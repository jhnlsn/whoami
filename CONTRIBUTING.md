# Contributing

Use stable Rust with rustfmt and Clippy. Run locally with `HOST=127.0.0.1 cargo run --locked`.

Before opening a pull request, run the following checks. Install cargo-audit and actionlint separately.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-features
cargo build --locked --release
cargo audit --deny warnings
actionlint
docker build -t whoami:test .
```

Open a PR against `main` with a conventional title such as `fix(http): validate proxy addresses`. Include behavior changes and test results. CI checks Linux, macOS and Windows, both Dockerfiles, dependencies, secrets, workflows and Rust security findings.

Merges use squash after the required checks pass. Only eligible same-repository PRs authored by `jhnlsn` opt into auto-merge. Other PRs, including Dependabot updates, need a maintainer to merge them.
