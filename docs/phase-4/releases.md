# Aura releases for macOS

## 0.6.0 Beta 3

Aura targets Apple silicon. The public release contains source. The local installer uses Apple Development signing for a personal Mac. Keep the disk image, signing configuration, test reports and recovery copy outside Git. Updates are manual.

### Check the candidate

The Tests workflow runs both checks on every change to main, including documentation edits. The `Aura project checks` job validates links, labels and comparison tools. The `Aura macOS` job runs Clippy and the tests on an Intel Mac and checks all Rust targets for Apple silicon. This keeps the default workflow independent of the hosted Apple silicon queue.

Run Clippy, the full test suite and the installed app on Apple silicon before release. For an additional native run in GitHub Actions, choose Tests, select Run workflow and enable the Apple silicon option. A cross-check on Intel cannot exercise native playback or Keychain behavior.

### Prepare release notes

Put the current version first in [CHANGELOG.md](../../CHANGELOG.md). Use a level-two heading such as `## 0.6.0 Beta 3 · macOS candidate` or `## 0.6.0`. Include short bullets for the update card. Aura bundles the current entry and displays it offline. After dismissing the card, open **Settings → About → What's new** to read it again. The GitHub link opens Aura's full changelog.

### Package an upgrade

Start from a clean checkout with stable Rust, Python 3, Swift and the Mac command line tools. Packaging uses a temporary Python environment. The installed player does not use Python or dmgbuild.

1. Complete the [development checks](../../README.md#development) and test the app. Follow the [Mac validation notes](../phase-3/validacion-macos.md) for a signed upgrade rehearsal.
2. Keep the same Apple Development identity as the existing installation. The local file `~/.config/aura/signing.env` supplies `RUBIOH_SIGN_IDENTITY` (certificate fingerprint) and `RUBIOH_TEAM_ID`. Store the two assignments as plain text, one per line, accessible only to your user. Never commit signing material.
3. Choose a new output directory outside the checkout. The script refuses an existing output or an incompatible previous app.

```sh
work=$(mktemp -d)
python3 -m venv "$work/packaging"
"$work/packaging/bin/python" -m pip install dmgbuild==2.0.0
export PATH="$work/packaging/bin:$PATH"
sh macos/package-aura.sh "$HOME/Documents/Aura Releases/0.6.0/Beta 3" /Applications/Aura.app
```

A first local bundle can be built with `sh macos/rubioh.sh target/release/ytm-rs "$work/first" --first-development` after a release build. Use that signed bundle as the previous app for packaging. Never install a rehearsal bundle signed with `--test-adhoc`.

The script verifies the application signature, disk image, Applications link and mounted executable. It writes the disk image, `SHA256SUMS` and the source revision in `COMMIT`. Run `shasum -a 256 -c SHA256SUMS` inside the output directory before installation. Keep one verified, compressed copy of the previous signed app. Quit Aura, drag the new app into Applications and eject the disk image before opening Aura.

### Validate and recover

Test a fresh profile and rehearse the signed replacement in a temporary directory before upgrading. Keep `com.rubioh.ytmusic`, the team identity and the default profile path unchanged. Verify that every enabled appearance setting, the queue and the encrypted session survive. Check playback quality on an eligible track and run `python3 -B tools/phase3/session_check.py --two-cycles` after two full renewal intervals. Check again after a coordinated Mac restart.

If the upgrade fails, quit Aura and restore the verified app archive to Applications. Recheck the signature and launch once with a separate profile. Never restore stale credentials or override a pending sign-out. Stop if the older app cannot read the newer profile format.

Spend five to seven days using the candidate. A known functional issue or an unverified essential check blocks the stable release. Repeat affected tests after fixes. Only minor cosmetic issues can carry over. Rebuild and recheck the final signed app before publishing the stable source tag.

## Previous local build · 0.6.0 Beta 2

The [Mac review and measurements](beta-2-macos.md) cover the local `0.6.0-beta.2` build (`0.6.0b2`). The first beta remains the published version.

## 0.6.0 Beta

The first Aura source release consolidates the Mac interface, player modes, Premium handling, encrypted session storage, and the test tools used during development. The public release contains no personal profile or development signing identity.

| Component | First beta |
| --- | --- |
| GitHub release | Aura 0.6.0 Beta |
| Git tag | `v0.6.0-beta.1` |
| Cargo package and About | `0.6.0-beta.1` |
| Mac short version | `0.6.0` |
| Mac build version | `0.6.0b1` |
| Bundle identifier | `com.rubioh.ytmusic` |

The package name and executable remain `ytm-rs`. Keep the bundle identifier and profile directory stable across upgrades. The application version comes from Cargo. The Mac packaging script translates its beta suffix for Info.plist.

## Recover the source

To inspect or rebuild the first beta without overwriting local work, create a separate worktree from a clone of this fork.

```sh
git fetch origin tag v0.6.0-beta.1
git worktree add --detach ../aura-060-beta1 v0.6.0-beta.1
cd ../aura-060-beta1
cargo build --locked --release
```

The tag recovers the source and dependency lockfile. User data lives outside Git. For testing, use a separate profile as shown in the [build instructions](../../README.md#building-from-source). A previous build may be unable to read a later session format. Keep the current installation until the replacement has been verified.

## Preparing the next version

1. Set the next package version in Cargo.toml, update its entry in Cargo.lock, and check the dependency diff. Use `0.6.0` only after candidate validation. Keep published tags unchanged.
2. Run the [project checks](../../README.md#development) on a clean checkout. Build a release binary and verify the bundle version, identifier, and launch in a separate profile.
3. For an installation update, follow the [signed upgrade rehearsal](../phase-3/validacion-macos.md). Test session restoration, normal renewal, and limited access when the Keychain is locked. Treat developer signing prompts separately from account access by Aura.
4. Review the public changes and scan the commits for credentials and private data. Keep temporary builds and certificates outside the source tree.
5. Tag the tested commit with an annotated tag matching the package version prefixed by `v`. Mark any published beta as a prerelease. Check that the release and the tag resolve to the tested commit.

The inherited Aeri release workflow only builds packages in the upstream repository. Public Mac installers and automatic updates are outside this source release.
