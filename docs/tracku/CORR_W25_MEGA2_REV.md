# CORR-W25-MEGA2-REV -- corrective leg for rev-w25-audit-mega2

Lane `corr-w25-mega2-rev`, branch `corr/w25-mega2-rev`, PR base
`wave1/integration`. Forked from `origin/wave1-integration` tip
`0ca9b81570e000383841138a1ac0605f1e4c9804` (BASE; merge a952a1cc1
is an ancestor of both the dash and slash refs).

Review under heal: `docs/tracku/reviews/w25-audit-mega2.md`
(rev-w25-audit-mega2, PR #723) -- REVISE 1C/2M/1m/2n against
`docs/tracku/AUDIT_MEGA2.md` (pinned tree
`1f5e79d429abf5d428276bebb446a262aa1dc890`, 250 files). All five
findings are RECORD/doc defects: the audit's site-table rows carry
wrong verdict classes, a drifted line column, and inconsistent
counts. This lane closes all five by correcting the doc -- zero
`kernel/src` production bytes.

Corr pin module:
`kernel/tests/r01a-host/src/r_corr_w25_mega2_rev.rs` (8 tests).
Sidecar:
`kernel/logs/solo-integration/corr-w25-mega2-rev.cmd.txt`; evidence
`kernel/logs/corr-w25-mega2-rev/`.

## F-MG2-REV-1 (C) -- door-reachable panic labeled BOOT-ONLY

The site-table row `| 1820 | expect | create_new_vspace | BOOT-ONLY
|` was wrong: `create_new_vspace` is reachable on the door path
(`SYS_VSPACE_CREATE` at syscall/mod.rs:4183; consumer.rs:536
issues the call). The kernel site itself was healed post-pin by
PR #711 (`.expect` -> rollback + `None`), so this is a pure doc
defect. Heal: the row now reads CONFIRMED-USER-PANIC with the door
chain and the healed-by-#711 status in its basis cell, and the
headline claim was corrected -- "CONFIRMED-USER-PANIC count: 0. No
door->panic chain was proven." now reads "1 at the audited pin
(...healed post-pin by #711 -- the current tree carries zero live
door->panic chains)". The coverage table's CONFIRMED column moved
0 -> 1 (set A; BOOT-ONLY column re-derived with it).

## F-MG2-REV-2 (M) -- 106 TEST-SCOPE rows in production-satisfiable cfg

The audit labeled 106 site rows TEST-SCOPE ("cfg(test)/test-fn")
inside regions a `test=false` configuration can still satisfy
(`#[cfg(not(test))]`, `all(not(test), ..)`, `any(feature, test)`):
cap/space.rs dma-domain + sharedframe fns (83), iommu/mod.rs (13),
pci/ecam.rs (8), syscall/abi.rs (2). Heal: each row re-verified
against the pinned tree and reclassified by its real semantics --
not a blanket relabel. The reviewer's census itself
under-covered by 32 sibling rows inside the same production-satisfiable
fns (the `sharedframe_dma_program` tail, all of `sharedframe_dma_unbind`,
parts of `dma_domain_*`, one `pci/ecam.rs` row) -- those were healed
with the identical semantic pass so no per-fn verdict mix survives; a
33rd same-name `read_dword_phys` row was excluded on review (it is a
second `#[cfg(test)]` fn, genuinely TEST-SCOPE).

- 107 rows -> OK: `ok_or` propagation arms, `unwrap_or` sentinel
  defaults, `let_else` diverging arms, `if_let_err` fail-closed
  unwinds, `ok_call` inside Option-typed closures, and the
  pointer-token `*`/`*mut`/`*const` sites that are not arithmetic.
- 31 rows -> INVARIANT-PROTECTED: const shifts (`<< 16`/`>> 3` BDF
  packing, `1u64 << size_bits` under its <64 guard), bound-
  established `sub`/`rem`/`index` sites, the guarded
  `frame_object_mut(id).unwrap()`, and the SAFETY-contracted
  `unsafe {}` blocks (ecam volatile accessors, `reclaim_thread_main`'s
  `sti`, map_ecam_page install), the stamped-above
  `iommu_domain.expect` in `sharedframe_dma_unbind`, and the bounded
  `leaf_pages * 4096` extent mul.

Per-row verdicts and bases are enumerated in the audit doc's
corrective addendum (the delta's source of truth).

## F-MG2-REV-3 (M) -- 54 BOOT-ONLY rows on runtime/test fns

- 9 runtime-fn rows: `syscall/telemetry.rs`'s
  record_context_switch/record_syscall/record_page_fault/
  record_cpu_tick/publish_sched_now_us/sched_now_us/note_cpu_online
  sites fire on the door path, in the PF/timer ISRs, and in the
  scheduler -- never boot-only. Each reclassified
  INVARIANT-PROTECTED under the true guard (`TELEMETRY_PHYS_FRAME
  != 0` publish gate before the direct-map deref; `1u64 <<
  cpu_index` under the cpu < 64 caller bound). The ninth row,
  `mm/vmm.rs:1820`, is the F-MG2-REV-1 site (CONFIRMED-USER-PANIC).
- 45 `#[cfg(test)]` host-test helper rows in
  `component/**/tests.rs` carried a fabricated "boot path" basis;
  they now read TEST-SCOPE ("inside #[cfg(test)] host-test
  module").

## F-MG2-REV-4 (m) -- site-line drift

Every site-table row was re-verified against the pinned tree: 383
rows in `cap/space.rs` carry a systematic +1 emission offset below
:7446 (a `\`-newline string continuation the emitter fused). Each
drifted row's `line` cell now states the true token line and the
site-preview cell re-emits that line under the proven convention
(strip -> non-ASCII `?` -> truncate 80 -> escape `|`); the
addendum's drift table is the row-by-row delta and the corr pin
re-derives every corrected preview from `git show
1f5e79d42:kernel/src/cap/space.rs`. Zero rows outside cap/space.rs
drifted; `framebuffer.rs:44` (`b'?' - FIRST_CHAR`) was a detector
false flag, not drift.

## F-MG2-REV-5 (n) -- count inconsistencies

- Uncommented `unsafe {}`: re-derived under the review's 6-line
  SAFETY lookback = 143 (the audit's contiguous-comment-block
  classifier gives 147; the 4 divergent sites are `main.rs:343`,
  `arch/x86_64/smp.rs:314`, `smp.rs:1850`, `iommu/amd_vi.rs:279`).
  The F-MG2-2 row now cites 143 under the stated method and the
  stricter figure in parentheses; its per-file concentration is
  corrected (`cap/space.rs` 24, not 25).
- Line total: `wc -l` recount = 166,284 `\n`-terminated lines --
  the doc's claim verified; logical-line count = 166,285
  (`test.rs` ends without a newline). The review's 166,286 is a
  +2 newline-convention artifact; the doc's figure stands.
- Per-fn verdict mix: 100 rows inside boot/self-test-only fns
  (`test_*`, `*_self_test`, `run_boot_test`, `ipc_self_test`)
  carried INVARIANT-PROTECTED/OK while siblings read BOOT-ONLY;
  all 100 normalized to BOOT-ONLY ("in-kernel self-test fn") --
  the audit's own reachability convention. `visited_test_set`
  (virtio/queue/chain.rs) is a live bitset helper, not a test --
  its verdicts stand.

## Corrective addendum

`docs/tracku/AUDIT_MEGA2.md` carries `## Corrective addendum
(corr-w25-mega2-rev)` at file end: the five `| CLOSED |` finding
rows, the 260-row reclassification table (doc row -> site ->
old/new verdict -> basis), and the 383-row drift delta table.
Original rows stand verbatim except the cells the defect pins
demanded (verdict/basis/line/preview) -- per the dispatch's
row-edit allowance.

## Discipline kept

Zero `kernel/src`, `shared/`, `libveridian/`, `vmm_smoke/`,
`init/`, `pm/`, `tools/` bytes; the review pin
`r_rev_w25_audit_mega2.rs` is byte-identical at lane head -- its
five `defect_*` pins flip green on the doc heal, not on pin
edits. TRACK-U +1 END row `| corr-w25-mega2-rev |`; lib.rs x3
admits (sorted MODS, pair-adjacent ROWS after
`| w25-audit-mega2-rev |`, END decl + lane comment); `.gitignore`
negation block with the unbraced twins; US-ASCII authored.

Gates: `cd /tmp && RUST_MIN_STACK=16777216
R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=<isolated> cargo test
--manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib
r_corr_w25_mega2_rev` (7/7) + `r_rev_w25_audit_mega2` (the five
defect_* pins flip green) + `bash tools/check-abi-freeze.sh` +
`rustfmt --edition 2021` own file + US-ASCII authored. Verbatim
tails in the sidecar.
