# NDU Build roadmap

NDU Build is a standalone Linux worker for trusted Cargo jobs. The prototype runs a single cooperating Cargo job using a shared lock, reports JSON and returns exit 75 when busy. Keep this local interface usable throughout remote development.

Pin the Rust toolchain to the suite's agreed version while retaining the documented minimum unless a tested change requires raising it. Use MIT licensing. Keep other projects' source and private worker configuration out of this public repository and its CI. Use repository-owned fixtures for hosted CI. No Kubernetes, other languages or durable job queue in this milestone.

## P00 · Safe local worker lifecycle

**Outcome.** Serial Cargo work is safe to cancel or time out, including when its wrapper is interrupted. Preserve existing output and busy behavior. Add explicit release build support for the remote client.

**Exit gate.** Exercise normal success, normal failure, concurrent busy rejection, interrupt and timeout through the CLI. The worker only releases the lock when the job has exited and its children are cleaned up. A known-bad fixture must catch early unlock or a surviving child. Document the supervisor failure model and the operational recovery procedure for uncatchable termination.

**Workslices**

- P00-S01 — [Supervise Cargo lifetime](https://github.com/ndx-au/ndu-build/issues/2)
- P00-S02 — [Independent lifecycle verification](https://github.com/ndx-au/ndu-build/issues/3) · depends on P00-S01

## P01 · Trusted SSH worker

**Prerequisite.** P00 lifecycle contract verified.

**Outcome.** Submit a disposable trusted checkout snapshot over an operator-configured SSH alias to a dedicated unprivileged worker. Return diagnostics, one structured result and requested release artifacts. Treat submitted project code as trusted executable code and use host key verification. Avoid persistent source checkouts and forwarding client credentials.

**Exit gate.** Isolated SSH trials include uncommitted source, exclude secrets and build outputs, refuse contention consistently, survive interrupted uploads, and bound cleanup after SSH disconnect or job timeout. Verify job and artifact isolation, worker-owned paths, archive validation, size bounds, and executable behavior on a real Cargo fixture. Confirm the client protocol is usable by NDU without embedding host-specific defaults.

**Workslices**

- P01-S01 — [Trusted SSH submission](https://github.com/ndx-au/ndu-build/issues/4) · depends on P00-S02
- P01-S02 — [Independent SSH verification](https://github.com/ndx-au/ndu-build/issues/5) · depends on P01-S01

## P02 · Cache and real-worker qualification

**Prerequisite.** P01 trusted worker contract for remote trials. Cache experiments can proceed against P00 locally.

**Outcome.** Document pinned toolchain setup, durable dependency cache and optional sccache. Prepare provisioning separately through the reviewed infrastructure pipeline after a pinned worker artifact exists. Retain private field evidence for operator-owned workers.

**Exit gate.** Compare serial cold and warm build/test runs with and without sccache on equivalent workloads. Measure end-to-end time, compiler cache hits, disk use and worker overhead separately. Keep caching opt-in until results demonstrate benefit. For representative lab workloads verify contention, cancellation, clean recovery and passive Resource Cop attribution through delayed writeback. Deployment and live qualification need an approved worker and exact-plan review in the infrastructure repository.

**Workslices**

- P02-S01 — [Cache setup and matched measurements](https://github.com/ndx-au/ndu-build/issues/6) · depends on P00-S02, P01-S02 for remote measurements
- P02-S02 — [Persistent worker qualification](https://github.com/ndx-au/ndu-build/issues/7) · depends on P01-S02, P02-S01 and approved deployment
- P02-S03 — [Independent worker qualification review](https://github.com/ndx-au/ndu-build/issues/8) · depends on P02-S01 and P02-S02
