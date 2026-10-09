# w25-pci-config -- PCI enumeration + config-space audit (records only)

Lane `w25-audit-pci-config` pinned at `7a7fc467e2e7a29397aa93afd598ce6d8d0e3abf`
(`origin/wave1-integration` tip; the lane's branch base itself is the
audit point). Companion audit doc:
`docs/audits/AUDIT-PCI-CONFIG-W1.md` (walk model, leg-by-leg coverage,
consumer surfaces). Pin module:
`kernel/tests/r01a-host/src/r_audit_pci_config.rs`.

## Coverage table

| set | files | lines |
|---|---|---|
| `kernel/src/pci/{ecam,capchain,device,topology,mod}.rs` | 5 | 1,298 |
| `kernel/src/acpi/{mcfg,dmar,ivrs}.rs` | 3 | 755 |
| `kernel/src/iommu/scope.rs` | 1 | 187 |
| `kernel/src/virtio/{transport,handoff}.rs` | 2 | 1,160 |
| `kernel/src/platform/interrupt.rs` | 1 | 299 |
| **total (read whole, census set)** | **12** | **3,699** |

Region-read consumer surfaces (anchors cited, not folded into the
census): `kernel/src/main.rs` `collect_endpoint_{irq,bar,chain,msi}_probes`
(:810-1364) + `install_door_mcfg` legs; `kernel/src/cap/space.rs`
`device_cfg` (:4295-4427), `interrupt_msi_bind` (:4774-5095),
`decode_claim_target` (:2122-2155), DMA-domain doors; `kernel/src/iommu/`
`msi_bind_route`, `attach_*` legs, `dmar_scope_claim`,
`bridge_scope_claim`, `device_id_to_bdf`;
`kernel/src/platform/{iommu_wiring,device_tree}.rs` bar/msi authoring +
`author_mmio_window`.

## Lexical totals (recounted live over the 12-file census set)

| needle | count |
|---|---|
| **lines** | **3,699** |
| `.expect(` | 1 |
| `.unwrap(` | 0 |
| `unwrap_or` | 3 |
| `checked_` | 39 |
| `wrapping_` | 1 |
| `saturating_` | 1 |
| `unsafe {` | 10 |
| `hops` | 21 |
| `visited` | 5 |
| `MAX_` | 69 |
| `0xFC` | 7 |
| `return Err` | 57 |
| `let _ =` | 4 |

## Findings

| id | sev | verdict class | site | shape |
|---|---|---|---|---|
| F-PCI-1 | P1 | CONFIRMED | main.rs:1017-1033 | BAR-probe restore leg discards every write error: `let _ = write_config_u32(...)` x7 (ROM BAR, six BARs, COMMAND). A `PciError::EcamTransient` (page-table OOM / shootdown timeout inside `map_ecam_page`) between mask-read and restore leaves a BAR latched at 0xFFFF_FFFF while the COMMAND restore -- if it lands -- re-enables MSE+BME on the corrupted window. No journal flag marks a restore-incomplete probe; masks record as though clean. Trigger: kernel-side transient, not malicious device. |
| F-PCI-2 | P1 | CONFIRMED | main.rs:980-1026 | The probe arm loop is header-blind: it reads six dwords 0x10..0x24 and arms all six + ROM(0x30) for every function named by a DMAR ENDPOINT scope, with no `header_type` gate (contrast `ecam.rs:199-203` `bar_count`, which is header-aware). On a type-1 function, offsets 0x18/0x1C/0x20/0x24 are bus-number + I/O/memory/prefetchable forwarding registers: the arm writes 0xFFFF_FFFF to live downstream routing, the RW registers read back all-ones "masks", and `decode_bar` decodes the bus-number dword as a Memory BAR (e.g. raw 0x0001_0100 -> phys 0x1000 window) feeding phantom `MmioWindow` authoring. Trigger: a type-1 function inside a DMAR ENDPOINT scope (firmware misdeclaration or malicious emulated device claiming endpoint scope). |
| F-PCI-3 | P1 | CONFIRMED | device_tree.rs `author_mmio_window` + iommu_wiring.rs `author_bar_window`/`BarConflict` | Authored MMIO windows are checked for overlap ONLY against other device records' declared `mmio[]` windows (`InvalidMemoryOverlap`), never against the physical memory map, kernel image, firmware regions, or the ECAM/physmap space itself. A BAR (real firmware placement, corrupted restore per F-PCI-1, or malicious/emulated device) decoding over RAM or kernel pages authors a real `MmioWindow` -> real MMIO grant -> the claim owner maps/writes non-device physical memory through the "device BAR" grant channel. Mechanism closes at the authoring layer. |
| F-PCI-4 | P2 | CONFIRMED | main.rs:965-1031 | The probe's COMMAND dword read-modify-write at offset 0x04 covers STATUS in the high half: writing `command & !MSE_BME` and later `command` writes back the originally-read STATUS, and under RW1C semantics each set bit written is cleared -- parity/abort evidence raised before or during the probe is silently consumed. The door path explicitly avoids this (`door_cfg_write_command` writes high16=0, ecam.rs:~470). |
| F-PCI-5 | P2 | CONFIRMED | intel_vtd.rs `bridge_scope_claim` (:332-370) + capchain.rs `walk_upstream` (:449-571) | Isolation-key derivation trusts device-programmed bytes: the DMAR bridge-scope sub-hierarchy claim resolves `first..=last` from the enumerated function's secondary/subordinate bus registers, and `walk_upstream` picks the parent as the first device reporting `secondary_bus == current_bus` plus device-reported devtype/ACS. An emulated function claiming header 0x01 + fabricated bus range widens a unit's claimed coverage (victim buses resolved under the wrong DRHD; same-rank overlaps go Conflicting = fail-closed DoS, unclaimed buses attach under the wrong authority). Conditional on malicious emulated device; real-hardware trigger needs compromised bridge firmware. |
| F-PCI-6 | P2 | CONFIRMED | cap/space.rs:4783-4786 | `interrupt_msi_bind` bounds `table_index <= 0x7FF` (11-bit ABI) but the function's declared MSI/MSI-X vector count (message-control table-size field) is never collected into evidence or consulted: a bind for an index beyond the declared table mints a real IRTE + band slot for an interrupt the device can never raise; the caller's table write lands out-of-table inside its own grant. Bounded waste (16-vector band + (claim,index) dedupe). |
| F-PCI-7 | n | CONFIRMED | cap/space.rs:4400-4414 vs pci/ecam.rs:500-544 | Door walk->write TOCTOU: `door_msix_cap_offset` walks the live chain and `door_cfg_write_msix_mc` re-resolves + RMWs the dword at the once-validated offset. A device mutating its chain between the two ECAM sequences lands the write on a dword no longer identified as MSI-X MC. Blast radius bounded to 0x40..=0xFC aligned offsets and the two mask bits (Enable/FuncMask); a malicious device already owns its own config bytes, so no kernel-observable escalation -- recorded for completeness. |
| F-PCI-8 | n | CONFIRMED | pci/ecam.rs:288-300 + pci/device.rs | `config_phys` bounds `offset <= 0x0FFC` aligned but never re-bounds `device < 32`/`function < 8`; `Bdf` fields are pub and constructible out-of-range (device>=32 silently slides `dev<<15` into the next bus's 1MiB window). Every current caller bounds via `PciBdf::new` (platform/interrupt.rs:19-32), DMAR scope validation, or enumerated values -- latent last-line gap, no live caller today. |
| F-PCI-9 | n | CONFIRMED | cap/space.rs:2131-2146 | `decode_claim_target` packs `bus<<16\|dev<<11\|fn<<8` and hardcodes segment 0 -- the claim namespace cannot name a non-segment-0 function (resolves silently onto segment 0's bus). The named identity is still the segment-0 device, so it is a coverage limitation, not a spoof. |
| F-PCI-10 | n | CONFIRMED | virtio/handoff.rs:182-197, 253-263, 332-337 | `register_device` admits duplicate BDFs (no uniqueness check); `entry_index_for_bdf` resolves the first active match while `set_iommu_domain_for_bdf`/`disarm_queue_for_bdf`/`clear_iommu_domain_for_bdf` stamp EVERY matching slot. Two entries name one function -> two independent mint-once `handed_off` latches on a single physical device. Current caller is boot provisioning (one register per enumerated function; enumeration cannot produce duplicates after the F-PCI-1-3 MCFG-overlap refuse) -- latent hazard recorded, no live trigger. |
| F-PCI-11 | n | CONFIRMED | virtio/transport.rs:158-233 | The vendor-capability walker diverges from the canonical `standard_cap_link_valid` rule: `cap_ptr` need only stay inside the 256-byte dump -- no 0x40..=0xFC range or dword-alignment gate (the three kernel walks all enforce it). Bounded by `hops < 48`, self-loop break, and +2/+16/+20 reads against dump length -- memory-safe, spec-lenient; consumed only for virtio caps on a 0x1AF4 vendor device whose bytes it owns anyway. |
| F-PCI-12 | n | CONFIRMED | pci/topology.rs:25-30 + pci/ecam.rs:63-76 | `push_device` never deduplicates and the 64-device bound silently drops records (single serial line + `truncated_devices` flag). Duplicates are structurally unreachable (bounded scan + F-PCI-1-3 overlap refuse) -- recorded as latent; the truncation degrade direction is fail-closed (dropped bridges break chains to ChainBreak/Unprobed, never widen coverage). |
| F-PCI-13 | withdrawn | WITHDRAWN | docs/ring0/R0_14_TCB_STATEMENT.md:530 | Drafted as "R0_14 kernel/src total cell 167,338 vs live 167,337 (-1 drift)" -- WITHDRAWN on self-audit: the raw `wc -l` count is 167,337 but the merge26 `wc_loc` census convention (lossy decode + unterminated-line bonus for non-UTF-8 `kernel/src/test.rs`) lands at exactly 167,338. The cell is live-true at this head; the mechanism did not close. |

**Verdict: 0C/0M/6m/6n + 1 withdrawn** -- no critical/major: the three
P1 legs (F-PCI-1 restore swallow, F-PCI-2 header-blind arm, F-PCI-3
missing phys-map check) each carry a bounded trigger (transient ECAM
failure, misdeclared/malicious scope, colluding device+firmware
placement) and the fail-closed posture of the claim/attach paths limits
escalation. Every capability-chain walk verified bounded (std 48-hop +
link-valid; ext visited-bitmap + 64-hop + range/align; door walk +
self-loop; virtio vendor walk 48-hop + in-dump); MCFG/DMAR parse bounds
verified; source-ids are pure BDF encodes (not device-reported).

## Self-audit (verdicts re-derived at the pin point)

Re-read of every verdict against the cited anchors at
`7a7fc467e`: F-PCI-1 restore `let _ =` sites confirmed at
main.rs:1017-1033 (ROM + six BARs + command); F-PCI-2 arm loop
confirmed header-blind (`header_type` absent from main.rs entirely)
vs ecam.rs:199 header-aware `bar_count`; F-PCI-3 `author_mmio_window`
overlap consult confirmed declared-windows-only; F-PCI-4 status-half
write-back confirmed vs door's high16=0 preserve; F-PCI-5 both
device-byte claim legs confirmed; F-PCI-6 ABI bound confirmed vs
absent table-size evidence field; F-PCI-7..12 anchor shapes
confirmed. **F-PCI-13 WITHDRAWN** -- the R0_14 167,338 cell is
live-true under the merge26 wc_loc convention (non-UTF-8 test.rs +
unterminated-line bonus); raw wc -l's 167,337 was the wrong ruler.
One withdrawal stands as self-audit evidence; every surviving
finding's mechanism closes in code at the pin point (no
hypothesis-as-bug).
