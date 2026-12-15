# Phase Fix Ledger — P01

- **Phase:** P01 — Trusted SSH worker
- **Pass:** 1
- **Reviewed UTC:** 2026-12-15T22:01:33Z
- **Reviewed revision:** `69f2420b6b4791a4e52ff6cc5bbf5e97ffdbbe6e` (`main`)
- **Verdict:** NEEDS_FIXES
- **Summary:** 1 open · 0 verified fixed · 0 regressed

## Slice audit

| Slice | Issue | GitHub state | Tested rev | Status | Notes |
| --- | --- | --- | --- | --- | --- |
| P01-S01 | #4 | OPEN | `69f2420` | FAIL | Snapshot selects known credential filenames. |
| P01-S02 | #5 | OPEN | `69f2420` | FAIL | Credential exclusion gate remains open. |

## Open findings

- [ ] **F01** (Major) — **Slice:** P01-S01 (#4) · **Ref:** `scripts/ndu-build-ssh:34`
  - **First seen:** Pass 1 (`69f2420`) · **Last checked:** Pass 1 (`69f2420`)
  - **Defect:** The archive filter rejects `id_ed25519` but admits the standard OpenSSH private-key basenames `id_ecdsa`, `id_dsa`, `id_ecdsa_sk`, `id_ed25519_sk` and the Git plaintext credential-store basename `.git-credentials`. Issue #4 requires excluding credential material.
  - **Reproduce:** In a disposable Git checkout, write harmless marker files with those basenames and `Cargo.toml`, then stage the markers with `git add`. Load the client with `runpy.run_path`, invoke `archive(root, [], io.BytesIO())`, rewind the BytesIO and inspect its USTAR member names using `tarfile`. Actual credentials are unnecessary. Check `id_ed25519` as a comparison.
  - **Expected vs observed:** Only `Cargo.toml` should enter that snapshot. Every credential marker other than `id_ed25519` is archived and would be uploaded through normal submission.
  - **Required to close:** Extend shared client/server filename filtering to cover documented default credential-store and private-key basenames. Test tracked exclusion, explicit-include refusal and worker archive validation with harmless markers. Document the scope of name-based protection and keep the existing operator review requirement for arbitrary file contents.

## Exit gate & known-bad control log (Pass 1)

| Gate | Passing check | Control and observed outcome | Result |
| --- | --- | --- | --- |
| Build and static checks | Formatting, strict locked Clippy, locked build, five Rust tests and four Python protocol tests on clean checkout | The suite rejects invalid upload members and lengths. | PASS |
| Remote worker lifecycle and artifacts | Loopback OpenSSH repeated clean and dirty Cargo submission, isolated release artifact, busy 75, timeout 124, interrupted upload and disconnect recovery | Wrong host key and invalid archive entries rejected. Disconnect check confirmed build process gone within the fixture deadline. Both cache and unrelated-job sentinels survived. | PASS |
| Credential filename filtering | Existing `id_ed25519` exclusion holds | Synthetic standard key names and a Git credential-store filename appear in client archive. | FAIL |

Independent loopback used the same unprivileged local UID for client and temporary server, with fresh test keys and a private worker home. The original dedicated-account hosted fixture passed at `2058b07`, whose runnable source is unchanged at `69f2420`. The known-bad implementation mutants will be rechecked with the fixed candidate. No persistent worker was needed.
