# Lane 8 Wave-13 verification — integrated tip `e197965ca`

Fresh verification (this lane changed no Wave-13 production code):
test-only additions plus this report, on branch
`orch2/lane8-verify13` from `e197965ca` in worktree
`/home/leonardo/wt/lane8w3`. Worktree was clean at start
(`orch2/lane8-verify12` at `c5e230485`, checked out to the new
branch from `e197965ca`). No QEMU run (QEMU absent and not
installed); no BOOTED or INTERACTIVELY-VALIDATED claim anywhere
in this report — the strongest claim made is TESTED (host).
All host gate commands ran from `/tmp` with `CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target` (shared
target) via `--manifest-path`; the r01a-host runs also used
`RUST_MIN_STACK=67108864`. The kernel check ran from the
worktree root. `init` was not touched, so no init link ran.

Scope: the Wave-13 range `cb3f1bc83..e197965ca` (29 files),
read directly per item below. New machine pins live in
`kernel/tests/r01a-host/src/lane8_wave13_pins.rs` (21 tests),
registered in `kernel/tests/r01a-host/src/lib.rs`.

## Verdicts

| Item | Verdict |
|---|---|
| (1) START delivery | **APPROVE** |
| (2) Mock cap lift coherence | **APPROVE** |
| (3) copy_from peer + CONFIGURE migration | **APPROVE** |
| (4) sec11 wraps + print-free validator | **APPROVE** (arch fastpath remains documented OPEN) |
| (5) Runtime R12 fix + libveridian wrapper | **APPROVE** (closes the wave-12 item-1 REQUEST-CHANGES) |
| (6) Cmdline STOP honesty | **APPROVE** |
| (7) Bridge ordering + detach matrix | **APPROVE** |

No production defect was found in any item and no production
edit was made. Test-only defects in this lane's own pins were
found on first runs and fixed test-only (a non-exhaustive tally
match, a doc window that ran into the following fn's docs, and
a size-bound scan that was not scoped to the mock size test);
final rerun 21/21 pass. One already-documented residual stands
(item 4, arch fastpath) and one modeled design decision is
recorded by the production code itself (item 7 ordering); both
are stated in their sections, neither is a Wave-13 regression.

## (1) START delivery — APPROVE

`start_thread_identity` calls the funnel as its first step
(`kernel/src/sched/scheduler.rs:3336`,
`deliver_arg_block_at_start(thread_idx, generation)?;` before
the legacy start loop), so a delivery refusal refuses START
before any state transition.

Funnel order (`scheduler.rs:3417`, pinned by
`lane8_wave13_start_order_edit_thread_copy_clear_pin`): the
probe admits only generation-matching, non-dying,
configured (`rip != 0`), `ThreadState::Inactive` threads with
`arg_block_len > 0`; every other shape returns `Ok(())` before
admission, EDIT, or user memory are touched, so the caller's
legacy checks produce their exact errors and a Suspended
(already-started) thread never re-delivers. Admission
(`vspace_thread_admission_begin`) precedes
`with_page_table_edit_locked`, which precedes the target
THREAD lock — the EDIT-before-THREAD order — and the second
guard re-checks dying/rip/Inactive/VSpace/length under that
hold, refusing `"thread changed while starting"` on any drift.
The layout (`spawn::arg_delivery_layout`,
`kernel/src/sched/spawn.rs:455`) and the stored-plan copy
(`copy_to_user_in_vspace(...).map_err(...)?`) precede every
rewrite: copy success precedes the len clear, and any failure
leaves the frame and stored block untouched.

Frame rewrite fields (pinned by
`lane8_wave13_start_frame_rewrite_fields_pin`):
`switch_ctx = Context::new_user_thread(kernel_stack_top, rip,
new_rsp, block_ptr, len)`, then `tcb.context.rsp = new_rsp`,
`rdi = block_ptr`, `rsi = len`, `arg_block = [0; MAX_ARG_BLOCK]`,
`arg_block_len = 0` — the same (ptr, len) pair in RDI/RSI the
boot doors pass.

Layout geometry is behavioral through the mounted production
fn (`lane8_wave13_start_layout_geometry_and_refusals_pin`): for
lens 1/16/17/255/256 under a valid top the block sits
immediately below the top (gap < 16, base 16-aligned,
`new_rsp == block_ptr`, oracle `align_down(top - len)`), and
zero/over-limit length, zero top, underflow, aligned-zero
base, above-canonical and kernel-half tops all refuse `None`.
Zero-length is `None` by construction, matching the probe's
untouched `Ok(())` path. TESTED only: the copy itself needs a
live VSpace and was not executed on this host lane.

## (2) Mock cap lift coherence — APPROVE

Alias chain, pinned source-and-value by
`lane8_wave13_mock_cap_alias_chain_values_pin`:
`VFS_MOCK_MAX_FILE_SIZE` aliases
`crate::memory::VFS_MAX_MOCK_REGION_SIZE`
(`crates/veridian-vfs-core/src/fs_mock.rs:54`), which is
literally `4096` (`memory.rs:36`); `WIRE_DATA_MAX_LEN` aliases
the same region cap (`wire_transport.rs:146`) with encoded
form `WIRE_DATA_BUF_BYTES = 8256` (`:150`). Mounted values
agree (4096/4096/4096/8256).

No consumer pins below 4096
(`lane8_wave13_mock_cap_no_consumer_below_4096_pin`): the mock
holds no `= 256` definition and no `.min(256)` clamp; create
copies clamp to the const, the wire readback clamps to the
const and sizes its temp by it, the D1 doc states the bound
symbolically, and the mock size bound in `server.rs` moved to
`40 * 1024` with the 8 × 4096 pool. (The unrelated
`WIRE_REPLY_MAX_PAYLOAD = 256` reply cap and
`VFS_MAX_OPEN_FILES = 256` are not file-size consumers and are
correctly untouched.)

Behavior, through the mounted mock: 257/300/1000/4096-byte
files round-trip byte-identically
(`lane8_wave13_mock_cap_roundtrip_past_old_bound_pin`), and
oversize refuses typed with nothing consumed
(`lane8_wave13_mock_cap_oversize_typed_no_slot_pin`): in
`write_data` the cap check (`fs_mock.rs:647`) precedes
`alloc_data_slot`, a 4097-byte write to an empty file leaves
`data_idx` at the no-slot sentinel with size 0, a crossing
write on a full 4096-byte file leaves it byte-identical, and
`create_file` refuses an oversize initial payload with
`VfsError::FileTooLarge` — never truncated.

## (3) copy_from peer + CONFIGURE migration — APPROVE

The CONFIGURE arm (`kernel/src/syscall/mod.rs:1754`) contains
no active-space `copy_from_user(` call at all (pinned by
`lane8_wave13_configure_no_active_copy_from_pin`): the copy-in
runs through the stored-plan peer
`copy_from_user_in_vspace(caller_vspace, frame.r9,
&mut arg_block[..arg_block_len])` (`mod.rs:1968`), reading the
caller's own VSpace (`tcb.vspace_root` read inside the guard)
at the exact gated length.

EDIT scope (`lane8_wave13_configure_edit_scope_captured_errors_pin`):
`with_page_table_edit_locked` (`mod.rs:1960`) opens first,
then `with_tcb_mut(caller_idx, ...)` (the source-owner THREAD
lock), then the peer copy; the error is captured into
`copy_err` and the thread-found/no-VSpace outcomes into flags.
The entire EDIT span contains no `serial_println!`; the
not-found, no-VSpace and copy-error log lines all sit after
both guards drop. Scope is exactly the `with_tcb_mut` section,
mirroring the SYS_CALL wrapper shape (sec7 fix (a)).

The peer itself (`kernel/src/mm/usercopy.rs:566`, pinned by
`lane8_wave13_copy_from_in_vspace_two_pass_pin`) keeps the
copy-to pass discipline in reverse: `validate_user_bounds`,
freeze via `build_vspace_plan`, re-validate via
`validate_vspace_plan`, then the verbatim chunk loop with
roles swapped (`dst_direct` as source, `src_offset` into the
kernel destination). A validation fault leaves the kernel
destination untouched (all-or-nothing), as documented there.

## (4) sec11 wraps — APPROVE (fastpath OPEN documented)

Exactly six `Lane 7 sec11:` sites exist in `mod.rs` (comments
at 527, 668, 2658, 3969, 4140, 4251), and each heads a
`let copy_result = with_page_table_edit_locked(|| {
write_recv_output/write_fault_snapshot_output(...) });` with
the result matched and logged only after the guard closes
(pinned site-by-site by
`lane8_wave13_sec11_six_edit_wrapped_sites_pin`): two SYS_RECV
copyouts, the fault-snapshot output, and three SYS_REPLY_RECV
copyouts (the two sender-tid sites complete their lookup
before the wrap). No serial output runs inside any wrap. The
two pre-existing peer-copy wraps in_vspace (proc9, at
`mod.rs:3430`/`:3813`) are separate and unchanged in shape.

Validator print-free (pinned by
`lane8_wave13_sec11_validator_print_free_pin`):
`grep serial_println` over the `validate_user_window` body
(`usercopy.rs:611`) is **0** — and over the whole
`usercopy.rs` file is also 0. The removed debug print's fault
path now carries the quiet-validator comment, and the typed
split (unmapped head `Unmapped` vs tail `BufferOverrun`) is
unchanged, so the walk is safe to run under EDIT.

Residual, honestly OPEN (pinned by
`lane8_wave13_sec11_arch_fastpath_open_documented_pin`): the
arch fastpath site (`kernel/src/arch/x86_64/syscall.rs:569`,
`let _ = crate::syscall::write_recv_output(tx_out_ptr, ...)`)
still copies holding `THREADS[current]`/`THREADS[peer]` with
no EDIT wrap, and `copy_to_user`'s doc (`usercopy.rs:138`)
states it "stays open until its owning wave restructures
`try_fastpath_lookup` to take EDIT before
`THREADS[current]`" (an internal EDIT take would invert
against the shootdown sweep). This is the documented sec10
posture, not a Wave-13 omission: Wave-13 wrapped every site
that could be wrapped without restructuring. TESTED only;
no boot exercised either path.

## (5) Runtime R12 fix + libveridian wrapper — APPROVE

This closes the wave-12 item-1 REQUEST-CHANGES. The init
payload's wrapper (`init/src/runtime.rs:529`, pinned by
`lane8_wave13_runtime_r12_syscall7_zero_pair_pin`) now
re-exports `syscall7` from libveridian and issues
`SYS_TCB_CONFIGURE` through `syscall7(..., 0, 0)` — the exact
legacy zero pair in arg6/arg7 position — and never through
the R12-less `syscall(`. The libveridian side (pinned by
`lane8_wave13_libveridian_wrapper_zero_pair_asymmetry_pin`):
plain `tcb_configure` delegates with literal `0, 0`
(`libveridian/src/syscalls.rs:284`), `tcb_configure_with_args`
(:300) forwards `(arg_ptr, arg_len)` in order through
`syscall7` (:30), which binds `inout("r9") arg6` /
`inout("r12") arg7`; `syscall()` still binds only
`inout("r9") 0u64` with no R12 operand — the asymmetry that
was the defect class. Kernel side unchanged and re-pinned:
entry pushes user R12 verbatim (`"push r12"`) and the
CONFIGURE guard reads the `(r9, r12)` pair, so a true 0/0
from every init/libveridian CONFIGURE caller is now exact,
not dependent on live register residue.

## (6) Cmdline STOP honesty — APPROVE

Re-derived independently from the raw repo payload bytes
(pinned by `lane8_wave13_cmdline_repo_payload_ptr0_size_fallback_pin`
with literal offsets, not the production constants):
`cmd_line_ptr` word at 0x228 is **0**, `cmdline_size` word at
0x238 is **2047**, protocol is 0x020f. Production offsets
agree (`BZ_CMD_LINE_PTR_OFF = 0x0228`,
`BZ_CMDLINE_SIZE_OFF = 0x0238`,
`kernel/src/arch/x86_64/linux_boot.rs:42-43`; fields parsed at
`:257`/`:264`). 2047 is the `COMMAND_LINE_SIZE - 1` capacity,
not a string in the file: `cmd_line_ptr` is a load-time
physical address naming nothing in the image, and
`payload_offset` names the gzip kernel. So the repo payload
carries no cmdline bytes, `linux_payload_cmdline` (:703)
returns `Ok(None)`, and selection
(`linux_guest_cmdline(linux_payload_cmdline(&header)?,
LINUX_CMDLINE)?` at `vmx.rs:1586`) lands on the fixed fallback
— operative and byte-unchanged for this payload.

Protocol gating and refusals (pinned by
`lane8_wave13_cmdline_protocol_gating_typed_refusals_pin`
through mutated mock images): `cmdline_size` reads only from
protocol 2.06 (0 below it), `cmd_line_ptr` reads at both
2.05 and 2.06, a 2.06+ header cut inside the size field
refuses typed `InvalidBzImage("header too small")`, and any
nonzero `cmd_line_ptr` (1, 0x98000, u32::MAX) refuses typed
`"payload cmd_line_ptr is not a file offset"` — never
dereferenced against the image. Selection behavior (pinned by
`lane8_wave13_cmdline_selection_helper_window_pin`): present
valid bytes win; empty/lone-NUL count as absent; unterminated,
interior-NUL, >4096-including-NUL and non-UTF-8 present
strings refuse typed, never silently falling back; exactly
4096 including NUL admits. Behavior is unchanged for every
payload this loader accepts today (ptr == 0 in both the repo
payload and the mock); the one deliberate tightening is that
a hypothetical nonzero-ptr payload now refuses at prepare
time instead of being silently ignored, which is the
fail-closed point of the STOP. VMX loads the selected
`cmdline` variable (`memory.load_at_gpa(LINUX_CMDLINE_GPA,
cmdline)?`), no longer the constant directly — verified by
source pin; no boot was run.

## (7) Bridge ordering + detach matrix — APPROVE

Behavioral, through the mounted production
`shared/src/vb_decide.rs::dispatch` (pinned by
`lane8_wave13_bridge_attach_ordering_detach_matrix_pin`):
in fresh Ready both `Attach` and `AttachAck` refuse
`VbDispatchError::BadState { code: VB_ERR_BAD_STATE }` (5,
from `vbridge_contract`) with state, flags and both
outstanding tables (a FuncReq id and a Ping) untouched; either
`Export` or `ExportAck` satisfies the gate for the same kind.
`Detach`/`DetachAck` clear `attached` only — `exported` and
`tagged` stand (there is no un-export op; detach names an
`fh`) — so a re-`Attach` is legal without a new `Export`,
the func table is untouched, and a detach with nothing
attached is an accepted idempotent clear that fabricates no
export (the gate still refuses afterwards).

Matrix tally (pinned by
`lane8_wave13_bridge_fresh_ready_tally_matrix_pin`): over all
14 `VbDispatchOp::ALL` ops on a fresh Ready session — 9
Accepted, 1 ByeAccepted, 2 ready-BadState (exactly
Attach/AttachAck), 2 UnknownRequest (FuncResp/Pong) — the
Attach pair moving from accepted to bad-state is the whole
Wave-13 delta, and each fresh refusal sets no flag. Source
shape is also pinned
(`lane8_wave13_bridge_gate_source_shape_pin`): the attach arm
(`vb_decide.rs:1339`) reads `session.sub_state.exported`
before setting `attached = true`, else refuses BadState; the
detach arm (:1354) sets `attached = false` and nothing else.

Recorded design decision (production docs state it, not a
hidden assumption): the contract implies the order only
through the payload dependency (`ATTACH` names the
`export_id` only `EXPORT_ACK` mints; no sentence says
"EXPORT before ATTACH"), so the enforced sequence is the
minimal order the payloads allow, modeled at skeleton level.
Still not modeled, unchanged by this wave: the §6
FUNC_REQ-before-ATTACH_ACK gate, direction, and handle/export
*values*. The shipped `r_l5_bridge` §15 pin and the
`vb_decide` in-file matrix were updated by Wave-13 itself and
agree with the tallies above.

## Gates (exact commands, observed results)

All commands from `/tmp`, `CARGO_BUILD_JOBS=3`,
`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`,
`--manifest-path` into this worktree; r01a-host runs also used
`RUST_MIN_STACK=67108864`. Filtered r01a only (Lane 9 owns the
full matrix); no QEMU, no init link (init untouched).

- `cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml --lib -- lane8_wave13`
  — **21 passed, 0 failed** (first run 19/21 with one compile
  error fixed before it: a non-exhaustive tally match; the
  two failures were test-only pin defects — an unscoped
  doc-window assertion and an unscoped `32 * 1024` scan —
  both fixed test-only; final rerun 21/21).
- `cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml --lib -- lane8_`
  — **133 passed, 0 failed** (1547 filtered out).
- `cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml --lib -- abi_gates`
  — **3 passed, 0 failed** (1677 filtered out).
- `cargo check -p veridian-kernel --target x86_64-unknown-none`
  (from the worktree root) — **rc 0**, `Finished dev profile`
  (503 pre-existing warnings).

Collected-count deltas, measured (not assumed): before this
lane's pins, `-- lane8_wave13 -- --list` collected **0**, `-- lane8_ -- --list`
collected **112**, `-- abi_gates -- --list` collected **3**,
and the lib total was 1659 (= the ENV baseline 1640 passed +
19 ignored). After: lane8_wave13 **21** (0 + 21), lane8_
**133** (112 + 21, all passing in the union run), abi_gates
**3** (unchanged), lib total **1680** (1659 + 21; 1680 =
21 + 1659 filtered in the wave13 run, and = 133 + 1547 in the
union run, cross-checked). No shared-target residue was
encountered; no `cargo clean` was needed.

