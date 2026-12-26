# Feedback for Aura

Aura is a personal macOS project maintained by Rubioh. Feedback is welcome through [GitHub Issues](https://github.com/RubiohOG/Aura/issues). Development stays with the maintainer. We do not accept external pull requests, including small fixes.

- [Report a bug](https://github.com/RubiohOG/Aura/issues/new?template=bug_report.yml) with the app version, macOS version and the shortest steps that reproduce it.
- [Suggest an improvement](https://github.com/RubiohOG/Aura/issues/new?template=feature_request.yml) by describing what you wanted to do and what got in the way.
- [Report a security issue privately](SECURITY.md). Public reports must never include cookies, session files, account identifiers, signing details or raw logs.

Search for a similar report first. If you have new information, add it to the existing thread. Please keep each new report focused on one issue.

## Maintainer workflow

Use the [Mac build guide](README.md#building-from-source) and the [release checklist](docs/phase-4/releases.md). Keep each internal pull request focused on one change. Fill in the [pull request template](.github/pull_request_template.md) and have at most two pull requests open at a time.

Before opening a pull request, run both checks from the repository root.

```sh
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Run the app and record what you tried, the result and any gaps. For visible changes, capture the affected views in a test profile. For performance claims, compare the same workload before and after the change.

Use American English for user-facing text. Add strings through `tr!` and `locales/en-US/`. Include a regression test when practical. Keep test profiles, logs, signing material and locally signed packages out of Git.

Aura retains the [GNU General Public License v3.0](LICENSE) and [Aeri credits](README-Aeri.md#acknowledgements).
