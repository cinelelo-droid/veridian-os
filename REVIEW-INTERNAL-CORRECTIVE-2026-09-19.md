# REVIEW-INTERNAL-CORRECTIVE — 24.8 / 25.13 corrective-wave re-hunt

- **Date:** 2026-09-19
- **Lane:** P26/C read-only re-hunt (adversarial second pass over the corrective waves)
- **Base audited:** `hoplite/parion-f1e092d0` @ `f1bf987` (branch `p26/c-rehunt`)
- **Inputs:** 24.7a fidelity report + 24.7b adversarial report (`REVIEW-EXTERNAL-PHASE24-*-2026-09-19.md`), 25.13 internal review (`REVIEW-INTERNAL-PHASE25-2026-09-19.md`), corrective diffs 24.8a–d + 25.13a–c as merged.
- **Verification:** `cargo check -p veridian-kernel --target x86_64-unknown-none` green (default); host suite `r01a-host` = **1525 pass / 0 fail / 19 ignored** (1442 baseline + 83 new pins).
- **Rules of engagement:** read-only; one report file + sidecar + one ledger row. No code changed. `cargo fmt` never run; `docs/ring0/` untouched.

---

## VERDICT: REGRESSION — corrective waves closed most findings but introduced 1 critical boot regression + 2 majors

The 24.8 wave closed its six 24.7b findings faithfully (IRQ u16 plumbing, bound-interrupt lifecycle, ACK ownership, multi-binding carrier, foreign-CNode attribution, MMIO alignment, VIRTIO_BIND gate) and 25.13's IOMMU corrective (GCMD recipe, IRTE attach gate, scope lattice) is largely sound — **but** the merged state does not boot past `init_interrupts` on real addressing semantics: the ioapic rewrite dropped `DIRECT_MAP_OFFSET` from its MMIO base, and every IOAPIC touch after `mm::init` step 4.5 faults. A second major exists in 25.13c: bridge-scope claiming reads the DMAR `start_bus` field as the covered bus; the spec says it names the *bridge's parent* bus, so coverage is wrong in both directions and multi-bridge DMARs can abort the whole inventory join. 25.13b leaves IRTE clears without an IEC invalidate on hardware (QEMU-tolerant, spec-required), and three minors plus ~8 notes round out the picture.

**Counts: critical 1 · major 2 · minor 4 · note 8.**

---

## CRITICAL

### C-1 — ioapic MMIO base lost `DIRECT_MAP_OFFSET`; every post-mm-init access faults (24.8b regression)

`kernel/src/arch/x86_64/ioapic.rs:52-53`:

```rust
fn get_ioapic_base() -> *mut u8 {
    0xFEC0_0000 as *mut u8
}
```

The 24.8b rewrite (commit `5e83dd6`, "line identity u16 + Result fail-closed") rewrote this helper and dropped the direct-map offset the pre-rewrite code carried (`(IOAPIC_BASE + DIRECT_MAP_OFFSET) as *mut u32`; the `use DIRECT_MAP_OFFSET` and `IOAPIC_BASE` const were removed in the same diff — `git log -S` confirms the removal).

Why this is a guaranteed fault, not a latent one:

1. `mm/mod.rs` (~L132–135) maps the IOAPIC page **only** at `0xFEC00000 + DIRECT_MAP_OFFSET` = `0xFFFF_8000_FEC0_0000`.
2. `mm/mod.rs` step 4.5 (~L154–172) **clears** PDPT entries 1–3 (the 1–4 GiB identity range) explicitly "to prevent cache alias conflicts on MMIO registers (LAPIC/IOAPIC)". Every other MMIO user adds the offset: LAPIC (`idt.rs:182`, `smp.rs:2385`), `VtdRegs`, HPET.
3. Callers of the raw-phys base after the teardown: `ioapic::configure_irq` via `arch::x86_64::init_interrupts` (`mod.rs:229,231`) — reached from `main.rs:1002` (`IntCtrl::init()`), which runs **after** `mm::init` (`main.rs:902`) → **page fault during Phase-10 init on every boot**. Even absent that call, `ioapic::mask(irq)` at `idt.rs:178` runs inside `irq_ack_common` on *every* legacy IRQ delivery → runtime panic on first interrupt. Also reached by BIND (`syscall/mod.rs` ~2760), IRQ_ACK unmask (~4053), reap/claim-death masks (`abi.rs:367`).

- **Fidelity:** the u16/`Result` rewrite is correct in itself (`MAX_IRQ_LINE=120`, `IOREDTBL` select ≤ `0xFF` — u8-safe) but the diff broke an orthogonal invariant the old code had right.
- **Pin gap:** `r24_8b_no_u8_truncation_on_the_irq_path` greps *signatures* (`fn configure_irq(irq: u16`, `fn mask(irq: u16`, "no `as u8` on irq") — it cannot observe the addressing regression. The host harness has no MMIO model, so the regression is invisible to all 1525 pins. This is exactly the "pin tests the wrong thing for this dimension" case the task called out.
- **Fix shape:** `get_ioapic_base` must return `(0xFEC0_0000 + mm::address::DIRECT_MAP_OFFSET) as *mut u8` (restore the pre-24.8b addressing).

## MAJOR

### M-1 — Bridge-scope claim reads DMAR `start_bus` as the *covered* bus; spec says it names the *bridge's* bus (25.13c F-8 fix models the scope wrong)

`kernel/src/iommu/intel_vtd.rs:275`:

```rust
DMAR_SCOPE_TYPE_BRIDGE => DmarScopeClaim::Bus(scope.bus),
```

with the comment claiming the scope's `bus` field "names the covered secondary bus", mirrored in `iommu_wiring.rs:67-77` (`bus_scope → DeviceScope::PciBus{segment, bus: scope.bus}`) and `dmar.rs:24` ("every device on the scope's start bus is covered").

Per the VT-d spec (§ Device Scope structure, "Start Bus Number" = "the number of the bus on which the PCI device identified by the Path field sits") — and per Linux's implementation (`dmar_acpi_dev_scope_init` resolves the scope device via `pci_get_domain_bus_and_slot(domain, scope->bus, path[0])`, then membership is `is_downstream_to_pci_bridge`), `scope.bus` is the **parent bus where the bridge lives** (typically bus 0); the covered set is the bridge's *entire subordinate hierarchy* (secondary bus through subordinate bus), not bus `scope.bus` itself.

Consequences, both directions wrong:

1. **Over-cover:** `Bus(scope.bus)` at rank 1 claims the parent bus wholesale — on the common DMAR shape (`DRHD #0 INCLUDE_ALL` + `DRHD #1 scope type-2 start_bus=0 path=hostbridge-devfn`), every bus-0 root-complex endpoint (xHCI, SATA, iGPU, LPC…) is claimed by the bridge unit over the wildcard unit → devices get programmed on the wrong unit → DMA fault-denial for the entire root complex.
2. **Under-cover:** real sub-hierarchy devices (the bridge's secondary/subordinate buses — Thunderbolt dock endpoints, PCI-riser cards) carry no claim → fall to `Wild` (programmed on the wrong unit → faults) or to `Blocked` under a `program_blocked_unit` posture.
3. **Whole-join rejection:** two type-2 scopes on different DRHDs sharing parent bus 0 produce same-rank `Bus(0)` claims → `resolve_covering` → `Conflicting`, and tree-side `register_iommu` rejects the same-specificity `PciBus{seg,0}` overlap with `IommuScopeCollision` → `apply_dmar_inventory`/`install_from_madt` aborts → **entire device-inventory install fails closed (all claims dead)** on multi-bridge DMARs.
- **Pin encodes the wrong model:** `r25_13c::bridge_scope_claims_whole_bus` (`r25_13c.rs:370-393`) asserts `buses=[9] ⇒ claim(bdf(9,*,*))=Bus` — it pins the spec-inconsistent reading as correct. The previous bug (phantom bridge BDF as an endpoint claim) is gone; the replacement is a different wrong set.
- Invisible on QEMU (QEMU never emits type-2 scopes); fires on real bridged DMARs.

### M-2 — No IEC (Interrupt Entry Cache) invalidate after IRTE program/clear (25.13b spec gap)

`intel_vtd.rs` `program_device_irte` (~L889–896) writes the IRTE lo/hi qwords and relies on `SeqCst` fencing; `unprogram_device_irte` (~L933–957) clears the present bit + hi qword. `run_invalidate_plan` issues CCMD context-cache + IOTLB flushes only. `VT_D_IECTL_REG = 0xa0` is **defined** (`intel_encoding.rs:44`) but never written anywhere in the tree — there is no IEC invalidation.

Per VT-d § (interrupt-remapping caches), software *must* issue an Interrupt Entry Cache invalidate after any IRTE update, including clears. A cached present-IRTE can keep remapping a detached device's MSIs to `IRTE_ATTACH_VECTOR` after `unprogram_device_irte`/`attach_gate_program_irte` unwind → the 25.13b guarantee "denied/rolled-back attach leaves no interrupt route behind" does not hold on silicon. QEMU is lenient (models no IEC), so this is invisible to the harness and to the `r25_13b` pins — flagging it as spec-noncompliant, fail direction is "stale route to a fixed vector" (denial/noise, not an arbitrary-vector hole).

## MINOR

### m-1 — Orphaned present-IRTE when `note_sid` fails after the volatile writes (25.13b unwind gap)

`iommu/mod.rs:1264` — `attach_gate_program_irte` propagates `program_device_irte(...)`'s `?` without unwinding. Inside `program_device_irte` (`intel_vtd.rs:871+`), `note_sid` runs **after** the IRTE volatile writes (~L902–910); on `CapacityFull` (unit's scope-sid provision already at `MAX_UNIT_IR_SIDS=32`, this sid the loser) the error propagates leaving a **programmed, present IRTE with no sid record**. `unprogram_device_irte` early-returns on `!sid_programmed` (~L928), so the orphan is unreachable by every unwind — a permanently live route to the attach vector. Reachability is narrow (provision-saturated unit) but deterministic. Fix shape: clear the IRTE before returning the `note_sid` error (or note the sid before the writes).

### m-2 — `quarantine_domain` wedges on any AMD-Vi assignment → domain can never reach Quarantined (25.13b)

`IommuManager::quarantine_domain` (`iommu/mod.rs:~955`) returns `Err(UnsupportedIommu)` if *any* assignment's covering unit is not `IntelVtd`. But `attach_device` still records AMD-Vi assignments (the AmdVi arm of `attach_and_program_device` returns `Ok(())` while recording the assignment), so a domain that ever touched an AMD-Vi-covered device is permanently denied quarantine — it stays `Faulted` forever after repeated faults instead of reaching `Quarantined`. Fail-closed but degraded (the documented "sibling sweep" cannot run). Related: `detach_and_deprogram_device` likewise returns `UnsupportedIommu` for AmdVi → the recorded assignment can never detach (stuck record in the registry).

### m-3 — `MmioWindow::new` alignment blast radius: unaligned GOP framebuffer rejects the whole platform manifest (24.8a boot regression risk)

`main.rs:672-675` passes firmware `fb.address` and `size.next_power_of_two()` into `try_with_mmio_window` → `MmioWindow::new` now rejects `phys % 4096 != 0 || len % 4096 != 0` (the 24.8a alignment fix) → `author_declared_resources` Err (`wiring.rs:118-165`) → `install_from_madt` Err → `main.rs:654` only logs and installs **nothing** — every device claim is dead on firmware with an unaligned GOP framebuffer base. QEMU fbs are aligned so the harness never sees it; real GOP bases are not guaranteed 4 KiB-aligned. Fix shape (coord): align-down the phys / align-up the len before constructing the window, or construct a best-effort window.

### m-4 — Reap↔insert TOCTOU leaves a bounded zombie binding (24.8b residual)

`SYS_INTERRUPT_BIND` runs `reap_dead_bound_interrupts` (two-phase: snapshot → `cap_still_live` under `CAP_SPACE` → evict under `BOUND_INTERRUPTS`) *before* the dedup+insert under a fresh `BOUND_INTERRUPTS.lock()` (`syscall/mod.rs:~2660-2790`). A notification cap that dies between `lookup_slot_cap`'s earlier liveness check and the insert produces a binding whose notification is already dead — a zombie line+slot. Bounded and self-healing (the *next* BIND reaps it; `trigger_hardware_interrupt` also evicts on dead-notification), but it is a real TOCTOU window the fix did not fully close; the strongest correct shape is a `cap_still_live` recheck inside the insert lock-hold, which was avoided for lock-ordering reasons (`BOUND_INTERRUPTS` is a leaf; `CAP_SPACE` cannot be taken under it) — documented rather than fixable without restructuring the lock graph.

## NOTES (verified sound / documented quirks)

- **n-1 — `irq_ack_allowed` claim arm is fail-closed by construction** (`abi.rs:429-446`): `binding_of` first-match vs `bound.claim` equality can false-negative for a multi-bound cap whose required claim isn't the first record — denial direction is fail-closed; the init `CPTR_KB_IRQ` mint works (`bound.claim=None` arm → live-edge singleton check only). A binding whose Interrupt cap dies while its notification lives is un-ACKable until claim/notification death — bounded, self-heals at `kill_claim_edges`.
- **n-2 — `attach_gate_program_irte` verdict leg is vacuous:** after a successful `program_device_irte` (which already noted the sid), `attach_verdict` (`device_tree.rs:614-671`, `enabled && sid_programmed`) cannot fail → the Err arm + `unprogram_device_irte` unwind are dead code. Harmless; all real refusals happen inside `program_device_irte`.
- **n-3 — `SYS_VIRTIO_DMA_UNMAP` double-flush:** the 24.8d epilogue `flush_iotlb_domain(domain)` (`syscall/mod.rs:~4588`) is a second domain-scoped invalidate on top of `unmap_iova`'s internal flush (`iommu/mod.rs:484`). Harmless redundancy.
- **n-4 — `iommu_units()` iterator bypasses the overlay** (`device_tree.rs:1106`): returns raw frozen records without `REPUBLISHED_UNIT_IR` shadowing — latent stale-IR misread surface; currently no callers. Relatedly the republish epilogue runs only under `r02b-i1-logical-topology` — under bare `iommu-program` the frozen records keep `absent()` IR forever (fail-closed direction; seam exists but unwired there).
- **n-5 — provision makes `sid_programmed` mean "slot provisioned":** the 24.8d provision loop (`iommu/mod.rs:~552-585`) notes every scope-device sid into `unit.ir` at IR-enable so the published verdict can pass pre-attach. Semantic is consistent for the gate but readers of the published record see provisioned-as-programmed.
- **n-6 — `map_iova` unwind `aw` fallback:** on map failure after slot reservation, the unmap+flush runs only `if let Ok(aw) = domain_intel_aw` — unreachable-in-practice skip path (map itself used the Intel path); note only.
- **n-7 — `VtdRegs::map`/`extend_window` partial-map leak on failure:** page-0 mapped then extension failure leaves the first mapping — bounded leak, retried windows re-map idempotently.
- **n-8 — fault-reply restart keeps rdi=0 deliberately** (24.8c): restart/resume/patch-context is not a spawn; the `SYS_THREAD_ARG0` read-back door survives so the value remains reachable — documented asymmetry, not a hole.

## KILLED ATTACKS (fix held; guard cited)

| # | Attack | Guard |
|---|--------|-------|
| K-1 | Cyclic CNode graph → infinite `cspace_reaches_cnode` DFS | Iterative DFS + visited bitmap + explicit stack bound (`cap/space.rs`); overflow → `true` = fail-closed, never fail-open. |
| K-2 | Foreign interior CNode delegation still attributing to caller root | `dest_cnode_root_packed` walks only registered roots, interior resolves to owning root, several→fail-closed (`space.rs` + `iommu_wiring` gate in COPY/MINT/MOVE + IPC-deposit pre-commit). |
| K-3 | Multi-binding cap surviving claim death via sibling records | `DeviceBindingTable` `bindings_of`/`rebind`/`unbind`/`note_bound_cap_use` operate on the whole record set; `kill_claim_edges` sweeps all bound edges; `claim_capacity_free` preflights before grant (`space.rs:2305-2308`). |
| K-4 | `SYS_VIRTIO_BIND` bypassing the §2.4 SystemManager gate | `bind_virtio_to_cnode_slot` SM profile check (`space.rs:~2280`); init's only call site (`init/src/loader.rs:95`) runs under SystemManager root → legal path preserved; unwind removes slot + `unbind_cap` + CDT revoke + `release_ownership`, mint-once latch unmarked on failure (`space.rs:2315-2336`). |
| K-5 | IRQ u16→u8 truncation re-arms wrong RTE | `irq >= MAX_IRQ_LINE` rejects at BIND *and* ACK; ioapic register-select math caps at `0xFF`; const assert pins `MAX_IRQ_LINE == MAX_BINDABLE_IRQ_LINE` (`ioapic.rs`, `abi.rs:311-314`). |
| K-6 | `BOUND_INTERRUPTS` zombie wedge / 16-slot exhaustion | `unbind_irq_lines_for_claim` on `kill_claim_edges` (all revoke paths funnel there, `abi.rs:347-370`), `reap_dead_bound_interrupts` snapshot-then-evict without `CAP_SPACE` under the registry lock (leaf-lock discipline, `abi.rs:382-409`), `trigger_hardware_interrupt` evicts dead notifications. |
| K-7 | IRQ_ACK by revoked/stale cap | `is_valid_at(ack_cap.cdt_node, ack_cap.cdt_gen)` generation-exact edge check precedes the claim match (`abi.rs:433-438`). |
| K-8 | EDGE-covered device programmed via a different unit's scope | `specificity` lattice — Scoped(2) > Bus(1) > Wild(0), ties→`Conflicting`, fold verified equivalent to tree `resolve_device_iommu`; cross-rank overlap resolves deterministically (`scope.rs:~143`). |
| K-9 | `register_block_len` overflow via FRO/IRO | `max(cap_fro*16 + nfr*16, ecap_iro*16 + 16)` with 10-bit fields → ≤0x3ff0; `covers()` `checked_add` guards; guards added at IVA/FRCD0/`read_fault_regs`/`drain_unit_faults` (`intel_vtd.rs`). |
| K-10 | GCMD write clobbering polled-latched enables | `gcmd_write(gsts,new) = (gsts & 0x96FF_FFFF) | new` preserves TE/EAFL/QIE/IRE/CFI + RsvdZ and drops one-shot SRTP/SFL/WBF/SIRTP — applied at every write site (SRTP ~L176, TE ~L225, ctx SRTP :753, first-TE :708-713 with fresh GSTS re-read); matches spec §10.4.4 recipe; QEMU-reads-0 case handled by the software-shadow `gcmd_base` on IrEnable. |
| K-11 | Stale-GSTS window between read and write re-enabling prematurely | All enables are polled-latched before attach paths run; the window is theoretical-only on this code path. |
| K-12 | `quarantine_domain` vacuous containment on never-stamped DID | `None => domain.attached_devices.is_empty()` — the inconsistent pair (assignments but no stamp) fails closed (`space.rs:~3832`). |
| K-13 | `map_iova` pre-reserve racing under concurrent attaches | Reservation + capacity check + install all inside the same domain-lock hold; unwind releases reservation on every Err path. |
| K-14 | INVT v1 readers misreading v2 page | `INVENTORY_VERSION` 1→2 bump + `resolve()` denies on `dropped_* != 0` or `rec.overflow != 0`; init reads `inventory.version == INVENTORY_VERSION` — same crate, consistent (`shared/src/inventory.rs`, `inventory_fill.rs`). |
| K-15 | `REPUBLISHED_UNIT_IR` overlay forging IR for un-joined units | `republish_unit_ir` validates id exists in tree → `NodeNotFound`; update-in-place; `iommu_unit(id)` shadows `record.ir` — production §5.1 gate reads the **live** record via `attach_gate_program_irte`, overlay feeds the host-mirror/read-side only. |
| K-16 | TCB_CONFIGURE forgotten-R9 → silent rdi | `syscall7` maps arg6→r9 explicitly; plain `syscall` zeroes r9; `spawn_driver_domain` passes `DDENV_MAP_VADDR` on both doors; trampoline reads rdi from stack+48; every other `create_user_thread` caller passes explicit rdi (24.8c). |
| K-17 | `cap_did_max` pathological ND=7 decode | Clamped to 0xFFFF (16-bit DID field). |

## HOST-PIN FIDELITY

The corrective pins exist and mostly exercise the claimed behavior on mounted kernel modules (868/430/204/556/208/385/538 lines for r24_8a/b/c/d + r25_13a/b/c). Two gaps found:

1. **r24_8b ioapic pins are signature-shape only** — they grep `fn configure_irq(irq: u16`/`fn mask(irq: u16` and the absence of `irq as u8`; they cannot observe the `DIRECT_MAP_OFFSET` loss → C-1 slipped through.
2. **r25_13c `bridge_scope_claims_whole_bus` pins the spec-inconsistent model** — it asserts `buses=[9]` claims bus-9 requesters, i.e. it proves the wrong reading of `start_bus` is implemented; the pin is internally consistent with the code, so it can never fail while the model is wrong → M-1 slipped through.

All other sampled pins bind real claimed properties (multi-binding propagation, reap-before-insert, `is_valid_at` denial, GCMD preserve-mask application sites, `covers()` guards, lattice cross-rank pairs, INVT v2 drop/deny semantics).

## RESIDUAL RISK

- The boot regression (C-1) means no merged-head QEMU/TCG run on this lane could have exercised the 24.8b IRQ path end-to-end; the TCG evidence in the 24.8 ledger row predates the regression or ran a different base. Re-run TCG after fixing C-1 before accepting the 24.8b lifecycle claims as hardware-verified.
- 25.13c bridge coverage (M-1) and the IEC gap (M-2) are both hardware-only surfaces — pins cannot see either; both need a spec-faithful re-derivation, not more host pins of the current shape.
