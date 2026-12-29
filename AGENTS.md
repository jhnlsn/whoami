# Working on WhoAmI

- Keep the service a single Rust binary. Both scratch images need a static musl executable and run as UID 65532.
- Keep credentials out of responses and logs. Treat forwarded addresses as untrusted. Add request tests in `src/tests.rs` for changes to routes, headers, or parsing.
- Follow the checks in CONTRIBUTING.md. Commit Cargo.lock with dependency changes.
- Keep required job names in sync with the default-branch ruleset. Never check out PR code in the auto-merge job.
- Version tags publish releases and deploy to a self-hosted runner. Do not create tags for testing.
