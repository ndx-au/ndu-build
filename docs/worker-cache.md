# Rust worker caches

The lab worker proposal pins the toolchain to Rust **1.97.1**. Record the
full `rustc -Vv` output with each comparison. The standalone worker still
supports the minimum Rust version declared in `Cargo.toml`. Use the same
worker revision, lockfile, compiler, profile, job count and dependency data
when comparing cache configurations.

Keep Cargo's downloaded registry and Git dependency data in a durable
`CARGO_HOME` owned by the dedicated worker user. Do not share this writable
directory across trust boundaries. Do not write client credentials to it.
Set Cargo offline when dependencies have been staged and networking would
obscure a comparison. Each SSH job uses a fresh target directory, even when
dependency data is already present.

Leave the compiler cache off by default. An approved operator can opt into
`sccache` with `RUSTC_WRAPPER`, a worker-owned `SCCACHE_DIR` outside the
per-job directory, and an explicit `SCCACHE_CACHE_SIZE`. Keep the server
endpoint local to the worker. Record its version, cache counters and disk
usage separately from Cargo's dependency store and target. Avoid unbounded
cache growth and use the same trust and retention boundaries as the worker.
A clean target with a warm compiler cache can still need linking and test
execution. A retained target can skip work through Cargo's own freshness
checks without any compiler cache.

## Matched local comparison

Use a private directory for the Cargo home, target and compiler cache. From
a clean pinned ndu-build checkout, prefetch the locked dependencies and build
the worker separately. Invoke the resulting worker for each ordinary
`build` and `test` of the same checkout. Keep Cargo offline and disable
incremental compilation across the matched arms so the compiler cache can
participate. Use **one Cargo job** throughout. Run both arms in alternating
order to reduce order effects.

1. Start each arm with an empty target. For the cache-on arm start with an
   empty compiler cache as well.
2. Remove only the completed run's target and rerun with the same
   dependencies and compiler cache. Use the same target path.
3. Rerun again with that target retained. Reset only sccache statistics
   before each invocation so hits and misses refer to one command.
4. Collect outer wall time around `ndu-build`, its JSON `elapsed_ms`,
   and Cargo's wall and CPU time. An executable `cargo` shim placed first
   on PATH can run `/usr/bin/time -f '%e %U %S'` around the real Cargo
   executable and record to a separate file. Clear the timing flag before
   entering Cargo so nested Cargo invocations cannot overwrite the sample.
5. Collect allocated bytes with `du -s -B1` for the target, dependency
   cache and compiler cache. Record sccache's JSON counters and server CPU
   tick delta separately when enabled. Check that a cold cache has no
   hits and that a fresh target with a warm cache has actual hits before
   attributing time saved to sccache.

## Live qualification

Run the persistent worker through the approved infrastructure pipeline.
After deployment, check the live revision and protected configuration
against the approved plan. Verify that a job runs under the dedicated
account using only the pinned toolchain and that its job directory is
removed on success and cancellation.

Exercise real serial build and test jobs, contention (exit 75), interruption
and recovery. Pair Resource Cop's passive workload measurements with
independent cgroup write counters through delayed writeback. Retain exact
binary digests and protection snapshots in private evidence. The local
cache trial does not satisfy this live gate.

## Local measurements at `8ba04ca`

Four paired repeats per task used only this worker repository as the job
input. The test workload included the worker integration tests. The
computer ran Debian 13 x86-64, rustc 1.97.1 (`8bab26f4f`), Cargo 1.97.1
(`c980f4866`) and Debian sccache 0.10.0-4. The worker ran all 48 invocations
successfully. Dependency data occupied 31,453,184 allocated bytes and did
not change between observations. Local measurements include no network
transfer.

| Cargo task | Cache state | sccache | Client wall ms | Worker elapsed ms | Cargo wall s | Cargo CPU s | Cache server CPU ticks | Hits/misses | Target MiB | Compiler cache MiB |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| build | cold | disabled | 4915.0 | 4911.5 | 4.90 | 5.06 | 0.0 | 0/0 | 24.43 | 0.00 |
| build | cold | enabled | 6900.2 | 6896.5 | 6.89 | 2.21 | 56.0 | 0/4 | 24.43 | 3.30 |
| build | warm-compiler-fresh-target | disabled | 5100.5 | 5096.5 | 5.08 | 5.27 | 0.0 | 0/0 | 24.43 | 0.00 |
| build | warm-compiler-fresh-target | enabled | 2978.3 | 2974.5 | 2.96 | 2.19 | 17.0 | 4/0 | 24.43 | 3.30 |
| build | warm-target | disabled | 95.1 | 91.0 | 0.08 | 0.07 | 0.0 | 0/0 | 24.43 | 0.00 |
| build | warm-target | enabled | 94.9 | 91.0 | 0.08 | 0.07 | 0.0 | 0/0 | 24.43 | 3.30 |
| test | cold | disabled | 7779.1 | 7775.0 | 7.76 | 7.79 | 0.0 | 0/0 | 38.35 | 0.00 |
| test | cold | enabled | 9465.7 | 9462.0 | 9.45 | 4.67 | 64.0 | 0/7 | 38.35 | 3.36 |
| test | warm-compiler-fresh-target | disabled | 7650.8 | 7647.0 | 7.63 | 7.65 | 0.0 | 0/0 | 38.35 | 0.00 |
| test | warm-compiler-fresh-target | enabled | 5705.3 | 5701.5 | 5.69 | 4.73 | 26.0 | 4/3 | 38.35 | 3.40 |
| test | warm-target | disabled | 1735.2 | 1731.5 | 1.72 | 1.44 | 0.0 | 0/0 | 38.35 | 0.00 |
| test | warm-target | enabled | 1767.0 | 1763.5 | 1.75 | 1.25 | 9.0 | 0/3 | 38.35 | 3.44 |

Values are medians. One server CPU tick is 10 ms on the measurement host.
Cargo CPU includes only Cargo and its descendants. The separately running
cache server is measured in its own column. The outer wall clock exceeded
the worker's internal elapsed clock by a median of 3.77 ms. Cargo's time
has 10 ms resolution and is useful as a separate measurement. It cannot
resolve sub-10 ms worker overhead.

Warming the compiler cache reduced median fresh-target build time from
5.10 s to 2.98 s and test time from 7.65 s to 5.71 s. Cold-cache build
and test runs were slower with sccache, and retained targets showed
little difference. The benchmark validates software behavior on one small
workload. Keep sccache opt-in until representative deployed runs also
demonstrate a benefit.

The summary check rejected an incomplete sample and a deliberately invalid
cold-replay report claiming one cache hit. A first measurement attempt
stopped when a nested Cargo invocation overwrote the timing file. The
completed trial used the scoped timing shim above and reran every cell.
