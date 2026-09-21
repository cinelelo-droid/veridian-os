# r32-7 — the config-write drop histogram (committed artifact)

The P32-R4 artifact the plan names at step 32.7: the `vmm_smoke/src/pt/
cfgshadow.rs` `DropHistogram` class table, committed as a snapshot. Every
guest config write outside the whitelist lands in `DropClass` and is
counted; this table enumerates every class with the counts observed in
the pinned runs. **Location declared:** this file is the committed
artifact (a `kernel/logs/` snapshot — the plan's either/or resolved
here). Class definitions: `cfgshadow.rs` `enum DropClass`; the live
counter is per-`CfgShadow` (`drops: DropHistogram`).

## Class table

| Class (`DropClass`) | id | Refused-write trigger | Pinned observation |
|---|---|---|---|
| `BadSize` | 0 | access size outside `{1,2,4}` | **H** — `r32_3::hostile_writes_counted_by_class`: 1 (8 B write at `0x10`) |
| `Misaligned` | 1 | `offset % size != 0` | **H** — same pin: 1 (`0x05` size 4) |
| `OutOfRange` | 2 | `offset + size` past the 256 B image | **H** — same pin: 1 (`0xFE` size 4) |
| `BarPartial` | 3 | sub-dword write inside the BAR region | **H** — same pin: 1 (`0x10` size 2) |
| `AbsentBar` | 4 | dword-aligned write to an absent/reserved BAR slot | **H** — same pin: 1 (`0x18` — BAR2 absent; the `BarKind::Reserved` arm shares the class) |
| `ReadOnly` | 5 | a whitelisted-else offset — non-BAR/non-command/non-status/non-MSI-X, incl. unlisted capability space | **H** — `r32_3::whitelist_each_allowed_write_observed`: 1 (`0x08` class dword) + `hostile_writes_counted_by_class`: 1 (`0xF8` cap-list beyond-end) — 2 pinned instances, 1 per run |
| `DoorRefused` | 6 | the `PCI_COMMAND` forward refused by the row-75 door itself | **H** — `r32_3::refused_command_write_leaves_shadow_untouched`: 1 (`refuse_command` armed `SYS_ERR_VM_DENIED`; shadow kept the old command) |

Pinned-run totals: `hostile_writes_counted_by_class` asserts `total() ==
6` with `DoorRefused == 0` inside that run; the two other pins above add
one `ReadOnly` and one `DoorRefused` respectively. Every class is
reachable and enumerable — `DROP_CLASSES = 7`.

## Whitelist complement (not drops — the writes that act)

For completeness — the writes the shadow answers with a verdict other
than `Dropped`: `BarProbe` / `BarProgram` (BAR dwords, shadow-only),
`CommandForwarded` (`PCI_COMMAND` `0x0407`-masked through the door),
`MsixShadowed` (the walked MSI-X cap, image-only per §11 deferral),
`StatusIgnored` (`PCI_STATUS` W1C).

## T-observed column — honest zero

Under the `pt` TCG profile (`kernel/logs/r32-4/`, `r32-6/` — both IR
postures, N=3 each) the shadow went live against the real e1000's cfg
reads, but **no guest ran** (P32-R8 — all guest legs K-parked), so no
guest-driven refused write exists: the T legs' only shadow write is
`pt shadow bar0 write verdict=BarProgram` — whitelist-legal, zero drops.
The two refused probes in those logs (`pt cfg write refused off=0x00`,
`pt cfg read refused off=0x1000`) are **door-level** refusals issued
directly on `SYS_DEVICE_CFG` — they bypass the shadow and are not
`DropClass` events. T column therefore reads **0 across all classes by
construction** — the histogram's guest-traffic counts are a K leg (the
32-K1/32-K2 payload drives real config writes).
