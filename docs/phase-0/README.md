# Playback bar experiment on macOS

This experiment asks whether a dark playback bar can follow the cover art without processing an unchanged backdrop every time the progress indicator moves. Keep the original branch and the reference binary available for comparison.

See the [initial measurements](results.md) for all playback modes and the [second pass](optimization.md) for the reduced blur allocation, matched screenshots and a rotating single-process comparison against both previous builds.

## Where the change belongs

| Responsibility | Existing code | Boundary |
| --- | --- | --- |
| Artwork | [art.rs](../../src/art.rs) and [ui/mod.rs](../../src/ui/mod.rs) | The worker provides a 64 × 64 tinted, blurred image and an accent. Reuse these after the active track check. Let the existing cover transition drive the colors. |
| Layout | [preset.rs](../../src/preset.rs) and [ui/mod.rs](../../src/ui/mod.rs) | The stock Aeri preset inherits a docked bar. A floating bar reserves its own slot and can be drawn over the page. Keep the current narrow-window layout as a fallback. |
| Controls | [ui/shell.rs](../../src/ui/shell.rs) | Keep the existing transport, seek, menu and volume actions. Changing the material must not start a second audio player or timer. |
| Drawing | [shader.rs](../../src/shader.rs) | OpenGL can blur a region of the current frame. The existing wgpu path, a flat background or disabled glass requires a readable tint. Verify the path actually drawn. |
| Playback | [ui/playback.rs](../../src/ui/playback.rs) and [ui/responses.rs](../../src/ui/responses.rs) | The queue, audio thread, network requests and lyric clock are independent of the experiment. No changes to these APIs are necessary. |
| Inactivity | [ui/integrations.rs](../../src/ui/integrations.rs) and [trim.rs](../../src/trim.rs) | Preserve the hidden-window schedule. Aeri can discard textures after 60 seconds. A new frame after that must redraw from current data. |
| Other modes | [ui/mini.rs](../../src/ui/mini.rs) and [ui/mod.rs](../../src/ui/mod.rs) | Mini and full screen have their own drawing paths. On macOS, use the OpenGL pill for lyrics. The expandable card is compiled for Windows only. |

## Reproducing the measurements

Build the original and the experimental revision on the same Mac. Keep separate paths to the two binaries. Use the same Rust toolchain, locked dependencies and production profile for both. The script requires Python 3, FFmpeg and the Xcode command line tools. Each output path must be new.

```sh
cargo build --release --locked
python3 tools/phase0/bench.py "$REFERENCE" target/phase0/reference original
python3 tools/phase0/bench.py target/release/ytm-rs target/phase0/candidate adaptive
python3 tools/phase0/bench.py target/release/ytm-rs target/phase0/bars bars --reference "$REFERENCE"
```

The runner uses the built-in development hooks, generated AAC audio, original timed test lines, and the repository's theme thumbnails served only on loopback. Each process has its own data folder and Discord is disabled. The app is muted. No change to system volume or login is needed. Aeri can still make normal background requests. Keep the test profiles, logs, binaries and credentials out of version control.

- **Modes.** The first two suites each run four instances together, one per mode. The script renders off screen at 1240 × 780, switches to the mini pill, uses the full-screen layout hook, or requests a minimized start. It never switches the user's desktop to full screen. The hidden process starts the local track by ID so it needs no mouse input.
- **Variants.** The third suite runs the original and three bars with the same media and static page background. Compare the variants within this batch. The CPU and GPU are shared, so the results characterize this workload. They cannot establish single-app battery life.
- **Timing.** Wait 15 seconds after launch. Aeri's input script finishes before sampling because it requests extra frames while active. Record three consecutive 120-second windows at one sample per second per process. Inspect the ready screenshots and playback logs before accepting the numbers. Keep transition tests separate.
- **Counters.** The sampler uses the process footprint in decimal MB, CPU time as a percentage of one core, interrupt wakeups, and CPU energy deltas from macOS. Convert millijoules per interval into average milliwatts by dividing by elapsed seconds. The [kernel accounting documentation](https://github.com/apple-oss-distributions/xnu/blob/main/doc/observability/recount.md) describes the CPU counter. It excludes the screen and cannot measure total GPU energy.
- **Decision.** Report the median and range of the three results for each mode. Compare CPU, memory, playback and visual behavior with the reference. If extra memory is needed, require repeatable energy savings above the observed variation before recommending the effect. A drop in blur passes alone is insufficient.

## Manual checks

Scroll the list, move over the controls, seek, change between contrasting covers, resize, open the queue and switch to the mini player and back. Check for stale images, flashes, overlapping controls and unexpected extra repaints. Test a rapid restore and another after more than 60 seconds. Compare a moving backdrop with a still one. Check playback on an audible output before drawing conclusions about interruptions. Keep observations separate from measured latencies.

## Trying the experiment

Use the built-in Aeri theme in dark mode. The experiment is inactive unless the environment variable below is set. Use a fresh data and music directory to keep the preview separate from a real profile.

```sh
profile="$(mktemp -d)"
mkdir "$profile/music"
printf '%s\n' '{"discord_enabled":"0","auto_update":"0","anim_bg":"0","reactive_bg":"0","appearance":"dark","mini_lyrics":"1"}' > "$profile/app.ron"
printf 'pill' > "$profile/mini_style"
export YTM_DATA_DIR="$profile" YTM_MUSIC_DIR="$profile/music"
export YTM_THEME=aeri YTM_APPEARANCE=dark
YTM_RUBIOH_GLASS=adaptive target/release/ytm-rs
```

- `tint` uses cover colors over a darker veil and skips the blur pass.
- `live` filters the current frame at each draw.
- `adaptive` does the same during interaction, cover transitions, buffering and background motion. After 450 ms of stillness, it can reuse the last valid filtered region. Each new second invalidates it on the next natural redraw to catch asynchronous arrivals. It creates no timer or second set of textures.
- Leave `YTM_RUBIOH_GLASS` unset to restore the stock layout. A light or flat theme follows the normal material path. On a dark non-flat background without OpenGL glass the experimental bar uses tint. `YTM_NO_GLASS=1` forces this fallback for testing.

Set `RUST_LOG=warn,ytm_rs=info,ytm_rs::shader=trace,ytm_rs::ui::glass_bar=trace` to distinguish `bar blur: live`, `refresh`, `reuse` and `tint` in the local log. Each `glass storage` entry reports the base dimensions of the blur textures and the full window when storage changes. Trace logging changes the workload. Keep it off during sampling.

Use the transitions suite to measure a separate three-cycle exercise of the mini player and the artwork, lyrics and queue views. Samples are 100 ms apart. Inspect captures and confirm transitions in the log. Scheduled input times are relative to the first frame and measurements start just after process launch. These peaks do not measure perceived latency. The script keeps injecting frames and its PNG exports can add CPU load, so never pool them with steady playback.

```sh
python3 tools/phase0/bench.py target/release/ytm-rs target/phase0/switch transitions --reference "$REFERENCE"
```

## Visual constraints

The design reference is concept 02. Use a graphite base (#0B0D13), a smoked layer, two soft reflections sampled from the art and a fine inner edge. The neutral center protects the time labels. Limit the brightest sampled channel to 172 and the gain on dark art to 2.6. For missing art, fall back to a neutral reflection. Keep the existing cover transition. Aim for 4.5:1 contrast for normal text and 3:1 for essential controls, including at the brighter ends.

Use 16 pt insets, an 88 pt bar, a 26 pt corner radius, a 60 pt square cover with a 10 pt radius, a 16 pt semibold title and 13 pt artist and time labels. The seek control sits inline from 1160 pt of available width. Narrower bars, long recordings and tempo controls keep the standard seek line. The inline variant omits the secondary Alt-hover popularity graph. The compact player and full-screen layouts retain their existing content. A future design should keep the active lyric or queue visible when hiding controls.
