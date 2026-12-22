# Adaptive glass on macOS, second pass

This is a follow-up to the [first comparison](results.md). Keep the stock preset available by leaving `YTM_RUBIOH_GLASS` unset. The preview uses a separate test profile and opts in with `YTM_RUBIOH_GLASS=adaptive`. The timing, the appearance and the playback engine are unchanged.

## What changed

- Allocate the shared OpenGL blur pyramid only after computing the visible crop. The experimental bar is at the bottom of the framebuffer. Keep all columns but reserve rows only through the top of the padded, grid-aligned crop. Use the allocated height for the sampled texture coordinates. Keep the screen dimensions for the clip and viewport.
- Grow back to full height if an unrelated panel needs the shared textures. Keep that capacity for this window size to avoid reallocating twice per frame. A resize invalidates the filtered content even when the new crop occupies the same number of rows. The existing hidden-window cleanup releases the capacity.
- Retain one highlight mesh per bar. Share its vertices and indices across progress updates while the two colors, radius and rectangle are identical. A different cover can replace the entry but never appends to a history.
- The inline seek control already encloses its knob. Extend its hit area by the knob radius at each end and use the same painter and input target as the track. Keep the separate layer for the narrow layout. Avoid laying out the unused time label on wide bars.

## Texture storage

The log line `glass storage` gives the base dimensions of the six RGBA8 textures. For level i from 1 through 6, the bytes are `max(1, width >> i) * max(1, rows >> i) * 4`. These figures exclude driver alignment, the framebuffer, thumbnails and allocations for other surfaces.

| Window in pixels | Old rows | New rows | Old bytes | New bytes | Reduction |
|---|---:|---:|---:|---:|---:|
| 781 × 595 | 595 | 224 | 616,736 | 232,768 | 62.3% |
| 1240 × 780 | 780 | 224 | 1,288,484 | 370,164 | 71.3% |
| 1536 × 940 | 940 | 224 | 1,923,840 | 458,592 | 76.2% |

The crop height depends on the scale, the bar and its blur radius. The values above apply to this display and preset.

## Reproduction

Keep the original Aeri binary and the previous phase 0 binary at separate paths. Use the same release profile for all three builds. From the repository root, set `REFERENCE` and `PREVIOUS` to those binaries, then run the following with a new output directory.

```sh
cargo build --release --locked
python3 tools/phase0/bench.py target/release/ytm-rs target/phase0/serial compare --reference "$REFERENCE" --previous "$PREVIOUS"
```

The runner launches each build alone with a fresh profile, a muted 480-second AAC fixture and the same still backdrop. It waits 15 seconds, samples once per second for 120 seconds, and terminates the child. It rotates the order across three runs. Inspect each ready image, log and frame rate before accepting raw counters. The 120-second default is for comparisons. The optional `--seconds` flag allows shorter diagnostics.

## Matched captures

Use the same isolated profiles and fixtures as the main window runs. Set the following input sequence in place of the usual script for each build. Wait for the process to quit before switching builds.

```sh
export YTM_SCRIPT="1.5:c:310,204;2.2:m:26,590;3:k:Space;3.8:k:0;6:s:idle;6.5:m:540,501;7:w:9;9:s:scrolled;10:w:-9;11.5:m:26,590;13:s:again;13.5:r:781,595;16:s:small;16.5:r:1536,940;19:s:big;20:r:1240,780;22:s:restored;23:c:295,363;26:s:red;27:q"
```

Compare RGB values in rows [height − 104, height − 16) and columns [16, width − 16) at this display scale. The seventh image is subject to playback timing.

## Checks

Two added unit tests cover allocation growth and reset, and replacement of a single cached mesh when its inputs change. The locked test suite produced 1,823 passes, 53 ignored tests and no failures. Clippy passed with warnings denied for the application. The existing dependencies still report warnings for vendored souvlaki and future compatibility of block 0.1.6.

In separate release runs, the RGB values of the bar matched exactly between previous and current builds in six paused captures including a scroll, return, two resizes and restoration. A first playing capture differed in 32 of 106,304 pixels by at most 4 levels per channel. Some thumbnails were missing in a separate test with concurrent windows. Repeating the entire comparison with only one running instance at a time yielded identical RGB values across all seven bar crops, including the playing capture. The trace from the optimized run showed 1,061 reuses, 28 refreshes and 512 live draws. Trace counts include scripted repaints and are separate from steady playback measurements.

Manual inspection of scripted controls covered seeking and dragging both ways, rapid song changes, switching to the mini player and back, the queue, the full-screen layout hook and restoring after 2 and 66 seconds. With motion enabled the trace showed only live draws. With glass disabled the bar used tint. The regular layout still loaded without the opt-in flag. The packaged preview was launched through macOS with an isolated profile.


## Serial results

Apple M5 Pro, 24 GB, macOS 27.3, OpenGL 4.1 on Metal, 1240 × 780, AC power. Each cell reports the median and range of three independent runs. Within a run, memory is the median physical footprint in decimal MB, CPU is the mean as a share of one core, and CPU power is the process energy delta divided by elapsed time. The frame rate is the median of the five-second log entries after warm-up.

| Build | Footprint (MB) | CPU (%) | CPU power (mW) | FPS |
|---|---:|---:|---:|---:|
| Stock Aeri | 193.6 (192.5–200.1) | 8.08 (7.62–8.35) | 29.2 (27.2–30.2) | 29.4 (29.4–29.5) |
| First adaptive bar | 196.5 (195.7–201.8) | 8.67 (8.05–8.74) | 30.7 (29.8–34.9) | 29.4 (29.4–29.5) |
| Optimized adaptive bar | 194.7 (194.2–195.0) | 8.60 (8.57–8.64) | 28.9 (28.5–32.6) | 29.4 (29.4–29.4) |

All three runs used less memory and CPU power than the corresponding first-prototype runs. The median difference in footprint was 1.87 MB, while the CPU share changed by only 0.07 percentage points. The ranges of CPU power overlap. Relative to stock Aeri the median footprint is still 1.05 MB higher and CPU time is 0.52 percentage points higher. A 0.28 mW difference in median CPU power is smaller than the variation between runs. Keep the optimized bar opt-in.

One nonplaying thumbnail arrived late in the first prototype's first run and in stock Aeri's second run. All eight thumbnails were cached by 15.2 seconds into sampling. Recomputing the last 90 seconds of every run gave median footprints of 193.61 MB for stock, 196.53 MB for the first prototype and 194.66 MB for the optimized bar. Corresponding CPU power was 28.91, 30.42 and 28.62 mW. The decision is unchanged.

These are muted, automated background runs. No audio continuity, whole-GPU energy or battery-life claim follows from them. Compare runs within this batch only. The first experiment used concurrently running processes.
