# Phase 0 results on macOS

**Keep the bar experimental.** The adaptive path avoids repeated blur work on a still page and uses less CPU power than continuous filtering in this run. The data does not demonstrate a power saving over stock Aeri. Preserve the stock default. Test the cost of the floating layout, the area of the page drawn underneath, and the extra gradient separately before moving the design into the main window.

The reference was built from `a9677195a53a8f5b99aa328ff275dedf4d9dc0df`. Both release builds used Rust 1.97.1 and locked dependencies. Tests ran on an M5 Pro with 24 GB, macOS 27.3 (26C62), OpenGL 4.1 on Metal, a 1920 × 1080 main display, and AC power. See the [experiment notes](README.md) for reproduction steps.

## Playback bar comparison

| View | Build | Footprint (MB) | CPU (%) | CPU power (mW) | FPS |
|---|---|---:|---:|---:|---:|
| Main | Aeri | 189.9 (189.4–195.4) | 7.30 (7.21–7.48) | 31.5 (29.2–32.9) | 29.5 |
| Main | Tint | 198.9 (198.8–198.9) | 7.69 (7.63–7.89) | 32.3 (29.8–32.9) | 29.5 |
| Main | Continuous | 195.3 (195.3–195.3) | 9.02 (8.84–9.30) | 42.4 (38.5–42.8) | 29.5 |
| Main | Adaptive | 199.1 (199.1–200.2) | 7.92 (7.65–7.93) | 34.0 (30.6–34.3) | 29.5 |

Compare these four rows with one another. Each process played the same muted AAC test track against a still background. The median of three consecutive two-minute windows is followed by the minimum and maximum. The footprint uses decimal MB, CPU uses one core as 100%, and CPU power comes from process energy deltas. Frame rates are median log entries after warm-up. These figures do not represent total GPU or battery consumption.

In a separate trace with scrolling and a still backdrop, the adaptive bar reused the filtered texture on 349 eligible draws and refreshed it 9 times. There were 306 other live draws. With animation enabled there were 587 live draws and 0 cache hits. Traces also verified the fallback when glass was unavailable and the default layout without the experiment.

## Playback modes

| View | Build | Footprint (MB) | CPU (%) | CPU power (mW) | FPS |
|---|---|---:|---:|---:|---:|
| Main | Aeri | 198.1 (198.1–198.2) | 5.66 (5.46–5.87) | 33.6 (33.2–37.5) | 29.6 |
| Main | Adaptive | 184.1 (183.6–184.7) | 6.08 (5.72–6.18) | 37.0 (35.7–39.7) | 29.6 |
| Mini with lyrics | Aeri | 106.1 (106.1–106.2) | 1.83 (1.78–1.83) | 8.9 (8.7–9.5) | 29.6 |
| Mini with lyrics | Adaptive | 88.2 (88.2–88.2) | 1.78 (1.77–1.79) | 8.7 (8.5–9.1) | 29.6 |
| Full-screen lyrics | Aeri | 197.3 (195.8–197.4) | 9.76 (9.42–10.54) | 64.9 (62.7–71.8) | 58.4 |
| Full-screen lyrics | Adaptive | 200.6 (197.7–200.7) | 10.05 (9.09–10.30) | 67.1 (63.9–72.8) | 58.5 |
| Minimized | Aeri | 82.7 (82.6–82.7) | 1.42 (1.38–1.47) | 7.4 (6.8–7.9) | — |
| Minimized | Adaptive | 79.5 (79.5–79.5) | 1.38 (1.37–1.42) | 6.7 (6.6–7.1) | — |
| Covered | Aeri | 117.8 (117.8–117.8) | 1.35 (1.32–1.36) | 7.3 (7.0–7.6) | — |
| Covered | Adaptive | 118.4 (118.4–118.4) | 1.33 (1.30–1.33) | 7.4 (7.0–7.6) | — |

The first two groups of four processes ran in separate batches. The reference main profile had been used for a pilot. Different texture residency and cache history could account for differences in footprint. The extra covered-window pair ran under a separate opaque macOS window while the bar comparison ran. Only windows with confirmed playback and the expected screenshot were accepted. A failed start with two covered processes was discarded before repeating the entire bar comparison. The full-screen layout used Aeri's development hook. It did not change macOS Spaces.

## Transition peaks

| Transition | Aeri (MB) | Adaptive (MB) | Aeri (% CPU) | Adaptive (% CPU) |
|---|---:|---:|---:|---:|
| Enter mini | 223.0 | 227.3 | 14.8 | 13.6 |
| Leave mini | 215.0 | 219.2 | 23.8 | 23.4 |
| Open lyrics | 222.2 | 226.5 | 15.4 | 18.0 |
| Show artwork | 222.0 | 216.2 | 15.0 | 21.4 |
| Show queue | 222.0 | 216.2 | 14.7 | 17.0 |
| Close now playing | 221.5 | 215.8 | 17.9 | 18.2 |

Each cell shows the largest 100 ms sample in the first 1.6 seconds of three scheduled transitions after an extra round trip to warm up the mini player. These transitions ran in a normal window to confirm the return to the list. The clock starts near process launch. Input is relative to the first frame. Image captures follow each sampling interval. Use these as workload indicators only. An initial return from mini was delayed in both builds while the test window was off screen. The warm-up was excluded. The candidate measured 219.0, 219.1 and 219.2 MB after returning from mini and 215.2, 215.4 and 215.7 MB after closing now playing. A longer run would be needed to rule out gradual growth. At 780 pt the Downloads header had overlapping buttons in both builds. A thumbnail was temporarily missing in one fast skip test.

## Validation

- The locked build and Clippy check passed. The test suite reported 1,821 passed, 53 ignored and no failures. Dependencies still report warnings for vendored souvlaki and future compatibility of block 0.1.6.
- Tested the running app with contrasting artwork, long titles, resizing, scrolling, seeking, track changes, mini controls, lyrics, artwork, queue, and short and long restoration. The process counters and screenshots were collected with app audio muted.
- Before enabling the new bar, repeat in alternating single-instance runs with a visible window, actual native full screen and audible playback. Check real audio continuity, input latency, GPU load and Energy Impact on battery. Collection of CPU counters alone cannot resolve those questions.
