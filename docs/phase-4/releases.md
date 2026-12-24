# Aura releases for macOS

## 0.6.0 Beta 2 candidate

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

1. Set the next package version in Cargo.toml, update its entry in Cargo.lock, and check the dependency diff. Use `0.6.0-beta.2` for a second beta or `0.6.0` for the stable release. Keep published tags unchanged.
2. Run the [project checks](../../README.md#development) on a clean checkout. Build a release binary and verify the bundle version, identifier, and launch in a separate profile.
3. For an installation update, follow the [signed upgrade rehearsal](../phase-3/validacion-macos.md). Test session restoration, normal renewal, and limited access when the Keychain is locked. Treat developer signing prompts separately from account access by Aura.
4. Review the public changes and scan the commits for credentials and private data. Keep temporary builds and certificates outside the source tree.
5. Tag the tested commit with an annotated tag matching the package version prefixed by `v`. Publish beta tags as GitHub prereleases. Check that the release and the tag resolve to the tested commit.

The inherited Aeri release workflow only builds packages in the upstream repository. Public Mac installers and automatic updates are outside this source release.
