# A-IOMMU-1 Corrective — AUDIT-REPORT-IOMMU-1 findings

Lane: `a-iommu-corr` · branch `corr/iommu-1` · cut from
`hoplite/parion-f1e092d0` tip `ca15fa87` (the merge that landed the
audit). Anchors re-derived at that tip.

Convention: one commit `corr a-iommu-corr: ×N`; semantic fixes only —
`shared/` byte-identical (`tools/check-abi-freeze.sh` PASS — every
refusal reuses existing `IommuError`/`DmaDomainError`/`AcpiError`
shapes; the one new variant `IommuError::AlreadyMapped` is a
kernel-internal enum outside the frozen pub-const/pub-struct
manifest, same class as prior lanes' enum extensions); host pins
re-aimed at equal-or-greater strength in `r_iommu_audit1.rs` plus 23
new post-fix pins in `r_iommu_corr.rs` (wired at the END of lib.rs).
TCG-only evidence; every VT-d/AMD-Vi claim below is the
compile-verified twin — nothing here claims hardware.

## Dispositions

| finding | verdict | pre anchor (audit tree) | post anchor (this lane) | what landed |
| --- | --- | --- | --- | --- |
| F-IOMMU-1-1 (M) | **FIXED** | `map_domain_range` mid-range `?` in intel_vtd.rs:742-763 + amd_vi.rs:289-308; `map_iova`'s `!recorded` arm `let _ =` | intel_vtd.rs `map_domain_range` per-page `if let Err(err)` arm; amd_vi.rs twin; mod.rs `map_iova` | Target invariant held: **a leaf installed in SLPT is either recorded or torn down before Err escapes**. Each backend's `map_domain_range` now catches a mid-range page-install `Err` and runs a total unwind — the non-allocating `*_existing` walk clears the installed prefix, a fence + domain flush follows, every clear-refusal is serial-logged per residue (`[IOMMU] map unwind residue: …`, plus `map unwind stranded {} residue(s)` when residue remains), and the PRIMARY error propagates verbatim (a-vmm-corr's `gmem unwind residue:` pattern — the `let _ =` swallow is gone from both arms). `map_iova`'s `!recorded` defensive arm keeps the belt with typed residue logs per candidate unit (`map_iova unwind residue:`), never a swallow. `record_range` is itself called only after every leaf landed, so a live leaf implies a live record. |
| F-IOMMU-1-2 (m) | **FIXED** | `amd_vi::flush_domain` hardcoded `encode_invalidate_iommu_pages(0)` | amd_vi.rs `flush_domain(manager, domain: Option<DmaDomainId>)`; mod.rs 5 call sites | The caller's did flows into the encode — `Some(did)` → `domain_id: d.0`, `None` → `0xffff` (all-domains form). Encode shape untouched; the two existing door arms pass `Some(domain)`, `flush_iotlb` passes `None`. |
| F-IOMMU-1-3 (m) | **FIXED** (option (b) of the sanction) | `dma_domain_map`/`dma_domain_unmap` bookkeeping-only Ok-on-noop | cap/space.rs `dma_domain_map` bound check | Option (a) would have wired the claim ledger into the hardware translation layer — a wire/contract change — so (b): a `DmaDomain` stamped `iommu_domain = Some(did)` (the hardware-ledger binding) now refuses `DmaDomainError::InvalidState("DmaDomain bound to a hardware IOMMU domain — bookkeeping map refused")`. Unbound domains keep claim-ledger semantics; `dma_domain_unmap` stays an unconditional subtractive drain (never refused — draining stale claims is always safe). The silent-success lie dies only where the two ledgers could double-claim. |
| F-IOMMU-1-4 (m) | **FIXED** | `map_iova`'s unconditional leaf write + first-match unmap | mod.rs `map_iova` overlap consult; `IommuError::AlreadyMapped` variant | `map_iova` consults the domain's `mappings` ledger BEFORE any install and refuses typed `IommuError::AlreadyMapped` on an overlapping IOVA — the tree never sanctioned replace, so refusal. Same-IOVA re-map, partial-overlap re-map, and supersets all fail fast instead of silently overwriting the leaf. |
| F-IOMMU-1-5 (m) | **FIXED** | `allocate_table_block` in-loop `table_pages.push` abandoning the buddy tail | mod.rs `allocate_table_block` rewrite | Record capacity is pre-checked (`capacity() - len() < pages → CapacityFull`) BEFORE the buddy allocate; the per-page `PreparedTablePage` records stage in a local `Vec` through the memset/populate loop; on any Err the block is freed and nothing records — on Ok the staged records commit all-or-nothing. The buddy tail is never orphaned. |
| F-IOMMU-1-6 (m) | **FIXED** | `cap_nfr` `as u8` wrap (NFR=0xFF → 0 registers) | intel_encoding.rs `cap_nfr → u16`, `frcd_reg_offset(index: u16)`, `VtdCaps.fault_regs: u16`; intel_caps.rs `frcd_offset`; fault.rs `drain_order(nfr: u16, pending: &[u16])` | The count computes widened — NFR=0xFF decodes 256 registers, no wrap. `fri` stays `u8` (FSTS.FRI is a genuine 8-bit field); `drain_order` iterates the u16 bound and the u16 pending set. Host-callers updated (r25_9 ×3, r27_7, r37_1 arrays → `u16`). |
| F-IOMMU-1-7 (m) | **FIXED** | `unmap_domain_range` reuses the allocating leaf walk — a drain mints phantom table pages | intel_vtd.rs `unsafe fn slpt_leaf_existing`; amd_vi.rs `unsafe fn page_table_leaf_existing`; both `unmap_domain_range` bodies | New read-only walks follow the same levels but return `None` on any absent entry — they never allocate. Unmap clears only what exists; `PRESENT` checks gate the leaf clear; the allocating variants remain for the map path. |
| F-IOMMU-1-8 (m) | **FIXED** | `attach_and_program_device` IRTE-before-attach with no unwind | mod.rs `GateIrteLease` + `unprogram_irte_under_lease` + `unwind_attached_device`; `attach_and_program_device` rewrite | Hardware genuinely needs the IRTE live before the context entries (the route must exist for the device to bind), so the unwind is carried INSIDE the function — never a caller-must contract. `GateIrteLease::capture` snapshots the slot's pre-state; on `attach_device` Err the IRTE is torn down (skipped when the slot pre-existed — teardown belongs to its owner); on `ensure_domain_root`/`program_device_context` Err the full detach mirror runs — `unprogram_device_context` → `set_blocked_domain` re-point → IRTE teardown — with every residue serial-logged (`attach unwind residue:`). The bare boot-selftest caller needs no new contract. |
| F-IOMMU-1-9 (n) | **FIXED** | `held_binding_queue_armed` two-hold (entry_index then with_entry) | mod.rs — single `armed_notify_for_bdf(bdf).is_some()` | One VIRTIO_DEVICES hold via the sibling's exact shape; the observed set is identical (both read `armed_notify`). |
| F-IOMMU-1-10 (n) | **FIXED** | `DeviceAssignment.hardware_programmed` write-false-only | mod.rs — field deleted | The dead field is gone outright (not documented — nothing consumed it); both stamp sites removed, the quiesce log simplified. |
| F-IOMMU-1-11 (n) | **FIXED** | `qi_submit_sync` `debug_assert!` bound | intel_vtd.rs — production `return Err(IommuError::CapacityFull)` + `debug_assert!` + IQH-skew doc | Release builds now type out `CapacityFull` on `descs.len() + 1 >= QI_QUEUE_ENTRIES`; the `debug_assert!` keeps the strict contract in test builds and the comment names the IQH tail-squat skew. |
| F-IOMMU-1-12 (n) | **FIXED** | IVHD fixed `offset += 4` stride | ivrs.rs `ivhd_entry_len` + bounds-checked walk | Linux `ivhd_entry_length` semantics: type <0x40 → 4 B, <0x80 → 8 B, 0xF0 → `bytes[offset+21] + 22`, anything else → `InvalidIvrs`. The loop advances `offset += entry_len` under a length bound. |
| F-IOMMU-1-13 (n) | **FIXED** | `unmap_iova` `authority.is_none()` gate | mod.rs — gate removed | Unmap drains by record, not by authority presence: any domain with a live record drains it (a stale post-authority-loss record is still cleaned). `revoke_domain_mappings`' drain callers are unaffected. |
| F-IOMMU-1-14 (n) | **FIXED** | RMRR reserved-field asymmetry; `VtdRegs::map` unchecked `register_base` | dmar.rs `parse_rmrr` reserved-refuse; intel_vtd.rs `VtdRegs::map` `is_address_in_usable_ram` gate | RMRR's flags|reserved u16 at +4 is now read and non-zero refused `InvalidDmar` — symmetric with DRHD's `flags & 0xFE` refuse. The register window maps only usable RAM (`InvalidAcpiTable` otherwise) — MMIO holes/other-region bases never reach `map_page_no_flush`. |
| F-IOMMU-1-15 (n) | **FIXED** | `map_page_no_flush` register windows never invalidated | intel_vtd.rs `extend_window` + amd_vi.rs `AmdRegs::map` — `invlpg` per page | Every register-window leaf write is followed by a local `invlpg` on the direct-map alias — the stoppable-without-TLB-shootdown gap closes (documented-reason exemption rejected; the flush is one instruction). |
| F-IOMMU-1-16 (n) | **FIXED** | `quiesce_msi_route` unbounded `slots.add(irte_index*2)` | mod.rs — `try_lock`-held `entries()` bound | The volatile write is bounded: `SMOKE_MANAGER.try_lock()` reads `tables.intel_ir.entries()` (a contended hold skips the best-effort quiesce — ISR-safe); `route.irte_index >= entries` returns without writing. No `MsiRoute` field added — that would violate the freeze. |

## Note dispositions (verbatim)

| note | verdict | reason / what landed |
| --- | --- | --- |
| A-IOMMU-1-1 | **VERIFIED** (informational) | No `SYS_IOMMU_*` door exists — the census resolves the commissioned question. The two-ledger split (`DmaDomainObject.mappings` claim ledger vs `DmaDomain.mappings` hardware ledger) is the tree's design; F-IOMMU-1-3's typed refusal now names the contract deficit at the cross point. |
| A-IOMMU-1-2 | **WON'T FIX** (reason) | `vtd_source_id`/`context_entry_offset` mask `dev&0x1f`/`fn&0x7` — aliasing is live only if an unvalidated `Bdf` reaches them directly; every door-side caller validates through `PciBdf::new` (dev≤31, fn≤7) and topology sources are real probed BDFs. The mask is the last line of a defense earlier validation carries. |
| A-IOMMU-1-3 | **WON'T FIX** (reason) | `note_sid`-before-write is itself the m-1 carry (a `CapacityFull` after the writes would leave an untracked IRTE) — the order is the fix, not the bug. The IEC-timeout residue is same-payload + bounded + fail-closed. F-IOMMU-1-8's lease now also gates teardown on whether the slot pre-existed. |
| A-IOMMU-1-4 | **FIXED** | `slpt_index` bounds the shift: level ≥6 yields index 0 (in-bounds, no UB) instead of a release-wrap. Callers already bound `aw ≤ 4` via `select_aw`; the encode is no longer one latent panic/wrap from an `aw=5` consumer. |
| A-IOMMU-1-5 | **FIXED** | `run_roundtrip` extracts `run_roundtrip_body(manager, hpa)` and frees the PMM hpa unconditionally on every exit (with a logged refusal only when `free` itself errors) — the boot-once leak is gone. |
| A-IOMMU-1-6 | **PARTIALLY FIXED** | The device-id bound landed: both scope-claim loops skip+serial-log `entry.device_id ≥ AMD_DEVICE_TABLE_ENTRIES` — a devid≥256 (nonzero bus) DTE read no longer falls outside the table. **Not fixed, by design**: IVMD log-only (a real deny list wants wiring parity with `register_rmrr_deny_list` — out of nit scope) and the AMD translate `Ok(())` arm (F-15-2's documented blocked-DTE claim stands). |
| A-IOMMU-1-7 | **WON'T FIX** (reason) | `drain_unit_faults` quiescing the requester's CURRENT CE on a stale FRCD record, and `nonzero_fault_snapshot` reading first-nonzero only, both fail CLOSED — under-delivery (a poll timeout → typed refusal), never over-delivery. Fixing needs generation-tagged fault records keyed to the faulting binding — a record-shape change, not a nit. |
| A-IOMMU-1-8 | **VERIFIED** (informational) | One `SMOKE_MANAGER` guard + named acquisition order at every nested site holds. `unmap_iova`'s absent bdf re-validation is named; F-IOMMU-1-13's drain-by-record makes the subtractive contract explicit. |
| A-IOMMU-1-9 | **VERIFIED** | Prior carries re-verified in place, not re-reported: repoint lattice, hi-then-lo/lo-first ordering, IEC on program+unprogram, QI-routed invalidation, RMRR deny list, note_sid-before-write, m-35-2 single-hold, m-34-2 orphan reclaim, F-3 pre-check, F-10 ordering, F-16 did bound, F-17 alignment. |

## Censuses (post-fix)

Unwind-totality census (F-IOMMU-1-1):

| site | Err arm | cleanup | residue |
| --- | --- | --- | --- |
| `intel_vtd.rs` `map_domain_range` per-page install | `if let Err(err) = map_domain_page` | `unmap_domain_range(root, iova, prefix_len, aw)` + fence + `flush_global` | `map unwind residue:` per refusal + `map unwind stranded {} residue(s)` |
| `amd_vi.rs` `map_domain_range` per-page install | twin | `unmap_domain_range(root, iova, prefix_len)` + `flush_domain(self, None)` | twin logs |
| `mod.rs` `map_iova` `!recorded` belt | `if let Err(err)` per candidate unit | `unmap_domain_range` + per-backend flush | `map_iova unwind residue:` typed logs, no `let _ =` |
| `mod.rs` `attach_and_program_device` post-IRTE | attach/context Err arms | `unwind_attached_device` (context → blocked re-point → IRTE under lease) | `attach unwind residue:` |

Non-allocating-walk census (F-IOMMU-1-7): `slpt_leaf_existing` (intel,
4 levels, `read_volatile`-gated) and `page_table_leaf_existing` (amd,
4 levels) are the only unmap-path walkers; the allocating
`slpt_leaf`/`page_table_leaf` remain map-path only.

Unsafe census (strict `unsafe {`/`unsafe fn`/`unsafe impl` substring
count, post-fix): intel_vtd.rs 24 (+2 — `slpt_leaf_existing` +
`invlpg` blocks), amd_vi.rs 21 (+4 — `page_table_leaf_existing` +
`invlpg`), mod.rs 2 (unchanged); all other census files 0.

## Mechanical recount — `kernel/src` at this lane's tree

| measure | before (audit-iommu-1 merged) | after |
| --- | ---: | ---: |
| `.rs` files | 248 | 248 |
| LoC | 145,828 | **146,317** (+489) |
| lexical unsafe | 564 | 570 (+6) |
| `asm!` (lines containing) | 133 | 135 (+2) |

Delta: `iommu/mod.rs` +199 net (AlreadyMapped consult + staged
alloc-block + internal IRTE unwind + drain-by-record + bounded
quiesce + single-hold armed); `iommu/intel_vtd.rs` +97 (`*_existing`
walk + total unwind + QI bound + usable-RAM gate + invlpg);
`iommu/amd_vi.rs` +103 (twin + Option-did flush + device-id bound);
`iommu/intel_encoding.rs` +12 (u16 NFR + bounded `slpt_index`);
`iommu/fault.rs` +8, `intel_caps.rs` ±0 (signature), `selftest.rs`
+10; `acpi/ivrs.rs` +33 (variable-stride); `acpi/dmar.rs` +8;
`cap/space.rs` +19 (DID-bound refusal). `asm!` +2: the two `invlpg`
sites.

Recount commands (verbatim): `find kernel/src -name '*.rs' | wc -l` →
248; `find kernel/src -name '*.rs' -exec cat {} + | wc -l` → 146,317;
`rg -c 'unsafe fn|unsafe \{|unsafe impl' kernel/src` sums → 570;
`grep -rhc 'asm!' kernel/src --include='*.rs'` sums → 135 (the audit's
line-count method; `rg -o` occurrence count = 136).

## Gates (recorded verbatim in `kernel/logs/solo-integration/a-iommu-corr.cmd.txt`)

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — see sidecar for the verbatim tail (prior suite + 23 `r_iommu_corr` pins + re-aimed audit cells; `| a-` family whitelisted → zero expected fallout).
- `tools/check-abi-freeze.sh` — PASS (`shared/` untouched; `IommuError::AlreadyMapped` is kernel-internal, outside the frozen manifest surface).
- `cargo check -p veridian-kernel` — PASS (warnings only; the `iommu-program` feature arm is text-verified per prior-lane convention — it compiles on neither host nor default check).

## Pre-existing observations (not lane findings)

- The `r19_reclaim_a2`/`r25_9` fixtures stamp `iommu_domain` directly
  rather than driving a hardware attach — the DID-bound refusal was
  verified behaviorally through that stamp (the stamp site in
  `bind_iommu_did` is post-hardware-program and unreachable on host).
- `#[cfg(feature = "iommu-program")]` arms compile on neither the
  host suite nor default `cargo check` — edits inside them
  (map_iova/unmap_iova/flush arms, allocate_table_block,
  attach_and_program_device, quiesce_msi_route) are text-verified
  via pins, same convention as prior lanes.
