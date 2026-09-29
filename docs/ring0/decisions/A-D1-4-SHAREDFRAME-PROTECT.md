# A-D1-4: `SYS_SHAREDFRAME_PROTECT` — the SharedFrame protect door (row 78, consumed)

- **Date:** 2026-09-29
- **Status:** **RECORDED** — ABI-FREEZE-1.0 §8 amendment. Row 78 leaves
  the typed reserved arm for a served door: the A-D1-1 named
  out-of-scope item ("a `SYS_SHAREDFRAME`-protect/reprotect door —
  write→read downgrade of an installed page") lands at lane
  `feat/w3-sharedframe-protect` with demote-only first semantics. One
  dispatch arm is adjoined; the reserved alternation is re-aimed a
  second time; no existing row's wire shape changes. No new cap type.

## Context

A-D1-1 (`A-D1-1-SHAREDFRAME-DELEGATED-WINDOW.md`) minted the
`SharedFrame` cap type — a GPA-scoped delegated window into a
`GuestMemory` object — and armed rows 81–83 for derive/map/unmap. Its
out-of-scope list named the fourth leg: tightening the rights of a
window's *installed* translations without unmapping them. The
unprotected window was honest because demotion needed the F-MM-1-8
conditional re-flag (`reprotect_page_expect`, a-mm-corr) to close the
unmap→map TOCTOU first — that primitive now exists, so the door lands.

## The consumed wire shape

The SharedFrame family's own map (same register discipline as rows
81–83 — scalars only, no user pointer):

| Reg | In | Out |
|-----|----|-----|
| RAX | `SYS_SHAREDFRAME_PROTECT` (78) | `0` / `u64::MAX` |
| RDI | SharedFrame CPtr (`SharedFrame`+WRITE) | — |
| RSI | `gpa_base` — one window page's base (4 KiB-aligned, inside `[gpa_base, gpa_end)`) | — |
| RDX | `rights` — the new `FRAME_MAP_*` word | installs re-protected |

Refusal classes mirror the family's: missing/stale cap or wrong type →
`SYS_ERR_CAP_*`-class (`CapSpace`); missing WRITE → the map door's
writable-authority gate verbatim; unknown `rights` bits,
`FRAME_MAP_EXEC`, or `gpa` outside the window → `SYS_ERR_VM_INVALID`
(`InvalidArgument`); unaligned `gpa` → `InvalidGpa`; a named page with
no installs, or an install whose owner vspace is lifecycle-unproven /
whose re-protect is blocked → `SYS_ERR_VM_INVALID` (`InvalidMapping`).

## Semantics — demote-only, paired records, consult discipline

- **Demote-only.** `rights` must be a subset of every live install's
  recorded `map_flags`; a widening bit refuses the whole call BEFORE
  any PTE or record is touched (two-pass: classify → subset check →
  execute). `FRAME_MAP_EXEC` refuses outright — the family mask never
  admits it.
- **Page-granular.** The install records the resolved `gpa` at map
  time (`SharedInstall.gpa`), so the door selects exactly the installs
  of ONE window page regardless of later gmem remaps — installs of
  sibling pages keep their rights word.
- **Per-record consult** is the A-D1-1 sweep verbatim: Destroyed owner
  → both records drop (stale bookkeeping); NeverRegistered → fail
  closed; pending-shootdown record → re-drive the acknowledged
  shootdown, ACK drops the pair; live → `reprotect_page_expect` under
  one `PAGE_TABLE_EDIT_LOCK` hold (phys-match + flag swap + Protect
  shootdown — no unmapped instant). Absent/foreign leaves on a live
  root drop both records; `NotMapped`/`ShootdownFailed` block the call
  with committed demotions persisted — the frame record marks pending
  (F-20-4 shape) and a later pass retries. On success BOTH paired
  records' `map_flags` rewrite in the same pass the PTE does.
- **Return** is the count of installs re-protected (0 when every
  in-scope record was stale bookkeeping — nothing live was demoted).

## Evidence (lane `w3-sharedframe-protect`)

Software-model evidence only — no hardware claim. The host model
`PageTableManager` now records the PTE flag word per leaf (the A-D1-4
model mirror), so the pins observe the rights rewrite itself:
`kernel/tests/r01a-host/src/r_w3_sharedframe_protect.rs` —
demote clears WRITABLE on the leaf AND both records in one pass;
page-exact selection on a 2-page window; every refusal shape
(widening, EXEC, unknown bits, unaligned/out-of-window gpa, empty
in-scope set, WRITE-less cap, wrong cap type); the wedged-shootdown
leg (leaf re-flagged, record pending, refused, retry-ACK drops the
pair); and the Destroyed-owner stale-pair leg. Doc:
`docs/tracku/W3_SHAREDFRAME_PROTECT.md`.

## Surface touched

`shared/src/syscall_abi.rs` — `[consts shared/src/syscall_abi.rs]`:
`SYS_SHAREDFRAME_PROTECT` `78` adjoined beside the kept
`SYS_DEVICE_RESERVED_78` alias; the `//!` register-map row and the
reserved-row note updated (row 78 left the reserved set).

`kernel/src/syscall/abi.rs` — `[consts kernel/src/syscall/abi.rs]`:
the identical twin const (twin parity is `abi_gates`-asserted).

`kernel/src/syscall/mod.rs` — `[dispatch kernel/src/syscall/mod.rs]`:

- `arm SYS_SHAREDFRAME_PROTECT` + `body SYS_SHAREDFRAME_PROTECT`
  adjoined beside the SharedFrame family arms.
- The reserved alternation re-aimed: `arm SYS_DEVICE_RESERVED_78 |
  SYS_DEVICE_RESERVED_79` → `arm SYS_DEVICE_RESERVED_79` (and its
  `body` row; the refusal body is byte-identical — membership drift
  only).
- `arms = 82`, `members = 84`.

The freeze doc `ABI-FREEZE-1.0.md` — the doc-hash rows for this
amendment: §2 (implemented set +1 outside-§3, reserved-typed 5→4,
const twin 91→92 names over 84 rows, members census), §12 (member
count); plus the §4 reserved-table row 78 removed and the §7
`syscall_abi.rs` verdict cell updated — both named above — and §13
this record.

`docs/ring0/decisions/` — this file adjoined.

Call/implementation sites (no decl rows — non-watched):
`kernel/src/cap/space.rs` `sharedframe_protect` (the door),
`SharedInstall.gpa`, `SharedFrameObject::update_install_flags`,
`update_shared_install_flags`; `libveridian/src/syscalls.rs`
`sharedframe_protect`; `kernel/tests/r01a-host/src/lib.rs` model
`TRANSLATION_FLAGS` + `reprotect_page_expect` mirror.

## Referenced rows

Row 78 (`SYS_SHAREDFRAME_PROTECT`, this amendment); row 79
(`SYS_DEVICE_RESERVED_79` — stays keep-reserved); rows 81–83
(`SYS_SHAREDFRAME_DERIVE/MAP/UNMAP`, A-D1-1 — unchanged); row 10
(`SYS_FRAME_PROTECT` — the per-vaddr precedent whose consult and
pending-shootdown legs this door mirrors); the `FRAME_MAP_*` rights
word space (unchanged — `WRITE|EXEC|WC`).

## Out of scope

- **Rights widening** — a widening door is a different authority
  question (the holder could re-arm pages the install owner demoted);
  it needs its own amendment.
- **Per-VA / per-install selection** — the gpa names the window page;
  demoting one vspace's install but not another's is deferred.
- **Reprotect across shared windows** — installs of OTHER windows
  covering the same gmem page are untouched (installs are keyed to
  their window).

## Consequences

- Row 78 is served; the reserved alternation returns
  `SYS_ERR_DMA_UNSUPPORTED` for row 79 alone (refusal body unchanged).
- `SYS_DEVICE_RESERVED_78` stays declared at `78` — a dual-name alias,
  same convention as rows 71–77's kept aliases.
- Every other row's wire shape is unchanged; the §13 record row and
  the regenerated manifest carry this amendment.
