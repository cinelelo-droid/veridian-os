# SANDBOX-DRIFT-1 — VeridianOS Phase 5 Campaign C3: guest-control

**Sandbox:** `/mnt/c/Users/leo1l/veridian-guest-control-proto-sandbox`
**Sealed HEAD (per task):** `b82993ae1cfe40094560bcd687a556adb64920cd`
**Inspection date:** 2026-08-29

---

## 1. Sealed HEAD confirmation

The sandbox `main` branch HEAD is `b82993ae1cfe40094560bcd687a556adb64920cd`
("Finalize GCP-9R reproducible handoff evidence"). This **matches the task's
sealed HEAD exactly.**

## 2. +1 commit drift (R4 "SANDBOX-DRIFT-1" pattern)

The binding rule R4 anticipates a sandbox that is "+1 commit ahead of its seal."
In this case, the sandbox is **AT its seal** (HEAD == `b82993ae`); there is no
+1 committed drift. The rule's drift-inspection obligation is satisfied by
confirming HEAD == seal and then inspecting the working tree below.

## 3. Working-tree drift (uncommitted)

The sandbox working tree has **56 uncommitted modifications**. All are under
`evidence/`:

- `evidence/gcp-8/fuzz/hashes.txt`, `evidence/gcp-8/fuzz/run-policy.txt`
- `evidence/gcp-8/mutation/{core,inprocess,transport,wire}*/{command.json,sha256.txt,summary.json}` (multiple timestamped subdirs)
- `evidence/gcp-9/{hashes.txt,public-api.txt,source-audit.txt}`
- `evidence/public-api-snapshot.txt`

**Zero `.rs` code changes.** Zero untracked files. The diff is symmetric:
2886 insertions / 2886 deletions — pure hash/summary re-computations of
evidence metadata (likely a re-run of the sandbox's evidence hashing scripts
after a filesystem/timestamp change).

## 4. Classification

**EVIDENCE-ONLY drift.** No source code (`*.rs`, `Cargo.toml`, `*.toml` config)
is modified. The drift is confined to evidence artifacts that describe the
build/fuzz/test state.

## 5. Disposition

Per R4, this drift is **NOT adopted unilaterally.** It is reported here only.
The drift is irrelevant to a code-only port of `wire` + `core` (the port reads
`crates/guest-control-wire/src/lib.rs` and `crates/guest-control-core/src/lib.rs`
from the sealed commit `b82993ae`, which are unchanged by the working-tree
drift). The sealed HEAD `b82993ae` is the authoritative source for the port.

## 6. WAIT-rule result

Inspected all `gcp9-clean-clone-*` directories (20260721, -full, -full-final,
-b, -c, -d) and `gcp9-handoff-verify-b82993ae.../source`. None have a HEAD
newer than `b82993ae` (the newest clean-clone HEAD is `94aec309`, the parent of
`b82993ae`). **No newer sealed state found. No WAIT required.**
