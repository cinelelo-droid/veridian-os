# Lane 8 wave-21 verification — fastpath sec19 falsification, ESP pin, fs_mock names, layout chain

Base: `320fff5a0` (solo-integration tip). Wave range under test:
`3d7840357..320fff5a0`. Branch: `orch2/lane8-verify21`. Scope:
tests/docs only (one pin module + this doc + its `lib.rs`
registration); no production code changed. Host-only: QEMU is
absent, nothing here was booted. Evidence grade: **TESTED only**.

## Verdict

**REQUEST-CHANGES (narrow)** — item (1a) only. Items (1b), (1c),
(1d), (2), (3), (4) pass. The (1a) finding does not exhibit a live
EDIT↔THREADS cycle: it falsifies sec19's census sentence ("every
other take in the span is try+bail") via callee blocking locks on a
practically unreachable error arm, and exposes a pre-existing latent
self-deadlock on that arm. The owning-lane fix and exact pin update
are specified under (1a). Two minor non-blocking observations
(stale `copy_to_user` doc paragraph; one post-drop restore
omission) are recorded for the integrator.

| Item | Verdict |
|---|---|
| (1a) blocking lock waiting on EDIT in guard span | **REQUEST-CHANGES (narrow)** — `push_recv` callee exception, see below |
| (1b) `push_ready_checked_inner` / EDIT-taker under guard | PASS |
| (1c) early return after partial mutation | PASS (latent pre-existing notes) |
| (1d) direct arms: EDIT across completion hook? | PASS |
| (2) ESP registry pin independent rebuild | PASS |
| (3) fs_mock `PathTooLong` recount | PASS |
| (4) layout pattern vs literal end-to-end | PASS |

## (1) Fastpath sec19 (`kernel/src/arch/x86_64/syscall.rs`, `try_fastpath_lookup` :315-835)

Sec19 shape re-read in full: try-take at :334
(`try_page_table_edit_locked`, bail `return 0` on `None`), sole
blocking `THREADS[current_idx].lock()` at :339, peer copy at :579
(`write_recv_output(tx_out_ptr, 0, &msg, &slots, 0)`), explicit
`drop(_edit_guard)` at :584 on the REPLY_RECV arm only; every other
exit drops by RAII. Census in the function body: one try-take, one
explicit drop, one direct `.lock()`, one `push_ready_checked_inner(`
call, three `ep.push_recv(` sites (:454/:652/:699), 43 `return 0`,
three `return 1;` (:506/:705/:831).

### (1a) Blocking locks under EDIT — REQUEST-CHANGES (narrow)

Direct arch text: the only blocking take in the span is
`THREADS[current]` at :339, taken EDIT→THREADS — the sanctioned
direction (funnel shootdown sweeps take THREADS under EDIT). An
independent 18-site census of every EDIT acquisition in
`kernel/src` (`PAGE_TABLE_EDIT_LOCK.lock/try_lock` in `vmm.rs`
:244/:257/:550/:610; 5 accessor + 4 guard sites in
`syscall/mod.rs`; 2 accessor sites in `scheduler.rs`
:3227/:3437; the arch try-take) found **no THREADS→EDIT blocking
holder**: spot-reads confirm `mod.rs:1960` takes EDIT then
`with_tcb_mut` inside, `mod.rs:4149/:4262` complete their
`with_tcb_mut` tid lookups before the guard take,
`scheduler.rs:3227/:3437` take THREADS inside the EDIT closure.
While this CPU spins on EDIT at :334 it holds nothing (the
`current_thread_idx` CORE_QUEUES temporary drops inside
`scheduler.rs:2589` before return); while it holds EDIT and spins
on :339, any slot holder that itself waited on EDIT would already
hold EDIT (EDIT-first sites), so the try at :334 bails instead.
Callees in the span verified lock-free or try-only by body:
`lookup_slot_cap` (`cap/space.rs:396-446`, no lock, no serial),
`endpoint_mut` (`:266`, plain `get_object_mut`),
`claim_blocked_handoff` (pure checks, `lifetime.rs:249`),
`begin_switch_out_locked` (pure field writes, `scheduler.rs:1279`),
`publish_pending_vspace` (atomic store, `tlb.rs:224`),
`write_recv_output`→`copy_to_user` (`helpers.rs:301`,
`usercopy.rs:144`; validator quiet since sec11, `usercopy.rs:630`),
and both `pop_*_already_locked` bodies try-lock only the next
slot (`ipc/endpoint.rs:228/:271`).

**The exception.** `ep.push_recv(receiver_idx)` at :454, on the
SYS_CALL `begin_switch_out_locked` Err arm, runs while EDIT +
`CAP_SPACE` + `CORE_QUEUES` + `THREADS[current]` +
`THREADS[receiver]` are all held. `push_recv`
(`ipc/endpoint.rs:138`) blocking-locks THREADS slots four times
(:142 own slot, :155 tail, :158/:166 own slot again). Its first
lock is the receiver slot this CPU already holds via
`receiver_lock` (:384) — a self-deadlock if reached. Reachability:
`begin_switch_out_locked` Err requires
`lifetime::begin_switch_out` (`lifetime.rs:169`) to fail — state
outside {Running, target state}, or `active_on_cpu != Some(cpu)`,
or an active target — for the thread currently executing the trap
with its own slot lock held, which current invariants exclude;
the Err arm is therefore practically unreachable, and the
self-deadlock is pre-existing (sec19 did not add the call). What
sec19 did add is EDIT to that arm's hold set, and its audit text
(`2026-12-09-arch-fastpath-edit-audit.md` sec19 append: "every
other take in the span is try+bail") plus the arch-text-only pin
census miss the callee locks. That overclaim is the falsification.

Fix direction for the owning lane (not taken here — tests/docs
only): drop `receiver_lock`/`current_thread_lock` before
`ep.push_recv` on the Err arm, mirroring the no-next arm's
:696-699 shape (or add an already-locked push variant), and update
the sec19 audit sentence. New pin
`lane8_wave21_fastpath_push_recv_blocking_exception_pin` encodes
the exception (3 sites, first before the drop, 4 blocking locks in
`push_recv`) so the fix must update it deliberately.

### (1b) EDIT-takers under guard — PASS

`push_ready_checked_inner` occurs once in the body (:795,
chained arm) and strictly after `drop(_edit_guard)` at :584; its
blocking THREADS re-locks (`scheduler.rs:1343,1362,1385,1388,1394`,
body re-read) therefore never run under EDIT. No other callee in
the :334-:584 span takes EDIT or calls a map/unmap funnel (bodies
above). On the SYS_CALL and no-next return-1 paths the ready-enqueue
work runs in `complete_switch_out_record`, invoked by asm only
after this function returns (see (1d)) — guard already dropped.

### (1c) Early returns after partial mutation — PASS, with latent notes

Every `return 0` in the span (:336-:566, 28 sites) enumerated
against already-mutated state; the slowpath re-dispatches from the
original frame (asm `cmp rax,1` fallthrough to `dispatcher`):

- :336 try-fail: nothing held, nothing mutated by the body.
- SYS_CALL checks :342/:346/:352/:357/:362/:371/:376/:381/:386/
  :390/:399/:404/:409/:424/:429: no mutation (slot/cap/queue reads
  and try-locks only; the receiver eligibility block :393-410
  precedes any pop).
- :434 pop-None: either the next-slot try-lock failed (no queue
  mutation — the `?` precedes the head store) or the receiver is
  dying and was dequeued intentionally (T2 semantics in
  `pop_recv_already_locked`, `endpoint.rs:228`); slowpath then
  finds no live receiver and the sender blocks on send. Intended.
- :437 identity mismatch: the pop succeeded, so this would be a
  consumed-without-push-back return — but it is unreachable by
  construction: `peer` is rebuilt from the passed `receiver_idx`
  and the same entry's generation read under the held receiver
  lock, and `CAP_SPACE` has been held since :360. Latent only;
  pre-existing; not introduced by sec19.
- :455 begin-switch Err: `begin_switch_out_locked` errs before any
  entry write (`scheduler.rs:1289` `?` precedes :1297-1299), the
  arm requeues via `ep.push_recv`, and the only prior mutation is
  the context rip/rsp/rflags overwrite (:443-445) with the frame's
  own user values — idempotent for slowpath re-dispatch. (Subject
  to the (1a) latent lock issue inside that `push_recv`.)
- REPLY_RECV :510/:515: reply target untouched / absent. :513
  `take_reply_target_any` consumes the target
  (`sched/tcb.rs:485`); every pre-copy bail (:523 try-fail, :531
  none, :541 gen/dying/active, :547 migrating, :553 cpu, :559
  state, :566 frame-addr) restores the identical identity via
  `set_reply_target` before returning. No pop and no copy precedes
  :570 (`syscall_frame` assignment), so no queue/user state is
  consumed on any pre-drop bail. The copy span itself (:570-:581)
  contains no return.
- Post-drop bails (:592/:601/:614/:623) restore the reply target
  but run after the peer copy — pre-existing semantics unchanged
  by sec19; slowpath re-entry re-copies the same message to the
  same pointer (overwriting the fastpath sender_tid 0 with the
  real tid), and the :570 `syscall_frame` store is benign.

Census pin: one `take_reply_target_any`, 19 identical
`set_reply_target(reply_identity...)` restores, 43 `return 0`.

Out-of-span observation (post-drop, pre-existing, not graded
against sec19): the no-next begin-switch Err arm (:649-655) drops
both THREADS guards and `ep.push_recv(current_idx)` but does not
restore the consumed reply target — the only bail in the body
without the restore shape. Recommend the owning lane confirm the
slowpath SYS_REPLY_RECV no-reply-target path covers it.

### (1d) Direct arms and the completion hook — PASS

SYS_CALL success (`return 1` :506) holds the guard by RAII across
the `FASTPATH_SWITCH` store, CPU_LOCAL/TSS writes, and
`publish_pending_vspace` — all plain stores/atomics, no lock, no
live serial (the span's `serial_println!` sites are commented).
Rust drops locals before the caller resumes, and the asm calls
`complete_fastpath_switch` only after `call {try_fastpath_lookup}`
returns and `cmp rax,1` succeeds (asm order pinned), on the
incoming stack. EDIT is therefore **not** held across
`complete_fastpath_switch`/`complete_switch_out_record` on any
arm: REPLY_RECV arms already dropped it explicitly at :584, and
the SYS_CALL arm drops it at return. No EDIT→THREADS nesting
exists past the return; the in-function EDIT→THREADS edge (:339)
matches the funnel sweep direction. The tail fallthrough (`0` at
:834, unreachable via the asm 33/34 dispatch) likewise drops by
RAII with no mutation.

Minor stale doc: `copy_to_user`'s precondition paragraph
(`usercopy.rs:122-143`) still calls the arch fastpath "the
documented exception … stays open until its owning wave
restructures" — sec19 landed that restructure; the sec19 audit
already flags this follow-up for the integrator. Not a behaviour
finding.

## (2) ESP pin — independent registry rebuild — PASS

Rebuilt exactly one payload (`registry`) from the main checkout
path `/home/leonardo/veridian-os` (HEAD `320fff5a0`, clean tree) in
the shared target, using the canonical recipe
(`docs/validation/reproducible-esp-lane9w10.md` §2): `export
RUSTFLAGS="-C link-arg=-Tagent.ld -C link-arg=--entry=_start -C
link-arg=-z -C link-arg=max-page-size=4096 -C
relocation-model=static -C code-model=small -C link-arg=-static
-C link-arg=--no-dynamic-linker"`, `CARGO_BUILD_JOBS=3`,
`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`, then
`cargo clean -p registry --target x86_64-unknown-none` (removed 17
files, 8.9 MiB) and `cargo build -p registry --target
x86_64-unknown-none` (recompiled `libveridian` + `registry`).

Result: SHA-256
`4b0e95e1df5653d343a8b81b29e0e3c3a712af53aa89f05fe05f5dd7939ac8ca`,
4,491,552 bytes — byte-identical to the wave-21 pin line
`payload.registry.elf=4b0e95e1…` in `tools/esp-sha256.pin`
(archive `sha256=fbf0f048…`, `bytes=15677440`). The pre-rebuild
shared-target artifact already hashed identically; the clean
rebuild reproduces it, so the pin is not a stale-artifact phantom.
Build-path caveat honoured: built from the exact
`/home/leonardo/veridian-os` directory (rustc ELFs embed source
paths; no cross-path claim). Only `registry` was rebuilt, per
assignment; the llm/vision payload pins were not independently
rebuilt here. Pin literals are also pinned by
`lane8_wave21_esp_registry_pin_pin`.

## (3) fs_mock `PathTooLong` — construction + rename recount — PASS

Recounted every `MockFsNode` construction route in
`crates/veridian-vfs-core/src/fs_mock.rs`: `make_root` (1 call
site, constant `/` name, `name_len=1`), `make_dir` (production
site `create_dir` :481 + 1 unit test), `make_file` (`create_file`
:509 + 2 unit tests), and exactly two `nodes[…]=Some(node)` stores
(:483/:522; the only other assignments store `None`). `Default`
yields empty names. Both constructors refuse
`name.len() > VFS_MOCK_MAX_NAME_LEN` (64) with
`VfsError::PathTooLong` before an exact copy; no
`.min(VFS_MOCK_MAX_NAME_LEN)` remains in the file (count 0).
Rename: `find_parent_and_name(new_path)` refuses a >64 final
component (`PathTooLong`, :966) before `check_dir_has_room`,
child removal, or the exact name copy (:872) — a refused rename
mutates nothing. Remaining `copy_len`/`.min` sites are not name
routes: the file-data cap copy (:516), the dirent copy (:622,
bounded by `VFS_DIRENT_NAME_MAX = 64`, `ipc.rs:435`, entry
`name_len` preserved whole), and `path.rs:225` parent-path copy
(components of a parsed `NormalizedPath` are ≤255 by the parse
reject at `path.rs:448`, so the `.min` is a no-op there).
Behaviour confirmed by the crate's own tests (run filtered):
5/5 `65char` tests pass (create file/dir refuse typed with no
node and no 64-byte alias, rename refusal unchanged, constructor
refusal) and the exactly-64 whole-name test passes. Pinned by
`lane8_wave21_fs_mock_name_refusal_recount_pin`.

## (4) Layout chain pattern vs literal — PASS

Literal: `vmx.rs:1716` is the `[HYP-LINUX] layout` format string
(markers cite `vmx.rs:1716` verified against the file line).
GPA chain re-derived from `linux_boot.rs` constants and pinned:
RSDP `0xE0000`, RSDT +48, FADT +48, MADT +224, XSDT +64, DSDT +64
= `0xE01C0`. Independent Python probe (`/tmp` scratch, importing
the production `BOOT_STEP_PATTERNS`): constructed the exact
vmx-produced shape (`{:#x}` = `0x`+lowercase hex, `0`→`0x0`;
`{:?}` of `Option<u64>` = `None`/`Some(<decimal>)`; `{}` lengths
decimal) with the constant GPAs — 12/12 cases as expected: full
None/Some arms and trailing tab match; pre-wave-21 fadt-ending,
pre-wave-17 rsdt-only, missing-madt, missing-dsdt, reordered
xsdt/madt, extra trailing field, and prefixed lines all reject.
The pattern also accepts uppercase hex, which `{:#x}` never
produces — over-permissive but advisory-only and harmless. Full
python suite: `tools/test_serial_log_markers.py` 33/33 OK.
Pinned by `lane8_wave21_layout_chain_literal_and_gpa_pin`
(literal at line 1716, ordered suffix chain, GPA arithmetic,
markers cite + one pattern piece per new suffix).

## Gates run (all from `/tmp` via `--manifest-path`, `CARGO_BUILD_JOBS=3`, `CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`, `RUST_MIN_STACK=67108864`)

- `cargo test … lane8_wave21` — 6/6 pass (new pins).
- `cargo test … lane8_` — 212/212 pass.
- `cargo test … abi_gates` — 3/3 pass.
- `cargo test -p veridian-vfs-proto 65char` — 5/5; `exactly_64` — 1/1.
- `python3 tools/test_serial_log_markers.py` — 33/33 OK; layout
  probe 12/12 as expected.

## Scope limits

- Item (1) is source inspection plus host pins; no SMP race or
  boot validation was run (QEMU absent). Sec12 step 7 boot
  validation (both REPLY_RECV arms, SYS_CALL handoff, funnel race
  against the fastpath copy) remains owed by the owning lane.
- The (1a) Err arm's practical unreachability rests on the
  syscall-entry state/active invariants re-read here; if those
  invariants ever weaken, the arm becomes a certain hang (with or
  without EDIT). The fix direction in (1a) removes the question.
- ESP: only `registry` independently rebuilt (per assignment);
  archive-level `--check-pin` over a full stage was not rerun.
- No production code was changed in this wave (tests/docs only);
  the (1a) fix belongs to Lane 7 / the integrator.

