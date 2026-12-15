# Full-auto exit report

- **Repository** · `ndx-au/ndu-build` (`main`)
- **Started UTC** · 2026-12-15T21:39:34Z
- **Finished UTC** · 2026-12-15T22:38:17Z
- **Start revision** · `536ace8`
- **End evidence revision** · `fec62db` before exit bookkeeping
- **Overall outcome** · `PARTIAL_WITH_BLOCKERS`
- **Phases** · 2 clean · 1 partial · 0 blocked · 0 unplanned

## Phase outcomes

| Phase | Milestone | Status | Fix passes used | Slices closed | Retained fix ledger | Evidence |
| --- | --- | --- | ---: | ---: | --- | --- |
| P00 | M0 | PHASE_CLEAN | 0 | 2 / 2 | None | [Independent cancellation and cleanup](https://github.com/ndx-au/ndu-build/issues/3#issuecomment-7751013978) |
| P01 | M1 | PHASE_CLEAN | 1 | 2 / 2 | None | [Trusted SSH review after credential filter fix](https://github.com/ndx-au/ndu-build/issues/5#issuecomment-7751406446) |
| P02 | M2 | PARTIAL | 0 | 1 / 3 | None | [Matched cache measurements](docs/worker-cache.md) |

## Open gates

- **B01 · Approved deployment.** P02-S02 [#7](https://github.com/ndx-au/ndu-build/issues/7) requires the persistent worker. Implementation and validation CI exist in the separate infrastructure proposal. Independent approval, confirmed merge and post-merge checks, the dedicated worker public key, and approval of the exact saved deployment plan are outstanding. Complete these through the authorized infrastructure pipeline, then verify live health and drift. No deployment was triggered by this run.
- **B02 · Field evidence.** Run serial build and test workloads after B01. Include busy refusal, cancellation, recovery, job-directory cleanup and exact passive Resource Cop attribution through delayed writeback. Capture binary and configuration provenance privately.
- **B03 · Independent verification.** P02-S03 [#8](https://github.com/ndx-au/ndu-build/issues/8) depends on #7. Review the source and cache measurements, check rejection of invalid cache reports and incomplete writeback, and verify both live qualification and pin integrity. The local P02 implementation agent did not independently review this phase.

## Resume order

1. Deliver the reviewed provisioning through the authorized lab pipeline.
2. Run the field protocol in the [worker cache guide](docs/worker-cache.md) and attach sanitized evidence to #7.
3. Send a fresh reviewer for P02-S03 and reconcile the issue and roadmap state.

There are no retained phase-fix ledgers.
