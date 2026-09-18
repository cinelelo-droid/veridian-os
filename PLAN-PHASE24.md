# PLAN-PHASE24 â€” R0.8 implementation (driver-domain ownership + Ring-3 delivery)

**Opened:** 2026-09-17, after Phase 23 closed CONFORMANT (contract
ratified at `9fbd76d7`).
**Mission:** implement the ratified R0.8 contract â€” `SYS_DEVICE_CLAIM`,
the ownership model, the `Authority` cap, the gates, DDENV/inventory
publication, and lifecycle coupling â€” with host-pin and TCG evidence.
The contract is the spec; deviations STOP to the architect.

## Normative inputs (binding)

- `docs/ring0/R0_8_DRIVER_DOMAINS.md` â€” the contract (INV-DD-1..14).
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` â€” amended ABI rows
  (Â§3.7 block 70â€“79, Â§2 error band, Â§4 CapType 18, gated rows
  1/3/7/21/22/32/33/34/36/47/50/60).
- `docs/ring0/R0_8_SURFACE_AUDIT.md` â€” the gap evidence + provenance.
- `docs/ring0/decisions/ADR-0011-device-claim-and-authority.md`.
- `docs/ring0/ABI_POLICY.md` â€” amendment discipline.

## Rulings

- **R-24-1:** the contract is normative. Anything the code cannot
  express without weakening an invariant is a STOP-and-report, not a
  silent compromise.
- **R-24-2:** one commit per step, sidecar per step
  (`kernel/logs/solo-integration/r24-*-*.cmd.txt`), ledger rows here.
- **R-24-3:** no hardware claims. TCG proves the emulated path only;
  real PCI enumeration, MSI, IOMMU programming, real `vmlaunch` stay
  named deferrals (R0.8 Â§10).
- **R-24-4:** contract-ahead-of-code markers flip to implemented only
  for rows that actually land; the rest stay Provisional markers.
- **R-24-5:** no `cargo fmt --all` (standing repo constraint).
- **R-24-6:** contract/text changes that diverge from the ratified
  wording require architect sign-off â€” the implementer flags, does
  not rewrite normative text.

## Steps

| Step | Work | Output |
|---|---|---|
| 24.1 | Resource-bearing platform inventory + ownership storage | `PlatformDevice` resource records (MMIO windows, IRQ identities, DMA scope, authority records incl. the virtualization record); static manifest authoring (DQ-24-1); `owns(DeviceId, gen) â†’ OwningRoot` storage reachable under `CAP_SPACE` (DQ-24-2). No behavioral change â€” data model only |
| 24.2 | `Authority` cap type | `CapType::Authority`=18 + grant classes in `object_ref`; non-retypeable, non-delegable (all channels incl. IPC deposit), mint-once-per-claim; twins + pins updated |
| 24.3 | `SYS_DEVICE_CLAIM` (70) | packed-RDI decode incl. bits-55:48 reserved-zero â†’ `CLAIM_INVALID`; SystemManager profile gate; atomic window install (IoMem/Interrupt-singleton/DEVICE_DMA/VirtioDevice handle) + `BROKER_FACING` anchor at R8 with CDT-child derivation; claim generation + RDX return; typed errors MAX-11..15; `libveridian` wrapper |
| 24.4 | The gates | RETYPEâ†’IoMem declared-range; COPY/MINT/MOVE ownership; **IPC deposit ownership** (`deposit_ipc_caps_transactional` receiver_root check, F-23-01); INTERRUPT_BIND/IRQ_ACK singleton dispatch reject; VIRTIO_BIND ownership. Test-impact audit: every existing caller of the changed verbs migrated (multi-line bind tests, etc.). **VM_CREATE/DMA_DOMAIN_CREATE authority re-point moved to 24.5** (architect re-scope: the re-point needs the initâ†’claimâ†’DDENV path or vmm_smoke has no legal way to obtain `VM_HOSTING` â€” it lands with the init integration and DQ-24-4) |
| 24.5a | DDENV + init integration (lane A, parallel) | DDENV layout (shared crate, slot_layout discipline), loader maps read-only + initial-RDI delivery; init-facing inventory publication page; init claims on behalf of a spawned driver domain (incl. `VM_HOSTING` for vmm_smoke's domain); the vmm_smoke `VM_CREATE` argument flip lands with the kernel re-point (24.5c) |
| 24.5b | Lifecycle coupling (lane B, parallel) | Boundâ†’Active on first delivered-cap use; anchor-revoke â†’ cap-death + containment â†’ `Revoked`/`RevokeIndeterminate`; re-claim bumps generation; revoke-sweep unbind wiring |
| 24.5c | Authority re-point (lane C â€” wave 2, after A+B) | VM_CREATE row 50 â†’ `Authority(VM_HOSTING)`; DMA_DOMAIN_CREATE row 60 â†’ `Authority(DEVICE_DMA\|VM_HOSTING)` or `Vm`; kernel self-test issuance path (DQ-24-4); vmm_smoke arg flip |
| 24.6a | Host evidence (lane D, parallel) | adversarial r01a-host pins on the claim+gate machinery (re-claim matrix, binding propagation, stale gen, capacity, edge cases) â€” each implementation lane also pins its own surface |
| 24.6b | TCG evidence (lane E, parallel scaffold) | QEMU fixture: claim â†’ DDENV â†’ driver boot â†’ IRQ bindâ†’notifyâ†’ack â†’ anchor revoke â†’ re-claim; scaffold + test-driver component lands parallel, integration run after wave 2. **Feature ruling:** fixture enables `r02b-i1-logical-topology` (the R0.8 static inventory lives behind it); ungating to default is a later architect call |
| 24.7 | External implementation review | GLM-5.3 read-only audit of code-vs-contract fidelity + adversarial soundness re-hunt on real code |

**Parallel-lane discipline (R-24-7):** lanes own disjoint files â€”
A: `shared/`+`loader/`+`init/`+`vmm_smoke/`; B: `cap/space.rs`+`platform/ownership.rs`; C: `cap/space.rs`(vm/dma arms)+`vm.rs`+tests (wave 2); D: `kernel/tests/`; E: fixtures+`init/Cargo.toml`; F: `docs/ring0/`; G: `libveridian/`. Every lane: `git pull --rebase` before push; ledger row appended at the END of the table; contract text untouched (R-24-6).

## Design questions (provisional rulings â€” evidence may revise)

- **DQ-24-1 inventory authoring:** static platform table compiled into
  the manifest (declared test device(s) for the TCG path + the
  CPU-node VMX/SVM authority record). ACPI/PCI enumeration stays a
  hardware-gated deferral â€” the manifest is authored data, not
  discovered data, this phase.
- **DQ-24-2 ownership storage:** records live in the broker/platform
  layer (contract Â§1.1); `cap/space` consults through a narrow
  read-only query + the claim path writes â€” all under `CAP_SPACE`.
  Do NOT put a second ownership copy inside CapabilitySpace.
- **DQ-24-3 capâ†”device binding:** caps carry an optional device
  binding `(DeviceId, claim_gen)` (None for undeclared IoMem);
  object_ref packing decided at implementation, flag if it forces a
  cap-layout change beyond current machinery.
- **DQ-24-4 existing VM/DMA callers:** vmm_smoke and kernel self-tests
  must migrate to the Authority path (claim â†’ DDENV for Ring-3; a
  kernel-internal issuance path for self-tests, flagged if it needs
  contract surface). No test may keep the retired tagged-VirtioDevice
  route.
- **DQ-24-5 DDENV transport:** read-only page at spawn + initial RDI
  (THREAD_ARG0 read-back already exists); versioned layout.
- **DQ-24-6 test fallout:** multi-line bind, declared-range retype,
  VIRTIO_BIND ownership, IPC transfer of device caps â€” audit and
  migrate; a rejection that breaks an existing pin means the test
  was relying on the pre-gate behavior â€” update the test, not the
  gate (unless the pin proves the contract wrong â†’ STOP).

## Out of scope (deferrals carried from the contract)

MSI/MSI-X door, IRQ trigger/polarity/destination, shared-IRQ
semantics, Shared-access shapes, SharedFrame, async VMM channel,
`Failed` hardware-reset, real inventory authoring (ACPI/PCI),
real passthrough/IRQ/IOMMU/vmlaunch evidence.

## Ledger

| Step | State | Summary | Sidecar | Verification |
|---|---|---|---|---|
| 24.0 | done | this plan | â€” | architect |
| 24.1 | done | resource-bearing inventory + ownership storage (data model): `MmioWindow`/`DeviceResources`/`AuthorityRecord` on `PlatformDevice`; fail-closed declare-time validation (PM-I020 + global MMIO/scope non-overlap at `register_device`); static authored records (TCG test device, framebuffer, reserved page, virtualization authority) via `BootResourceHints`; `platform/ownership.rs` `owns(DeviceId, gen) â†’ OwningRoot` under leaf mutex, empty at boot | `r24-1-inventory-ownership.cmd.txt` | `cargo check` kernel+shared+libveridian green; no syscall/gate/behavior change |
| 24.2 | done | `Authority` cap type 18 + twins/pins: `CapType::Authority`=18, `object_ref` packs u8 grant class (`AuthorityGrantClass` repr u8 1/2/3, no fork); non-retypeable (absent from `parse_cap_type` + `validate_retype_request` catch-all); unconditionally non-delegable (`resolve_source_grantable` COPY/MINT, explicit MOVE check, `deposit_ipc_caps_transactional` pre-commit); fixed `R|W` funnel mask; `mint()` rejects; DQ-24-3 binding carrier = CDT-keyed side table (`DeviceBindingTable`, no cap-layout change); twins get `SYS_DEVICE_CLAIM`=70 + reserved 71â€“79 + `SYS_ERR_DEVICE_*`/`SYS_ERR_CLAIM_INVALID` MAX-11..15 + `CAP_TYPE_AUTHORITY`=18 + `AUTHORITY_GRANT_*` 1/2/3; 24.1 fallout fixed (`DeviceCapabilities::from_bits(0)`, host-mirror `ownership` module) | `r24-2-authority-cap.cmd.txt` | `cargo check` kernel(+r02b-i1 feature)/shared/libveridian/vmm_smoke/init green; r01a-host 1226 pass 0 fail incl. 8 `r24_2` behavioral tests + 4 new abi gates; no dispatch/claim/gate wiring |
| 24.3 | done | `SYS_DEVICE_CLAIM` dispatch + atomic install: arm 70 in `syscall/mod.rs` (reserved-reg gate â†’ `CLAIM_INVALID`, `RDX`=generation); packed-RDI decode (ns 0/1/2, bits 55:48 reserved-zero, PCI BDF field validation); SystemManager root-profile gate via new `root_profiles` table keyed on generation-exact handle (registered at `create_root_cspace`, fail-closed, no recycled-slot inheritance); `claim_inventory_tree()` 3-arm cfg accessor (test override / `PHASE2_STATE` / absentâ†’`DEVICE_UNKNOWN`); Â§2.6 lifecycle matrix (`ClaimRecordState` tombstones); all-or-nothing install â€” `BROKER_FACING` anchor + IoMem/Interrupt-singleton/DEVICE_DMA/VirtioDevice window as CDT children, anchor-revoke cascade as the unwind, ownership + CDT-keyed bindings published post-install; non-pow2 MMIO len â†’ `DEVICE_FAILED` (no silent widening); generation counter in `ClaimTables` (starts 1, never aliases); `libveridian::device_claim()` + `device_claim_target()` | `r24-3-device-claim.cmd.txt` | `cargo check` kernel(+r02b-i1 feature)/shared/libveridian/vmm_smoke/init green; r01a-host 1243 pass 0 fail incl. 16 `r24_3` behavioral tests + dispatch-arm abi gate |
| 24.4 | done | ownership gates wired: RETYPEâ†’IoMem scans `claim_inventory_tree()` for declared-window overlap â†’ caller root must be OwningRoot under live gen (undeclared unaffected, INV-DD-12); `dest_cnode_root_packed` resolves the literal "dest CNode's root" (registered root = itself, interior = caller's root) feeding `delegation_binding_gate` on COPY/MINT/MOVE â€” legal derivations `rebind_cap` the child pre-install with unbind+CDT-revoke unwind; `deposit_ipc_caps_transactional` packs `receiver_root` and applies the identical rule pre-commit + rebinds deposited children post-prepare (F-23-01 closed); `Capability::interrupt_singleton_line` carries Â§5 â€” INTERRUPT_BIND/IRQ_ACK dispatch arms reject multi-line ranges (silent-start removed); VIRTIO_BIND claim-equivalent â€” `PciBdf` device identity, `claim_state` non-empty â†’ reject (row names no typed error â†’ `u64::MAX`), fresh `allocate_claim_generation` + `grant_ownership` keyed to dest root + `bind_cap` on the minted handle + full unwind, mint-once latch kept | `r24-4-gates.cmd.txt` | `cargo check` kernel(+r02b-i1 feature)/shared/libveridian/vmm_smoke/init green; r01a-host 1260 pass 0 fail incl. 16 `r24_4` behavioral tests + ownership-gates abi gate; test-migration: `r19_identity_a3` resets claim tables (its bind is now claim-equivalent), `ClaimTablesCleanup` drop-guard in `r24_3`/`r24_4` stops CDT-init alias residue; VM_CREATE/DMA_DOMAIN_CREATE untouched (24.5) |
| 24.5a | done | Ring-3 delivery path â€” DDENV + inventory publication + init claim integration: `shared/ddenv.rs` (repr(C) one-page block, `DDEV` v1, â‰¤8 device entries, `corroborate()` writes every `cap_slot` in Â§2.2 window order â€” MMIO 0..n, IRQ singletons, DEVICE_DMA authority, handle â€” `DDENV_SLOT_NONE` sentinels, authority-claim entries carry only the grant cap at `handle_slot`); `shared/inventory.rs` (`INVT` v1 page, â‰¤16 device + â‰¤8 authority records, `resolve()` = `(namespace, record_id)` selector + expected `(class, class_tag)` fail-closed join, `non_isa_irq_count` honesty field for MSI-only records); kernel `loader/inventory.rs` publishes the boot-frozen tree read-only at `INVENTORY_MAP_VADDR` inside `spawn_user_process` (zero-record page when no authored inventory â€” the same `DEVICE_UNKNOWN` polarity the claim path reports); `configure_user_thread` registers an unprofiled bound CSpace root as `Minimal` (the Â§2.4 `OwningRoot` for init-spawned domains â€” `SYS_TCB_CONFIGURE` is the only path where a retyped CNode becomes a root); init `DRIVER_DOMAINS` declarative specs + `spawn_driver_domain` (resolve-first â†’ Minimal root provision â†’ staged ELF/stack â†’ `arg0`=`DDENV_MAP_VADDR` â†’ configure â†’ per-request `SYS_DEVICE_CLAIM` with anchors â†’ corroborate â†’ RO map â†’ start; anchor-revoke unwind on any failure, a declared request never silently skipped); production claims wired: `vmm_smoke` ns=2 id=0 â†’ `VM_HOSTING` at child slot 32 (`CHILD_CSPACE_VMM_AUTHORITY_SLOT`), `tcg_driver` ns=1 id=0 â†’ window 32..34 (IoMem@32/Interrupt@33/handle@34) | `r24-5a-ddenv.cmd.txt` | `cargo check` kernel default + r02b-i1-logical-topology, shared, libveridian, vmm_smoke, init â€” all green; r01a-host 1269 pass 0 fail incl. 9 new ddenv/inventory contract tests (layout, Â§3.2 resolution, corroboration, authority-only, fail-closed); feature-gate flag: authored inventory exists only under `r02b-i1-logical-topology`; slot-1 untyped shared (SYS_RETYPE cannot mint a dedicated Untyped); `tcg_driver.elf` unstaged (lane-E tooling) â€” absent ELF = domain skipped |
| 24.5b | done | authority consumption re-point: `lookup_vm_authority` requires `Authority`+`VM_HOSTING`+`WRITE`+valid CDT (row 50); `lookup_dma_creation_authority` accepts `Authority`(`DEVICE_DMA`\|`VM_HOSTING`) or `Vm`, each +`WRITE` (row 60, Vm route preserved); `Vm`/`DmaDomain` caps derive as CDT children of the source; `Authority`-source rights = family mask (fixed `R\|W` is a verb gate, A-19-4 degenerate â€” masking by `R\|W` would strand `SYS_VM_DERIVE_GMEM`); Â§1.1 one-`Vm`-per-instance kept as one-live-`Vm`-per-grant-identity via packed `(cdt_node,cdt_gen)` `authority_ref` (`AuthorityConsumed`); tagged path deleted (`VM_AUTHORITY_TAG`, `VM_AUTHORITIES` + 10 registry fns, `is_vm_authority_ref` checks in attach/detach); `VirtioDevice` returns to pure device handle; test seam `test_install_authority_cap` (`#[cfg(test)]`, claim-only production preserved); `vmm_smoke` reads `VMM_AUTHORITY_SLOT`=cptr 32 (DDENV delivery, honest `VM_DENIED`, no fallback); ~73 call sites migrated (DQ-24-4), `r19_rights_a1` masking moved to the legal `Vm` route | `r24-5b-authority.cmd.txt` | `cargo check` kernel(+r02b-i1 feature)/shared/libveridian/vmm_smoke/init green; r01a-host 1266 pass 0 fail incl. 6 `r24_5b` behavioral tests (claimâ†’authorityâ†’VM_CREATE end-to-end, negative matrix, one-live-Vm, all three row-60 routes, attach type/phantom rejects) + re-point abi gate |
| 24.5c | done | lifecycle coupling (Â§4 + GCP-6): `ClaimPhase` facet on the ownership record â€” install publishes `Bound`, first successful delivered-cap use edges `Active` (`note_bound_cap_use` in VSPACE_MAP_FRAME/INTERRUPT_BIND success arms; `dma_domain_map` marks after commit via the domain's `claim_binding`); `dma_domain_create` copies the authority cap's claim binding into `DmaDomainObject.claim_binding` (forward-compatible with the stream-B `Authority(DeviceDma)` re-point); every sweep removal site runs `note_swept_cap` (gen-exact `unbind_cap` + released/anchor-death collection, `Authority`+`BrokerFacing` = anchor); post-sweep `resolve_swept_claims` on BOTH triggers â€” Phase A `kill_claim_edges` (revoke every surviving bound edge, orphan-work-flagged) then Phase B: bindings empty + `claim_containment_confirmed` (no live claim-bound `DmaDomain`) â†’ `release_ownership` (`Revoked` = record absence, re-claim bumps gen), unconfirmed â†’ `mark_claim_indeterminate`; destroy trigger pre-kills the destroyed root's claims (`live_claims_of` + `claim_binding_keys`) since the anchor lives in the caller's root; `free_dma_domain` runs `recheck_indeterminate_claim` â€” the confirming teardown is the Â§4.3 late confirmation â†’ `complete_indeterminate_revoke`; `Failed` stays terminal (mark surface kept, no automatic producer â€” documented honest state) | `r24-5c-lifecycle.cmd.txt` | `cargo check` kernel(+r02b-i1 feature)/shared/libveridian/vmm_smoke/init green; r01a-host 1273 pass 0 fail incl. 12 `r24_5c` behavioral tests + `lifecycle_coupling_is_wired` abi gate; `r24_3` reclaim-after-release pin updated (anchor death now auto-releases) |
