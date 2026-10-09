# Review: w25-audit-mega2 (hostile re-verification)

- Lane under review: `feat/w25-audit-mega2`, merged PR #716 at `a3a9b76ed`
  (integrator heal `8adedf63e` re-anchored its pins to merged tip).
- Audit doc: `docs/tracku/AUDIT_MEGA2.md`, pinned at
  `1f5e79d429abf5d428276bebb446a262aa1dc890` (its own merge base), lane head
  `e99daeee316c96b6a48ccdb521f1319411544cc6`.
- Reviewed at merged tip `a31977f0344d0eab0a687b5c53754b4ee9815fcc` on
  `wave1-integration` (dash; `wave1/integration` slash resolves to the same
  commit -- the earlier dash/slash divergence is healed).
- This lane: `rev/w25-audit-mega2`, BASE `a31977f03`, doc
  `docs/tracku/reviews/w25-audit-mega2.md`, pin
  `kernel/tests/r01a-host/src/r_rev_w25_audit_mega2.rs`, evidence
  `kernel/logs/rev-w25-audit-mega2/`, sidecar
  `kernel/logs/solo-integration/rev-w25-audit-mega2.cmd.txt`.

## VERDICT: REVISE -- 1C / 2M / 1m / 2n

The audit's factual substrate re-derives byte-exact (lexical census,
coverage table, site-table totals, self-audit rows, window confinement)
and its F-MG2-1..5 findings are honest. But the semantic layer carries a
critical miss -- a door-reachable `.expect()` labeled BOOT-ONLY under the
headline "0 CONFIRMED-USER-PANIC" -- plus two systematic
scope-classification defects (~160 mislabeled rows) and bookkeeping nits.
A corr lane must re-verdict the mislabeled rows (or append a corrective
addendum) before the "0 CONFIRMED" claim stands.

## Hostile method

No claim trusted. Re-derived from the pinned tree (`git archive
1f5e79d42 kernel/src` extracted out-of-tree; all counts/parses against
the extraction, never the doc):

1. Lexical census: naive byte-level substring occurrence count of the 10
   recorded tokens over all 250 `.rs` files.
2. Site-table parse: all `| line | kind | fn | verdict | basis | site |`
   rows in per-file tables (10,479 rows) re-parsed; verdict histogram
   cross-checked against the coverage table.
3. Independent cfg-scope evaluator: a region is test-only iff its
   `#[cfg(..)]` expression cannot be satisfied with `test=false`
   (`not(test)`, `all(not(test), ..)`, `any(feature, test)` are all
   production-satisfiable). Every TEST-SCOPE row membership-checked; the
   inverse direction (non-TEST-SCOPE rows inside test-required regions)
   checked too.
4. Reachability sweeps: every BOOT-ONLY Set-A fn's callers grepped
   against `syscall/`, `interrupts.rs`, `timer.rs`, `virtio/handoff.rs`,
   `ipc/`; every TEST-SCOPE row's enclosing fn cross-checked.
5. Seeded sample: `random.Random(0xD31DB0).sample(pool, 10)` per set
   (40 rows); each re-classified independently against the source.
6. Findings: each F-MG2-N row's sites verified in the tree; severities
   and mechanisms assessed independently.
7. Self-audit: all 20 claimed rows located in the parsed table (verdict
   INVARIANT-PROTECTED each); 6 re-derived independently from source.
8. Window diff: `git diff --name-only 1f5e79d42..e99daeee3`.

## Checklist verdicts

| claim | result |
|-------|--------|
| lexical census at pin | VERIFIED byte-exact: panic! 81, unreachable! 11, .unwrap( 828, .expect( 219, assert!( 506, assert_eq!( 890, assert_ne!( 28, debug_assert!( 20, debug_assert_eq!( 12, unsafe { 658 (census-rederiv.txt) |
| coverage table A/B/C/D 2554/658/5353/1914 = 10479 | VERIFIED -- per-set verdict histograms from the parsed site table match the doc exactly |
| file/line counts 250 / 166,284 | files exact; my extraction counts 166,286 lines (2-line newline-convention delta -- nit) |
| semantic verdicts | SAMPLED 39/40 upheld; corpus sweep finds systematic mislabels (F-MG2-REV-1/2/3) |
| F-MG2-1..5 rows exist + severity honesty | VERIFIED (see below; F-MG2-5's "consistent with rulings" sub-claim refuted by F-MG2-REV-1) |
| self-audit 20 re-verified / 0 withdrawals | VERIFIED: all 20 rows exist with INVARIANT-PROTECTED; 6 independently re-derived, all uphold |
| window diff records-only | VERIFIED: 1f5e79d42..e99daeee3 touches exactly TRACK-U + doc + sidecar + lib.rs + pin (window-diff.txt) |

## Findings

### F-MG2-REV-1 (C) -- door-reachable `.expect()` labeled BOOT-ONLY; "0 CONFIRMED-USER-PANIC" is unsound at the pin

`mm/vmm.rs:1820` `.expect("[VMM] telemetry mapping: page table OOM
during boot")` inside `pub fn create_new_vspace` is labeled
`BOOT-ONLY | telemetry map at boot`. The fn is called from the
`SYS_VSPACE_CREATE` door handler (`syscall/mod.rs:4183`, arm at
`SYS_VSPACE_CREATE =>` :4172) and from `component/consumer.rs:536`
(spawn pipeline). With telemetry enabled (`TELEMETRY_PHYS_FRAME != 0`),
every vspace creation runs `vspace_mgr.map_page(..).expect(..)` for the
telemetry page; a `map_page` Err on page-table-alloc OOM under a
door-driven allocation storm panics the kernel. The panic text's own
"during boot" assumption is the bug the doc repeated.

Worse, the doc contradicts itself in the same function: the entry-gate
`.expect`s at :1792/:1796 (direct-map overflow) carry
INVARIANT-PROTECTED -- reachable-code verdicts -- while :1820 got
BOOT-ONLY. And this is a carried site: AUDIT_FINDINGS.md F-PU-1 /
F-SYS2-4 (P1) already named exactly this span "user-panic ... 1767-1821"
(MERGED via PR #711 *after* the pin -- pin tree carries the pre-heal
shape). F-MG2-5's claim that carried sites were "classified under their
post-ruling invariants -- consistent with the rulings" is false for
this site: BOOT-ONLY is not the ruling's invariant, it is the opposite
of the ruling's P1 user-panic call.

Mechanism (pinned tree): `SYS_VSPACE_CREATE` -> `create_new_vspace` ->
`telemetry_phys != 0` -> `map_page` -> OOM Err -> `.expect` -> panic!.
The audit's Set-A honest-negative ("every .expect() in door-reachable
code resolves to .. a boot-only caller") is thereby disproven. At merged
tip the site is healed (PR #711: `telemetry_mapped: bool` + `None` arm +
`reclaim_unregistered_vspace`) -- the finding is a doc defect, not a
live code defect today.

Expected-red pin: `defect_c_mg2rev1_door_panic_labeled_boot_only`.

### F-MG2-REV-2 (M) -- TEST-SCOPE misapplied to production-satisfiable code: 106 rows

The classifier treats any `cfg` expression containing `test` as
test-scope, so sites inside `#[cfg(not(test))]` and
`#[cfg(all(not(test), feature = ..))]` production-only blocks and
`#[cfg(any(feature = "..", test))]` dual-scope fns were labeled
`TEST-SCOPE | cfg(test)/test-fn` and skipped semantic review
(scope-mislabels.txt):

- `cap/space.rs` x79: `pack_dma_device_bdf`, `unpack_dma_device_bdf`,
  `claim_handoff_index`, `bind_virtio_to_cnode_slot`, `device_cfg`,
  `interrupt_msi_bind`, `frame_id_covering_phys`, `dma_retain_phys_range`
  (incl. the guarded `.unwrap` at :5813), `dma_domain_attach_device`,
  `dma_domain_detach_device`, `sharedframe_map`,
  `sharedframe_dma_program`, `sharedframe_dma_unbind`,
  `sharedframe_dma_widen`, `narrow_shared_dma_claim`,
  `reclaim_thread_main` (`#[cfg(not(test))]` extern).
- `iommu/mod.rs` x14 (`domain_fl_capable`, `create_authorized_domain`,
  `msi_bind_route`, `domain_mut`, `release_held_binding`),
  `pci/ecam.rs` x8 (`#[cfg(not(test))]` `read_dword_phys`/
  `write_dword_phys`/`map_ecam_page`), `syscall/abi.rs` x2
  (`drain_orphaned_msi_routes`).

These compile under `iommu-program`/`virtio`/`pci-program`
features -- which `tools/check-boot-smoke.sh`'s default kernel feature
set (`r02b-i1-logical-topology,pci-program,iommu-program-confirm`)
enables -- so they are production-visible, not test-only. Spot-verified:
the panic-relevant members are individually protected (unwrap guarded
by an `is_none` arm; index sites via bound-checked lookups), so the
zero-panic conclusion survives the hole, but the coverage claim
("every site semantically classified") does not: 106 production-visible
sites never received a semantic verdict.

Expected-red pin: `defect_m_mg2rev2_test_scope_on_production`.

### F-MG2-REV-3 (M) -- BOOT-ONLY misapplied to runtime/door code and to cfg(test) helpers: 54 rows

- `syscall/telemetry.rs` x9: `record_context_switch` (:49),
  `note_cpu_online` (:68, :74), `record_syscall` (:82),
  `record_page_fault` (:94), `record_cpu_tick` (:106),
  `publish_sched_now_us` (:124), `sched_now_us` (:140) all labeled
  BOOT-ONLY on the file-level basis "init_telemetry_page at boot". Their
  callers are runtime: `record_syscall` fires at the dispatch door
  itself (`syscall/mod.rs:44`), `record_page_fault` in the PF ISR,
  `record_cpu_tick` in the timer ISR, `record_context_switch` in the
  scheduler. Unsafe-block sites (the guarded
  `if TELEMETRY_PHYS_FRAME != 0` derefs) are sound but the
  reachability verdict is wrong.
- `#[cfg(test)]`-gated `*/tests.rs` helpers x45 (`native_parts`,
  `linux_parts`, `dep_cmp`, `src`, fixture builders across
  canonical/types/validate test files) labeled BOOT-ONLY with basis
  "file reachable only during boot (firmware/loader/adapter path)" -- a
  fabricated basis; the correct verdict is TEST-SCOPE. Harmless
  direction but the BOOT-ONLY coverage count is inflated by 45.

Expected-red pin: `defect_m_mg2rev3_boot_only_on_runtime_and_test`.

### F-MG2-REV-4 (m) -- site-line attribution drift

~5% of rows' stated `line` does not carry the site's token (the token
lands +/-1..3 lines off; e.g. doc `cap/space.rs:12740 expect` previews
`for index in 0..count {` while `.expect(` sits at :12741; doc
`cap/space.rs:16998 index/sub` previews `}` while the real site
`self.dma_domains[(domain_id - 1)]` is :16999). Previews match stated
lines, so this is emission-map drift, not fabrication -- but anyone
following a cited line lands off by one. No verdict depended on it in
the sample.

### F-MG2-REV-5 (n) -- small numeric/consistency residuals

- F-MG2-2's "147 uncommented unsafe blocks" recounts at 143 under a
  6-line SAFETY lookback (concentrations match: vm.rs 50, vmxrun.rs 29,
  cap/space.rs 24-vs-25, guest_apic_runtime.rs 15, syscall/mod.rs 12).
  Window-convention delta; claim direction holds.
- Per-row verdict inconsistency inside single fns: e.g.
  `test_dma_window_validation` carries BOOT-ONLY rows and an
  INVARIANT-PROTECTED `mul` (:8636); cfg(test) test files mix BOOT-ONLY
  helpers with TEST-SCOPE `#[test]` fns.
- Line-total nit: 166,284 claimed vs 166,286 re-derived.

## F-MG2-1..5 re-verification

| finding | verdict |
|---------|---------|
| F-MG2-1 vmresume_failed SUSPECT P2 | SOUND. Site verified at vmx.rs:1971 `panic!("[HYP] vmresume failed")` inside `extern "C" fn vmresume_failed` (:1963), the `resume_failed = sym` arm of the VM-entry asm (:1913). Mechanism `SYS_VCPU_RUN -> VcpuObject::run -> vcpu_run -> VM-entry` matches the tree; the stated missing link (user-influenceable VMCS passing host validation yet tripping VMFailInvalid) is honestly framed -- unproven input, not overclaim. Consistent with the F-PU-6 CONDITIONAL-BENIGN ruling the integrator applied (same site family). |
| F-MG2-2 147 uncommented unsafe P3 | SOUND modulo count (143 re-derived; F-MG2-REV-5). Pattern claim verified: sampled uncommented blocks are object-pointer reborrows on cap-hold/latch-pinned objects. |
| F-MG2-3 alloc_slot().expect P3 | VERIFIED at scheduler.rs:1761/:1819 (`create_user_thread`/`create_kernel_thread`); callers are loader/reclaim/component-spawn boot paths; `SYS_TCB_CREATE` correctly routes to `create_managed_user_thread` (:2303, ok_or). |
| F-MG2-4 release-inert debug_asserts P3 | VERIFIED: cited sites exist (vm.rs:2884 `cpu < 64`, layout.rs:109, intel_vtd.rs:1248/:1795/:1799, amd_vi.rs:600); each carries a release-side guard -- "dev-only trips" honest. |
| F-MG2-5 carried-site overlap | PARTLY REFUTED: rows citing F-SYS2/F-PU do carry post-ruling invariants where healed, but F-PU-1's own site (the telemetry .expect) is classified BOOT-ONLY at the pin -- inconsistent with the ruling (see F-MG2-REV-1). |

## Self-audit re-verification

All 20 claimed rows exist in the site table with INVARIANT-PROTECTED.
Independent re-derivation of 6 (cap/space.rs:16042 sub via
`phys.max(iv.hpa_base)` lower bound; fragment.rs:584 loop-bound index;
version.rs:561 `starts[1]` after `count != 3` early return;
vmm.rs:1053 `HUGE_PAGE_SIZE - 1` const; elf.rs:273 `PAGE_SIZE - 1`
const; abi.rs:585 `u64::MAX - 4` const) -- all uphold. The claim "20
random INVARIANT re-verified, 0 withdrawals" stands; note the
self-audit sampled only INVARIANT rows, so it could not have caught the
reachability-class errors above (all in BOOT-ONLY/TEST-SCOPE cells).

## Pins

Green (verified verbatim): doc existence + pinned SHA + coverage
totals; pinned lexical recount via `git show` (219/506/890 at pin);
F-MG2-1..5 row presence; self-audit row census; window-diff
records-only; records/bookkeeping admits.

Expected-red `defect_*` (assert the healed/corrected shapes; red until
a corr lane heals the doc): `defect_c_mg2rev1_door_panic_labeled_boot_only`,
`defect_m_mg2rev2_test_scope_on_production`,
`defect_m_mg2rev3_boot_only_on_runtime_and_test`,
`defect_n_mg2rev4_site_line_drift`, `defect_n_mg2rev5_residual_counts`.

## Residuals

- Not a new kernel bug hunt: sites flagged only through the audit's own
  mislabels were spot-verified, not re-audited exhaustively; the corr
  lane owns the re-verdict of the full 106+54 row set.
- `#[cfg(test)]`-vs-`any(feature,test)` dual-scope verdicts may want a
  distinct label (e.g. FEATURE-GATED) rather than re-bucketing to
  production unconditionally -- corr lane's call.
- F-MG2-1 stays SUSPECT -- ruling and missing-link unchanged by this
  review.

## Evidence

`kernel/logs/rev-w25-audit-mega2/`: census-rederiv.txt (naive recount
at pin), sample-reclass.txt (seeded 40-row re-classification),
scope-mislabels.txt (cfg-evaluator census: 106 TEST-SCOPE + 54
BOOT-ONLY mislabels, per-row listing), window-diff.txt
(records-surface confinement), plus sidecar verbatim gate tails.
