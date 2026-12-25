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

## Project rules

- No telemetry.
- Source code and credentials are sent only to the model provider the user chose.
- Keep `LICENSE`, `NOTICE` and existing copyright notices.

## License

Contributions are accepted under the Apache License 2.0, as described in section 5 of the `LICENSE` file.
