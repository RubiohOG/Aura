<div align="center">
  <img src="assets/icon/onda.png" width="92" alt="Aura waveform">
  <h1>Aura <sub>by Rubioh</sub></h1>
  <p>A native YouTube Music player for macOS, built in Rust.</p>
  <p><strong>0.6.0 Beta 3</strong> &nbsp; · &nbsp; Apple silicon &nbsp; · &nbsp; Source only</p>
  <p><a href="#building-from-source">Build on Mac</a> &nbsp; · &nbsp; <a href="CHANGELOG.md">What's new</a> &nbsp; · &nbsp; <a href="PRIVACY.md">Privacy</a> &nbsp; · &nbsp; <a href="#feedback">Feedback</a></p>
</div>

![Aura Home with a violet glass sidebar, the album grid and the playback queue](docs/readme/aura/home.png)

## Pick up where you left off

**Home** opens with your YouTube Music shelves. Browse your history and favorite artists in **Discover**, or head to **Explore** for mixes and new recommendations. Open an album, follow an artist, then go back to your place in the results.

The cover sets the color of the glass, sidebar icon and player. A thin seek bar follows the top edge of the player. Hover to preview a position or drag to move through a track.

## Follow the lyrics

Open the full-screen player to see synced lyrics when available. Switch to the queue or leave just the artwork on screen. The controls fade when you stop moving the pointer.

![Full-screen player with album artwork and a highlighted lyric line](docs/readme/aura/lyrics.png)

## Keep the music close

The floating mini player keeps playback controls within reach while you work. Turn on lyrics to follow the current line when the controls fade.

<p align="center">
  <img src="docs/readme/aura/mini.png" alt="Mini player showing the track and controls" width="291">
  &nbsp;&nbsp;&nbsp;
  <img src="docs/readme/aura/mini-lyrics.png" alt="Mini player showing the current lyric line" width="217">
</p>

Adjust **Adaptive glass**, **Immersive player** and **Reduce playback animations** independently in **Settings → Appearance**. The **Premium** badge reflects the current audio source. Quality depends on your account, the track and the stream YouTube Music provides.

<sub>Captured in Aura using a local demo catalog, original artwork and sample lyrics.</sub>

## Building from source

This beta is available as source code. There is no public signed installer. The macOS build uses manual updates.

On an Apple silicon Mac, install the Xcode Command Line Tools and [stable Rust](https://rustup.rs/). Build with the locked dependencies from the repository root.

```sh
git clone https://github.com/RubiohOG/Aura.git
cd Aura
cargo build --locked --release
```

Try Aura with a separate profile before signing in. The executable keeps its original name.

```sh
YTM_DATA_DIR="$(mktemp -d)" ./target/release/ytm-rs
```

For regular use, see the [Mac packaging and upgrade guide](docs/phase-4/releases.md). Keep your signing identity consistent across upgrades to preserve Keychain access. Read [how Aura stores your session](PRIVACY.md#your-google-session-on-macos) before moving profile files.

## Feedback

[Report a bug](https://github.com/RubiohOG/Aura/issues/new?template=bug_report.yml) · [Suggest an improvement](https://github.com/RubiohOG/Aura/issues/new?template=feature_request.yml) · [Report a security issue privately](SECURITY.md)

Rubioh maintains Aura as a personal project. Feedback is welcome through Issues. Development stays with the maintainer. Please keep account details, logs and session files out of public reports.

## Development

- [Build checks and maintenance](CONTRIBUTING.md)
- [Design, playback tests and release documentation](docs/README.md)
- [Version history](CHANGELOG.md)

## Credits and license

Aura is an independent, unofficial client. It is not affiliated with Google or YouTube. Changes to YouTube Music can affect playback and sign-in.

Aura is a macOS fork of [Aeri](https://github.com/grapedjuice/ytm-rs). Thanks to the original contributors and [projects behind Aeri](README-Aeri.md#acknowledgements). The [GNU General Public License v3.0](LICENSE) applies.
