# Declaration — V0 + V0.R1 + V0.R2 + V0.R3

> This file preserves the V0 commit's closing declaration verbatim,
> then appends the V0.R1 reconciliation entry, then the V0.R2
> evidence-and-plan-consistency-closure entry, then the V0.R3
> Plane-B / exact-import-closure entry. Each historical block is
> preserved exactly as it was committed; only additive appends are
> made.

---

## V0 historical closing declaration (committed at `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2`)

The text below is the literal closing statement from V0 commit
`e14bff2f`, **preserved verbatim**. V0.R1, V0.R2, and V0.R3 do not amend
this block.

```
Validation integration audit complete
V0 complete
No production code imported
V1 not started
Hardening state untouched
```

(V0 audit-full assertions, V0 file list, and V0 commit summary are
preserved in `git show e14bff2f:DECLARATION.md` for the audit trail.)

---

## V0.R1 reconciliation entry (committed at `0127c9df3d61235914b99dfadfaab4ec63f5d423`)

This V0.R1 entry records what changed during V0.R1, without
deleting the V0 historical declaration above. V0.R2 and V0.R3
preserve this block verbatim.

### Closing statement (literal)

```
Validation integration V0.R1 complete
Canonical contracts reconciled
Phase plan contains no fictitious gates
No production code imported
V1 not started
Hardening state untouched
```

---

## V0.R2 evidence and plan-consistency entry (committed at `d72e6deb3385d1fb2443255f3d0eb234e2fd7409`)

This V0.R2 entry records what changed during V0.R2. V0.R3 preserves
this block verbatim and adds its own entry below.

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

---

## V0.R3 Plane-B decision and exact-import-closure entry (this commit on top of `d72e6deb3385d1fb2443255f3d0eb234e2fd7409`)

This V0.R3 entry is the **final** V0 reconciliation. The parent
chain is:

```
V0        c63927e9c89fafd6459b513454129693ce4eff02  (VeridianOS master baseline)
V0        e14bff2f4f2f5ba3bdb37b6cb254569a121766a2  (V0 baseline-and-inventory)
V0.R1     0127c9df3d61235914b99dfadfaab4ec63f5d423  (V0.R1 reconciliation)
V0.R2     d72e6deb3385d1fb2443255f3d0eb234e2fd7409  (V0.R2 evidence and plan consistency)
V0.R3     <this commit>                              (V0.R3 Plane-B decision and exact-import closure)
```

No V0 / V0.R1 / V0.R2 block above is modified.

### Closing statement (literal)

```
Validation integration V0.R3 complete
All VFS-coupled tests remain behind Plane B
V1 exact-import policy is frozen
Commit and cumulative artefacts match the delivered state
No production code imported
V1 not started
Hardening state untouched
```

### V0.R3 corrections (per-file)

| File | What was wrong at V0.R2 | What V0.R3 records now |
|---|---|---|
| `CONTRACTS.md` | root tests labelled "integrate (V2)" / "integrate (locked)" / "integrate (V2, locked leg)"; SHA-locked leg mis-classified as portable; `R0_2B_R0_2B` typo in VFS-I012 row | All six root tests labelled `reference` (external provenance) or `blocked`, keyed to direct `veridian_vfs_model` import; SHA locking does not promote a VFS-coupled test to generic; `R0_2B_R0_2B_I3AR2_…` typo replaced with `docs/ring0/R0_2B_I3AR2_LINEARIZABLE_POST_INIT_ADMISSION_HANDOFF.md` |
| `COLLISIONS.md` | test/gate collision rows contained "integrate through new VOS crate shells", "Trace replay integrates V1/V2", "Determinism integrates V2", and "V2/V3 unlock" | All root-test collisions reworded to: "root tests remain external references; generic crates may enter V1/V2; root tests enter only after Plane B's four conditions"; no "crate shell" phrasing; no "V2/V3 unlock" |
| `INVENTORY-SANDBOX.md` | root-test dependency closure showed `not proven` for "compiles when veridian-vfs-model removed" | All six tests explicitly record `"No — direct import of veridian_vfs_model"` for the compiles-without-vfs-model field; the five referenced tests remain `reference` with the exact reason `direct VFS-model dependency; external provenance reference only`; the one direct-import test (`tests/vfs_properties.rs`) remains `blocked` |
| `DECISIONS-PER-COMPONENT.md` | workspace-member declaration required `edition 2021 → 2024`; §G totals lumped four categories into one sum | (a) V1/V2 edition policy changed to **exact-import first, adaptation second**: preserve `edition = 2021` for the initial import; record upstream Git blob IDs + SHA-256; edition bump requires a separate, explicitly justified adaptation commit; mixed Cargo editions allowed. (b) §G split into four separate reproducible count tables (A canonical component rows; B contract rows; C always-excluded path/ref rows; D V8 informational rows). Categories are NOT summed. |
| `RISKS-AND-BLOCKERS.md` | §G single-row totals lumped categories | same four-table separation as DECISIONS-PER-COMPONENT.md; no summation across categories |
| `PLAN-V0-V7.md` | "crate shells" in corrector-prose about V0; V1 §3 / §6 phrasing needed extra provenance | "crate shells" corrector-prose reworded; new §8 V1 provenance procedure: pre-copy `git hash-object` + `sha256sum` of upstream files, post-copy exact-equality gate, allowed paths, six mandatory subruns, recording of canonical test count = 0, executed test count = 0, `cargo test` exit 0, behavioural coverage = none |
| `ARCHITECTURE-TARGET.md` | cross-reference ring0 path `R0_2B_R0_2B_…` not used (the typo was in CONTRACTS.md only); no other V0.R3 changes required | no live normative change; cross-plane invariants retained |
| `BASELINE.md` | no V0.R3 changes required | preserved |
| `DECLARATION.md` (this file) | itself needs an entry | preserved V0 / V0.R1 / V0.R2 closures verbatim; appended V0.R3 entry with V0.R3 closing literal |

### V0.R3 commit summary (parent chain, no self-hash)

| Field | Value |
|---|---|
| V0.R3 parent commit | `d72e6deb3385d1fb2443255f3d0eb234e2fd7409` (V0.R2) |
| V0.R2 grandparent commit | `0127c9df3d61235914b99dfadfaab4ec63f5d423` (V0.R1) |
| V0.R1 great-grandparent commit | `e14bff2f4f2f5ba3bdb37b6cb254569a121766a2` (V0) |
| V0 great-great-grandparent commit | `c63927e9c89fafd6459b513454129693ce4eff02` (VeridianOS `master`) |
| V0.R3 commit hash | The V0.R3 commit hash is recorded externally in the final report and format-patch artefact; the document records its fixed parent only. |
| Branch | `validation-integration @ c63927e9...` (still local-only; not merged into master) |
| Files changed | V0.R3 only modifies files under `docs/integrations/validation-sandbox/V0/`. No `Cargo.toml`, no `Cargo.lock`, no `.cargo/`, no `.github/`, no `src/`, no `crates/`, no `kernel/`, no `bootloader/`, no `tools/`, no `scripts/`, no `tests/`, no ring0 docs. |
| Hardening state | unchanged |
| V1 | not started |

### Reproduced closing declaration

```
Validation integration V0.R3 complete
All VFS-coupled tests remain behind Plane B
V1 exact-import policy is frozen
Commit and cumulative artefacts match the delivered state
No production code imported
V1 not started
Hardening state untouched
```