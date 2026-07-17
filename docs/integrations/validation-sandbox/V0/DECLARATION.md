# Declaration — V0 + V0.R1

> This file preserves the V0 commit's closing declaration verbatim, then
> appends the V0.R1 reconciliation entry on top.

---

## V0 historical closing declaration (committed at `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2`)

The text below is the literal closing statement from V0 commit
`e14bff2f`, **preserved verbatim**. V0.R1 does not amend this block.

```
Validation integration audit complete
V0 complete
No production code imported
V1 not started
Hardening state untouched
```

(V0 audit-full assertions, V0 file list, and V0 commit summary are
preserved in `git show e14bff2f:DECLARATION.md` for the audit trail.)

(V0 had a separate closing-statement reproduction in §5 of the V0 file;
V0.R1 does not re-list the body content here. The text above is the
literal V0 statement.)

---

## V0.R1 reconciliation entry (this commit, on top of `e14bff2f`)

This V0.R1 entry records what changed during V0.R1, without
deleting the V0 historical declaration above.

### Closing statement (literal)

```
Validation integration V0.R1 complete
Canonical contracts reconciled
Phase plan contains no fictitious gates
No production code imported
V1 not started
Hardening state untouched
```

### Authoritative facts at `e2cf830` (used for V0.R1 reconciliation)

| Fact | Authoritative value |
|---|---|
| Canonical source | `validation-v7.3r7-final @ e2cf8307c5d952d06d2a2f751511cf4a827b1779` |
| VFS-I canonical list (verbatim from upstream `INVARIANTS.md`) | 15 (VFS-I001..VFS-I015) |
| Root integration tests (verbatim from upstream `tests/`) | **6** |
| Files in `LOCKED_TESTS.sha256` | **3**: `tests/replay.rs`, `tests/shrinking.rs`, `tests/fault_rollback.rs` |
| Cumulative `sha256` of upstream `LOCKED_TESTS.sha256` | `55517085ed9e4ff06f0e1eda41b48c38e07ab682f4cd75e803d2215aa5a1aeac` |
| Lines in upstream `FINAL_GATES.txt` | **422** (not 425) |
| Bytes in upstream `FINAL_GATES.txt` | **15,603** (not 15,665 — see §B'' in `RISKS-AND-BLOCKERS.md`) |
| Cumulative `sha256` of upstream `FINAL_GATES.txt` | `339759c01f6b17357e83df78069a549b039753625293dddfb9b3b9bc28932836` |
| Sandbox workspace members | 8 (listed verbatim in `INVENTORY-SANDBOX.md` §3) |
| VeridianOS workspace members at `c63927e` | **11** (verbatim: `shared`, `kernel`, `bootloader`, `init`, `read_elf`, `libveridian`, `registry`, `llm_agent`, `vision_agent`, `crates/microtensor-kv-cache`, `crates/microtensor-core`) |
| Dependencies absent in VeridianOS `Cargo.toml`/`Cargo.lock` at `c63927e` | 4: `serde`, `serde_json`, `clap`, `toml` (each **No**, factual) |
| V8 reference-only branch | `validation-v8-adapter-sdk @ 4a058aa` (not imported) |
| Rejected refs | dirty `c9b88a7`; `master @ 3aee093`; `validation-v8-r2-lock-check @ 1cf1595`; separate product `validation-integration @ 629b0af` |

### V0.R1 corrections (per-file)

| File | What was wrong at V0 | What V0.R1 records now |
|---|---|---|
| `CONTRACTS.md` | VFS-I001..VFS-I015 names were invented; total contract count was `≥41` | VFS-I names from upstream `INVARIANTS.md`; total is **27** (15 VFS-I + 6 trace/state/manifest + 6 VeridianOS kernel + 6 ring0 named), no `≥` |
| `INVENTORY-SANDBOX.md` | six-LOCK phrasing; "FNV/sha256" double wording; `425 lines`; `15,665 bytes`; `.crates/` typo | Three-LOCK exact; sha256 wording unique; **422 lines**; **15,603 bytes** (per authoritative measurement); `crates/` no typo |
| `INVENTORY-VERIDIANOS.md` | "members include kernel, bootloader, init, and additional crates under crates/"; `serde/serde_json/clap/toml` described as likely present or "and others" | Exact 11-member list (verbatim from `Cargo.toml [workspace.members]` at `c63927e`); all four deps **explicitly absent** |
| `DECISIONS-PER-COMPONENT.md` | "integrate directly" for crates without import analysis; "needs re-architecture to drop unsafe" claim on V8 adapters | Generic Foundation = `reference until source-audit clears`; VFS-specific tests classified individually by listed-crate-imports; V8 adapters reworded to actual upstream V8A/V8B/V8B.2 limitations (no fabricated `drop unsafe` claim) |
| `COLLISIONS.md` | "likely already present"; "and others"; `42` rows with `≥` prefixes | Factual absence/presence for four deps; no `likely`; no `and others`; row counts exact |
| `ARCHITECTURE-TARGET.md` | Single five-layer model that drifted into "all six tests in root `tests/`" and "model run = VFS evidence" | Three planes: A (Generic Foundation 4 pure crates), B (VFS reference self-tests, individually classified), C (Real-system adapters + acceptance evidence); no plane-by-plane conflation of model evidence with real-VFS evidence |
| `PLAN-V0-V7.md` | "empty crate shells", "scaffold comment", "runner that prints a header and exits 0"; collective import of six root tests | V1 = authentic minimum slice: source audit gate + adapt `veridian-validation-core` only + wire as real workspace member + four absent-deps rule; real `cargo` subrun commands; no no-op runner; exit criterion: real imported core compiles and real tests pass. V2 = other three Generic Foundation crates, **one per commit**. VFS-specific subphase is explicitly blocked until live VFS import + adapter contract + snapshot contract + ID mapping contract. V3+ gates not activated until their subsystems are imported. |
| `RISKS-AND-BLOCKERS.md` | "≥42" collision rows; lock phrasing pre-reconciled; FINAL_GATES listed as 425 lines; bytes unconfirmed | Reconciled to exact counts (collisions row count: 49; total contracts: 27); three-file lock exact; FINAL_GATES = **422 lines / 15,603 bytes** (with explicit surface of the 62-byte text discrepancy vs the user's listed checklist value of 15,665); VFS activation gate with four conditions; no-way-out no-op runner rule recorded as a hard rule. |
| `BASELINE.md` | (factual correction only if needed) | minimal touch-up: `crates/` for the typo only; no other changes |
| `DECLARATION.md` (this file) | itself needs reconciliation | preserved V0 historical declaration verbatim; appended V0.R1 entry with closing literal |

### V0.R1 commit summary (to be filled at commit time)

| Field | Value |
|---|---|
| Parent commit | `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2` (V0) |
| This commit | `<filled at commit time>` |
| Branch | `validation-integration @ c63927e9...` (still local-only; not merged into master) |
| Files changed | V0.R1 only modifies files under `docs/integrations/validation-sandbox/V0/`. No `Cargo.toml`, no `Cargo.lock`, no `.cargo/`, no `.github/`, no `src/`, no `crates/`, no `kernel/`, no `bootloader/`, no `tools/`, no `scripts/`, no `tests/`, no ring0 docs. |
| Hardening state | unchanged |
| V1 | not started |

### Reproduced closing declaration

```
Validation integration V0.R1 complete
Canonical contracts reconciled
Phase plan contains no fictitious gates
No production code imported
V1 not started
Hardening state untouched
```
