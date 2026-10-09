# rev-w25-fix-untyped-retype -- hostile re-verification of the w25-untyped-retype heals (F-UR-1..7)

TIMESTAMP: 2026-10-09 UTC (merged-tree source re-derivation;
every claim recomputed against git objects and the live
sources at reviewed tip `2c74ef36f` -- no runtime evidence
claimed; this lane's claims are git-level and source-level
invariants, ledger bookkeeping, and paired suite runs)
RUNNER:    this review -- `git` (merge-base / rev-parse /
           diff --name-only / show) + source reads +
           `cargo test --manifest-path
           kernel/tests/r01a-host/Cargo.toml --lib
           <module>` paired at base `2c74ef36f` (this
           lane's own fork point) vs branch head, plus
           targeted module runs at the reviewed tip.
BASE:      reviewed at merged tip `2c74ef36f` on
           `wave1-integration` -- the fix merge
           `38b56c569` (PR #748; parents `37ee7aaec`
           integration / `9dc435c56` lane) plus the
           integrator heal commit `2c74ef36f` on top
           ("post-#748 ledger F-UR-1..7 -> MERGED +
           census re-anchors").
BRANCH:    lane/rev-w25-fix-untyped-retype
PR:        rev-w25-fix-untyped-retype (base wave1/integration)
VERDICT:   REVISE -- 0C / 0M / 0m / 2n / 2nn
           (F-UR-REV-1..4). All seven heals verified
           correct as designed; the findings are one
           incomplete kernel-MMIO guard set on the slot-20
           foreign-untyped scan (F-UR-6's own mechanism
           class, conditional reach), one residual
           registry-exhaustion lane on the shared frames
           table (F-UR-2's class, disclosed scope cut),
           one stale-witness audit anchor pair, and one
           undisclosed second cfg gate on the slot-20
           reserved leg. No carried findings re-reported.

HOSTILE METHOD: nothing trusted from the lane's own docs.
The merge's parents were re-derived (`git rev-parse
38b56c569^1 38b56c569^2`), the lane's frozen window
`2addd4545..7704f946c` (production) and
`7704f946c..9dc435c56` (records) diffed name-only and
matched against the declared surface, the heal commit's
own delta diffed file-by-file, and every production line
the merge touched (`kernel/src/cap/space.rs` +171/-42
neighborhood, `kernel/src/cap/untyped.rs` +20, `cap/
mod.rs` +3 per `git diff 37ee7aaec 38b56c569 --
kernel/src`) was read in full context. Each pin the merge
or the heal touched was re-run live at `2c74ef36f`; reds
were attributed merge-caused vs ambient by replaying the
same modules at merge first parent `37ee7aaec`. Every
asserted needle was located verbatim in the live text
before being cited.

## VERIFIED (clean)

- Merge identity: `38b56c569` parents `37ee7aaec` +
  `9dc435c56` exactly; integrator heal `2c74ef36f` is a
  single non-merge commit whose parent is `38b56c569`
  and whose delta is exactly {`docs/ring0/R0_14_TCB_
  STATEMENT.md`, `docs/tracku/AUDIT_FINDINGS.md`,
  `r_audit_merge26_w1.rs`, `r_audit_merge27_w1.rs`,
  `r_audit_merge28_w1.rs`, `r_audit_merge29_w1.rs`,
  `r_audit_pci_config.rs`, `r_rev_w25_fix_capspace.rs`,
  `r_rev_w25_fix_loader.rs`} -- record surfaces only,
  zero kernel/src bytes.
- Grant confinement CONFIRMED on the bytes: the lane
  window `2addd4545..7704f946c` is 9 files; the
  kernel/src delta inside it is exactly {`cap/mod.rs`,
  `cap/space.rs`, `cap/untyped.rs`} plus the granted
  caller migration `kernel/tests/r01a-host/src/
  r20_f20_2.rs`. Post-LANE_HEAD (`7704f946c..9dc435c56`)
  is 6 record files only (pin file, sidecar, 4 evidence
  logs).
- F-UR-1 scrub VERIFIED as designed: `retype_into_slot`
  (space.rs:3221-3249) carries
  `#[cfg(target_os = "none")] if object_type ==
  CapType::Frame { let frame_ptr = retyped.phys_base
  .as_u64().checked_add(DIRECT_MAP_OFFSET).expect(..)
  as *mut u8; unsafe { core::ptr::write_bytes(
  frame_ptr, 0, total_size as usize) } }` -- AFTER
  `untyped.retype(object_type, object_size_bits,
  count)` moved the watermark (:3216) and BEFORE
  `self.retype_alloc(` (:3255) mints. Bounds derive
  from the same `retyped.phys_base` / `total_size`
  the mint uses (`RetypeResult.phys_base` ==
  `untyped.base + aligned_watermark`,
  `total_size == 1 << object_size_bits` since the
  validator enforces `count == 1` for every supported
  type :2766-2801) -- the scrub extent IS the carve
  extent; no recompute that could diverge. Coverage
  census: `self.alloc_frame(FrameObject {` sites are
  exactly the Frame arm (:3445) and the IoMem arm
  (:3457) -- both downstream of the same carve; the
  only other production `alloc_frame` caller is the
  declared-device claim door (:3932), an IoMem-class
  mint that must never write. `untyped.rs` stays pure
  accounting (zero `write_bytes`); the kernel builds
  `--target x86_64-unknown-none` (`rust-toolchain.toml`,
  tools/check-boot-smoke.sh) so the gate arms the
  shipped binary and compiles out only for the host
  suite, whose accounting path is line-identical (the
  cfg wraps only the write_bytes block, not the carve
  or the quota). seL4 retype-clear semantics: retry
  after `abort_retype` (:3356-3374) re-runs
  `retype_into_slot`, which re-advances the restored
  watermark onto the same phys range and re-scrubs --
  no scrub-free re-carve exists. Revoked/destroyed
  frames return to the parent untyped's pool by
  `ParentRef::Untyped` ownership (free path :16050)
  with NO watermark rewind in `untyped.rs::retype`
  (bump allocator), so returned phys is dead capacity,
  not a scrub-free re-carve lane. gmem backing is
  Frame-cap `phys_base()` (gmem_map :11440-11549);
  every Frame phys came through the scrubbed carve;
  no donated-phys channel bypasses it.
- F-UR-2 quota VERIFIED as designed: `source_gen` +
  `parent_ref` are hoisted above the carve
  (:3143-3149); `live_children` counts
  `slot.has_parent(parent_ref)` in the matching
  table only (endpoints/notifications/cnodes/tcbs
  arms :3163-3183; `has_parent` = `object.is_some()
  && parent == parent_ref` -- generation-exact, dead
  slots self-decrement since frees clear
  `slot.object`); `registry_quota = MAX_REGISTRY_*/
  4` = 64 for each 256-entry table (:3185-3191);
  `live_children.saturating_add(count as usize) >
  registry_quota` refuses `"untyped registry-object
  quota exhausted"` BEFORE `pre_watermark` capture
  and the carve (:3194-3213) -- refused quota burns
  no pool. Mint/derive legs mint no new registry
  object (cap copies share the object), so
  retype_into_slot is the only arm that consumes
  untyped budget into registry objects; the
  `_ => usize::MAX` arm is unreachable for
  retype-supported types since the validator
  already refused non-{Endpoint,Notification,CNode,
  Tcb,Frame,IoMem}.
- F-UR-3 VERIFIED: refusal text reads `"Non-RAM/
  Reserved memory can only be retyped to IoMem"`
  (:3121) on the non-IoMem arm; the inverted
  "normal kernel objects" wording is absent
  kernel-wide.
- F-UR-4/6 VERIFIED: slot-20 scan (:2919-2991) still
  iterates non-Usable regions via `MmioWindow::new(
  base, 1u64 << size_bits)` (Err -> blocked, an
  inexpressible window can never retype) and skips a
  candidate overlapping `KERNEL_OWNED_MMIO`
  ({(0xFEC0_0000, 0x1000) IOAPIC, (0xFEE0_0000,
  0x1000) LAPIC} :183-186), a bootloader-reserved
  range (`reserved_blocked`, bare-metal leg), or the
  fb range slot 21 describes (computed BEFORE the
  scan :2914-2918), or that is descriptor-sub-page
  (`region.size < (1u64 << size_bits)` -> skip,
  keeping the minted window inside its descriptor).
  The `let base = 0xFEC00000u64;` fallback mint is
  deleted kernel-wide; absence emits the honest
  serial line "No eligible Reserved/MMIO region for
  slot 20" and `found_reserved` stays false -- a
  missing slot-20 cap fails closed (init/src/main.rs
  `let _ =` mint tolerates the empty slot).
- F-UR-5 VERIFIED: `pub fn new(` absent from
  `untyped.rs` (only `new_owned(base,size_bits,
  order)` PmmOwned / `new_foreign(base,size_bits)`
  Foreign remain); zero `UntypedMemory::new(`
  callers anywhere under kernel/, init/, vmm_smoke/
  (the surviving hits are the fix pin's own
  asserts + a stale FINDINGS-A.md doc mention).
  `cap/mod.rs` self-test migrated to
  `new_owned(0x10_0000, 20, 8)`; `r20_f20_2.rs`
  compile-forced migration verified in the diff.
- F-UR-7 VERIFIED: `MAX_RETYPE_COVERED_DEVICES`
  comment now reads "a retype IoMem window spans
  one leaf granule (`size_bits` in {12,21,30},
  `count=1` -- validator at `validate_retype_
  request`)" (:172-177) -- matches the validator's
  IOMEM_CHUNK_SIZE_BITS ladder {30,21,12} + count==1.
- Abi-freeze claim VERIFIED as bounded: `bash
  tools/check-abi-freeze.sh` at `2c74ef36f` prints
  overall `PASS: all 79 manifest-touching
  transition(s) ... amendment-covered` + `PASS:
  frozen surface identical`; the inner FAIL line is
  the documented ambient provenance marker noise
  (decision A-IPC5-1-ABSOLUTE-DEADLINE evidence
  unresolve), not a drift of this merge's surface.
- Fix pin honesty VERIFIED: `r_fix_w25_untyped_
  retype.rs` carries 10 `#[test]` fns asserting the
  carve<scrub<mint ordering, the quota needle
  ordering, the honest message, the guard set, the
  fallback absence, `new()` deletion, and the audit
  flip map; the claimed `cargo check -p veridian-
  kernel --target x86_64-unknown-none` PASS is
  consistent with the shipped cfg gating.
- Audit-pin flip map CONFIRMED as documented:
  `r_audit_untyped_retype::defect_state_pins` flips
  red on the F-UR-3/4/5/6/7 anchors (healed shapes
  no longer match the pinned defective needles) and
  `lexical_recount_matches_doc` is red by
  construction at the healed tip; the F-UR-1/2
  anchors stay GREEN (see F-UR-REV-3).
- Ledger flips honest: `docs/tracku/AUDIT_FINDINGS.
  md` rows F-UR-1..7 read `MERGED (PR #748)`;
  TRACK-U row `| w25-fix-untyped-retype |` present.

## Findings

| id | sev | claim | file:line evidence | verdict |
|----|-----|-------|--------------------|---------|
| F-UR-REV-1 | n | KERNEL_OWNED_MMIO is complete only for the two hardcoded windows it lists -- IOAPIC 0xFEC0_0000 and LAPIC 0xFEE0_0000 (both hardcoded constants, ioapic.rs:69 / tlb.rs:89) -- while the kernel programs three further MMIO windows at ACPI/MCFG-DERIVED dynamic bases that the slot-20 guard never consults: (a) the VT-d DMAR `register_base` per DRHD unit (iommu/intel_vtd.rs:143-172 `VtdRegs::map(register_base)`; live volatile writes incl. iommu/mod.rs:2892 `write_volatile` for translation enable / IOTLB invalidate), (b) the HPET `physical_address` from the ACPI GAS (acpi/hpet.rs:61-208; pre_if_hpet.rs programs it), (c) the PCI ECAM windows (pci/ecam.rs `map_ecam_page` maps the MCFG `base_address` per bus into the direct map WRITABLE|NO_CACHE :322-324 and `write_volatile`s config space :254). If a non-Usable memory-map descriptor's START page is one of those windows (a real map shape -- e.g. the usual reserved descriptor at the HPET base 0xFED0_0000, or a DRHD/ECAM-sized descriptor), the slot-20 scan mints a retypeable foreign Untyped over registers the kernel actively writes through the direct map -- INV-DD-12 then hands a live IoMem cap over them to the SystemManager root, the exact F-UR-6 mechanism. Narrower than the deleted fallback (needs descriptor-start coincidence, not a constant pin) -- conditional reach keeps it n, not M. FIXED shape: the guard set covers kernel-programmed MMIO windows beyond the two constants (a dynamic/kernel-window registry, or the const's comment enumerates and discloses the excluded DMAR/HPET/ECAM classes). | kernel/src/cap/space.rs:183-186 (the set), :2937-2949 (the only consumer); kernel/src/iommu/intel_vtd.rs:143-172; kernel/src/iommu/mod.rs:2892; kernel/src/acpi/hpet.rs:61-208; kernel/src/pci/ecam.rs:239-254,322-324 | CONFIRMED -- `defect_n_w25urx_rev1_kernel_mmio_set_incomplete` pins the fixed state (guard coverage or honest disclosure of the DMAR/HPET/ECAM classes) |
| F-UR-REV-2 | n | The F-UR-2 quota binds only the four 256-entry object tables; the phys-bearing arms take `_ => 0` live children and `_ => usize::MAX` quota, so Frame AND IoMem retypes consume the SHARED 12288-entry `frames` registry (both arms stamp `self.frames[...]` :3453/:3465) bounded only by carved bytes. The F-UR-2 defect class -- untyped-driven exhaustion of a shared global registry -- persists for those types: the slot-21 framebuffer untyped (size = fb.size, typically MiBs of MMIO) can IoMem-carve ~2^12 objects, and a single >=48 MiB RAM untyped can Frame-carve all 12,288 slots; the declared-device claim door (:3932) is a third unquota'd frames-table consumer. Disclosed scope cut (the comment says phys-bearing types keep the byte bound because "the carve consumes the range the object names") -- but the scarce resource the audit named was the registry entry, not the phys range, so the heal is partial-by-design, not a contradiction. FIXED shape: the quota match arms cover Frame/IoMem (e.g. `MAX_REGISTRY_FRAMES / 4`), or the doc/comment binds the residual-exhaustion bound honestly. | kernel/src/cap/space.rs:3163-3191 (`_ => 0` / `_ => usize::MAX`), :3445-3466 (both arms into `self.frames`), :212-214 (MAX_REGISTRY_FRAMES = 12288), :3932 (claim-door mint) | CONFIRMED -- `defect_n_w25urx_rev2_frames_table_unquota` pins the fixed state (Frame/IoMem under quota or the residual bound disclosed) |
| F-UR-REV-3 | nn | The audit pin's `defect_state_pins` F-UR-1/F-UR-2 anchors stay GREEN post-heal by construction: the F-UR-1 anchors bind `untyped.rs` has-no-write_bytes, PMM's lone write_bytes count, the Frame mint arm's 900-char window (the scrub lives ~200 lines upstream in `retype_into_slot`, outside the window), and the SYS_FRAME_MAP arm window (maps `frame_obj.phys_base()` raw -- still true, scrub is at carve not at map); the F-UR-2 anchors bind the MAX_REGISTRY_* constants + `"capability space table full"` (all still present -- the quota adds lines without deleting pinned ones). So the defective-state witness for the two heaviest findings no longer witnesses a defect -- the heal did not re-aim it and the integrator heal `2c74ef36f` re-anchored census siblings but left `r_audit_untyped_retype.rs` untouched. A future corr leg re-editing those sites gets no flip signal; records-accuracy nit only (the fix doc DID disclose "F-UR-1/2 anchors stay green by design"). FIXED shape: the audit pin carries a `Re-aim` tag and anchors the healed shapes (scrub present upstream of mint; quota present above carve) or discloses the stale-witness split. | kernel/tests/r01a-host/src/r_audit_untyped_retype.rs:247-340 (the anchors), :261-295 (F-UR-1 window), :296-311 (F-UR-2 consts); no `Re-aim` tag naming w25-fix-untyped-retype | CONFIRMED -- `defect_nn_w25urx_rev3_audit_anchor_stale` pins the fixed state (re-aim tag or healed-shape anchors) |
| F-UR-REV-4 | nn | The F-UR-1 scrub runs a `write_bytes` of up to `total_size` = 2^30 (1 GiB -- the validator caps `object_size_bits` at 30) while holding the single `CAP_SPACE` lock: `retype_into_slot` is entered with CAP_SPACE already held (SYS_RETYPE -> `fn retype` takes `CAP_SPACE.lock()` :3279), the scrub sits at :3238-3249 inside that hold, between the carve (:3216) and the mint (:3255). A single SYS_RETYPE on a maximally-sized untyped can therefore stall every other capability-space operation system-wide for a GiB memset on one core -- a latency bound introduced by the heal that neither the code comment above the block nor the fix doc's F-UR-1 section accounts for (the design note argues ordering and coverage, never the under-lock bound). Not correctness-wrong -- just unaccounted; a bound or a batched-write shape would discharge it. FIXED shape: the bound is accounted (comment/doc names the worst-case under-lock memset extent) or the scrub is bounded/batched (e.g. per-page with lock drops, or a documented smaller cap). | kernel/src/cap/space.rs:3221-3249 (scrub under the CAP_SPACE hold), :3238 `#[cfg(target_os = "none")]` arm, validator cap :2766-2801 (`object_size_bits <= 30`), `CAP_SPACE.lock()` entry :3279 | CONFIRMED -- `defect_nn_w25urx_rev4_scrub_under_global_lock` pins the fixed state (the under-lock memset bound is accounted or bounded) |

## Defect pins (expected-red until healed)

- `defect_n_w25urx_rev1_kernel_mmio_set_incomplete`
  (F-UR-REV-1): asserts the KERNEL_OWNED_MMIO guard
  set or its comment covers the kernel-programmed
  DMAR/HPET/ECAM window classes (coverage or honest
  disclosure of the exclusion).
- `defect_n_w25urx_rev2_frames_table_unquota`
  (F-UR-REV-2): asserts the registry-quota match
  binds Frame/IoMem (a `MAX_REGISTRY_FRAMES / 4`
  arm) or the wildcard `usize::MAX` no longer
  silently covers them.
- `defect_nn_w25urx_rev3_audit_anchor_stale`
  (F-UR-REV-3): asserts `r_audit_untyped_retype.rs`
  carries a `Re-aim (w25-fix-untyped-retype` tag or
  its defect anchors bind the healed shapes
  (scrub-before-mint / quota-before-watermark).
- `defect_nn_w25urx_rev4_scrub_under_global_lock`
  (F-UR-REV-4): asserts the scrub's under-CAP_SPACE-
  lock bound (up to 1 GiB memset) is accounted -- a
  comment/doc names the bound, or the scrub block
  carries a bounded-shape marker (batched writes or
  a smaller cap disclosed).

## Scope / record surfaces

Review doc + pin module
`kernel/tests/r01a-host/src/r_rev_w25_fix_untyped_
retype.rs` + TRACK-U END row `| rev-w25-fix-untyped-
retype |` + lib.rs x3 (sorted MODS seat between
`r_rev_w25_fix_loader` and `r_rev_w25_fix_vspace_ucv`,
sorted ROWS seat among the `rev-*` rows, END decl
append + lane comment) + `.gitignore` negations
(+unbraced twins for `*.log`/`*.txt`) + sidecar
`kernel/logs/solo-integration/rev-w25-fix-untyped-
retype.cmd.txt` + evidence under `kernel/logs/
rev-w25-fix-untyped-retype/` (paired base/head suite
logs + per-module reds + evidence slices). ZERO
production bytes -- review, not patch. Zero edits to
the reviewed lane's files: the stale anchors and the
guard-scope residuals are recorded, not rewritten (a
corr leg / integrator heal owns the re-aims).

## REVIEW CARD

```
LANE:    rev-w25-fix-untyped-retype (record-only)
MERGE:   38b56c569 (PR #748) P1 37ee7aaec / P2 9dc435c56
TIP:     2c74ef36f (integrator heal -- records only)
VERDICT: REVISE -- 0C/0M/0m/2n/2nn (F-UR-REV-1..4)
HEALS:   F-UR-1 scrub-at-carve VERIFIED (ordering +
         extent + coverage + gate honesty);
         F-UR-2 quota VERIFIED (right parent,
         pre-watermark, honest decrement);
         F-UR-3..7 VERIFIED (text, guards, fallback
         gone, new() gone, comment corrected)
FINDINGS: F-UR-REV-1 (n) KERNEL_OWNED_MMIO misses
         kernel-programmed DMAR/HPET/ECAM windows;
         F-UR-REV-2 (n) frames table unquota'd for
         Frame/IoMem (12288 shared slots);
         F-UR-REV-3 (nn) audit F-UR-1/2 anchors stale;
         F-UR-REV-4 (nn) up-to-1-GiB scrub under
         the single CAP_SPACE lock, bound unaccounted
PINS:    kernel/tests/r01a-host/src/r_rev_w25_fix_
         untyped_retype.rs -- 16 tests
         (12 green re-derivation + 4 defect_* red)
```

## Corrective addendum (corr-w25-untyped-rev)

| id | status | closure |
|----|--------|---------|
| F-UR-REV-1 | CLOSED | Dynamic half of the slot-20 kernel-MMIO guard: `KERNEL_PROGRAMMED_MMIO` (bounded 32, dedup'd) populated by `register_kernel_mmio_from_acpi` from the same parsed ACPI tables `boot_resource_hints` feeds the phys-deny / inventory join -- every DMAR DRHD `register_base` page, the HPET `physical_address` window, each MCFG ECAM span. Registered at `run_phase11a_probe` before any device programming; the scan now consults const + dynamic sets. |
| F-UR-REV-2 | CLOSED | Frame/IoMem products join the F-UR-2 per-untyped live-children quota against `MAX_REGISTRY_FRAMES / 4` -- the carved bytes stay phantom; the scarce resource is the shared 12,288-entry frames registry, bounded identically to the 256-entry tables. |
| F-UR-REV-4 | CLOSED | The under-CAP_SPACE-lock scrub bound is accounted: the memset chunks into `FRAME_SCRUB_CHUNK_BYTES` (2 MiB) `write_bytes` bursts -- no single unbounded write -- and the worst-case extent (1 GiB at `object_size_bits == 30`) is disclosed in FIX_W25_UNTYPED_RETYPE.md (F-UR-1 "Under-lock bound"). Residual disclosed: the whole scrub still completes under the same hold; splitting the carve/mint critical section would re-open the untyped to concurrent revoke/retype. |

Defect pins: `defect_n_w25urx_rev1_kernel_mmio_set_incomplete`,
`defect_n_w25urx_rev2_frames_table_unquota`, and
`defect_nn_w25urx_rev4_scrub_under_global_lock` flip green by
healing the surfaces (zero edits to the rev pin's defect
asserts); `defect_nn_w25urx_rev3_audit_anchor_stale` stays with
the integrator (F-UR-REV-3 heals integrator-side per the corr
dispatch) and is not re-aimed by this lane.

Tagged re-aims (F-CFX-REV-2 convention; every cell carries
`Re-aim (corr-w25-untyped-rev)`): this file's
`rev_fur1_scrub_arm_shape` needle and the TRACK-U row /
`pub mod` decl / cap-scope / kernel-src LoC census cells are
re-anchored to live (1,170 / 1,383 / 19,494 / 168,036);
`r_fix_w25_untyped_retype.rs::fix_ur1_frame_carve_scrubbed_at_retype`
is re-anchored to the chunked scrub literal. The audit pin,
the ledger, and the defect asserts stay byte-untouched.
