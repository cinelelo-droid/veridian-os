# A-EXP-IRQ-1: IRQ delivery to userland — `SYS_IRQ_CONTROL` on row 87

- **Date:** 2026-09-30
- **Status:** **RECORDED** — ABI-FREEZE-1.0 §8 amendment. One
  additive served row at **87**, allocated out of the `_` arm's
  previously undeclared space (rows 67–69 unchanged — no reserved
  row consumed): `SYS_IRQ_CONTROL` — mint a per-line IrqHandler
  object and bind its IOAPIC line to a Notification in one
  capability-governed door. Four additive typed-error consts
  — `SYS_ERR_IRQ_VECTOR` `MAX-20`, `SYS_ERR_IRQ_DENIED` `MAX-21`,
  `SYS_ERR_IRQ_BOUND` `MAX-22`, `SYS_ERR_IRQ_BADGE` `MAX-23` —
  adjoined under the `SYS_ERR_*` tail band; `LAPSE_BAND_FLOOR`
  re-pointed `SYS_ERR_IPC_CANCELLED` → `SYS_ERR_IRQ_BADGE` (the
  floor names the lowest allocated code — classification
  semantics unchanged). Every other row's wire shape is
  unchanged.

## Context

The driver-domain IRQ protocol (contract §7) already binds a
*pre-existing* singleton `Interrupt` cap to a Notification
(`SYS_INTERRUPT_BIND`, row 32) and re-arms a bound line
(`SYS_IRQ_ACK`, row 36). What never existed is the *mint door*:
no syscall creates a per-line `Interrupt` object for an IOAPIC
line, so the only reachable singletons are the claim-minted caps
`SYS_DEVICE_CLAIM` plants — a driver that needs a line outside a
declared record has no door. The mandate asks for exactly that:
a capability-governed control call that allocates (or
authoritatively references) the IrqHandler object and binds it
in one step. This amendment consumes it on the dispatching
shape the mandate names — the same `BOUND_INTERRUPTS` registry,
the same retained-notification discipline, the same
mask-on-arrival → signal → `SYS_IRQ_ACK` lifecycle.

## Semantics

- `SYS_IRQ_CONTROL` (87) — RDI = `control_cptr`: an `Interrupt`
  cap carrying **GRANT** whose encoded `(end<<16)|start` range
  covers `line = vector - 32` — the IRQControl authority. The
  bootstrap global cap (`IRQs 0..255`), a `SYS_CNODE_MINT`-minted
  sub-range, and a claim-minted singleton all qualify; the door
  never checks *how* the caller got the authority, only that the
  cap carries it. RSI = the IDT vector — the servable window is
  **33..=151** (IOAPIC lines 1..=119; vector = `IRQ_BASE` +
  line). RDX = `notification_cptr` — `Notification` + **WRITE**
  (the signal right — matching rows 32/77; READ is not required:
  a handler may bind a notification it itself never waits on).
  R10 = `badge`, **nonzero** — the kernel stamps the badge into
  the binding at bind time; the ISR's `signal_and_consume`
  path ORs *only* the recorded badge, never delivery-time bits
  (the "IRQ badge defined at bind" rule). R9 = `out_slot` — a
  vacant slot in the caller's root CNode receiving the minted
  handler cap.
- Refusal order (typed, fail-closed, before any state moves
  except where the post-insert unwind is named): vector outside
  33..=151 → `SYS_ERR_IRQ_VECTOR`; `badge`=0 →
  `SYS_ERR_IRQ_BADGE`; caller root dead → `u64::MAX` plumbing;
  control cap missing / wrong type / missing GRANT / dead CDT
  edge → `SYS_ERR_IRQ_DENIED`; `line` outside the control cap's
  encoded range → `SYS_ERR_IRQ_DENIED`; notification missing /
  wrong type / missing WRITE / unusable → `SYS_ERR_IRQ_DENIED`;
  `out_slot` occupied → `SYS_ERR_IRQ_DENIED`; line already bound
  (non-MSI `BOUND_INTERRUPTS` entry with `irq == line`) →
  `SYS_ERR_IRQ_BOUND`; registry full or dedupe failure →
  `SYS_ERR_IRQ_DENIED`; RTE programming failure →
  `SYS_ERR_IRQ_DENIED` with the binding evicted. RAX = 0 on
  success.
- **The minted object.** The IrqHandler is `CapType::Interrupt`
  (discriminant 9) — the reserved object-type slots are left
  untouched; a new `CapType` is *not* consumed. The cap encodes
  the singleton `(line<<16)|line`, carries `READ | GRANT`, is
  installed as the CDT child of the control cap's edge (so the
  authority's revoke tree sweeps it), and propagates the control
  cap's authored INTx record (`with_interrupt_authored`) when
  one rides the edge — level/ polarity/dest shaping follows the
  A-36-3 record verbatim. Derivability: `GRANT` on the minted
  cap admits `SYS_CNODE_COPY`/`MINT` delegation into worker
  CSpaces under the standard gates; revocability is the parent's
  — revoke the control edge and the minted handler dies with it.
- **Bind-then-program ordering.** The `BOUND_INTERRUPTS` row
  `{irq: line, notification, badge, claim, msi: None}` inserts
  under the registry hold *before* the RTE programs; a
  `configure_irq_shaped` failure evicts the row and the mint —
  the wire never observes a bound-but-unprogrammed line.
- **Delivery.** The arm programs the RTE *masked*; on a
  delivered interrupt the IDT arm masks the line, calls
  `trigger_hardware_interrupt(line)` — which ORs the recorded
  badge into the bound notification and wakes at most one
  waiter — then EOIs the LAPIC. `SYS_IRQ_ACK` on the minted cap
  re-arms (claim leg when the control edge was claim-bound;
  singleton-edge liveness otherwise — row 36 unchanged).
  Mask-on-arrival bounds coalescing: a second IRQ before ACK
  re-sets the same bit, idempotent — never a queue.
- **Waiter discipline unchanged.** `pop_wait`/`push_wait`,
  `ipc_block_seq`, and the one-queue invariant are untouched —
  a blocked waiter stays in exactly one queue; the signal leg is
  the notification family's existing path verbatim.
- **IDT coverage.** `isr_no_error` stubs now wire vectors
  48..=151 alongside 32..=47; the dispatch arm `33..=47` widens
  to `33..=151` (same mask+trigger+EOI body). Vector 32 stays
  the kernel-owned LAPIC timer — line 0 refuses through the
  window check. The MSI band 152..=167, unrouted vectors
  168..=249, the kernel IPI cluster 250..=254, and spurious 255
  all refuse `SYS_ERR_IRQ_VECTOR` — no served door can seize a
  kernel-internal vector.

## Surface touched

- `shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` —
  `SYS_IRQ_CONTROL` `87` adjoined past `SYS_SHAREDFRAME_DMA_WIDEN`
  (const rows + `//!` register-map row); the
  `SYS_ERR_IRQ_VECTOR`, `SYS_ERR_IRQ_DENIED`, `SYS_ERR_IRQ_BOUND`, `SYS_ERR_IRQ_BADGE` band `MAX-20..23`
  adjoined past `SYS_ERR_IPC_CANCELLED`; `LAPSE_BAND_FLOOR`
  re-pointed to `SYS_ERR_IRQ_BADGE` on both twins.
- `kernel/src/syscall/mod.rs` — one new dispatch `match` arm/
  `body` row (`SYS_IRQ_CONTROL` → `space.irq_control`,
  RDI=control cptr, RSI=vector, RDX=notif cptr, R10=badge,
  R9=out_slot) in `_`-arm space; `match`-site count unchanged;
  the arm's dead-binding reap mirrors the row-32/77 ordering
  (reap before `CAP_SPACE`).
- `kernel/src/cap/space.rs` — `IrqControlError` + the
  `irq_control` door: the gate battery, the dedupe/insert under
  `BOUND_INTERRUPTS`, the gated RTE program, the CDT-child mint
  + authored-record propagation, the claim-leg `bind_cap`, and
  the `unwind_irq_control_binding` unwind (kernel-internal,
  unwatched).
- `kernel/src/arch/x86_64/idt.rs` — 104 `isr_no_error` stubs
  (48..=151), the `irq_stubs` array 16→120, the init loop
  `0..16`→`0..120`, and the dispatch arm `33..=47`→`33..=151`
  (kernel-internal, unwatched).
- `libveridian/src/syscalls.rs` — `irq_control` wrapper
  (implementation leg, non-watched).
- `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` — §2 error-table rows
  `MAX-20..23` + the free-band line `MAX-19`→`MAX-24`; §3.6 note
  16 + the new §3.8 row-87 entry; §7 notification-model bullet;
  the Deferred cell's reserved numbers `87+`→`88+`,
  `MAX-19+`→`MAX-24+`; the recorded-amendments bullet.
- `docs/ring0/decisions/A-EXP-IRQ-1-IRQ-CONTROL.md` — this file
  adjoined; the freeze doc `ABI-FREEZE-1.0.md` itself — §2
  census cells (implemented-row enumeration names row 87,
  nine→ten more implemented rows, `SYS_*` names 96→97 over
  87→88 rows, the `_`-arm note re-aims `≥87`→`≥88` /
  `78–86`→`78–87`, dispatch member paragraphs 87→88, the
  lineage paragraph gains the A-EXP-IRQ-1 boundary), §12 count
  87→88 + the §13 record row and the doc-hash rows for this
  amendment.

## Referenced rows

| Row | Relationship |
|---|---|
| 87 `SYS_IRQ_CONTROL` | this amendment — new served row |
| 32 `SYS_INTERRUPT_BIND` | sibling bind door — same registry, same retained-notification discipline, byte-identical |
| 36 `SYS_IRQ_ACK` | the re-arm door the minted handler passes verbatim — unchanged |
| 77 `SYS_INTERRUPT_MSI_BIND` | mint-door sibling (claim-gated MSI path) — unchanged; its `bound.msi.is_some()` rows are invisible to the line dedupe |
| 70 `SYS_DEVICE_CLAIM` | the other source of singleton Interrupt caps — unchanged |
| 21 `SYS_CNODE_MINT` / 7 `SYS_CNODE_COPY` | the sub-range authority + handler-delegation paths under standard gates — unchanged |
| every other row | arg/out/error/authority | **unchanged** |

## Out of scope (named honestly)

- MSI/MSI-X routes — row 77's claim-authority door stays the
  only MSI mint; a vector in the MSI band refuses `IRQ_VECTOR`
  here, and `SYS_IRQ_CONTROL` minted handlers are IOAPIC lines
  (`bound.msi = None`).
- Unbinding — the binding lifecycle is row 32's verbatim:
  notification destroy drains the row (dead-binding reap),
  claim revoke unbinds (`unbind_irq_lines_for_claim`), handler
  revoke ends the cap. No `SYS_IRQ_UNBIND` row is allocated.
- Deferred/batched delivery and IRQ sharing — one line, one
  binding, one notification; the mandate's mask-on-arrival
  coalescing is the whole model.
- Affinity steering — `RteShape.dest` follows the authored
  record (or 0); no door picks a target CPU.
- The bootstrap Minimal profile carries no Interrupt authority;
  this row is reachable through the SystemManager global cap,
  a minted sub-range, or a claim-minted singleton only.

## Disposition

§8 amendment: one additive served row at 87 out of the `_` arm's
previously undeclared space (no reserved row consumed; 67–69
unchanged), four additive `SYS_ERR_IRQ_*` codes at `MAX-20..23`,
and the `LAPSE_BAND_FLOOR` re-point (classification bound, not a
wire value). No new `CapType` — the IrqHandler object rides the
existing `Interrupt` discriminant. RAX = 0; the refusal alphabet
is the typed `SYS_ERR_IRQ_*` band + `u64::MAX` plumbing.
Manifest regenerated via `tools/freeze_manifest.py --amend`.

## Renumber record (corr-exp-irq)

At the `wave1/integration` merge under `corr/exp-irq-notification`
(F-EXPIRQ-REV-1), this amendment's row collided with the IPC-FASE1
union's already-landed `SYS_TCB_SET_IPC_BUFFER` = 87, and its error
band `MAX-20..23` collided with `SYS_ERR_IPC_NO_RECV_SLOTS` = `MAX-20`.
The landed numbering is:

- `SYS_IRQ_CONTROL` = **88** (was 87).
- `SYS_ERR_IRQ_VECTOR` = `MAX-21`, `SYS_ERR_IRQ_BADGE` = `MAX-22`,
  `SYS_ERR_IRQ_DENIED` = `MAX-23`, `SYS_ERR_IRQ_BOUND` = `MAX-24`
  (was `MAX-20..23`, and the declaration order now follows the door's
  gate order — BOUND is the lowest armed refusal).
- `LAPSE_BAND_FLOOR` = `SYS_ERR_IRQ_BOUND` (was
  `SYS_ERR_IRQ_BADGE`), and `SYS_ERR_BAND` spans `MAX-15..=MAX-24`.
- `SYS_ERR_IPC_NO_RECV_SLOTS` = `MAX-20` is byte-identical — the IPC
  row wins the collision.

The §8 disposition above is the proposal-time record; this section is
the merged-truth record. Wire semantics of the row are unchanged —
only its number and error-code placement moved, keeping the served
space dense (0..=88).
