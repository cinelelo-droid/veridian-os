# a-shared-corr — the audit-shared-1 corrective

Lane: `corr/shared-1` over `hoplite/parion-f1e092d0`. One commit
`shared corr: ×8`. Sidecar `kernel/logs/solo-integration/a-shared-corr.cmd.txt`.
Report pins `kernel/tests/r01a-host/src/r_shared_corr.rs`.

This lane closes all eight findings filed by `docs/audit-shared-1.md`.
Every fix is classification- or contract-hygiene-level: **zero
wire-shape changes** — the band move changes what a word *is*, never
what bytes the wire carries (SYS_ERR_IPC_CANCELLED was always minted;
it now classifies Lapsed like the rest of the armed alphabet).

## F-SHARED-1-1 (major) — the lapse-band floor, structurally closed

The four pull sites drew the lapse band from a hand-picked constant
(`SYS_ERR_MSI_KIND_ABSENT` = `u64::MAX-18`), which left the
post-band-minted `SYS_ERR_IPC_CANCELLED` (`u64::MAX-19`) classified
`PullWord::Data` — a typed refusal silently read as payload.

Fix: single source of truth in `shared/src/syscall_abi.rs`:

- `pub const LAPSE_BAND_FLOOR: u64 = SYS_ERR_IPC_CANCELLED;` — names
  the **lowest armed refusal in the SYS_ERR_* alphabet** by name, not
  a hand-drawn literal. Deliberately non-`SYS_ERR_*`-prefixed so
  refusal-alphabet censuses never count it.
- `pub const fn is_lapse_word(w: u64) -> bool { w >= LAPSE_BAND_FLOOR }`
  — the only classifier definition; all four pull sites consume it:
  `userland_rt/src/lib.rs` (both classifiers + the import),
  `vfs_server/src/main.rs` (drain terminator + import),
  `conformance/fuzz/src/harness/d3_wire.rs` (classify leg).

Structural kill: `r_shared_corr.rs` census iterates every armed
`SYS_ERR_*` refusal and asserts `code >= LAPSE_BAND_FLOOR`, asserts
the floor equals the alphabet minimum, and count-locks the census —
a newly minted refusal can never sit below the floor without failing
loudly, and the four site needles re-verify the verbatim shape.

## F-SHARED-1-2 — reserved doors 72/78/79 refuse typed

`kernel/src/syscall/mod.rs`: rows `SYS_DEVICE_RESERVED_72`,
`_78`, `_79` moved out of the `_` tail into a typed alternation with
the same arm shape as `67..=69` — `SYS_ERR_DMA_UNSUPPORTED`
("capability claimed but operation unsupported"). Same claim ⇒ same
shape. The `_` tail still owns undeclared numbers (≥80) → `u64::MAX`.
ABI-FREEZE-1.0.md amended via §13 (a-shared-corr row) and the
manifest regenerated: 80 members / 76 arms / reserved 72,78,79 → MAX-6.

## F-SHARED-1-3 — console band comment is true

`shared/src/console_contract.rs`: the comment's D3 band end corrected
`0x43` → `0x4A` (`D3_VFS_READ_BULK`); the band-disjointness claim a
future allocation reads is now accurate (D3 0x30–0x4A, ASSIST
0x50–0x5e, console ≥0x60).

## F-SHARED-1-4 — one canonical const family

`CSPACE_*_SLOT` ×5 became `pub const` literal-equal aliases of
`slot_layout::BOOTSTRAP_ROOT_*` — one canonical definition, no
driftable twins. The alias-equality asserts (r_shared_corr v +
r34_4's value check) make drift structurally impossible.

## F-SHARED-1-5 — BootInfo repr(Rust) residual documented

`shared/src/boot_info.rs`: the `repr(C)` contract comment now names
the residual — `Option<FramebufferInfo>`/`Option<u64>` fields are
repr(Rust) sub-layouts whose tag/payload packing is
toolchain-determined (niche optimization): consistent for the
in-tree bootloader+kernel pair built by one toolchain, **not** a
foreign-writer-safe ABI. Disposition-only per the audit.

## F-SHARED-1-6 — ddenv slices clamp to bounds

`shared/src/ddenv.rs` corroborate path: mmio/irq slice extents clamp
to **both** array bounds (`.min(DDENV_MAX_MMIO)` /
`.min(DDENV_MAX_IRQ)` then `.min(rec.mmio.len())` /
`.min(rec.irq_lines.len())` — the `inventory.rs:269` shape), and the
published `entry.mmio_count`/`entry.irq_count` record the clamped
values. A corrupt record count can no longer reach a panic index on
either the read or write side.

## F-SHARED-1-7 — the slot program saturates

Both `slot += 1` bumps became `slot = slot.saturating_add(1);` — a
`u16::MAX` (`DDENV_SLOT_NONE`) slot stays pinned at "not installed"
instead of wrapping into a small aliased slot. The pin carries the
edge probe.

## F-SHARED-1-8 — `assist_negotiate_version` validates the floor

`client_min == 0` is typed-refused (`None`) as the function's FIRST
check — a hello that never declared a real floor does not negotiate.
Both arms pinned: `(0, *) → None` on every max, in-window calls
unchanged (`(1,2)→2`, `(2,9)→2`, `(3,2)→None`).

## Evidence

- Host suite `r01a-host --lib`: 4482 passed / 0 failed / 19 ignored.
- `tools/check-abi-freeze.sh`: PASS (band move is classification-only;
  the frozen wire surface is unchanged; the dispatch census row is
  amended per §13, not weakened).
- `cargo check` clean: veridian-kernel (default + pci-program),
  veridian-shared, userland_rt, vfs_server, conformance-fuzz.
- 40+ prior-lane pins re-aimed at equal-or-greater strength, each
  marked `// Re-aim (a-shared-corr):` — broken verbatim needles
  replaced with post-fix verbatim; disjunctions/unions got
  admissions; count cells bumped to merged truth (246 files /
  147,636 LoC / 570 unsafe / 135 asm).
