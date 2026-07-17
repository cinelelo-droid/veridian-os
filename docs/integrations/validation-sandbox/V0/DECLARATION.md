# Declaration — V0 + V0.R1 + V0.R2

> This file preserves the V0 commit's closing declaration verbatim, then
> appends the V0.R1 reconciliation entry, then appends the V0.R2
> evidence-and-plan-consistency-closure entry. Each historical block is
> preserved exactly as it was committed; only additive appends are made.

---

## V0 historical closing declaration (committed at `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2`)

The text below is the literal closing statement from V0 commit
`e14bff2f`, **preserved verbatim**. V0.R1 does not amend this block, and
V0.R2 does not amend this block either.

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
V0.R1 does not re-list the body content here. V0.R2 likewise preserves
this block exactly.)

---

## V0.R1 reconciliation entry (committed at `0127c9df3d61235914b99dfadfaab4ec63f5d423`)

This V0.R1 entry records what changed during V0.R1, without
deleting the V0 historical declaration above. V0.R2 preserves this block
verbatim and adds its own entry below.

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

---

## V0.R2 evidence and plan-consistency entry (this commit)

This V0.R2 entry records the third-commit closure. The parent chain is
`c63927e` → `e14bff2f` (V0) → `0127c9d` (V0.R1) → **V0.R2** (this commit).
No V0 or V0.R1 block above is modified.

### Closing statement (literal)

```
Validation integration V0.R2 complete
Commit artefact matches the delivered commit
Catalog counts and phase plan are internally consistent
Upstream provenance remains immutable
No production code imported
V1 not started
Hardening state untouched
```

### V0.R2 corrections (per-file)

| File | What was wrong at V0.R1 | What V0.R2 records now |
|---|---|---|
| `DECLARATION.md` (this file) | self-hash placeholder `<filled at commit time>`; V0.R1 contract total "27" | self-hash placeholder **removed**; V0.R2 hash is recorded externally (commit + format-patch artefact only); catalog total reconciled to **33** (= 21 sandbox canonical + 6 VOS kernel invariant areas + 6 ring0 named contracts) |
| `RISKS-AND-BLOCKERS.md` | V0.R1 contract total "27"; line "no V8 reference contracts counted" buried | V0.R2 contract total = **33**; decomposition explicit (15 + 6 + 6 + 6) and exact |
| `PLAN-V0-V7.md` | Plane A timeline not pinned; V1 phrasing "its real tests pass" could mask a 0-test scenario; VFS-specific subphase acknowledged only in passing | Plane A timeline = **V1–V2**; V1 explicitly states **canonical unit/integration test count = 0**, **`cargo test` must still execute and exit 0**, and that this is **compile/test-harness evidence, not behavioural contract coverage**; Plane B reduced to **single state**: blocked until all four live-VFS unblock conditions hold |
| `ARCHITECTURE-TARGET.md` | Plane B contained a proposal to add `veridian-vfs-model` behind a `plane-b` feature flag | Plane B reduced to a **single state**: not added until all four live-VFS unblock conditions hold; upstream provenance phrasing added |
| `BASELINE.md` | §7 contained a `(? removed ".crates/" typo)` stray comment | stray comment **removed**; only `crates/` remains in the prohibited-paths list |
| `INVENTORY-SANDBOX.md` | root-test dependency closure implicit; self-hash placeholder present | explicit **6-root-test dependency closure table** with full per-test attributes; self-hash placeholder **removed** |
| `INVENTORY-VERIDIANOS.md` | §2 table linebreak merged the `toml` row with the corrector note; runners section described existing QEMU/KVM as if no validation-integration runner existed | §2 table linebreak **fixed** (corrector note separated); runners section now states **"No validation-integration runner exists. Existing QEMU/KVM runners remain authoritative and are enumerated."** |
| `DECISIONS-PER-COMPONENT.md` | workspace member table marked two microtensor crates as `(anonymous, path-based)` | explicit `package.name`, `manifest_path`, `edition`, and `features` per member, including `microtensor-kv-cache` and `microtensor-core` |
| `CONTRACTS.md` | VFS-I011 row did not explicitly distinguish unlocked `test_rollback_move` from the locked fault-evidence leg | VFS-I011 row now states **"test_rollback_move is unlocked; tests/fault_rollback.rs is the separately locked fault/rollback evidence leg"** |
| `COLLISIONS.md` | dependency-collision rows could be misread without an explicit alternation search | dependency-collision rows now reference the **byte-equal** alternation search `(^|[^A-Za-z0-9_-])(serde|serde_json|clap|toml)([^A-Za-z0-9_-]|$)` and quote its zero-match output |

### V0.R2 commit summary (parent chain, no self-hash)

| Field | Value |
|---|---|
| Parent commit | `0127c9df3d61235914b99dfadfaab4ec63f5d423` (V0.R1) |
| Grandparent commit | `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2` (V0) |
| Root commit | `c63927e9c89fafd6459b513454129693ce4eff02` (VeridianOS `master`) |
| V0.R2 commit hash | The V0.R2 commit hash is recorded externally in the final report and format-patch artefact; the document records its fixed parent only. |
| Branch | `validation-integration @ c63927e9...` (still local-only; not merged into master) |
| Files changed | V0.R2 only modifies files under `docs/integrations/validation-sandbox/V0/`. No `Cargo.toml`, no `Cargo.lock`, no `.cargo/`, no `.github/`, no `src/`, no `crates/`, no `kernel/`, no `bootloader/`, no `tools/`, no `scripts/`, no `tests/`, no ring0 docs. |
| Hardening state | unchanged |
| V1 | not started |

### Reproduced closing declaration

```
Validation integration V0.R2 complete
Commit artefact matches the delivered commit
Catalog counts and phase plan are internally consistent
Upstream provenance remains immutable
No production code imported
V1 not started
Hardening state untouched
```