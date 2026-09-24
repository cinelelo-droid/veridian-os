# A-PCI-1 Corrective — AUDIT-REPORT-PCI-1 findings

Lane: `a-pci-corr` · branch `corr/pci-1` · cut from
`hoplite/parion-f1e092d0` tip `7829e707` (the merge that landed the
audit). Anchors re-derived at that tip.

Convention: one commit `corr a-pci-corr: ×N`; semantic fixes only —
`shared/` byte-identical (`tools/check-abi-freeze.sh` PASS — every
refusal reuses existing `AcpiError`/`PciError`/`CapWalk` shapes; no
enum extends). Host pins re-aimed at equal-or-greater strength in
`r_pci_audit1.rs` plus 9 new post-fix pins in `r_pci_corr.rs` (wired
at the END of lib.rs). TCG-only evidence; nothing here claims
hardware.

## Dispositions

| finding | verdict | pre anchor (audit tree) | post anchor (this lane) | what landed |
| --- | --- | --- | --- | --- |
| F-PCI-1-1 (c) | **FIXED** | `walk_extended_caps` `visited = [false; 256]` indexed `pointer/4` ∈ 64..=1023 over a `0x100..=0xFFC` gate (capchain.rs:272-285) | capchain.rs `const EXT_CAP_VISITED_LEN: usize = (EXT_CAP_MAX_OFFSET as usize + 4) / 4;` + `visited = [false; EXT_CAP_VISITED_LEN]` | The sanctioned bitmap fix, not the `pointer < 0x400` gate — the index basis census confirmed `next = cur[3]` is dword-aligned so `pointer/4` indexes `0xFFC/4 = 1023` at most; a 1024-entry bitmap (one bit per config dword) covers the entire gated window mechanically, while a `<0x400` gate would REFUSE legitimate deep caps (GPUs/switches/enterprise NICs place extended caps there routinely). The loop still terminates on a self-pointing cap: the `visited[dword_index]` check precedes the `visited[dword_index] = true` mark, which precedes the `read_config_dword` next-hop read — mark-before-read ordering pinned in `r_pci_corr`. The boot-time DMAR-scope probe path (`probe_endpoint` → `unsafe_capabilities`/`acs_evidence` ← `collect_endpoint_chain_probes`) can no longer index-OOB panic on a deep or malformed chain. |
| F-PCI-1-2 (m) | **FIXED** | `door_msix_cap_offset` (ecam.rs:390-413) dropped the `Status.CapList` gate + `≤0xFC` bound sibling `walk_standard_caps` enforces (capchain.rs:196-202) | `capchain::status_declares_cap_list(status)` + `capchain::standard_cap_link_valid(ptr)` called from the door walk; helpers live once in capchain.rs | Single mechanism, not a copy: the sibling's inline checks were hoisted into `pub fn status_declares_cap_list` (`status & STATUS_CAP_LIST != 0`) and `pub fn standard_cap_link_valid` (`(STANDARD_CAP_MIN..=STANDARD_CAP_MAX).contains(&pointer) && pointer % 4 == 0`); `walk_standard_caps` itself now calls them. The door reads the Status word through `door_cfg_read(bdf, COMMAND_STATUS_OFFSET)` — a function with no CapList bit yields `None` before the `0x34` pointer is trusted, and every hop enforces the `0x40..=0xFC` + dword-alignment bound the sibling applies. The self-loop guard (`next == ptr`) and 32-hop bound survive. A fabricated `0x11` offset can no longer steer `door_cfg_write_msix_mc`'s Enable/FuncMask RMW to a config offset the function never declared. |
| F-PCI-1-3 (m) | **FIXED** | `mcfg::parse` never cross-checked (segment, bus-range) overlap; every consumer resolves first-match (ecam.rs door/probe resolvers, `enumerate_segment`) | `entries.iter().any(|prior: &McfgEntry| …)` arm before `entries.push(entry)`, typed `Err(AcpiError::InvalidMcfg)` | Typed refuse chosen — parse is fail-closed everywhere else (declared length, `start_bus > end_bus`, overflow); an inert-skip would leave half-coverage where the surviving first-match still steers door writes, strictly worse than refusing the table. The check is (same `segment_group`) ∧ (bus intervals intersect) — different segments legitimately share bus numbers, so base-address overlap is deliberately not the predicate (the wrong-window steering is by (segment, bus) match, not by physical base). An overlapping duplicate can no longer steer door RMW + probe reads to the wrong ECAM aperture. |
| F-PCI-1-4 (n) | **FIXED** (truth arm of the sanction) | `collect_endpoint_bar_probes` OR-accumulated `armed` + unconditional `masks = read_back` (main.rs:918-947) vs the documented `masks[i] = 0`/`BarUnsized` contract | per-slot `let mut armed = [false; 6];` + `let rom_armed`; `masks[index]` read-back only `if armed[index]`; `rom_mask` only `if rom_armed` | Truth over doc-fix: the documented contract is the right one — a refused arm write must leave `masks[i] = 0` so `bar_extent` never decodes an un-armed BAR's original dword as a size mask (a fabricated ~256MiB extent at the BAR's own base). The OR-fold was deleted outright (no final-fold variant) — each slot's read-back is gated on its own arm success; the ROM bar follows the same shape via `rom_armed`. `read_bar_dwords`'s bulk read is replaced by per-slot `read_config_dword` at `0x10 + index*4` — identical offsets, only armed slots read. Restore ordering unchanged (ROM → BARs → COMMAND, MSE masked until last). |
| F-PCI-1-5 (n) | **FIXED** | `parse_device_scopes` read reserved bytes +2/+3 never, truncated odd `length` half-pairs silently, and let out-of-domain path hops reach downstream disagreement: `join_iommu_inventory`'s `PciBdf::new(...).map_err(...)?` aborts the whole install while `dmar_endpoint_bdfs`/collectors skip the scope | envelope arms in `parse_device_scopes`: `bytes[offset+2] != 0 \|\| bytes[offset+3] != 0 \|\| length % 2 != 0 → InvalidDmar`; per-hop `device > 31 \|\| function > 7 → InvalidDmar` | The asymmetries unify at the STRICTER semantic without touching either downstream arm: a scope that would split join-abort from collector-skip — or carry reserved/odd-length slop — never parses. Reserved-byte refuse matches `parse_rmrr`'s nonzero-reserved refuse one function up (same spec class). A DMAR scope's PCI path is defined as {dev,fn} PAIRS (VT-d §8.3.1), so an odd `length` is malformed, not truncatable. The per-hop dev≤31/fn≤7 gate is `PciBdf::new`'s own domain enforced at the envelope — the join's `map_err` belt and collectors' `if let Ok` arms remain as belts but can no longer disagree on parsed input. |

## Note dispositions (verbatim)

| note | verdict | reason / what landed |
| --- | --- | --- |
| A-PCI-1-1 | **VERIFIED + RECORDED** (root cause for the platform corrective) | Confirmed at this tip: `enumerate_pci_semantics` remains zero-caller in `kernel/src` (definition + `adapters/mod.rs` re-export only) AND `PciDevice` captures no capability state — no MSI/MSI-X fields, no cap list. `declares_msi` therefore has no evidence source in the live tree: the blindness is at the **record layer**, deeper than F-PLAT-1-2's call-site scoping. Per the work order, the enumerator is NOT wired in this lane — record-layer evidence plumbing is the platform corrective's scope; this is the honest root cause it must fix. |
| A-PCI-1-2 | **WON'T FIX** (reason) | The audit itself scoped it verdict-noise: every consumer arm already fails closed on an all-ones probe (`decode_bar(0xFFFFFFFF)` → `BarIo`; `rom_phys` fails `MmioWindow` alignment → `BarUnaligned`; IRQ `line = 0xFF` → `Unbindable`). The honest fix is a `probe_endpoint`-style vendor refuse at the collector — but that collector's contract is "push a probe per scope BDF"; adding a vendor read gate would change which probes exist for absent functions, a semantic the platform layer owns (`Unprobed` vs `Blocked` verdict shaping). Recorded, not wired. |
| A-PCI-1-3 | **WON'T FIX** (documented-unreachable) | `acpi/mod.rs` `read_u16/u32/u64` keep `bytes.get(offset..offset + N)` — every call site's offset is already length-bounded before the add (`madt`/`fadt`/`hpet` `checked_add` twins harden unbounded sites; mod.rs's sites are all bounded). Verified: no caller path reaches `offset + N` unbounded at this tree. The asymmetry stays documented; a cosmetic unification would churn the freeze-adjacent parse layer for zero reachability gain. |
| A-PCI-1-4 | **VERIFIED** (all three postures documented-benign) | `read_config_dump` partial-zeros: the vendor-0xFFFF gate reads its own dword, so a skipped dword can only zero-fill LATER fields — consumers tolerate; `map_ecam_page` `.expect` on page-table OOM is the bounded panic posture (ECAM page set is fixed and small); `truncated_devices` is write-only observable — a truncated topology under-claims devices, fail-closed by construction. No code change; dispositions stand. |
| A-PCI-1-5 | **VERIFIED** (tolerances documented) | `fadt.rs` `PM_TMR_LEN == 0`-with-honored-`PM_TMR_BLK` is spec-inconsistent but harmless (the block is only consulted when nonzero); `dmar.rs` records `host_address_width`/DRHD `flags` raw with downstream validation (`include_all` bit 0; reserved bits already refused — and this lane now refuses scope reserved bytes too, the strict-direction move); IVMD `memory_base`/`memory_length` stored-not-consumed (amd_vi logs only). No action. |

## Censuses (post-fix)

Shared-helper census (F-PCI-1-2 — single mechanism, pinned):
`fn status_declares_cap_list(` ×1 and `fn standard_cap_link_valid(`
×1, both in `pci/capchain.rs`; call sites = `walk_standard_caps`
(both) + `door_msix_cap_offset` (both); `door_msix_cap_offset`'s body
carries NO re-inlined bound (`0xfc`/`0x1000`/`STATUS_CAP_LIST` absent
from the fn body — pin asserts).

Envelope-gate census (F-PCI-1-5): `parse_device_scopes` now carries
4 typed `Err(AcpiError::InvalidDmar)` arms — trailing-garbage bound,
length/in-window bound, reserved+odd-length arm, path-hop domain arm
— vs the pre-fix 2.

Overlap arm census (F-PCI-1-3): one `entries.iter().any` arm
positioned before `entries.push(entry)`, refuse typed
`InvalidMcfg`.

## Mechanical recount — `kernel/src` at this lane's tree

| measure | before (audit-pci-1 merged) | after |
| --- | ---: | ---: |
| `.rs` files | 246 | 246 |
| LoC | 146,500 | **146,573** (+73) |
| lexical unsafe | 570 | 570 (±0) |
| `asm!` (lines containing) | 135 | 135 (±0) |

Delta: `pci/capchain.rs` +20 net (EXT_CAP_VISITED_LEN const + shared
gate helpers + doc); `pci/ecam.rs` +9 (door Status read + shared-gate
calls + doc); `acpi/mcfg.rs` +14 (overlap refuse + doc);
`acpi/dmar.rs` +16 (reserved/odd-length + hop-domain gates + docs);
`main.rs` +14 (per-slot armed + rom_armed + doc). All safe Rust —
the bitmap is a plain `[false; N]` const, no `unsafe`, no `asm!`.

Recount commands (verbatim): `find kernel/src -name '*.rs' | wc -l` →
246; `find kernel/src -name '*.rs' -exec cat {} + | wc -l` → 146,573;
`rg -c 'unsafe fn|unsafe \{|unsafe impl' kernel/src` sums → 570;
`grep -rhc 'asm!' kernel/src --include='*.rs'` sums → 135.

## Gates (recorded verbatim in `kernel/logs/solo-integration/a-pci-corr.cmd.txt`)

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — see sidecar for the verbatim tail (prior suite + 9 `r_pci_corr` pins + re-aimed audit cells + renumbered recount cells; `| a-` family whitelisted → zero expected fallout).
- `tools/check-abi-freeze.sh` — PASS (`shared/` untouched; no pub-const/pub-struct surface moved).
- `cargo check -p veridian-kernel` — PASS (warnings only, baseline count unchanged; the `pci`/`r02b-i1-logical-topology` feature arms additionally check-clean under `--features "pci,virtio,iommu-program,r02b-i1-logical-topology,r02b-i2-bootstrap-slot"`).

## TCG leg — honest status

F-PCI-1-1's crash path is TCG-reachable in principle (the DMAR-scope
probe runs at boot; a QEMU chipset function CAN carry extended caps
at deep offsets) but no DMAR-fabric/emulation harness exists in the
tree to place a fabricated `next`-cycle or ≥0x400 cap behind the
probe — the fix is compile-verified (`cargo check` under the probe
features) and pin-anchored (bitmap domain + ordering), not
TCG-executed. Documented honestly rather than claimed.

## Pre-existing observations (not lane findings)

- The `r_pci_audit1` pins sliced `door_msix_cap_offset`'s body by
  `pub fn` boundary; the fixed door body now legitimately contains
  `status`/`capchain::` tokens — the audit file's `!contains("status")`
  buggy-shape assert was re-aimed to the shared-helper presence, at
  equal-or-greater strength with `Re-aim (a-pci-corr)` markers.
- R0_14's hop ledger already reuses label (xxxi) for a-lo-corr (its
  carry sentence calls it (xxxii)); this lane appended (xxxiii).
- `door_msix_cap_offset` reads `COMMAND_STATUS_OFFSET`'s dword and
  shifts right 16 for the Status half — the same convention
  `read_device` uses; no new read primitive added.
