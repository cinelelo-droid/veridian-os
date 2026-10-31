# REV-PCI-1 — adversarial + fidelity review of corr a-pci-corr

Lane `review/pci-1` (cut from `hoplite/parion-f1e092d0` tip `72ee2d87`
— the merged tree carrying `a-pci-corr` at corrective `daf4ead4`).
Reviewed corrective: `docs/corr/PCI-1-CORRECTIVE.md` (discharges
`docs/audits/AUDIT-REPORT-PCI-1.md`, verdict `findings-filed`
1c/0M/2m/2n + 5 notes). Review lane: findings are reported, never
fixed — the only edits are this lane's own pins
(`kernel/tests/r01a-host/src/r_pci_rev1.rs`), this report, one
`## U-ledger` row, and the sidecar
(`kernel/logs/solo-integration/pci-rev-1.cmd.txt`).

Verdict: **REVISE** — 0c/0M/0m/2n (0 critical / 0 major / 0 minor /
2 nits)

The critical claim survives adversarial re-derivation:
`walk_extended_caps`'s OOB panic is closed — the bitmap is sized to
the whole gated pointer domain, the mark precedes the next-hop read,
and no substitute `0x400` gate was taken. All four other findings
landed at the claimed shape or stronger, all five notes are
dispositioned honestly, the evasion census is clean, and the
recount re-derives byte-exact at merged truth (246 / 146,573 /
570 / 135). Two nit-class residuals filed, both fail-closed and
latent.

## Findings

### F-PCI-REV-1-1 (nit) — the hop-domain gate is uniform where the tree's own convention is type-scoped

`parse_device_scopes` (kernel/src/acpi/dmar.rs:290-312) applies
`device > 31 || function > 7` to every hop of EVERY scope type, and
refuses the whole DMAR (`InvalidDmar` → `dmar = None` → join skipped
+ collectors empty → every device `DEVICE_UNKNOWN`/`Blocked`).

Both richer adapters gate that domain only inside the PCI scope-type
arm: `acpi_pci_dma.rs:1591` and `acpi_pci_device_routing.rs` apply
`dev > 31 || func > 7` only under
`matches!(scope_type, DMAR_SCOPE_TYPE_ENDPOINT | DMAR_SCOPE_TYPE_BRIDGE)`
and preserve unknown types verbatim — "do not interpret path"
(acpi_pci_dma.rs:1611).

The gate is spec-correct for every scope type VT-d currently defines
(types 1-5 all carry PCI dev/fn path pairs), so the divergence only
fires on unknown/future scope types whose path encoding the spec
leaves open. Refusing there converts "one uninterpreted scope" into
"no DMA authority for the whole platform". TCG-unreachable (QEMU's
DMAR emits endpoint scopes only), fail-closed direction, and the
consequence is undocumented in the corrective — it claims the arm
"unifies the downstream postures on the strictest semantic" without
noting the posture exceeds both adapters' own type-scoped strictness.

The honest shape is the adapter's: refuse dev>31/fn>7 hops only where
the scope type declares a PCI path.

### F-PCI-REV-1-2 (nit) — the 64-bit BAR pair decode still fabricates an extent on a split arm

F-PCI-1-4's fix arms per slot (`armed[index]`), so a failed 32-bit arm
leaves `masks[i] = 0` → `BarUnsized` per the contract. But a 64-bit
BAR is a PAIR: `bar_extent` (kernel/src/platform/iommu_wiring.rs:630)
computes
`m = (u64::from(masks[i + 1]) << 32) | u64::from(lo & 0xFFFF_FFF0)`
— if the low slot's arm failed (`masks[i] = 0`) while the high slot's
succeeded (`masks[i+1]` = real mask), `size = !m + 1` is a fabricated
GiB-to-TiB extent authored as a claimable window — the parent
finding's class, narrowed but not closed. The symmetric case
(`masks[i+1] = 0`, `masks[i]` real) shrinks the fabricated extent to
the low dword alone — still not `BarUnsized`.

Doubly latent: arm writes for one BDF share `config_phys`
resolution, so per-slot arm outcomes are all-or-nothing today — a
split pair needs a per-slot write failure mode that does not exist
yet, exactly the parent's latency. The right shape is a pair-level
armed verdict (`decode_bar`'s `consumed = 2` arm probes `masks[i]` AND
`masks[i+1]` only when both armed).

## Adversarial axes

| Axis | Evidence | Verdict |
|------|----------|---------|
| bitmap bound mechanically right | `EXT_CAP_VISITED_LEN = (EXT_CAP_MAX_OFFSET + 4) / 4 = 1024` ≥ max index `0xFFC/4 = 1023`; gate `!(0x100..=0xFFC).contains && %4` precedes every index; `visited[` indexed only by `dword_index` (2 sites); ordering check<mark<read<next verified positionally (capchain.rs:298-314); no `0x400` substitute; hop bound `MAX_EXT_CAP_HOPS = 64` survives; `pointer+4`/`pointer+8` legs ride `read_config_dword`'s `config_phys` bound and `.ok()?`-refuse; `[false;` census across pci/+acpi/ = 1 total — no second traversal, no sibling bitmap | PASS |
| shared msix gate | ONE mechanism, not a copy: `status_declares_cap_list` + `standard_cap_link_valid` each defined once (kernel/src census = 1 site each), called by BOTH `walk_standard_caps` and `door_msix_cap_offset`; door body free of re-inlined bounds (no `0x1000`/`STATUS_CAP_LIST`/`0xfc`/`CAP_MIN`); Status read through the door leg (`COMMAND_STATUS_OFFSET >> 16`); `next == ptr` self-guard + 32-hop ceiling preserved; the write leg `door_cfg_write_msix_mc` RMWs only the resolved offset (`current & !mask | value & mask`) | PASS |
| mcfg overlap | pairwise `(segment, bus-interval)` overlap arm precedes `entries.push`; typed `Err(InvalidMcfg)` — refuse, never inert-skip, so no half-covered table exists to steer first-match resolvers (`door_entry_for_bdf`/`entry_for_bdf`/`mcfg_entry_for_bus` `.find()` verified intact and now unambiguous); `Ok(McfgTable` has exactly one producer — the gated parse | PASS |
| nits | per-slot `armed = [false; 6]` + `rom_armed` matches the `masks[i]=0`→`BarUnsized` contract — code fixed to the doc, consumers' semantics honored (extent consumers need per-slot truth); restore order ROM→BARs→COMMAND verified; scope envelope unified at the stricter arm — see F-PCI-REV-1-1 for the one posture that overshoots | PASS (with nit) |
| evasion census | `[false;` bitmaps in pci/+acpi/: 1 total (the fixed one); `as u16` in pci/: 17 sites, every one a `>>`-masked extraction or `index as u16` cast — no pointer truncations; table-length walks all `checked_add`-bounded | PASS |
| notes dispositions | A-PCI-1-1 carry honest — `enumerate_pci_semantics` still zero-caller in kernel/src and `PciDevice` still fieldless at this tip; the corrective names the platform corrective as owner (in-scope, not dropped). A-2 won't-fix matches the audit's own assessment; A-3/4/5 verified verbatim | PASS |
| fidelity | r_pci_corr needles re-derive at merged tip; r_pci_audit1 carries ≥5 `Re-aim (a-pci-corr)` markers at fixed-truth strength; recount cells mechanically re-derived: **246 files / 146,573 LoC / 570 unsafe / 135 asm!** — byte-exact | PASS |

## Per-finding verdicts

| Finding | Claim | Verdict |
|---------|-------|---------|
| F-PCI-1-1 (critical) | OOB panic closed | **VERIFIED** — bitmap spans the domain; ordering preserved |
| F-PCI-1-2 (minor) | door carries sibling gates via one mechanism | **VERIFIED** — hoisted helpers, no copy |
| F-PCI-1-3 (minor) | overlap refused before push | **VERIFIED** — typed refuse, single producer |
| F-PCI-1-4 (nit) | per-slot arm honors masks contract | **VERIFIED** — residual pair-decode filed as F-PCI-REV-1-2 |
| F-PCI-1-5 (nit) | envelope gates at strictest arm | **VERIFIED** — residual over-refusal filed as F-PCI-REV-1-1 |
| A-PCI-1-1..5 | dispositions | **HONEST** — deferral named, carried, and its precondition persists |

## Whitelist fallout (expected — `| pci` is a NEW family)

The `| pci-rev-1 |` ledger row and `pub mod r_pci_rev1;` at lib.rs
END trip prior lanes' successor-whitelist pins by design — recorded
verbatim in the sidecar; no prior pin was re-aimed by this lane.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml --lib` — verbatim tail in sidecar
- `tools/check-abi-freeze.sh` — verbatim tail in sidecar
- Recount: 246/146,573/570/135 (mechanical, at `72ee2d87`). Merged truth post a-plat-corr: 246/146,647/570/135.

TCG-only evidence, never hardware.
