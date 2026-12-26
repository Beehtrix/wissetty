# Contributing to Wissetty

## Before you start

- Open an issue before a larger change, so the approach can be agreed first.
- Read `AGENTS.md`. Its code, test and documentation rules apply to everyone.

## Setup

You need the Rust toolchain pinned in `rust-toolchain.toml`.

```bash
cargo check --workspace
cargo test --workspace --all-features
cargo clippy --workspace --all-features --all-targets -- -D warnings
cargo fmt --all -- --check
```

Review snapshot changes with `cargo insta review` before you commit them.

## Pull requests

- Branch from `main` and name the branch `feat/...` or `fix/...`.
- Use [Conventional Commits](https://www.conventionalcommits.org/) for titles.
- Keep one topic per pull request and add tests for behaviour changes.
- The files in `.github/workflows` that start with a generated-file warning come from `crates/forge_ci`. Change the generator, not the YAML.

## Dependencies

Every dependency must come from crates.io and have a license that `deny.toml` allows. GPL, AGPL and LGPL are not allowed. The check runs on every pull request and before the release binaries are built. To run it locally:

```bash
cargo install cargo-deny --locked
cargo deny --locked check licenses sources
```

## Releases

Release Drafter keeps a draft of the next release, starting at v1.0.0. To release it:

1. Review the version and the notes of the draft. Do not publish it by hand, because it has no binaries yet.
2. Run the Release workflow on `main` with the tag of the draft.

The workflow builds every binary, starts those that its runners can start, and uploads them with their SHA-256 sums. It publishes the draft only if every step succeeds.

## Project rules

- No telemetry.
- Source code and credentials are sent only to the model provider the user chose.
- Keep `LICENSE`, `NOTICE` and existing copyright notices.

## License

Contributions are accepted under the Apache License 2.0, as described in section 5 of the `LICENSE` file.
