<div align="center">
  <img src="assets/icon/onda.png" width="100" alt="Aura's Onda icon">
  <h1>Aura <small>by Rubioh</small></h1>
  <p>A native YouTube Music player for macOS, built in Rust.</p>
  <p><a href="https://github.com/RubiohOG/yt-music-by-rubioh/releases/tag/v0.6.0-beta.1">0.6.0 Beta</a> · <a href="#building-from-source">Build on Mac</a> · <a href="PRIVACY.md">Privacy</a> · <a href="LICENSE">GPL-3.0</a></p>
</div>

Aura is a macOS fork of [Aeri](https://github.com/grapedjuice/ytm-rs). It uses egui for the interface and rodio for playback. The main window, full-screen player, and floating mini player share a dark interface that picks up colors from the current artwork.

**0.6.0 Beta is a source release for developers.** This release contains the source code, tests, and packaging tools. There is no signed public installer. The Mac build uses manual updates. Earlier development notes refer to this project as YT Music by Rubioh.

## Listening in Aura

- **Discover** brings recent plays and new releases together. Your Artists uses listening history and can fill gaps with artists you follow. Recommended for You mixes familiar artists with new suggestions.
- **Explore** puts personalized mixes and artist suggestions ahead of charts when YouTube Music provides them.
- **Switch players** to read synced lyrics, check the queue, or leave the artwork on screen. Under **Settings › Appearance**, try **Adaptive glass**, **Immersive player**, and **Reduce playback animations** independently.
- **Premium** in the top bar describes the current audio source. Availability depends on your account, the track, and the stream YouTube Music returns.

## Building from source

On a Mac with a recent stable [Rust toolchain](https://rustup.rs/) and the Xcode Command Line Tools, check out the beta and build with the locked dependencies.

```sh
git clone --branch v0.6.0-beta.1 --single-branch https://github.com/RubiohOG/yt-music-by-rubioh.git
cd yt-music-by-rubioh
cargo build --locked --release
```

For a first look, start the executable with a separate test profile. The executable retains the upstream name. This command leaves the profile of an installed copy alone.

```sh
test_profile=$(mktemp -d) && YTM_DATA_DIR="$test_profile" ./target/release/ytm-rs
```

For a local app bundle, see the [Mac signing and validation guide](docs/phase-3/validacion-macos.md). Use your own signing identity consistently across builds. The bundle identifier is `com.rubioh.ytmusic`. Replacing a signed installation with a differently signed build can interrupt Keychain access.

## Session storage

The default profile is `~/Library/Application Support/yt-music-by-rubioh`. Aura stores the encrypted Google session in that profile and a separate key in the macOS login Keychain. Routine cookie updates reuse the key in memory. An older installation may require a one-time authorization to migrate its session. If the Keychain is unavailable at launch, Aura can open with limited access.

Keep your profile, logs, certificates, and signing configuration out of bug reports. See [Privacy](PRIVACY.md) for the services involved.

## Development

Run the following checks on macOS with Python 3 available.

```sh
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
python3 -B tools/phase3/test_aura_sign.py
```

- [Release process and recovery](docs/phase-4/releases.md)
- [Design and player modes](docs/phase-2/README.md)
- [Playback stability](docs/phase-3/estabilidad.md) and [artwork memory tests](docs/phase-3/portadas-macos.md)
- [Contribution guidelines](CONTRIBUTING.md)

## Credits and license

Aura is an unofficial client and is independent of Google and YouTube. Changes to their services can affect sign-in, recommendations, and playback. The focus of this beta is macOS on Apple silicon.

Aura retains Aeri's [GPL-3.0 license](LICENSE). Thanks to the Aeri contributors and the projects listed in the [original README and acknowledgments](README-Aeri.md#acknowledgements). That document describes upstream Aeri, including its own downloads and benchmarks.
