# Lane 8 wave-23 verification — push_recv drop window, name_as_bytes Option, FACS recompute, detach-forgets stress

Base: `c80d67fe9` (solo-integration tip, wave-23 integrated).
Wave range under test: `468cfdbdf..c80d67fe9`. Branch:
`orch2/lane8-verify23`. Scope: tests/docs only (one pin module +
this doc + its `lib.rs` registration); no production code changed,
no defect demonstrated in any of the four items, so no failing-pin
fix was needed. Host-only: QEMU is absent, nothing here was booted.
Evidence grade: **TESTED only**.

## Verdict

**PASS on all four items.** The sec21 drop closes the latent
self-deadlock without opening a wrong-receiver window (held-lock
exclusion + callee dying guard); the `name_as_bytes` Option fix
cannot false-match a long caller query and cannot panic at any
stored length (one LOW downward-alias residuum inside the
`get_node_mut` holder's own threat model, characterized by pin);
the FACS wiring recomputes independently in both Rust (source-
expression evaluation + builder bytes) and python (constants parsed
from `linux_boot.rs`, tables rebuilt from builder stamps); and the
detach-forgets decision is behaviorally vindicated — survival
semantics wedge a slot structurally, wave-23 semantics fresh-accept.

| Item | Verdict |
|---|---|
| (1) push_recv drop-before-requeue (sec21) | PASS |
| (2) `name_as_bytes` Option (Lane 2) | PASS; LOW residuum characterized |
| (3) FACS GPA chain / FADT stamp (Lane 4) | PASS (dual-route recompute) |
| (4) Detach-forgets (Lane 5 decision) | PASS — decision endorsed |

## (1) push_recv Err-arm drop — PASS

Fix site re-read (`kernel/src/arch/x86_64/syscall.rs:446-461`,
commit `e2d892943`): the SYS_CALL `begin_switch_out_locked` Err arm
now does `drop(receiver_lock); ep.push_recv(receiver_idx); return 0;`
with explanatory comment. Before the fix, `push_recv`'s blocking
`THREADS[receiver_idx].lock()` (`kernel/src/ipc/endpoint.rs:142`)
self-deadlocked on the held receiver guard.

Post-drop use hunt: between the drop (:457) and the push (:458)
nothing references receiver state — `receiver_entry` (the `&mut`
borrowed from the guard at :388), `receiver_identity` (:413), and
`rx_frame` (:406) are all dead on this arm, and the borrow checker
enforces it (any use after the move-drop would not compile).
`receiver_idx` is a `Copy` local captured at :379. Already-applied
side effects on this arm are benign: the caller's saved context
(:443-445) was stamped with the same frame values the slowpath
re-entry re-derives.

Wrong-receiver falsification (slot reused/minted between drop and
`push_recv`'s own lock): **excluded by locks held continuously
across the window**, never released on this arm:

- The CAP_SPACE guard (`syscall.rs:360`) — the endpoint `ep` being
  mutated lives under it, so no other CPU can touch this endpoint's
  queues in the window.
- The current-CPU queue lock `q` (`syscall.rs:427`,
  `CORE_QUEUES[cpu]`), taken before the pop and held to the return.

Thread deletion is three-phase (`scheduler.rs:3680+`): phase 1
stamps `dying`+Inactive under the slot lock only; phase 2 purges
IPC queues under CAP_SPACE (`cap/space.rs:1308`); phase 3 erases
the slot (`*thread = None`, `scheduler.rs:3812`) under
`CORE_QUEUES[assigned_cpu]` (:3780) — after which, and only after
which, a fresh occupant with a fresh generation
(`tcb.rs:336`, `NEXT_GENERATION.fetch_add`) can exist. The Err
arm's own gate (:395) proved `receiver.assigned_cpu ==
current.assigned_cpu` on the running CPU whose queue `q` this CPU
holds, and CAP_SPACE is held throughout — so in the drop..push
window a competing delete can reach phase 1 at most. A
phase-1-stamped (dying) or already-`None` slot is then refused by
`push_recv` itself: it locks the pushed slot first and returns
untouched when dying/`None` (`endpoint.rs:141-152`), before any
linking. The requeue therefore lands either on the original
receiver or nowhere — never on a wrong occupant.

Honest residuals (neither blocks): (a) `push_recv` carries no
generation check — its window safety rests on the held-lock
exclusion above (the same shape the REPLY_RECV arm's drops at
`syscall.rs:654-656` and `:699-703` already relied on); a future
lock-order change should add identity revalidation. (b) The
requeue appends at the recv tail, so on this arm the receiver
loses FIFO head position (slowpath retry re-pops the head) —
ordering nit only, same as the sibling Err arm. (c) The Err arm
stays practically unreachable, as graded wave-21/22:
`begin_switch_out` (`lifetime.rs:169-194`) errs only `NotRunning`
(state neither Running nor the `BlockedOnReceive` target) or
`WrongCpu` (not active on this CPU) — the locked fastpath caller
is Running and active by construction. The fix makes that latent
arm deadlock-free rather than reachable.

Pins: `lane8_wave23_push_recv_err_arm_drop_no_post_drop_use_pin`,
`lane8_wave23_push_recv_callee_dying_guard_and_begin_switch_err_pin`
(source pins over `syscall.rs` / `endpoint.rs` / `lifetime.rs`).

## (2) name_as_bytes Option — PASS (LOW residuum characterized)

Fix site re-read (`crates/veridian-vfs-core/src/fs_mock.rs:256-262`,
commit `dcd051db7`): `name_as_bytes` now returns
`Option<&[u8]>` via `self.name.get(..self.name_len as usize)` over
the `[u8; 64]` storage (:146), and the sole production comparator
`find_child` (:926) tests `child.name_as_bytes() == Some(name)`.

Long-query falsification: caller components may reach
`VFS_MAX_COMPONENT_LEN` = 255 (`path.rs:32`) while stored names cap
at 64. `Option` slice equality is full-slice equality (length and
bytes), so `Some(short)` can never equal `Some(long)` — a 255-byte
query carrying the whole stored name as prefix misses, as does a
65-byte query over a 64-byte stored name, while exact-length
queries still resolve (controls pinned). Panic falsification:
`slice.get(..len)` returns `None` for any `len > 64` and `Some`
for `len ≤ 64` (storage is exactly 64) — never panics. Behavioral
sweep through the public `get_node_mut`: stored lengths 65, 1000,
and `u16::MAX` are each typed `NotFound` at
`lookup`/`exists`/`lookup_authorized` and typed `InvalidInput` at
`read_dir_entry` — whose bound `VFS_DIRENT_NAME_MAX` equals the
storage bound (64 both, `ipc.rs:435` / `fs_mock.rs:83`), so its
refusal (:634) precedes its slice (:638) at every oversized value,
not just the wave-22-pinned 65. No residual oversized panic found
on any read surface.

Residuum (LOW, characterized, not a boundary): corrupting
`name_len` *downward* (64-name cut to 3) makes the node answer to
its 3-byte prefix — `get(..len)` aliases by construction. The
holder of the public `get_node_mut` can already rewrite the name
bytes or rename the node outright, so this grants no capability
the mutator lacks; the wave-23 fix correctly scoped to oversized
lengths (panic + stored-side truncation alias). Pinned as observed
behavior so the residuum stays on record.

Pins: `lane8_wave23_fs_mock_long_query_no_false_match_pin`,
`lane8_wave23_fs_mock_oversized_sweep_no_panic_pin`,
`lane8_wave23_fs_mock_downward_len_alias_characterization_pin`
(behavioral via public `InMemoryMockFs` API).

## (3) FACS independent recompute — PASS

Two independent routes over `kernel/src/arch/x86_64/linux_boot.rs`
(commit `bbf7bb343`): (a) the Rust pin re-evaluates the GPA chain
from the constant *expressions* (window `0xE0000`, then
`+48/+48/+224/+64/+64/+72`) and checks them against the imported
constants, then verifies builder output bytes; (b) a standalone
python probe parsed the same constants from source, evaluated the
chain, rebuilt FACS/FADT/RSDT/XSDT from the builder stamp offsets
(anchored to the source lines), and verified every property below.
Both agree on every value.

GPA chain (ascending, pairwise disjoint, all inside the BIOS
window `0xE0000..0x100000`): RSDP `0xE0000` len 36 (end
`0xE0024`); RSDT `0xE0030` len 44 (`0xE005C`); FADT `0xE0060` len
220 (`0xE013C`); MADT `0xE0140` len 52 (`0xE0174`); XSDT `0xE0180`
len 52 (`0xE01B4`); DSDT `0xE01C0` len 65 (`0xE0201`); FACS
`0xE0208` len 36 (`0xE022C`). Alignment gaps (4/4/12/7 bytes)
only — no overlap anywhere, FACS included.

Checksums and stamps: FACS byte at offset 9 solves to `0x69`
(completing hardware signature `0x00006956`), whole-table sum
0 mod 256, waking/global/flags tail all zero. FADT
`[36..40]` (FIRMWARE_CTRL) == `0xE0208`, `[40..44]` == DSDT GPA
`0xE01C0`, checksum byte `[9]` == **100**, sum 0 mod 256. RSDT
entries (32-bit) and XSDT entries (64-bit) are both exactly
`{0xE0060 FADT, 0xE0140 MADT}` with sum 0 — the FACS GPA appears
in neither root table, so FADT FIRMWARE_CTRL is the sole channel,
as documented at `linux_boot.rs:906-913`.

Pin: `lane8_wave23_facs_gpa_chain_independent_recompute_pin`.
Python probe output (verbatim, run this session, temp file
removed after):

```
RSDP: GPA=0xE0000 len=36 end=0xE0024
RSDT: GPA=0xE0030 len=44 end=0xE005C
FADT: GPA=0xE0060 len=220 end=0xE013C
MADT: GPA=0xE0140 len=52 end=0xE0174
XSDT: GPA=0xE0180 len=52 end=0xE01B4
DSDT: GPA=0xE01C0 len=65 end=0xE0201
FACS: GPA=0xE0208 len=36 end=0xE022C
GPA chain: ascending, pairwise disjoint, inside BIOS window; FACS=0xE0208 len36 PASS
builder stamp anchors present PASS
FACS byte9=0x69 sum%256=0 hw_const=0x00006956
FADT[36..40]=0xE0208 checksum_byte[9]=100 sum%256=0 pm_port=0xC108
RSDT entries=['0xe0060', '0xe0140'] sum%256=0
XSDT entries=['0xe0060', '0xe0140'] sum%256=0
ALL FACS PROBE CHECKS PASS
```

## (4) Detach-forgets decision stress — PASS, decision endorsed

Semantics re-read (`shared/src/vb_decide.rs:1620-1637`, commit
`79907b809`): an accepted `Detach`/`DetachAck` in Ready now clears
`attached` + `attach_acknowledged` *and* forgets the FUNC table
(`clear()`) and ping slot (`None`), beside the standing
`exported`/`export_id`/`tagged` sub-state.

Wedge demonstration (why the reversed wave-13/14 survival rule was
unsafe): the census over the whole file shows exactly **one**
per-entry FUNC removal — `func_correlation.remove(request_id)` in
the `FuncResp` completion arm (:1670) — and whole-table clears only
at BYE dispatch (:1568), BYE_ACK (:1734), `close()` (:915), and
now Detach (:1634). Under survival, therefore: detach without a
response → peer abandons the request on the closed attachment (the
correct peer behavior) → re-AttachAck → re-issue the same id =
`DuplicateRequest` (code 5) **forever**, short of tearing the
session down with BYE; fresh ids each cycle fill the 8-entry table
(`VB_FUNC_OUTSTANDING_CAP`) and then refuse `InflightFull` (code
10) forever; the ping slot wedges identically (sole removal is the
`Pong` arm). Survival additionally let a `FuncResp` complete a
request whose attachment was already gone.

Wave-23 behavior pinned through production `dispatch`: detach
without response forgets id 7 and the ping; late `FuncResp`/`Pong`
refuse `UnknownRequest` code 9 with snapshot zero-mutation
(sub-state + table + ping compared before/after); after a fresh
`AttachAck` on the standing export the same id and ping tag
fresh-accept; ten attach→request→detach cycles on the same id all
accept (survival wedged at cycle 2); one-attachment capacity is
unchanged (8 outstanding accept, 9th `InflightFull` code 10); and
the forget is unconditional in Ready (an unattached `DetachAck`
still clears a recorded ping — corner recorded, semantics
consistent with BYE).

Grading the architect decision: **correct**. Detach is "close one
attachment" and its ACK the confirm; correlations minted under an
attachment dying with it matches the BYE treatment and the
protocol's own unknown-request refusal for late responses.
Survival traded a bounded, typed late-response refusal for an
unbounded silent slot leak. No counter-case found: a peer that
does respond is refused code 9 typed and retries on the new
attachment; nothing is misdelivered.

Pins: `lane8_wave23_detach_forgets_fresh_accept_pin`,
`lane8_wave23_detach_leak_stress_no_wedge_pin`.

## Gates

- `lane8_wave23` filter: **8 passed** (1920 lib tests total in
  crate; 1912 filtered out) — after `rustfmt` on the new file,
  re-run green.
- `lane8_` filter: **230 passed**, 0 failed.
- Python FACS probe: all checks pass (output above; probe ran
  from `/tmp`, deleted after — no retained artifacts).
- No production code changed; no QEMU run (absent on host);
  evidence ceiling TESTED.

Files: `kernel/tests/r01a-host/src/lane8_wave23_pins.rs` (new),
`kernel/tests/r01a-host/src/lib.rs` (registration only), this doc.

