# AUDIT_IOMMU -- record-only deep static audit of kernel/src/iommu/

Lane `w25-audit-iommu`, branch `w25-audit-iommu`, audited base
`18501d4b9bb220d09c57e853e5c64eb28348812a` (the `origin/wave1-integration` tip
the lane rides on; the authored window above it is records-only).

* Scope: the VT-d DMA translation surface of `kernel/src/iommu/` (14 files,
  9,326 lines) -- domain setup (`DmaDomain` lifecycle,
  `create_authorized_domain`, `program_blocked_domains`, the blocked domain),
  table walks (`slpt_leaf`/`slpt_leaf_existing`, `map_domain_page`,
  `map_domain_range`, `unmap_domain_range`, `read_leaf_pte`, the AMD-Vi
  `page_table_leaf*` twins, `IntelContextMap` per-bus install), attach/detach
  (`attach_and_program_device`, `attach_gate_program_irte`,
  `unprogram_irte_for_attach`, `detach_and_deprogram`, `release_held_binding`,
  `drain_held_binding`, `program_device_irte`, `unprogram_device_irte`,
  `GateIrteLease` provenance), invalidation ordering
  (`run_invalidate_plan`/`_qi`, `flush_domain`, `flush_global`,
  `iec_invalidate_*`, `qi_submit_sync`, `InvalidatePlan` scope selection, the
  AMD-Vi command-buffer flush), DMA-domain cap wiring (`map_domain_iova`
  bdf re-validation, `map_fl`/`unmap_fl` ledgers, `msi_bind_route`,
  `release_msi_route`, `quiesce_msi_route`, `IrteBand` stamped ownership), and
  the fault-drain leg (`drain_unit_faults`, `quarantine_device_context`,
  `DomainDrainBudget`). Prior-lane boundaries honored: audit-iommu-1's
  F-IOMMU-1-{1,4,5,8,9,10,13,16} sites, EXT_IOMMU_DMA_CORRECTNESS's
  F-IOMMU-2 (host model + write-only widening), F-DMA-1..6 (dma atomicity),
  F-ACFIX-REV-1 (leaf MMIO door), F-PCI-5 (scope-claim cross-check), and
  F-SD-* (door-side drain discards, incl. `dma_domain_attach_device`'s
  unwind) were all re-verified as landed and are NOT re-reported.
* Verdicts: `0c / 0M / 3m / 2n` -- F-IO-1 (m) `enable_unit_ir` commits
  GCMD.SIRTP/IRE to hardware BEFORE the ECAP.QI guard, so an IR-but-no-QI
  unit arms interrupt remapping with a published, orphaned all-zero IRTE
  table while `unit.ir` stays absent (hardware/bookkeeping divergence; every
  MSI faults on a unit the manager believes has no IR); F-IO-2 (m)
  `release_msi_route` discards `unprogram_msi_irte`'s result with `let _ =`
  -- the returned owner verdict carries no hardware-revert verdict, so a
  failed IEC invalidation frees the band slot (and the caller the vector)
  while a stale cached route may still deliver; F-IO-4 (m) the AMD-Vi map
  path lacks the F-DMA-5 journal entirely -- `page_table_leaf` never stamps
  `parent_slot` and `map_domain_range`'s failure arm never rewinds minted
  intermediate tables, so each aborted map strands owned-empty table pages
  against the 32-record `table_pages` ceiling and the PMM; n-class
  F-IO-3 + F-IO-5 (both attach-side IRTE teardown arms discard
  `unprogram_device_irte` results where the sibling `unprogram_irte_under_lease`
  serial-logs residue; `revoke_domain_mappings` reports an empty-mappings
  domain as `DomainNotFound`, an error variant that names absence for a
  domain the function just proved present).
* Findings F-IO-1..5 recorded Status OPEN in `docs/tracku/AUDIT_FINDINGS.md`
  `### w25-audit-iommu`; `| audit-iommu |` is the TRACK-U END row; the
  contract sidecar `kernel/logs/solo-integration/audit-iommu.cmd.txt`
  rides the lane window.

## Findings

Confidence column: high = the mechanism was verified in source at the cited
lines (the defected text is reproduced); reachability conditioning is stated
per finding.

### F-IO-1 (m) -- enable_unit_ir arms hardware IRE before the ECAP.QI gate

Sites: `kernel/src/iommu/intel_vtd.rs:1196-1222` (sequence order),
`:1265` (the arm-time global IEC that then runs through a queue the
manager never installs), `:1267-1268` (bookkeeping commit).

The section-5.4 enable sequence allocates + zeroes the IRTE table, builds `irta`,
and runs `IrEnable::run(regs)` -- which writes IRTA, commits
GCMD.SIRTP -> GSTS.IRTPS, then GCMD.IRE -> GSTS.IES. Only *after* that does
the code check `ecap_qi(caps.ecap)`:

```rust
    let mut machine =
        IrEnable::begin(true, irta, GCMD_SRTP, POLL_LIMIT).map_err(|_| IommuError::UnsafeToEnable)?;
    machine.run(regs).map_err(|err| match err {
        IrEnableError::InterruptRemapAbsent => IommuError::UnsafeToEnable,
        IrEnableError::SirtpTimeout | IrEnableError::IreTimeout => IommuError::HardwareTimeout,
    })?;

    // M-2 (26.9): the queued-invalidation interface is required before
    // any IRTE is programmed -- IEC invalidations submit only through it.
    // A unit with ECAP.IR but no ECAP.QI cannot flush stale interrupt
    // routes at all, so IR stays absent rather than arming a unit whose
    // IRTE writes could never reach the cache.
    if !ecap_qi(caps.ecap) {
        crate::serial_println!(
            "[IOMMU][VT-d] ECAP.QI=0 unit={} -- cannot invalidate IEC; IR stays absent",
            unit_index
        );
        return Err(IommuError::UnsafeToEnable);
    }
    let queue_base = manager.allocate_table_page(IommuTableKind::IntelInvQueue)?;
```

On the ECAP.IR=1 / ECAP.QI=0 unit the comment claims "IR stays absent" --
but `machine.run` already latched GSTS.IES in hardware and published
IRTA at the freshly allocated table. The return path then assigns
`gcmd_desired = GCMD_SRTP` in the caller, and the final GCMD write is
composed with `gcmd_write(gsts, ...)` which carries latched enable bits
forward -- so IRE stays requested. Bookkeeping diverges from hardware in
both directions:

* `unit.tables.intel_ir` is never set and `unit.ir.mark_enabled()` never
  runs -- the manager records the unit IR-absent, so `msi_bind_route` and
  `program_device_irte` fail closed on bookkeeping while the hardware
  consults a live (all-zero) IRTE table: every MSI/MSI-X delivery faults
  under a "no IR" lie.
* The `allocate_table_block` pages the IRTA register points at stay in
  `table_pages` but are unreachable through `unit.tables.*` -- orphaned
  live hardware state (bounded, but owned-and-abandoned).
* The `iec_invalidate_global` at arm-time can never run on this unit --
  pre-kernel interrupt-entry cache state is carried into a live IES.

Boundary: QEMU's intel-iommu advertises IR+QI together, so the rig never
exercises this arm; conforming hardware where ECAP.QI=0 exists is exactly
where the ordering bites. Not a duplicate of M-2 -- that ruling required
QI *before any IRTE is programmed*; this finding is about the register
commit happening before the guard.

Impact: availability kill for every device behind such a unit (all
remappable interrupt requests fault), plus incoherent attach-gate
evidence; not a DMA privilege escalation (fail-closed direction).

Fix: hoist the `ecap_qi` check above `IrEnable::begin` (pure caps
snapshot, zero cost), so the refusal precedes any register write; on the
refused arm also drop the allocated IRTE table pages or wire them into
`unit.tables.intel_ir` consistently.

Confidence: high -- the order is verbatim; the divergence follows the
spec'd GCMD desired-state semantics the same file documents.

### F-IO-2 (m) -- release_msi_route discards the hardware-revert verdict

Site: `kernel/src/iommu/mod.rs:1337-1348` (inside `release_msi_route`,
called from `space.rs`'s F-SD-6-healed `if !release_msi_route(route)` arms).

```rust
        #[cfg(feature = "iommu-program")]
        {
            let _ = intel_vtd::unprogram_msi_irte(self, route.unit_index, route.irte_index);
        }
        if let Some(unit) = self.units.get_mut(route.unit_index) {
            unit.irte_band.free(route.irte_index);
        }
        true
    }
```

`unprogram_msi_irte` clears the band IRTE's two qwords and then runs the
index-selective IEC invalidation; its only fallible leg is the IEC
(`HardwareTimeout` / `ProgramGuardFailed`). The `let _ =` swallows that
result: the caller's `true` verdict says only "the owner tag matched",
never "the hardware route dropped". On IEC failure the band slot is still
freed (and the door frees the vector, per the doc contract), while the
interrupt-entry cache may keep the authored route -- a stale remappable
delivery targeting a vector handed back to the allocator for reuse.

Boundary: the table qwords ARE cleared before the failed IEC (the residue
is the *cached* copy only), and re-minting the slot re-writes + re-IECs
it -- so the exposure window is "IEC failed at release AND the device's
MSI-X entry still fires AND a new binding hasn't yet landed". F-SD-6 made
the door-side callers check the returned bool; this finding is inside the
verdict itself -- `true` currently reports owner-agreement, not teardown.

Impact: recycled vectors can absorb interrupts authored for an evicted
route (misdirected delivery, spurious IRQ at an unrelated destination);
bounded by the IEC-failure window.

Fix: fold the `unprogram_msi_irte` result into the return (or return a
verdict enum: Stale / Released / ReleaseResidue) so the F-SD-6 callers'
`if !release_msi_route` arms can serial-log the residue like the sibling
arms do.

Confidence: high -- the discard is verbatim; the IEC-failure condition is
real (bounded-poll timeout on hardware).

### F-IO-4 (m) -- AMD-Vi map path keeps no mint journal (F-DMA-5 twin unhealed)

Sites: `kernel/src/iommu/amd_vi.rs:266-280` (`page_table_leaf` mints
without `parent_slot` stamping), `amd_vi.rs:361-410` (`map_domain_range`'s
failure arm -- prefix clear + `flush_domain` only, no minted-table
rewind). Twin: `kernel/src/iommu/intel_vtd.rs:744-758,856-931`
(the healed shape).

`page_table_leaf` mints intermediate tables via
`allocate_table_page(IommuTableKind::AmdPageTableRoot)` and immediately
programs the parent slot -- but never writes the slot address into the
minted page's `PreparedTablePage.parent_slot` record (the field the
F-DMA-5 heal introduced and the Intel walk stamps at :752-758).
`map_domain_range`'s error arm then unwinds only the leaf prefix:

```rust
        if let Err(err) = map_domain_page(
            manager, root, Iova(iova.0 + page * PAGE_SIZE), Hpa(hpa.0 + page * PAGE_SIZE), perms,
        ) {
            // F-IOMMU-1-1 (audit-iommu-1): total unwind -- ...
            let mut residue: u64 = 0;
            let prefix_len = page * PAGE_SIZE;
            if prefix_len != 0 {
                if let Err(unwind_err) = unmap_domain_range(root, iova, prefix_len) { ... }
            }
            fence(Ordering::SeqCst);
            if let Err(flush_err) = flush_domain(manager, None) { ... }
            ...
            return Err(err);
        }
```

There is no `journal_start` snapshot and no reverse-order free of the
attempt's minted, all-zero intermediates -- the loop the Intel arm runs
at intel_vtd.rs:896-931 is absent. Every aborted AMD map leaves its
freshly minted empty table pages linked into the domain root: owned and
reachable, but dead -- each one permanently consumes a `table_pages`
record (32-entry ceiling shared by ALL table kinds) and a PMM frame for a
map that returned `Err`.

Boundary: the stranded pages are still linked (not orphaned), so a later
successful map reuses them -- the burn is capacity, not an unaccounted
leak. F-DMA-5's ledger row named the intel file only; the AMD twin was
outside that heal's window.

Impact: repeated mid-walk map failures on AMD-Vi units can exhaust the
shared table-page census, denying all later IOMMU table allocation
system-wide; per-failure burn is up to 3 pages.

Fix: stamp `parent_slot` in `page_table_leaf`'s mint leg verbatim from
the Intel twin, and add the `journal_start` + reverse free loop in
`map_domain_range`'s failure arm (only detaching all-zero mints, exactly
like the Intel shape).

Confidence: high -- both absences are verified verbatim against the
healed Intel twin.

### F-IO-3 (n) -- attach-side IRTE teardown discards the unprogram result

Sites: `kernel/src/iommu/mod.rs:2762` (`attach_gate_program_irte`'s
verdict-refused arm), `mod.rs:2790` (`unprogram_irte_for_attach`).

```rust
            if !lease.slot_preexisted() {
                let _ = intel_vtd::unprogram_device_irte(&mut manager, unit_index, bdf);
            }
            Err(IommuError::UnsafeToEnable)
```

and

```rust
    let _ = intel_vtd::unprogram_device_irte(&mut manager, unit_index, bdf);
}
```

Both teardown arms intend "drop the gate-created IRTE" and discard the
result with no serial residue. On IEC failure `unprogram_device_irte`
leaves the sid claim recorded (`forget_sid` runs only after the
invalidate lands) and possibly a stale cached entry -- i.e. a refused or
unwound attach can keep a live sid claim its gate ledger still treats as
programmed. The sibling teardown `unprogram_irte_under_lease` serial-logs
the same residue class explicitly (`[IOMMU][VT-d] ... residue`), so the
discard is also inconsistent with the file's own residue discipline.

Boundary: the residue is honest-shaped (the sid record still matches a
programmed-or-cached slot; `note_sid` is idempotent so a re-attach
self-heals); no DMA escalation -- a bookkeeping divergence.

Impact: attach-verdict evidence can survive a refused attach; failed
teardowns are invisible in logs, degrading the audit trail these lanes
rely on.

Fix: classify the result like `unprogram_irte_under_lease` (serial-print
residue, keep `Err` propagation where the arm owns it).

Confidence: high (mechanism verbatim); severity n for bounded
reachability (IEC failure inside an already-failed arm).

### F-IO-5 (n) -- revoke_domain_mappings mislabels "nothing to revoke" as DomainNotFound

Site: `kernel/src/iommu/mod.rs:1985-1989` (inside
`revoke_domain_mappings`, reached by `drain_held_binding`,
`drain_faults_for_space` callers and the public
`iommu::revoke_domain_mappings` wrapper).

```rust
        let snapshot: heapless::Vec<(u64, u64), 8> = self
            .domain(domain)?
            .mappings
            .iter()
            .map(|m| (m.iova.0, m.len))
            .collect();
        if snapshot.is_empty() {
            return Err(IommuError::DomainNotFound);
        }
```

`self.domain(domain)?` one line above just proved the domain exists;
the empty-`mappings` case is "nothing to revoke" -- a trivially
consistent state -- yet the function reports `DomainNotFound`, an error
variant that names *absence*. Both live callers today pre-check
`has_mappings` (`mod.rs:1751,1917`), so the bad verdict is unreachable
through them, but the public wrapper exposes it to any future caller that
wants to distinguish "domain gone" from "domain drained" -- the two
conjunctions collapse into one variant that lies about which failed.

Fix: return `Ok(0)` for the empty snapshot (a zero-revoke success), or a
dedicated variant; keep `DomainNotFound` for the actual `self.domain()`
miss.

Confidence: high (verbatim); severity n -- no current caller reaches the
arm and the failure direction is refusal, not grant.

## Honest negatives (verified, NOT findings)

1. `map_iova`'s program arm is transactional (F-IOMMU-1-1): bounds ->
   state -> authority -> overlap -> capacity -> backend program -> fence ->
   domain flush -> `unwind_installed_range` -> record push -- no third
   state between installed and recorded.
2. `unmap_iova` consults the exact `(iova, len)` record before touching
   hardware; a missing/undersized record returns `Ok(None)` without a
   leaf write or flush (subtractive, F-DMA-2 shape kept).
3. `program_device_irte`'s write order is hi-then-lo (binding qword
   before present bit), `note_sid` before the volatile writes (no live
   untracked IRTE), IEC invalidation after -- all per its F-11/m-1
   comments; `unprogram_device_irte` clears lo then hi and `forget_sid`
   only after IEC lands, keeping the record honest on flush failure.
4. `map_domain_iova` re-validates `assignment_domain(bdf) == Some(domain)`
   inside the SMOKE_MANAGER hold before delegating (m-35-2 door-side cap
   wiring intact); `unmap_domain_iova` is subtractive by design
   (F-IOMMU-1-13 record-keyed, no bdf check by contract).
5. `attach_and_program_device` runs the GateIrteLease capture BEFORE
   `program_device_irte` (the note_sid would erase the pre-existing-slot
   distinction) and unwinds via `unwind_attached_device` /
   `unprogram_irte_under_lease` with serial-logged residue.
6. `qi_submit_sync` re-arms the status dword to 0 before writing, derives
   the write position from IQH (stateless -- a skewed head lands
   mid-ring, never re-issues), refuses an over-capacity batch by typed
   error before any slot write, fences before the IQT doorbell and after
   it.
7. `drain_unit_faults` is bounded by `FAULT_DRAIN_PASS_BUDGET`, processes
   records in FRI-anchored order, releases each record (W1C FRCD.F) once,
   and acknowledges FSTS last after a re-scan -- no record acked before
   consumption; `quarantine_device_context` clears the CE lo qword first.
8. `program_blocked_domains` installs the blocked domain for every PCI
   device and provisions sid records for scope devices; the blocked-root
   walk is scope-exact (uncovered buses keep not-present root entries).
9. `InvalidatePlan::for_iova_range` upgrades to page-selective only when
   CAP.PSI and a legal `covering_am` exist -- otherwise stays
   domain-scoped (never under-invalidates); `covering_am`'s checked
   arithmetic refuses zero len and overflow.
10. `unmap_fl`'s `(gpa, len)` claim-tuple keying is a verbatim F-IOMMU-1-13
    ruling ("the same claim tuple every door-side drain already knows")
    -- the first-match `position` drain follows the documented tuple; the
    shared-install GPA uniqueness the contract assumes holds door-side.
11. `write_blocked_device_table` writes V=1/TV=0 blocked DTEs (deny-by-
    fault, never V=0 passthrough); AMD scope claims bounded to the
    256-entry device table (A-IOMMU-1-6).
12. `enable_unit_ir` sizes the IRTE table by max covered source-id
    (bus claims -> `vtd_source_id(bus, 0x1f, 0x7)`), and the MSI band is
    `max_sid+1 .. entries` clamped to 64 -- a band index can never equal
    a direct-mapped sid slot (P36-R3 guard present in
    `program_msi_irte`).

## Recommended fix order

F-IO-1 first (ordering hoist is a 5-line move; eliminates a real
hardware/bookkeeping divergence), then F-IO-2 + F-IO-3 together (same
discard family -- one verdict-shape change plus two residue prints),
then F-IO-4 (mechanical port of the Intel journal), F-IO-5 last
(trivial semantic fix, zero blast radius).

## Gates

* `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=/tmp/cargo-target-audit-iommu cargo test
  --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib
  r_audit_iommu` -- records pins green; the five `defect_io*` pins are
  expected-red until a fix lane flips them (intermediate red before the
  evidence files land is the lane contract).
* `bash tools/check-abi-freeze.sh` -- PASS (records-only window).
* `rustfmt --edition 2021` on `kernel/tests/r01a-host/src/r_audit_iommu.rs`
  only (never cargo fmt).
* US-ASCII on every authored file.
* Verbatim gate tails appended to
  `kernel/logs/solo-integration/audit-iommu.cmd.txt`.

## Corrective addendum (reserved)

Reserved for the corrective lane that flips `defect_io*` green.

## Corrective addendum (corr-w25-io-irte)

Corrective lane `corr-w25-io-irte` at `wave1/integration` tip
`c5fe9808c` closing three of the five findings; the audit pin's
asserts were never edited -- each armed `defect_io*` pin flips
green via the real literals. F-IO-4/5 stay OPEN for the next
corrective lane (their defect pins stay armed red).

| finding | status | heal |
|---------|--------|------|
| F-IO-1 | CLOSED | `enable_unit_ir`: the `if !ecap_qi(caps.ecap)` refusal now sits between the `interrupt_remap` early-`Ok(None)` and `ir_table_size_sel`/`allocate_table_block`/`IrEnable::begin`/`machine.run(regs)` -- `Err(UnsafeToEnable)` before any register commit; the IRTE table is never allocated, the unit never arms, its pages are never minted (intel_vtd.rs). |
| F-IO-2 | CLOSED | `release_msi_route`: `if let Err(err) = intel_vtd::unprogram_msi_irte(..)` folds the hardware-revert verdict into the owner verdict -- serial-logs `route release residue`, frees the band slot for the self-healing re-mint, returns `false` so the caller refuses the vector free (fail closed). `-> bool`, owner-check ordering and the happy-path free are verbatim (mod.rs). |
| F-IO-3 | CLOSED | `attach_gate_program_irte`'s verdict-refused arm + `unprogram_irte_for_attach`'s tail: `if let Err(err) = intel_vtd::unprogram_device_irte(..)` serial-logs `gate refusal residue` / `attach unwind residue` like `unprogram_irte_under_lease`; zero `let _ =` discards of it remain (mod.rs). |

Defect-pin flips: `defect_io1_qi_gate_after_ire_commit`,
`defect_io2_release_discards_revert`,
`defect_io3_attach_teardown_discards` all flip GREEN at the lane
head via the healed literals. Frozen-shape cells stay
integrator-owned expected-reds: `defective_sites_verbatim_at_pin`
(the pin-time defected order + `let _ =` literals),
`lexical_spine_recount` (scope census 9,326 -> 9,384, +58 heal
lines), `census_re_derived_at_pin_point` (rows 1,247 -> 1,248,
decls 1,461 -> 1,462, kernel/src dir_loc 174,805 -> 174,863);
sibling `r34_6::{gate_created_slot_still_tears_down_on_refusal,
gate_and_unwind_carry_the_lease_provenance}` flattened
`let _ =` literals join the same re-aim class
(`r34_6::door_conditions_the_unstamp_on_released_held` is an
ambient red already present at c5fe9808c, predating the lane). Ledger
rows F-IO-1/2/3 carry assignee `corr-w25-io-irte`, status stays
`| OPEN |` for the integrator flip; F-IO-4/5 keep
`fix lane pending`. Same-class sweep: 18 `let _ =` sites across
mod.rs/intel_vtd.rs/amd_vi.rs, zero on the unprogram/iec family.
Corr doc `docs/tracku/CORR_W25_IO_IRTE.md`; evidence
`kernel/logs/corr-w25-io-irte/` + sidecar
`kernel/logs/solo-integration/corr-w25-io-irte.cmd.txt`.


## Corrective addendum (corr-w25-io-amd)

Findings closed by the corrective lane `corr-w25-io-amd`
(branched off the `wave1-integration` tip `3a11400e5` that carries
this review's merge). The findings above stand verbatim; this
section is append-only.

| id | status | closure |
| --- | --- | --- |
| F-IO-4 | CLOSED | `amd_vi.rs` carries the mint journal the healed Intel twin (`intel_vtd.rs:744-758,856-931`) defined: `page_table_leaf` now stamps `record.parent_slot = entry_ptr as usize` into the freshly minted page's `PreparedTablePage` record immediately after `write_volatile` links it (:289-301), and `map_domain_range` snapshots `journal_start = manager.table_pages.len()` before the page loop (:385) so its failure arm -- after the existing prefix teardown through `unmap_domain_range` -- rewinds the attempt's minted intermediates deepest-first (:420-447): each stamped record whose page scans all-zero detaches from its parent slot (`write_volatile(parent_slot, 0)`) and returns to the PMM via `free_table_page`; a non-empty table (a sibling branch survives) stays, as do records minted before `journal_start`. No owned-empty table page can strand against the 32-record `table_pages` ceiling after an aborted map. |
| F-IO-5 | CLOSED | `revoke_domain_mappings` now reports a real drained domain truthfully (kernel/src/iommu/mod.rs:1987-1994): the `snapshot.is_empty()` arm returns `Ok(0)` -- the `self.domain(domain)?` probe one statement above already proved the domain exists, so an empty mapping set is a successful no-op drain (zero ranges revoked), and only a genuinely absent domain still surfaces `DomainNotFound` through that probe. Callers distinguishing gone-vs-drained (the held drain's `has_mappings` gate, `virtio::handoff::revoke_device`) now read the distinction honestly. |

Defect pins: `r_audit_iommu::defect_io4_amd_map_unwind_no_journal`
(`parent_slot` inside the `page_table_leaf` window + `journal_start`
inside the `map_domain_range` window) and
`r_audit_iommu::defect_io5_revoke_empty_reports_absent` (no
`DomainNotFound` inside the `snapshot.is_empty()` arm) assert the
healed state and are expected green at this lane's head (integrator
re-verifies post-merge); `defect_io1`/`defect_io2`/`defect_io3` stay
armed red for the sibling corrective lane. The corr pin
`r_corr_w25_io_amd` re-derives the healed state host-side (the
journal/rewind shape re-read from source plus a model-level unwind
leg) and recounts the live census cells at its tip.
