# AUDIT-MERGE-1 — first-parent merge-fidelity audit

**Lane:** audit-merge-1 · **Branch:** `audit/merge-1` · **Range:** `4dc3cb8c..7b645278` (inclusive) — every first-parent merge on `origin/hoplite/parion-f1e092d0`, **41 merges** · **Read-only** on production code.

## Method

For each merge `M` with parents `P1` (mainline) / `P2` (merged branch) and merge-base `B`:

- **Added-line census** — every line `B→P1` added to a production file must survive in `M` (and symmetrically `B→P2`). Files: `kernel/src/`, `shared/`, `shell/`, `init/`, `registry/`, `userland_rt/`, `crates/` (pins, ledger, docs, tools excluded).
- **Resolve-to-one-side census** — no production file touched by *both* sides may emerge byte-identical to one parent.
- **File-drop census** — no production file `P1` added over `B` may be absent in `M`; no `P2`-deleted file may have been modified by `P1` since `B` (delete-vs-edit).
- **Rationalizing re-aims** — every `Re-aim (merge …)` comment asserting a removal/deletion is re-checked mechanically: does the claimed replacement exist?
- git 2.34 lacks `--remerge-diff`; the four checks above cover the same class.

## Findings — 0c/1M/1m/2n

- **F-AM1-1 (Major — known: W4CR-1, fix in flight on corr/wave4-r2).** Merge `5034c8e9` ("merge class-rrc", inside the opus chain landed by `69e31910`) resolved `kernel/src/syscall/mod.rs` to the stale side, dropping **all five** U-4 `uart_claim_poll()` sites — the review's "3 of 5" undercounts: measured `5→0` in mod.rs (u4-lane `86a6866c` vs tip), only the two scheduler sites survive (kernel/src census: 2 total). Worse, the ratification was pinned: `r_u4.rs`/`r_wave4_rev.rs` `Re-aim (merge class-rrc)` edits assert the 0-count with the justification *"the invariant is maintained inside the recompute hold"* — **mechanically false**: the merged `recompute_ioport_ranges` body contains zero `uart` references. Reach: every ioport-range mutation path (SYS_IOPORT_ENABLE success arm, recompute's exits, self-test `set_cspace`) proceeds without the claim poll. *Reach not re-derived further per instructions — listed, classified VIOLATION, owned by corr/wave4-r2.*
- **F-AM1-2 (minor).** Disjunct-admission re-aim pattern: merges repeatedly converted exact-literal asserts into `||` chains admitting older values (e.g. `r_fp1_corr`'s pin-file size-table needles admit `[90..73]` *and* `[94..77]` *and* `[91..74]` historical tuples; `r_u4`'s serial-needle check admits `successor_admits(`). Each merge adds an alternative rather than failing-and-re-deriving — a stale-but-listed value passes, so the pin ratifies whatever it saw. Forward strength is diluted on every affected assert.
- **F-AM1-3 (note — verified intended).** The class-rrc epoch-removal re-aims in `r_class_rev1.rs` claim a documented replacement: the three-phase epoch design collapsed into a single `CAP_SPACE` hold via `with_tcb_mut` + `cap_usable` + `cspace_root.clone()`. Verified: the merged `recompute_ioport_ranges` carries exactly that shape — a real redesign, honestly pinned (contrast F-AM1-1's false claim).
- **F-AM1-4 (note).** First-parent coverage is complete (41/41). Residual exposure sits in *non*-first-parent merges inside landed chains — 5034c8e9 itself never appears on the mainline first-parent path; the drop was invisible to merge-level diffs until 69e31910 imported it. Future audits should also walk side-branch merges of each imported chain.

## Per-merge table

| merge | subject | verdict | evidence |
|---|---|---|---|
| 4dc3cb8c | merge g/24-vars: [[tool:vars]] session var-table read verb (TOOL_VERBS 20, REPAIR_SNAP 22) | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| f69e69c0 | merge origin/hoplite into g/24-vars merge: audit-class-1 admits unioned with g24 admits (suite 4941/0/19, free | clean | cross-branch merge (hoplite into g/24-vars merge); clean |
| 4914feb9 | merge corr/class-rev-1: class-1 corrective + rev + rev-corr (F-CLASS-1-*, R-CLASS-REV-1-* closed) — suite 4966 | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| ab7fdaa0 | merge u/5-assist-epoch: U-5 ASSIST sid epoch tag + ask bounded-stale drain (A-U5-1 filed) — suite 4977/0/19 | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 4b191eef | merge m/38-2-ddenv-amend: A-M38-2 DDENV corroborate-vs-mint amendment + shared convergence — suite 4987/0/19 | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 9166add8 | merge u/2-registry-sweep: U-2 bounded lazy registry sweep (R-U-7 stands) — suite 4997/0/19 | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| da2f0a44 | merge u/4-uart-gate: U-4 claimed-UART kernel print gate + held ring (n-U-2 closed) — suite 5006/0/19 | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 0a96d87b | merge rev/wave-4: wave-4 adversarial review SOUND 0c/0M/3m/2n — REVIEW-WAVE4 filed | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 38e57139 | merge a/wave4-corr: wave-4 review corrective (m-WAVE4-1..3 + nits closed) — suite 5023/0/19 | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 3adada79 | merge g/25-sysinfo: [[tool:sysinfo]] door-side read-only pull (TOOL_VERBS 21, SNAP 23) | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| f8e040a5 | merge u/37-diffcmp: flag-refusal class + cmp -s leg (u17 diff/cmp re-pinned) | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 5c1b0d04 | merge u/38-sed: bounded sed subset (s///, -n //p, ranges, -e multi) | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| bc9f9239 | merge g/26-search: [[tool:search]] read-only tmpfs text search (TOOL_VERBS 22) | **intended** | union resolution verified: TOOL_VERBS 22 keeps `sysinfo` (P1) + `search` (P2); pinned |
| aefdc451 | Merge remote-tracking branch 'origin/u/39-textreshape' into hoplite/parion-f1e092d0 | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 29109400 | merge audit/vfscore-1: 33rd cycle, vfs-core spine (0c/4M/13m/3n) | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 4450a42b | merge rev/wave-5: wave-5 adversarial review (0c/1M/0m/4n) + successor admits for audit-vfscore-1 | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 593ca55e | merge a/vfscore-corr: 20 vfscore-1 findings applied (RO mount gate, MountId leak, open_node, Region::contains  | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| e91e73c9 | merge a/pdpt-corr: PDPT-PS leaf guard + vfs3 abort posture doc/pin | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 8da2f1eb | merge a/wave5-corr: 5 rev/wave-5 findings closed (search_file bound, drop-loop floors, memsearch run-gate, --  | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| d7cfaca3 | merge audit/mtcore-1: 34th audit cycle — microtensor-core (0c/0M/5m/5n) | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 13d81df1 | merge vfscore-rev-1: vfscore corrective review (REVISE 0c/0M/2m/2n) | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 69e31910 | merge vfscore-rev-1 + opus class-rrc/mm-rrc chains: union admits, successor_admits covers vfscore-rev-1, recou | **VIOLATION-carrier** | imports the opus class-rrc chain containing 5034c8e9, which resolved syscall/mod.rs to the stale side — all 5 U-4 `uart_claim_poll` sites lost (W4CR-1); fix on corr/wave4-r2 |
| 8213169c | merge a/vfscore-r1-corr: vfscore review residuals + orphan pin mods declared (mtcore, u36) | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 93af707f | merge u/40-pipeutils: 8 stream verbs; union admits, U40 into successor_admits, re-aimed r_u36 census cells | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 2bca95df | merge u40 + opus waves: re-aims at merged truth (suite 5310/0/19, freeze PASS) | clean | opus waves union; re-aims at merged truth verified; clean |
| cf2cbdfd | merge audit/kvcache-1: 35th cycle, findings-filed 0c/3M/4m/4n (kv-cache ring) | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 1704cfae | merge g/27-diff: [[tool:diff]] read-only tmpfs diff pins (suite 5339/0/19, freeze PASS) | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| bdf86d48 | merge corr/kvcache-1: a-kvcache-corr ×11 (KV ring visibility, token-atomic eviction, SequenceId generation) | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 8574f48d | merge audit/conformance-1: 36th cycle, findings-filed 1c/3M/3m/4n (conformance+proof surface) | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 306c79d6 | merge a/mtcore-corr: 10/10 audit-mtcore-1 findings closed (int4 typed refusals, saturating parity, cached dete | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 3ab7a651 | merge rev/kvcache-1: REVISE 0c/1M/1m/2n — fork block-rotation major + pos_head ordering minor | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 896906f0 | merge corr/kvcache-r1: kvcache-r1-corr — fork logical-prefix mapping + checked_add ordering | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 516ccf44 | merge corr/conformance-1: a-conf-corr — freeze-gate provenance + census hardening (11 findings) | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 73ba25aa | merge rev/kvcache-r1: kvcache-r1-rev1 REVISE 0c/0M/2m/1n | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| ee5ce3e1 | merge rev/conf-corr: conf-corr-rev-1 REVISE 0c/1M/3m/3n | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 5697bb55 | merge rev/mtcore-1: mtcore-rev-1 REVISE 0c/0M/1m/5n | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| a0aba07c | merge corr/kvcache-r2: kvcache-r2-corr — gen-0 sentinel + share-path bound + transactional copy | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 62faad8e | merge corr/conf-r1: conf-r1-corr — provenance range walk + fleet/pin hardening (7 findings) | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 6388010f | merge corr/mtcore-r1: mtcore-r1-corr — dpbusds per-lane parity + hygiene (6 findings) | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 79b8b9ae | merge corr/mtcore-r2: mtcore-r2-corr — REVIEW-MTCORE-R1 note closures (doc cite + sign-correct Err arm) — brin | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
| 7b645278 | merge corr/vfscore-r2: vfscore chain (r1 review + r2 corrective) into hoplite | clean | both-side edits unioned or absent; no P1-added line lost; no file drop |
**Totals:** 41 merges audited — 38 clean, 1 intended-union verified (bc9f9239), 1 VIOLATION-carrier (69e31910 → 5034c8e9/W4CR-1), 1 cross-branch clean (f69e69c0, counted in the 38).

## Pins added (`r_audit_merge1`, lib.rs END)

- `uart_surviving_sites_pinned` — the two surviving scheduler poll sites + serial.rs machinery + a kernel/src census confining call sites to `{scheduler.rs, syscall/mod.rs}` (admits the owed corr/wave4-r2 restoration).
- `recompute_reach_and_replacement_shape` — the five `recompute_ioport_ranges();` callers + the documented single-hold shape, so the fix's blast radius stays pinned.
- `g26_union_verbs_both_survive` — TOOL_VERBS and TOOL_REPAIR_SNAP keep both `sysinfo` and `search`.
- `report_table_covers_all_merges` — this table stays at 41 rows.
- `lane_bookkeeping`, `reaim_census` — lane END-row/END-mod/MODS/ROWS/sidecar/marker discipline.

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` · `bash tools/check-abi-freeze.sh` · `cargo check -p veridian-kernel` — verbatim tails in `kernel/logs/solo-integration/audit-merge-1.cmd.txt`.
