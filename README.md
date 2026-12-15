# ndu-build

A small Rust CLI for running Cargo jobs one at a time on a shared build worker.

Two developers can start builds in different worktrees at the same time. Cargo's target-directory lock alone cannot coordinate those separate output directories. **ndu-build** gives cooperating clients a shared worker slot, returns a clear busy result to the second client and records how long each accepted job took.

The worker supports local invocation and optional SSH submission. It works independently of the NDU suite and a GitHub account.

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
ndu-build release
```

The example path is the default. Its parent must exist and be writable. Keep the file in place between calls. The OS releases the lock when the handle closes. Deleting a locked file can let a second caller lock a different file.

| Invocation or result | Behavior |
| --- | --- |
| `check`, `test`, `build` | Runs the corresponding Cargo operation with `--locked --jobs 1` in the current directory |
| `release` | Runs `cargo build --locked --jobs 1 --release` |
| Worker busy | Returns 75 immediately with `{"task":"test","status":"busy"}` for a test request. Retry later with backoff. |
| Completed | Returns Cargo's ordinary exit code and reports wall time in milliseconds |
| Cancelled | Stops and reaps the job, then returns 128 plus the interrupt signal number. The JSON status is `cancelled`. |
| Deadline exceeded | Stops and reaps the job, then returns 124. The JSON status is `timeout`. |
| Invalid arguments | Returns 2 with usage on stderr |
| Local setup or launch error | Returns 1 with a diagnostic on stderr |

Only participating callers sharing the same lock are serialized. Cargo's job limit does not cap test threads, linker memory or other processes. The CLI does not queue requests, enforce host quotas or sandbox builds. Run only trusted checkouts.

## Cancellation and recovery

Set `NDU_BUILD_TIMEOUT_SECS` to a positive integer to override the default 30-minute job deadline. Cancel by sending SIGINT, SIGTERM or SIGHUP to the worker. Cargo runs in a dedicated process group. On cancellation or timeout the worker sends TERM and allows 500 ms for the group to exit before sending KILL. It keeps the slot until Cargo and all adopted descendants have exited and been reaped. Cleanup also runs if Cargo exits but leaves children behind. That case returns a failed result.

This supervision assumes build processes stay in their assigned group and use the worker identity. Jobs that daemonize or change identity or process group are unsupported. The deadline starts termination. A process stuck in an uninterruptible kernel wait can hold the slot longer.

If the worker is killed with SIGKILL or crashes, the kernel releases the lock when the worker dies. Stop new submissions before retrying. Inspect processes for any surviving Cargo job and its descendants, verify the job group belongs to the interrupted worker, and stop that group through the host’s normal operational procedure. Resume submissions after the group is gone and the worker slot can be acquired. Keep the same lock file in place throughout recovery.

## Trusted SSH submission

Install the executable [scripts/ndu-build-ssh](scripts/ndu-build-ssh) on the
client and on the Linux worker's noninteractive SSH PATH. The worker also
needs `ndu-build`, Cargo, a Rust toolchain and Python 3. Use a dedicated,
unprivileged worker account and a verified host key. The client uses normal
OpenSSH config aliases with strict host key checking and disables forwarding
and connection sharing. The remote command is always `ndu-build-ssh serve`.
It can be the fixed command for a dedicated SSH key. Authorize only operators
who may execute arbitrary trusted project build scripts and tests as that
account. Per-job directories separate ordinary build outputs. They provide
no boundary against malicious code running under the same UID.

From a Git checkout with a root Cargo workspace:

```sh
ndu-build-ssh submit my-worker test
ndu-build-ssh submit my-worker check --include src/new_module.rs
ndu-build-ssh submit my-worker release --artifact my-tool --output ./my-tool
```

The snapshot reads current tracked files from the working tree, so staged and
unstaged edits are both included. Deleted files are absent. Repeat
`--include` for each new, unignored, repo-relative file. The transfer skips
common credential names and suffixes, VCS metadata and target directories.
Both client and worker reject standard OpenSSH private-key basenames and
Git’s `.git-credentials` store at any depth. An explicit include matching
the exclusion rules fails submission.
It rejects link entries, special files and paths that escape the snapshot.
Always review tracked and explicitly selected files for private content
before sending them. Name filtering cannot identify secrets stored in
ordinary source and configuration files. Submodules and symlinks are
unsupported. Maximum upload is 128 MiB, with at most 10,000 files and 32 MiB
per source file.

Worker state defaults to a private directory at `~/.ndu-build-jobs`.
An operator can set `NDU_BUILD_JOB_ROOT` to a different absolute private
directory whose parent already exists. All workers must share the same
`NDU_BUILD_LOCK` path. Cargo uses a private target directory per job. The
upload is allowed up to two minutes. The existing worker deadline applies
after upload. The client holds SSH stdin open until completion. EOF or
unexpected input during a running build cancels it using the worker's
supervised shutdown. If a wrapper is killed uncatchably, use the recovery
procedure above, then remove the abandoned job directory.

The client relays Cargo stderr live. It emits one JSON result on stdout and
returns the worker status, including busy 75 and timeout 124. Transport or
validation failures emit a stderr diagnostic and return 1. Release artifact
retrieval accepts one executable basename from the private release directory
up to 128 MiB. The client publishes it to a new local output file after the
full response and SSH exit status agree. An existing output path is refused.

The version 1 wire format uses one JSON line carrying task, artifact name and
upload byte count, followed by a regular-file USTAR archive. The server returns
one JSON line containing the worker result and artifact byte count, followed
by that many raw artifact bytes. The Git snapshot and protocol are handled by
the installed script, so an NDU client can invoke the `submit` CLI without
constructing any SSH command or parsing the wire format.

## Worker toolchain and caches

For pinned Rust worker setup, dependency caching and optional sccache, see
[Worker caches](docs/worker-cache.md).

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

- Qualify the cache and cleanup behavior on an approved persistent worker using real build and test jobs.
- Compare bounded waiting with immediate busy responses under concurrent submissions.

## License

[MIT](LICENSE)
