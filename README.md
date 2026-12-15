# ndu-build

A small Rust CLI for running Cargo jobs one at a time on a shared build worker.

Two developers can start builds in different worktrees at the same time. Cargo's target-directory lock alone cannot coordinate those separate output directories. **ndu-build** gives cooperating clients a shared worker slot, returns a clear busy result to the second client and records how long each accepted job took.

The prototype runs locally on the machine where you invoke it. It works independently of the NDU suite, a GitHub account or a network service. It has no external crate dependencies.

## Try it

Use Rust 1.89 or later with Cargo on Linux. From this checkout, build the CLI and run it against the included sample crate.

```sh
cargo install --locked --path .
cd fixtures/counter
ndu-build test
```

Cargo diagnostics and test output go to stderr. For a completed job, stdout contains one JSON line like this one.

```json
{"task":"test","status":"passed","exit_code":0,"elapsed_ms":326}
```

Run the same command from any trusted Rust project with a current Cargo.lock. To share a slot across worktrees, use the same absolute path on a local filesystem for every invocation.

```sh
export NDU_BUILD_LOCK="$HOME/.ndu-build.lock"
ndu-build check
ndu-build build
```

The example path is the default. Its parent must exist and be writable. Keep the file in place between calls. The OS releases the lock when the handle closes. Deleting a locked file can let a second caller lock a different file.

| Invocation or result | Behavior |
| --- | --- |
| `check`, `test`, `build` | Runs the corresponding Cargo operation with `--locked --jobs 1` in the current directory |
| Worker busy | Returns 75 immediately with `{"task":"test","status":"busy"}` for a test request. Retry later with backoff. |
| Completed | Returns Cargo's ordinary exit code and reports wall time in milliseconds |
| Invalid arguments | Returns 2 with usage on stderr |
| Local setup or launch error | Returns 1 with a diagnostic on stderr |

Only participating callers sharing the same lock are serialized. Cargo's job limit does not cap test threads, linker memory or other processes. The CLI does not queue requests, enforce host quotas, sandbox builds, upload source or provide remote execution. Run only trusted checkouts. A killed wrapper may leave a child running, so check worker health before retrying an interrupted job.

## Development and CI

From the repository root, run the same checks as [CI](.github/workflows/ci.yml).

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

The [integration tests](tests/worker.rs) hold a worker slot, verify contention, release it, execute the [sample crate](fixtures/counter) and check failure reporting against an invalid manifest.

GitHub Actions here builds and tests **ndu-build itself**. Test inputs are maintained as part of this product. Keep other projects' builds in their own CI or on their owners' workers. Do not push private source snapshots, arbitrary job payloads, internal configuration or unredacted worker logs here. The workflow accepts no external repository or command inputs.

Contributions should include a reproducible worker scenario and a regression test. Follow the [GitHub Actions terms](https://docs.github.com/en/site-policy/github-terms/github-terms-for-additional-products-and-features#actions) and review the [billing rules](https://docs.github.com/en/billing/concepts/product-billing/github-actions) before expanding the test matrix.

## Next experiments

- Measure cold and warm builds with and without sccache, including end-to-end test time.
- Test cancellation and recovery before adding unattended queues.
- Compare bounded waiting with immediate busy responses under concurrent submissions.

## License

[MIT](LICENSE)
