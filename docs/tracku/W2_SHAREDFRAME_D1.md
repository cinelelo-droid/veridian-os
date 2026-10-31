# W2 lane: SharedFrame D-1 — first slice (A-D1-1)

Lane `feat/w2-sharedframe-d1`, base `wave1/integration` @ `a6ddd2b5`.

## What landed

The FIRST D-1 amendment (`docs/ring0/decisions/A-D1-1-SHAREDFRAME-DELEGATED-WINDOW.md`)
activates `CapType::SharedFrame = 12` — the discriminant reserved in the frozen
cap-type table since 1.0, nominated "first 1.x amendment candidate" by
`R0_14_DIRECTION_1.X.md` (DQ-42-4). The slice implements R0.8 §7.3's
**GPA-scoped delegated window** as a registry-backed `SharedFrameObject`
plus three additive syscall rows (81–83, contiguous after
`SYS_TCB_EXIT_STATUS = 80`):

- `SYS_SHAREDFRAME_DERIVE = 81` — mints a window cap as a CDT child of a
  GRANT-held `GuestMemory` cap into a destination CNode slot. The window
  `[gpa_base, gpa_base + len_pages·4096)` must lie wholly inside the bound
  gmem's committed guest-RAM coverage (`len_pages` 1..=1024, 4 KiB-aligned
  base). No HPA is pinned and **no mapping is created** — cap-only
  transfer per ADR-0002.
- `SYS_SHAREDFRAME_MAP = 82` — installs one window page into a registered
  target VSpace at a canonical, aligned, unmapped `user_vaddr`. The page's
  gpa resolves through the bound gmem's **current** interval table and
  must land on the `phys_base` of a live 4 KiB `FrameObject`. The commit
  writes the PTE plus the paired records — `FrameMapping` on the backing
  frame (so the frame-death sweep tears the PTE down) and `SharedInstall`
  on the window (so unmap/revoke sweep it) — inside one `CAP_SPACE` hold;
  record-capacity is pre-checked and a record failure unwinds the PTE.
  Returns the installed HPA. `FRAME_MAP_EXEC` refuses outright;
  `FRAME_MAP_WRITE` requires WRITE on the cap.
- `SYS_SHAREDFRAME_UNMAP = 83` — batch-uninstalls the window's user-space
  translations. The `owner_cspace_root` caller with WRITE sweeps every
  install; a non-owner caller with REVOKE sweeps only installs its own
  root recorded as `mapper_cspace_root`. Each removal follows the
  `unmap_frame_translations` consult discipline (Destroyed → drop stale
  records, NeverRegistered → fail closed, shootdown-failure → mark
  pending + refuse); committed removals persist, the door is idempotent.
  Returns the removal count.

Cross-cutting wiring: gen-exact registry liveness (`registry_table` /
`cap_names_live_object`), CDT ancestry + revocation cascade
(`is_cdt_scoped_object`, `has_live_child_with_parent`, `derive_cdt_node`
parent = the gmem cap), EXECUTE funnel (`insert_cap_slot` refuses EXECUTE
on SharedFrame caps), `free_orphan`/`free_sharedframe` reclaim arm
(sweeps installs, refuses on unresolved), and the IPC deposit lift —
a foreign-`owner_cspace_root` SharedFrame cap now delivers only on a
REVOKE-bearing cap (the blanket refuse-all arm is gone). libveridian
exposes `sharedframe_derive`/`sharedframe_map`/`sharedframe_unmap`.

ABI surface: +3 rows (81–83) on both twin ABI files, 3 dispatch arms,
registry `arms = 80` / `members = 84`, `_`-arm bound now `≥84` —
the §8 amendment records every drifted surface row and the manifest was
rebaked through the gated `--amend` regen.

## Out of scope (named honestly in the amendment)

- 2 MiB-backed windows — map refuses an HPA that isn't a 4 KiB
  FrameObject's phys_base.
- UC/IoMem-backed pages — derive/map consult only non-UC intervals.
- Nested/shadow sharing (a SharedFrame as another window's parent).
- A protect/reprotect door (flag changes post-install).
- DMA-domain binding of installs.

## Evidence shape

host-model only — no hardware claim. The pins run the production
`CapabilitySpace` door bodies verbatim (derive refusals: unaligned gpa /
zero or over-cap length / uncovered window / occupied slot / non-gmem
source; map refusals: EXEC flag / out-of-window index / unregistered
vspace / already-mapped VA; unmap: owner full sweep, foreign REVOKE
scoped sweep, no-REVOKE refusal, idempotence) plus the source-shape and
amendment-record gates. On metal, the same code paths are the ones the
doors run; the TCG/QEMU legs are future lanes.
