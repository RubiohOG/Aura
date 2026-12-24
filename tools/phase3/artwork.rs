//! Run with artwork.py. Use a private test process and the native Now Playing API.
use objc::rc::{autoreleasepool, StrongPtr, WeakPtr};
use objc::runtime::{Object, BOOL, YES};
use objc::{class, msg_send, sel, sel_impl};
use souvlaki::{MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig};
use std::ffi::CStr;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

type Id = *mut Object;

#[link(name = "MediaPlayer", kind = "framework")]
extern "C" {
    static MPMediaItemPropertyArtwork: Id;
    static MPMediaItemPropertyTitle: Id;
    static MPNowPlayingInfoPropertyElapsedPlaybackTime: Id;
}

#[repr(C)]
#[derive(Copy, Clone)]
struct Size {
    width: f64,
    height: f64,
}

unsafe fn field(key: Id) -> Id {
    let center: Id = msg_send![class!(MPNowPlayingInfoCenter), defaultCenter];
    let info: Id = msg_send![center, nowPlayingInfo];
    msg_send![info, objectForKey: key]
}

#[track_caller]
fn wait_until(ready: impl Fn() -> bool) {
    let start = Instant::now();
    while !autoreleasepool(&ready) {
        assert!(
            start.elapsed() < Duration::from_secs(8),
            "Timed out waiting for Now Playing"
        );
        autoreleasepool(|| unsafe {
            let run_loop: Id = msg_send![class!(NSRunLoop), currentRunLoop];
            let date: Id = msg_send![class!(NSDate), dateWithTimeIntervalSinceNow: 0.02_f64];
            let _: () = msg_send![run_loop, runUntilDate: date];
        });
    }
}

fn publish(media: &mut MediaControls, title: &str, url: Option<&str>) {
    autoreleasepool(|| {
        media
            .set_metadata(MediaMetadata {
                title: Some(title),
                cover_url: url,
                artist: Some("Local recording"),
                album: Some("Playback tests"),
                duration: Some(Duration::from_secs(30)),
            })
            .unwrap();
        media
            .set_playback(MediaPlayback::Paused {
                progress: Some(MediaPosition(Duration::from_secs(7))),
            })
            .unwrap();
    });
}

fn check_image(path: &Path) -> (WeakPtr, WeakPtr) {
    autoreleasepool(|| unsafe {
        let artwork = field(MPMediaItemPropertyArtwork);
        assert!(!artwork.is_null());
        let bytes = std::fs::read(path).unwrap();
        let data: Id = msg_send![class!(NSData), dataWithBytes: bytes.as_ptr() length: bytes.len()];
        let raw: Id = msg_send![class!(NSImage), alloc];
        let reference = StrongPtr::new(msg_send![raw, initWithData: data]);
        let size: Size = msg_send![*reference, size];
        let expected: Id = msg_send![*reference, TIFFRepresentation];
        // Repeated retrieval after the original worker pool has drained.
        let image: Id = msg_send![artwork, imageWithSize: size];
        assert!(!image.is_null());
        let actual: Id = msg_send![image, TIFFRepresentation];
        let equal: BOOL = msg_send![actual, isEqualToData: expected];
        assert_eq!(equal, YES, "Cover pixels differ from the original");
        let title: Id = field(MPMediaItemPropertyTitle);
        let name: *const std::ffi::c_char = msg_send![title, UTF8String];
        assert!(!name.is_null());
        assert_eq!(CStr::from_ptr(name).to_bytes(), b"Current");
        let seconds: f64 = msg_send![
            field(MPNowPlayingInfoPropertyElapsedPlaybackTime),
            doubleValue
        ];
        assert_eq!(seconds, 7.0);
        (WeakPtr::new(artwork), WeakPtr::new(image))
    })
}

fn check_commands(enabled: bool) {
    autoreleasepool(|| unsafe {
        let center: Id = msg_send![class!(MPRemoteCommandCenter), sharedCommandCenter];
        let commands: [Id; 6] = [
            msg_send![center, playCommand],
            msg_send![center, pauseCommand],
            msg_send![center, togglePlayPauseCommand],
            msg_send![center, nextTrackCommand],
            msg_send![center, previousTrackCommand],
            msg_send![center, changePlaybackPositionCommand],
        ];
        for cmd in commands {
            let on: BOOL = msg_send![cmd, isEnabled];
            assert_eq!(on == YES, enabled);
        }
    })
}

fn attach(media: &mut MediaControls) -> std::sync::Weak<()> {
    let guard = Arc::new(());
    let weak = Arc::downgrade(&guard);
    autoreleasepool(|| {
        media
            .attach(move |_| {
                std::hint::black_box(&guard);
            })
            .unwrap()
    });
    check_commands(true);
    assert!(weak.upgrade().is_some(), "Handler released while active");
    weak
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let dir = Path::new(&args[1]);
    let url = &args[2];
    let mut media = MediaControls::new(PlatformConfig {
        display_name: "Artwork test",
        dbus_name: "artworktest",
        desktop_entry: None,
        hwnd: None,
    })
    .unwrap();
    let handler = attach(&mut media);
    publish(&mut media, "Earlier", Some(&format!("{url}/late.jpg")));
    wait_until(|| dir.join("loading").exists());
    publish(&mut media, "Current", Some(&format!("{url}/current.jpg")));
    wait_until(|| unsafe { !field(MPMediaItemPropertyArtwork).is_null() });
    let (art, image) = check_image(&dir.join("current.jpg"));
    std::fs::write(dir.join("continue"), []).unwrap();
    wait_until(|| dir.join("delivered").exists());
    let start = Instant::now();
    wait_until(|| start.elapsed() >= Duration::from_millis(600));
    check_image(&dir.join("current.jpg"));
    println!("Current image, title and playback position preserved after late response");

    publish(&mut media, "No cover", None);
    wait_until(|| art.load().is_null() && image.load().is_null());
    assert!(autoreleasepool(|| unsafe {
        field(MPMediaItemPropertyArtwork).is_null()
    }));
    println!("Artwork and image released after track change");

    publish(&mut media, "Invalid", Some(&format!("{url}/invalid.jpg")));
    wait_until(|| dir.join("invalid").exists());
    let start = Instant::now();
    wait_until(|| start.elapsed() >= Duration::from_millis(300));
    assert!(autoreleasepool(|| unsafe {
        field(MPMediaItemPropertyArtwork).is_null()
    }));
    publish(&mut media, "Current", Some(&format!("{url}/recovered.jpg")));
    wait_until(|| unsafe { !field(MPMediaItemPropertyArtwork).is_null() });
    check_image(&dir.join("current.jpg"));
    println!("Invalid image skipped and the next valid image displayed");

    publish(&mut media, "Last", Some(&format!("{url}/detach.jpg")));
    wait_until(|| dir.join("detaching").exists());
    autoreleasepool(|| media.detach().unwrap());
    check_commands(false);
    wait_until(|| handler.upgrade().is_none());
    std::fs::write(dir.join("done"), []).unwrap();
    wait_until(|| dir.join("detached").exists());
    let start = Instant::now();
    wait_until(|| start.elapsed() >= Duration::from_millis(600));
    assert!(autoreleasepool(|| unsafe {
        field(MPMediaItemPropertyArtwork).is_null()
    }));
    println!("Commands detached and pending cover discarded");
    for _ in 0..3 {
        let handler = attach(&mut media);
        autoreleasepool(|| media.detach().unwrap());
        check_commands(false);
        wait_until(|| handler.upgrade().is_none());
    }
    println!("Six commands enabled and disabled, no handler retained after four cycles");
}
