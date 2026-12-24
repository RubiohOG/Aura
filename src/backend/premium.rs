//! One subscription check per sign-in and channel. Playback may wait for the first
//! answer, but never for a retry. A prefetch can wait for the player in the background.

use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use tokio::sync::watch;
use tokio::time::Instant;

use super::{AskedAs, Backend, Found, Shared, Source, StreamSlot, Want};
use crate::quality::Origin;
use crate::webmusic;

const RETRIES: [u64; 4] = [5, 15, 60, 300];
const COOLDOWN: Duration = Duration::from_secs(300);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Status {
    Checking,
    Retrying,
    Standard,
    /// Subscription confirmed. The player can still be preparing.
    Premium,
    Ready,
    Failed(Instant),
}

struct Check {
    epoch: u64,
    status: watch::Receiver<Status>,
    task: tokio::task::AbortHandle,
}

impl Drop for Check {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[derive(Default)]
pub(super) struct Checks(Mutex<Option<Check>>);

impl Checks {
    fn subscribe(
        &self,
        epoch: u64,
        current: impl FnOnce() -> bool,
        start: impl FnOnce(watch::Sender<Status>) -> tokio::task::AbortHandle,
    ) -> Option<watch::Receiver<Status>> {
        let mut slot = self.0.lock().unwrap();
        if !current() {
            return None;
        }
        if let Some(check) = slot.as_ref()
            && check.epoch == epoch
            && !matches!(*check.status.borrow(), Status::Failed(at) if at.elapsed() >= COOLDOWN)
        {
            return Some(check.status.clone());
        }
        let (tx, status) = watch::channel(Status::Checking);
        *slot = Some(Check { epoch, status: status.clone(), task: start(tx) });
        Some(status)
    }

    pub(super) fn account_changed(&self, epoch: u64) {
        self.0.lock().unwrap().take_if(|c| c.epoch != epoch);
    }

    fn status(&self, epoch: u64) -> Option<Status> {
        self.0.lock().unwrap().as_ref().filter(|c| c.epoch == epoch).map(|c| *c.status.borrow())
    }
}

fn transient(status: Option<reqwest::StatusCode>) -> bool {
    // Don't retry an authorization failure or a rate limit on a short timer.
    status.is_none_or(|s| s.is_server_error() || s == reqwest::StatusCode::REQUEST_TIMEOUT)
}

async fn check<F: Future<Output = anyhow::Result<bool>>>(tx: &watch::Sender<Status>, mut request: impl FnMut() -> F) -> bool {
    let mut delays = RETRIES.into_iter();
    loop {
        match request().await {
            Ok(premium) => {
                log::info!("account has Premium: {premium}");
                tx.send_replace(if premium { Status::Premium } else { Status::Standard });
                return premium;
            }
            Err(e) => {
                let status = e.downcast_ref::<reqwest::Error>().and_then(|e| e.status());
                let Some(seconds) = delays.next().filter(|_| transient(status)) else {
                    log::warn!("Premium check failed: {e:#}");
                    tx.send_replace(Status::Failed(Instant::now()));
                    return false;
                };
                log::warn!("Premium check failed: {e:#}, retrying in {seconds}s");
                tx.send_replace(Status::Retrying);
                tokio::time::sleep(Duration::from_secs(seconds)).await;
            }
        }
    }
}

async fn first_answer(mut status: watch::Receiver<Status>) -> bool {
    status.wait_for(|s| *s != Status::Checking).await.is_ok_and(|s| matches!(*s, Status::Premium | Status::Ready))
}

impl Backend {
    fn premium_check(&self, session: &webmusic::Session) -> Option<watch::Receiver<Status>> {
        let epoch = self.api.epoch();
        let current =
            || self.api.account().is_some_and(|s| s.same_login(session) && s.channel() == session.channel()) && self.api.epoch() == epoch;
        self.premium.subscribe(epoch, current, |tx| {
            let (api, player) = (self.api.clone(), self.jsc.clone());
            self.rt
                .spawn(async move {
                    // Pick up cookies refreshed during a delay, never a different account.
                    let premium = check(&tx, || async {
                        let Some(session) = api.account().filter(|_| api.epoch() == epoch) else {
                            return Ok(false);
                        };
                        session.is_premium(&crate::proxy::http()).await
                    })
                    .await;
                    if premium && api.epoch() == epoch {
                        match player.warm(&crate::proxy::http()).await {
                            Ok(()) => {
                                tx.send_replace(Status::Ready);
                            }
                            Err(e) => log::warn!("solver warm-up failed: {e:#}"),
                        }
                    }
                })
                .abort_handle()
        })
    }

    pub fn warm_signed_in(&self) {
        let Some(session) = self.api.account() else { return };
        // If preparation failed after a positive answer, a later play can try it again.
        if let Some(status) = self.premium_check(&session)
            && status.has_changed().is_err()
            && *status.borrow() == Status::Premium
            && !self.jsc.ready()
        {
            let player = self.jsc.clone();
            self.rt.spawn(async move {
                if let Err(e) = player.warm(&crate::proxy::http()).await {
                    log::warn!("solver warm-up failed: {e:#}");
                }
            });
        }
    }

    pub(super) fn known_not_premium(&self) -> bool {
        self.premium.status(self.api.epoch()) == Some(Status::Standard)
    }

    pub(super) fn not_premium_as_of(&self, epoch: u64) -> bool {
        self.premium.status(epoch) == Some(Status::Standard) && self.api.epoch() == epoch
    }

    pub(super) async fn is_premium(&self, session: &webmusic::Session) -> bool {
        let epoch = self.api.epoch();
        let Some(status) = self.premium_check(session) else { return false };
        first_answer(status).await && self.api.epoch() == epoch
    }
}

/// Only the standard stream in the prefetch slot can be replaced. Play and gapless
/// handoff take it out of that slot before either starts using it.
pub(super) struct Pending(watch::Receiver<Status>);

impl Backend {
    pub(super) async fn pending_premium(&self, restored: bool) -> Option<Pending> {
        let session = self.api.account()?;
        let mut status = self.premium_check(&session)?;
        if restored {
            // Give the initial check and player preparation a head start at launch.
            // A timeout releases the standard prefetch immediately.
            let _ = status.wait_for(|s| !matches!(s, Status::Checking | Status::Premium)).await;
        }
        let pending = matches!(*status.borrow(), Status::Checking | Status::Retrying | Status::Premium);
        pending.then_some(Pending(status))
    }

    pub(super) async fn upgrade_prefetch(&self, pending: Pending, asked: AskedAs, id: &str, old: Weak<Shared>, restored: Option<Duration>) {
        if !pending.ready().await {
            return;
        }
        let stale = || self.asked_as() != asked || !matches_slot(&self.prefetched.lock().unwrap(), &old);
        if stale() || self.refused(id, Source::WebMusic) {
            return;
        }
        let stream = match self.resolve_from(Source::WebMusic, id, Want::Play, &stale).await {
            Ok(s) if s.info.is_premium() && !stale() => s,
            Ok(_) => return,
            Err(e) => {
                log::debug!("keeping standard prefetch: {e:#}");
                return;
            }
        };
        let next = self.start_stream(id, Found::Url(Source::WebMusic, stream), true);
        install_upgrade(&self.prefetched, &old, next, restored, || self.asked_as() == asked).await;
    }
}

impl Pending {
    async fn ready(mut self) -> bool {
        // The sender also closes on sign-out, a negative answer or exhausted retries.
        self.0.wait_for(|s| *s == Status::Ready).await.is_ok()
    }
}

/// Keep the old audio playable until the replacement has downloaded and, for
/// a restored song, warmed its saved position. A late upgrade never wins over Play.
async fn install_upgrade(
    slot: &StreamSlot,
    old: &Weak<Shared>,
    next: Arc<Shared>,
    restored: Option<Duration>,
    current: impl FnOnce() -> bool,
) {
    let buffer = next.clone();
    let warm = tokio::task::spawn_blocking(move || {
        buffer.warm_head(Duration::from_secs(8));
        if buffer.head_in_memory().is_zero() || buffer.error().is_some() || buffer.cancelled() {
            return false;
        }
        restored.filter(|at| !at.is_zero()).is_none_or(|at| crate::stream::warm_at(&buffer, at).is_ok())
    });
    let ready = matches!(tokio::time::timeout(Duration::from_secs(12), warm).await, Ok(Ok(true)));
    let mut slot = slot.lock().unwrap();
    if ready
        && current()
        && next.error().is_none()
        && !next.cancelled()
        && let Some((_, stream)) = slot.as_mut()
        && Arc::as_ptr(stream) == old.as_ptr()
    {
        std::mem::replace(stream, next).cancel();
        log::debug!("upgraded prefetch to Premium");
    } else {
        next.cancel();
    }
}

pub(super) fn standard(s: &Shared) -> bool {
    s.info().is_some_and(|info| matches!(info.origin, Origin::Stream | Origin::Cached { premium: false }))
}

fn matches_slot(slot: &Option<(String, Arc<Shared>)>, old: &Weak<Shared>) -> bool {
    slot.as_ref().is_some_and(|(_, s)| Arc::as_ptr(s) == old.as_ptr())
}
#[cfg(test)]
mod tests {
    use super::super::{take_prefetched, usable_prefetch};
    use super::*;
    use crate::quality::{Codec, StreamInfo};
    use std::future::ready;

    fn audio(origin: Origin) -> Arc<Shared> {
        let s = Shared::new(1_000_000, 180_000, None, false, true);
        s.set_info(StreamInfo::new(Codec::Aac, None, None, origin));
        s
    }

    fn slot(s: &Arc<Shared>) -> StreamSlot {
        Arc::new(Mutex::new(Some(("v".into(), s.clone()))))
    }

    fn buffered() -> Arc<Shared> {
        let s = audio(Origin::Premium);
        s.put_for_test(0, bytes::Bytes::from_static(b"first"));
        s.put_for_test(1, bytes::Bytes::from_static(b"second"));
        s
    }

    #[tokio::test(start_paused = true)]
    async fn a_timeout_releases_playback_and_recovers_without_another_request() {
        let checks = Checks::default();
        let start = Instant::now();
        let status = checks
            .subscribe(
                1,
                || true,
                |tx| {
                    tokio::spawn(async move {
                        let mut replies = [Err(anyhow::anyhow!("timeout")), Ok(true)].into_iter();
                        if check(&tx, || ready(replies.next().unwrap())).await {
                            tx.send_replace(Status::Ready);
                        }
                    })
                    .abort_handle()
                },
            )
            .unwrap();
        let other = checks.subscribe(1, || true, |_| panic!("duplicate check")).unwrap();
        assert!(!first_answer(other).await);
        assert_eq!(checks.status(1), Some(Status::Retrying));
        assert_eq!(start.elapsed(), Duration::ZERO);
        let old = audio(Origin::Stream);
        let prefetched = slot(&old);
        assert!(Pending(status.clone()).ready().await);
        assert_eq!(start.elapsed(), Duration::from_secs(5));
        assert!(first_answer(status).await);
        tokio::time::resume();
        let next = Shared::from_bytes(include_bytes!("../testdata/opus-chirp.webm").to_vec(), 2018, None);
        next.set_info(StreamInfo::new(Codec::Opus, Some(774), None, Origin::Premium));
        assert!(next.opus);
        install_upgrade(&prefetched, &Arc::downgrade(&old), next.clone(), Some(Duration::from_millis(750)), || true).await;
        assert!(old.cancelled());
        let play = take_prefetched(&prefetched, "v", None, |s| usable_prefetch(s, true)).unwrap();
        assert!(Arc::ptr_eq(&play, &next) && !play.cancelled());
    }

    #[tokio::test(start_paused = true)]
    async fn failures_back_off_and_stop_until_a_later_demand() {
        let checks = Checks::default();
        let start = Instant::now();
        let status = checks
            .subscribe(
                7,
                || true,
                |tx| {
                    tokio::spawn(async move {
                        let mut attempts = 0;
                        check(&tx, || {
                            attempts += 1;
                            assert_eq!(start.elapsed().as_secs(), [0, 5, 20, 80, 380][attempts - 1]);
                            ready(Err(anyhow::anyhow!("offline")))
                        })
                        .await;
                    })
                    .abort_handle()
                },
            )
            .unwrap();
        assert!(!Pending(status).ready().await);
        assert_eq!(start.elapsed(), Duration::from_secs(380));
        assert!(matches!(checks.status(7), Some(Status::Failed(_))));
        checks.subscribe(7, || true, |_| panic!("cooldown ignored")).unwrap();
        tokio::time::advance(COOLDOWN).await;
        let fresh = checks
            .subscribe(
                7,
                || true,
                |tx| {
                    tokio::spawn(async move {
                        tx.send_replace(Status::Ready);
                    })
                    .abort_handle()
                },
            )
            .unwrap();
        assert!(first_answer(fresh).await);
    }

    #[tokio::test(start_paused = true)]
    async fn a_negative_answer_is_final_and_does_not_trigger_a_refresh() {
        let (tx, status) = watch::channel(Status::Checking);
        let start = Instant::now();
        assert!(!check(&tx, || ready(Ok(false))).await);
        drop(tx);
        assert_eq!(*status.borrow(), Status::Standard);
        assert!(!first_answer(status.clone()).await);
        assert!(!Pending(status).ready().await);
        assert_eq!(start.elapsed(), Duration::ZERO);
    }

    #[test]
    fn only_transient_errors_get_automatic_retries() {
        use reqwest::StatusCode as Code;
        for status in [None, Some(Code::REQUEST_TIMEOUT), Some(Code::SERVICE_UNAVAILABLE)] {
            assert!(transient(status));
        }
        for status in [Code::UNAUTHORIZED, Code::FORBIDDEN, Code::TOO_MANY_REQUESTS] {
            assert!(!transient(Some(status)));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn account_change_cancels_the_timer_and_rejects_late_subscribers() {
        let checks = Checks::default();
        let status = checks
            .subscribe(
                1,
                || true,
                |tx| {
                    tokio::spawn(async move {
                        check(&tx, || ready(Err(anyhow::anyhow!("timeout")))).await;
                    })
                    .abort_handle()
                },
            )
            .unwrap();
        assert!(!first_answer(status.clone()).await);
        let now = Instant::now();
        checks.account_changed(2);
        assert!(!Pending(status).ready().await);
        assert_eq!(now.elapsed(), Duration::ZERO);
        assert_eq!(checks.status(1), None);
        assert!(checks.subscribe(1, || false, |_| panic!("stale session")).is_none());
    }

    #[test]
    fn refresh_only_targets_standard_youtube_audio() {
        for origin in [Origin::Stream, Origin::Cached { premium: false }] {
            assert!(standard(&audio(origin)));
        }
        for origin in [
            Origin::Premium,
            Origin::Cached { premium: true },
            Origin::Downloaded { ext: "opus".into() },
            Origin::Podcast,
            Origin::Source { name: "local".into() },
        ] {
            assert!(!standard(&audio(origin)));
        }
        assert!(!usable_prefetch(&audio(Origin::Stream), true));
        let next = buffered();
        assert!(usable_prefetch(&next, true));
        next.fail_for_test("refused", true, true);
        assert!(!usable_prefetch(&next, true));
    }

    #[tokio::test]
    async fn a_broken_download_or_settings_change_keeps_the_previous_buffer() {
        for (failed, current) in [(true, true), (false, false)] {
            let old = audio(Origin::Stream);
            let prefetched = slot(&old);
            let next = buffered();
            if failed {
                next.fail_for_test("offline", false, false);
            }
            install_upgrade(&prefetched, &Arc::downgrade(&old), next.clone(), None, || current).await;
            assert!(matches_slot(&prefetched.lock().unwrap(), &Arc::downgrade(&old)));
            assert!(!old.cancelled() && next.cancelled());
        }
    }

    #[tokio::test]
    async fn a_broken_seek_never_replaces_the_restored_song() {
        let old = audio(Origin::Stream);
        let prefetched = slot(&old);
        let next = Shared::new(64, 2000, None, true, true);
        next.set_info(StreamInfo::new(Codec::Opus, Some(774), None, Origin::Premium));
        next.put_for_test(0, bytes::Bytes::from_static(&[0; 64]));
        install_upgrade(&prefetched, &Arc::downgrade(&old), next.clone(), Some(Duration::from_secs(1)), || true).await;
        assert!(matches_slot(&prefetched.lock().unwrap(), &Arc::downgrade(&old)));
        assert!(!old.cancelled() && next.cancelled());
    }

    #[tokio::test]
    async fn play_or_another_prefetch_wins_even_for_the_same_song() {
        let old = audio(Origin::Stream);
        let prefetched = slot(&old);
        let playing = take_prefetched(&prefetched, "v", None, |_| true).unwrap();
        let other = audio(Origin::Stream);
        *prefetched.lock().unwrap() = Some(("v".into(), other.clone()));
        let next = buffered();
        install_upgrade(&prefetched, &Arc::downgrade(&old), next.clone(), None, || true).await;
        assert!(!playing.cancelled() && !other.cancelled() && next.cancelled());
        assert!(matches_slot(&prefetched.lock().unwrap(), &Arc::downgrade(&other)));
    }
}
