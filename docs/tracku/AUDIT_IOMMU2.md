# AUDIT_IOMMU2 -- w25-audit-iommu2: hostile second pass over kernel/src/iommu/

- Lane: `w25-audit-iommu2` (branch `w25-audit-iommu2`)
- Base: `wave1-integration` tip `bd00a0d1a774ad8f084ba99355547549ac2b1b9b` (`bd00a0d1a`)
- Scope: `kernel/src/iommu/` -- 14 files, 9,454 loc, deep-walked cold
- Contract: RECORD-ONLY audit lane -- findings + records minted; zero `kernel/src` bytes touched
- Prior coverage honored (verified, not re-minted): audit-iommu-1 (init/enumeration),
  corr-iommu-1, iommu-rev-1; this wave's w25-audit-io-amd + corr-w25-io-amd (F-IO-4 AMD
  map mint journal, F-IO-5 revoke empty-arm -- both MERGED at ledger), w25-audit-io-irte
  + corr (F-IO-1 ECAP.QI-before-commit, F-IO-2 `release_msi_route` discard, F-IO-3
  attach-teardown discards -- all MERGED). This pass targets the REST of the directory:
  domain attach/detach lifecycle, page-table walk/translate paths, invalidation-QUEUE
  handling (not IRTE commits), device-to-domain binding state, DMA-translation
  correctness, unsafe aliasing/ownership gaps.
- Hostility bar: device-supplied traffic, MSI tables, queue entries, ACPI topology are
  untrusted. Every unchecked index, missing bounds, unprovenanced pointer, swallow-error
  site, TOCTOU between mapping ops was a candidate. Findings cite file:line, name the
  defect class, state the exploit/invariant violated, give a heal sketch.

## Verdict

`0c / 0M / 1m / 4n` -- five findings minted `F-IOM2-1..5`.

| id | sev | site | defect class |
|----|-----|------|--------------|
| F-IOM2-1 | m | kernel/src/iommu/intel_vtd.rs:1297,1310-1314,1333-1343 | stale-completion aliasing on a shared QI status word |
| F-IOM2-2 | n | kernel/src/iommu/mod.rs:2050,3181,3247 + intel_encoding.rs:676,708-716 | permission-bit conflation: `leaf & 1` tests Read, not present |
| F-IOM2-3 | n | kernel/src/iommu/mod.rs:944-952 | orphan-reclaim gate ignores the FL claim ledger |
| F-IOM2-4 | n | kernel/src/iommu/mod.rs:2037-2040 (+:879) | wrong-key drain + swallowed error |
| F-IOM2-5 | n | kernel/src/iommu/mod.rs:2573-2577,2784-2786 | gate-internal Err escapes every IRTE teardown arm |

---

### F-IOM2-1 (m): `qi_submit_sync` polls a shared status dword for a FIXED marker -- a straggler wait-completion from a prior timed-out submission satisfies the next poll early

**Site.** `kernel/src/iommu/intel_vtd.rs`:

```text
1297  const MARKER: u32 = 0x51_00_51_00;
1299-1304  // ... "the re-armed status dword can never alias a stale completion write."
1310-1311  let head = qi_iqh_index(...); let status = (invq.status_base.as_u64()
           + DIRECT_MAP_OFFSET) as *mut u32;
1314  core::ptr::write_volatile(status, 0);          // re-arm shared dword
1333-1343  poll: observed == MARKER => Ok(()); timeout => Err(HardwareTimeout)
```

**Defect class.** Shared-completion TOCTOU / stale-write aliasing. The completion
channel is one dword shared by every submission on the unit, and the marker is a
compile-time constant.

**Mechanism / invariant violated.** The queue is deliberately stateless: on a timeout
the next submission re-reads IQH as its write position and re-arms the status dword
(:1299-1304 comment). The comment's claim "a stale completion write can never alias"
holds only while the straggler wait descriptor is still *in the ring* -- a later
submission overwrites it. It does NOT hold once hardware has dequeued the wait:
a wait descriptor's SW status write may retire late (hardware dequeued it, the
invalidations drained, the status posted write sat in flight while our poll timed
out). That late write lands in the SAME dword after the next submission's re-arm --
and inside its poll window -- so submission B returns `Ok(())` before ITS descriptors
have drained. Every caller relies on the returned `Ok` for ordering ("the Wait's SW
status write ... orders every earlier descriptor before the caller returns", :1276-1281);
an early Ok breaks exactly the invariant the Wait descriptor exists to provide --
`unmap_iova`/revoke paths believe stale translations are dead while the invalidate is
still in flight (device DMA into a frame the kernel has released; F-DMA-1 blast-radius
class).

**Reachability.** Requires a prior QI submission to time out (a stalled/wedged unit)
and hardware to complete the orphaned wait during the next submission's poll -- narrow,
but entirely inside the hostile model (device-triggered fault storms are exactly the
traffic that wedges invalidation units) and the failure is silent: no log marks the
premature completion.

**Heal sketch.** Make the marker per-submission unique: carry a monotonically
increasing sequence on `IntelInvQueue`/`IommuManager` (or take `marker: u32` from the
caller) and encode it into `encode_qi_wait_sw`; a straggler write then can never equal
the live marker, and an equality miss degrades to the honest timeout. (Ring-residue
hygiene is secondary -- the fix is one integer.)

**Confidence.** High on the aliasing mechanism (the re-arm precedes the descriptor
window by construction); medium on the hardware straggle window.

---

### F-IOM2-2 (n): `leaf & 1` treats an Intel SLPT Read bit as "present" -- every verify/idle walk misjudges a write-only leaf absent

**Site.** `kernel/src/iommu/mod.rs`:

```text
2050  if walk(root, iova_page)? & 1 != 0 {          // revoke post-walk leak proof
3181  if leaf & 1 == 0 {                            // verify_domain_translation
3247  if leaf & 1 == 0 {                            // verify_iova_translation
```

`kernel/src/iommu/intel_encoding.rs`:

```text
676   pub const SLPT_PRESENT: u64 = 1 << 0;          // this IS the Read bit
708-716 encode_slpt_leaf_entry(hpa, read, write): entry |= SLPT_PRESENT iff read;
         entry |= SLPT_RW iff write  => a {read:false, write:true} leaf is
         architected (comment at intel_vtd.rs:791-799: "a W-only leaf is
         architected"; CAP.ZLR covers reads on write-only pages)
```

**Defect class.** Permission-bit conflation / wrong "present" predicate.

**Mechanism / invariant violated.** For a VT-d second-level leaf, bits [1:0] are the
R/W permission pair -- "present" = any-permission = `(leaf & 0x3) != 0`. All three
walks test bit 0 alone, i.e. *readable*, not *present*. A write-only leaf (installed
verbatim -- the mask is preserved, per the F-IOMMU-2 comment) therefore: (a) fails
`verify_iova_translation` / `verify_domain_translation` with a false
`ProgramGuardFailed` on a legal install (verifier/hardware disagreement -- the door's
verify lies about a live mapping), and (b) escapes the revoke post-walk leak proof:
a still-armed W-only leaf reads `& 1 == 0` and passes as "not present", so the
fail-closed proof (:2042-2054) is blind to exactly the residue it exists to catch.
(AMD is NOT affected on its leaf-present check: the AMD PTE bit0 is a genuine Present
bit -- the shared `& 1` is only wrong for Intel W-only leaves.)

**Heal sketch.** Test the backend's full presence mask -- e.g. for the Intel arm
`leaf & (SLPT_PRESENT | SLPT_RW) != 0` -- so a write-only leaf is judged present by
the verify paths and seen by the revoke leak proof.

**Confidence.** High -- the encoder admits the W-only shape the check cannot see.

---

### F-IOM2-3 (n): `create_authorized_domain`'s orphan-reclaim gate checks `mappings.is_empty()` but never `fl_mappings.is_empty()` -- stale first-level claims transplant into a fresh authority

**Site.** `kernel/src/iommu/mod.rs`:

```text
944-952  let orphan = self.domains.iter().position(|domain| {
             domain.state == DmaDomainState::GuestCandidate
                 && domain.mappings.is_empty()
                 && domain.authority.map(|bound| bound.domain_token()
                     == authority.domain_token()).unwrap_or(false)
                 && !assignments.iter().any(|a| a.domain == domain.id)
         });
953-961  // on hit: domain.bind_authority(authority); return Ok(domain.id);
```

**Defect class.** Ownership/ledger gate asymmetry -- claim-ledger provenance not
cleared on reclaim.

**Mechanism / invariant violated.** The gate exists to reclaim "a refused-attach
record ... mapping nothing" (:930-934 comment). It empties-checks only the SL record
ledger (`domain.mappings`) -- the w9 nested-shadow FL claim ledger (`fl_mappings`) is
not consulted. A refused attach that mapped FL claims before dying leaves a
`GuestCandidate` orphan carrying shadowed `(gva,gpa,len)` claims bound to the retired
issuance's authority; reclaim binds the fresh authority without draining those claims --
the new binding inherits claim tuples it never authorized. The ledger is the
deliverable today (the FL hardware arm is parked), so the harm is bounded to
ledger provenance -- but the gate's own invariant ("mapping nothing") is violated on
the axis it forgot to check, and any future un-parking of the FL arm re-activates the
stale claims under a wrong token.

**Heal sketch.** Add `&& domain.fl_mappings.is_empty()` to the orphan predicate
(and, defensively, an absent-or-unclaimed `second_level_root`), so a residue-carrying
orphan is never reclaimed under a new issuance.

**Confidence.** High on the asymmetry; bounded impact while the FL arm stays parked.

---

### F-IOM2-4 (n): `revoke_domain_mappings`'s FL drain feeds the SL `(iova,len)` snapshot into a `gpa`-keyed `unmap_fl` and `let _ =`-swallows every result -- the documented "(gpa,len) twins" drain can never fire

**Site.** `kernel/src/iommu/mod.rs`:

```text
2006-2012  let snapshot: heapless::Vec<(u64, u64), 8> = self.domain(domain)?
               .mappings.iter().map(|m| (m.iova.0, m.len)).collect();
2033-2039  // w9-iommu-nested-shadow: the shadowed first-level ledger dies with
           // its domain -- drain-by-record `(gpa, len)` twins for every revoked
           // claim, then any residue ...
           for &(gpa, len) in snapshot.iter() {
               let _ = self.unmap_fl(domain, Gpa(gpa), len);
           }
2040       self.domain_mut(domain)?.fl_mappings.clear();
```

and `unmap_fl`'s key axis:

```text
879  .position(|mapping| mapping.gpa == gpa && mapping.len == len)
```

**Defect class.** Wrong-key drain (aliasing across key axes) + swallowed error --
silent dead leg beside a logging sibling convention.

**Mechanism / invariant violated.** `snapshot` iterates the SL mapping ledger --
tuples `(iova, len)`. `unmap_fl` removes the FL record whose `gpa` matches. The loop
binds the SL **iova** into `Gpa` and searches the FL ledger by it: an FL record is
only removed when a guest-physical claim happens to coincide with an SL iova -- an
accident, not a drain. Every call therefore returns `Ok(None)`/`Err` and is discarded
via `let _`, while the sibling residue arms on the map unwind path serial-log their
failures (`[IOMMU] map unwind residue:`). `fl_mappings.clear()` at :2040 then
blankets the whole ledger -- including aliased-gva rows no tuple could ever match --
making the misses invisible today. The invariant broken: "drain-by-record (gpa,len)
twins" is documented but never executed; if `unmap_fl` ever gains a hardware arm, the
wrong key axis would silently skip real claims, and the `let _` hides even the
mismatch count.

**Heal sketch.** Iterate an FL-ledger snapshot (its own `(gva/gpa,len)` claims),
match `unmap_fl` on the record's true key, and log/residue-count the failures like
the map-unwind siblings -- or drop the decorative loop and say `clear()` plainly.

**Confidence.** High -- key axis mismatch is literal; bounded while the leg is a
record-only no-op masked by `clear()`.

---

### F-IOM2-5 (n): `program_device_irte`'s own `Err` escapes every gate teardown arm -- a gate-created sid claim + written IRTE survives a refused attach

**Site.** `kernel/src/iommu/mod.rs`:

```text
2570-2577  let irte_lease = if backend == IommuBackendKind::IntelVtd
               && manager.units[unit_index].ir.is_enabled() {
               let lease = GateIrteLease::capture(&manager.units[unit_index].ir, bdf);
               intel_vtd::program_device_irte(&mut manager, bdf)?;   // <-- bare `?`
               Some(lease)
           } else { None };
2783-2786  let lease = GateIrteLease::capture(&manager.units[unit_index].ir, bdf);
           intel_vtd::program_device_irte(&mut manager, bdf)?;       // <-- bare `?`
```

and the failure window inside `kernel/src/iommu/intel_vtd.rs`:

```text
1422-1426  note_sid(sid) recorded BEFORE the volatile writes
1429-1434  IRTE qwords written present
1441       iec_invalidate_irte(...)?  -- the Err edge that escapes
```

**Defect class.** Missing unwind arm -- provenance captured then dropped on the
program leg's own error.

**Mechanism / invariant violated.** Both attach gates capture `GateIrteLease`
provenance precisely so teardown can distinguish a slot the gate created from one
that pre-dated it -- but the `?` on `program_device_irte` propagates the call's own
failure past every consult. When the failure lands after `note_sid` (the volatile
writes ran, `iec_invalidate_irte` timed out), the device leaves the refused attach
with (a) a live programmed IRTE carrying the parked payload and (b) an honest
`ir.sids` claim -- while the caller never received the lease it would need to tear
the slot down (`attach_gate_program_irte`'s `Err` discards it; door-side
`unprogram_irte_for_attach` is only reachable with a returned lease). The M-34-1
comment tolerates the residue as "a prior gate's survivor", but the asymmetry is
real: every *named* Err arm (attach_device, ensure_domain_root,
program_device_context, verdict-refusal) runs the provenance-gated teardown, and the
most ordinary arm -- the program leg itself failing -- runs none. Hardware/bookkeeping
diverges on a refused attach; a re-attach reads the orphaned slot as `preexisted`
and preserves it forever.

**Heal sketch.** Wrap the call: on `Err`, run the same `unprogram_irte_under_lease`
consult the `attach_device` arm runs (created-by-gate -> unprogram + forget_sid;
preexisting -> preserve), then propagate -- one match in each gate.

**Confidence.** High on the escape path (both `?` sites verified); bounded blast
radius -- parked payload, honest claim, self-heals on retry.

---

## Honest negatives

Sites audited and found NOT defective (non-exhaustive, the candidates that most
resembled findings):

1. `map_iova`/`map_fl` overlap consults (mod.rs:473-478, 830-836) DO enforce
   range-intersection `AlreadyMapped` (F-IOMMU-1-4 heal stands) -- not the
   exact-duplicate-only consult a first read suggests.
2. `bounds.rs` -- all checked arithmetic (`validate_map_range`/`validate_unmap_range`/
   `allocate_table_byte_count`/`page_address`); fail-closed throughout.
3. `slpt_leaf`/`page_table_leaf` allocate-then-stamp journals + reverse-order rewind
   (F-DMA-5/F-IO-4 heals stand): minted intermediates' `parent_slot` stamps verified
   at intel_vtd.rs:752-758, amd_vi.rs:295-301.
4. `unmap_iova` requires an exact `(iova,len)` record match -- a subrange unmap
   refuses honestly rather than carving records.
5. `qi_submit_sync`'s descriptor bound is a typed `CapacityFull` refusal, not
   debug-only (intel_vtd.rs:1305-1308) -- F-IOMMU-1-11 stands.
6. `run_invalidate_plan`'s QI-vs-register routing honours GSTS.QIES; register-window
   `covers()` guards every caps-derived offset (F-9 heals stand).
7. `unprogram_device_context` clears the CE *before* the domain-scoped invalidate --
   the window direction is fail-closed (DMA faults against the blocked posture).
8. `drain_unit_faults`'s `pending` heapless push `let _` is capacity-safe: NFR is a
   CAP-derived field <=256 entries; the vec holds 256.
9. `enable_unit_ir` checks `ecap_qi` BEFORE the IRTE-table allocation and any
   register commit -- F-IO-1 heal verified live at intel_vtd.rs:1206-1212.
10. `release_msi_route`/`unprogram_irte_under_lease`/`unwind_attached_device` carry
    typed/provenance-gated teardowns -- F-IO-2/F-IO-3 heals verified (the named Err
    arms); the surviving hole is the program leg's own `?`, minted as F-IOM2-5.
11. `revoke_domain_mappings` post-walk leaf-clear proof is real (only its Intel
    presence bit is wrong -- F-IOM2-2), and F-IO-5's `Ok(0)` empty-arm stands.
12. `detach_and_deprogram`'s AMD arm is a documented bookkeeping-only fallback --
    the blocked re-point still denies the device (fail-closed), so the missing DTE
    quiesce is a feature gap, not a defect this pass mints.
13. `AmdRegs::map`/`VtdRegs::map` refuse unaligned + in-usable-RAM register bases
    (F-IOMMU-1-14/F-ACPI-1 heals stand).
14. `write_blocked_root_table`/`ensure_context_table` give every covered bus its own
    context page -- the old shared-page dev:fn aliasing is gone (GAP-25-2 verified).

NOT audited this pass (explicit): the AMD/IRTE commit surfaces healed by
corr-w25-io-amd + corr-w25-io-irte (beyond verifying the heals live); the
`#[cfg(test)]`-only arms of host harnesses; `selftest.rs`'s boot diagnostic body
beyond its leaf-walk predicate (shares F-IOM2-2's bit via the same `& 1` contract
family -- flagged once, not double-minted).

## Record surfaces

- Pin: `kernel/tests/r01a-host/src/r_audit_iommu2.rs` -- census cells LIVE (TRACK-U
  `^| ` rows / `pub mod ` decls / `fn defect_` sites across
  `kernel/tests/r01a-host/src` / `dir_loc` over `kernel/src` + `kernel/src/iommu`),
  findings-row asserts, verbatim-site captures, honest-negatives, five armed-RED
  `defect_iommu2_*` pins asserting healed-form literals (they FAIL at pin time).
- Doc: `docs/tracku/AUDIT_IOMMU2.md` (this file).
- Evidence: `kernel/logs/w25-audit-iommu2/` (census.txt, sites.txt, suite.txt,
  fmt.txt, us-ascii.txt, markers.txt) + sidecar
  `kernel/logs/solo-integration/w25-audit-iommu2.cmd.txt`.
- TRACK-U: `| w25-audit-iommu2 |` END row.
- lib.rs: sorted MODS seat (`r_audit_iommu` < `r_audit_iommu2` <
  `r_audit_ipc_endpoint`), sorted ROWS seat (`| w25-audit-capspace |` <
  `| w25-audit-iommu2 |` < `| w25-audit-loader |`), END decl
  `pub mod r_audit_iommu2;` + lane comment.
- .gitignore: `!kernel/logs/w25-audit-iommu2/**/*.{log,txt}` + unbraced twins +
  `!kernel/logs/solo-integration/w25-audit-iommu2.cmd.txt`.
- Ledger: `### w25-audit-iommu2 findings` + `| F-IOM2-1..5 | ... | fix lane pending | OPEN |`
  rows in `docs/tracku/AUDIT_FINDINGS.md`.

## Gates

- Host pin gate: `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<iso> cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml
  --lib r_audit_iommu2` -- bookkeeping green; the five `defect_iommu2_*` pins RED by
  design (armed against the healed literals).
- rustfmt --edition 2021 on the pin file only; US-ASCII over authored files; marker
  scan clean. Verbatim tails in the sidecar.


## Corrective addendum (corr-w25-iommu2)

Closed by lane `corr-w25-iommu2` (branch `corr/w25-iommu2`,
forked at `wave1-integration` tip `df9d10963`); heals landed
byte-real in `kernel/src/iommu/` and the five armed
`defect_iommu2_*` pins flip GREEN via real literals. The frozen
findings text above stays verbatim; this addendum is
append-only.

| id | status | closure |
|----|--------|---------|
| F-IOM2-1 | CLOSED | `qi_submit_sync` (`kernel/src/iommu/intel_vtd.rs`) polls for a per-submission-unique marker: `qi_wait_marker()` OR-s the nonzero template byte (`const MARKER = 0x51_00_0000`) with a strictly-increasing ticket from `QI_WAIT_TICKET` (`fetch_add` low 24 bits). A straggler wait-completion from a timed-out submission can still land in the re-armed status dword, but it carries its own already-issued marker, never the live `let MARKER` this poll matches -- the shared-dword alias is closed. |
| F-IOM2-2 | CLOSED | `verify_domain_translation`, `verify_iova_translation` and the revoke post-walk leak proof (`kernel/src/iommu/mod.rs`) test presence via the architected perm mask `leaf & 0x3` (Intel SLPT R|W; a superset of AMD's P bit, whose leaves are always written P=1) -- a write-only SLPT_RW leaf is no longer misjudged absent, and the encoder comments in `intel_encoding.rs` now state the R|W present rule. |
| F-IOM2-3 | CLOSED | `create_authorized_domain`'s orphan-reclaim gate (`kernel/src/iommu/mod.rs`) demands `domain.fl_mappings.is_empty()` alongside `mappings.is_empty()` -- stale first-level claims can no longer transplant into a reclaimed fresh authority. |
| F-IOM2-4 | CLOSED | `revoke_domain_mappings` (`kernel/src/iommu/mod.rs`) drains the FL ledger's OWN `(gpa,len)` claim tuples via `fl_snapshot`, serial-logging every miss / refusal / residue count like the map-unwind siblings (the `let _ =` discard and the iova-keyed feed are gone); the drain precedes the SL-empty early return so an FL-only domain still drains. |
| F-IOM2-5 | CLOSED | both attach gates (`attach_and_program_device`, `attach_gate_program_irte` in `kernel/src/iommu/mod.rs`) bind the `program_device_irte` Err inside `if let Err(err)` and run `unprogram_irte_under_lease` -- the provenance-gated teardown (slot-preexistence) -- before propagating, so a post-note_sid failure no longer leaves a gate-created sid claim + written IRTE surviving a refused attach. |
