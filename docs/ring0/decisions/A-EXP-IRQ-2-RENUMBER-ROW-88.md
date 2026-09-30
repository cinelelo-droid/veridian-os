# A-EXP-IRQ-2 — `SYS_IRQ_CONTROL` renumber record (row 87 → row 88)

Recorded at the `wave1/integration` merge into `corr/exp-irq-notification`
(merge 6214a106d — the amendment marker the freeze replay requires at the
drifting transition; the corr leg's §13 record row lands with its own
manifest bake).

## Reason

The IPC-FASE1 union landed `SYS_TCB_SET_IPC_BUFFER` on ABI row **87** — the
row `exp-irq-notification` had armed for `SYS_IRQ_CONTROL` — and
`SYS_ERR_IPC_CANCELLED`/`SYS_ERR_IPC_NO_RECV_SLOTS` on error codes
`u64::MAX-19`/`u64::MAX-20`, colliding with the IRQ band's `MAX-20..23`.
(F-EXPIRQ-REV-1 in `docs/reviews/REVIEW_EXP_IRQ.md`.)

## Renumber

- `kernel/src/syscall/abi.rs` + `shared/src/syscall_abi.rs` (both const
  twins): `SYS_IRQ_CONTROL: u64 = 87` → `SYS_IRQ_CONTROL: u64 = 88`.
- Same files: the `SYS_ERR_IRQ_*` band `MAX-20..23` → `MAX-21..24`, re-
  declared in the door's gate order — `SYS_ERR_IRQ_VECTOR = u64::MAX - 21`,
  `SYS_ERR_IRQ_BADGE = u64::MAX - 22`, `SYS_ERR_IRQ_DENIED = u64::MAX - 23`,
  `SYS_ERR_IRQ_BOUND = u64::MAX - 24`.
- `LAPSE_BAND_FLOOR` re-points `SYS_ERR_IRQ_BADGE` → `SYS_ERR_IRQ_BOUND`
  (the lowest armed refusal — the floor contract).
- `SYS_ERR_IPC_CANCELLED = u64::MAX - 19` and
  `SYS_ERR_IPC_NO_RECV_SLOTS = u64::MAX - 20` — byte-identical, the union's.
- `kernel/src/syscall/mod.rs`: the `SYS_IRQ_CONTROL` dispatch arm re-keys
  on the row-88 const (match-site count unchanged; the arm body sha drifts
  with the comment row-88 re-aim).
- Census: `arms = 87` / `members = 89` / `98` `pub const SYS_*` names over
  `89` rows — the union keeps 0…88 dense.

## Surface touched

- `kernel/src/syscall/abi.rs` (consts): `SYS_IRQ_CONTROL` 87 → 88;
  `SYS_ERR_IRQ_VECTOR`, `SYS_ERR_IRQ_BADGE`, `SYS_ERR_IRQ_DENIED`,
  `SYS_ERR_IRQ_BOUND` `u64::MAX-20..23` → `u64::MAX-21..24`;
  `LAPSE_BAND_FLOOR` `SYS_ERR_IRQ_BADGE` → `SYS_ERR_IRQ_BOUND`.
- `shared/src/syscall_abi.rs` (consts): the same `SYS_IRQ_CONTROL` 87 → 88
  and `SYS_ERR_IRQ_*` band `u64::MAX-21..24` renumber — the served twin.
- `kernel/src/syscall/mod.rs`: the `SYS_IRQ_CONTROL` dispatch arm re-keys
  on the row-88 const (arm/body sha256 drift; match-site count
  unchanged).
- Census: `arms = 87` / `members = 89` / `98` `pub const SYS_*` names over
  `89` rows — rows 0…88 dense; `SYS_TCB_SET_IPC_BUFFER` keeps row 87.

The §13 record row for the corrective leg (`corr-exp-irq`) lands alongside
its gated manifest bake; this file is the merge transition's own marker.
