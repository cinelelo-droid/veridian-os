# Lane 8 Wave-11 verification — integrated tip `4315da3a5`

Fresh verification (this lane changed no Wave-11 production code):
test-only additions plus this report, on branch
`orch2/lane8-verify11` from `4315da3a5` in worktree
`/home/leonardo/wt/lane8w3`. Worktree was clean at start
(`orch2/lane8-verify10` at `0f49b14ac`, checked out to the new
branch from `4315da3a5`). No QEMU run (QEMU absent); no BOOTED or
INTERACTIVELY-VALIDATED claim anywhere in this report. All host
gate commands ran from `/tmp` with `CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target` (shared target)
via `--manifest-path`; the r01a-host runs also used
`RUST_MIN_STACK=67108864`. The kernel build ran from the worktree
root (rustflags discovery).

Scope: the four Wave-11 changes named in the lane task over base
`57765c2ca` — Lane 7 usercopy EDIT hold at both copy sites (commit
`bc6de5eba`, merge `aed6c2015`), Lane 1 full-stack host D1 scenario
+ `fs_mock` readdir hole fix (commit `3630726ad`, merge
`2e6c162ff`), Lane 4 initramfs GPA placement (commit `8ae1d9eee`,
merge `3a4f36286`), and Lane 5 VB1 FUNC correlation pairing
(commit `ab7596448`, merge `a9213c960`). New machine pins live in
`kernel/tests/r01a-host/src/lane8_wave11_pins.rs` (12 tests),
registered in `kernel/tests/r01a-host/src/lib.rs`.

## Verdicts

| Item | Verdict |
|---|---|
| (1) Usercopy EDIT hold, both sites (sec9) | **APPROVE** |
| (2) Full-stack D1 scenario + fs_mock hole fix (shell9) | **APPROVE** |
| (3) Initramfs GPA past kernel span (linuxboot10) | **APPROVE** |
| (4) FUNC correlation pairing (bridge10) | **APPROVE** |

No production defect found in any target; no production edits made.
Three test-only defects in this lane's own pins were found on first
run and fixed (byte-slice array typing, a missing `&` on the mock
image, and `///` doc markers splitting a multi-line phrase);
production code was not touched. Rerun: 12/12 pass.

## (1) Usercopy EDIT hold — APPROVE

Both production call sites of the in-vspace copy now wrap the peer
`with_tcb_mut` section in `with_page_table_edit_locked`, taken
before the peer THREADS lock (EDIT -> THREADS): the `SYS_CALL`
site at `kernel/src/syscall/mod.rs:3306-3366` (`with_tcb_mut(rx_idx`
at `:3307`, `write_recv_output_to_vspace` at `:3325`, guard close
at `:3366`) and the `SYS_REPLY_RECV` site at
`kernel/src/syscall/mod.rs:3689-3747` (`with_tcb_mut(tx_idx` at
`:3690`, copy at `:3707`, guard close at `:3747`). These are the
only two `write_recv_output_to_vspace(` calls and the only two
EDIT takes in `syscall/mod.rs` (count-pinned). The remaining
`SYS_REPLY_RECV` copy paths (`mod.rs:4010`, `:4115`) use the
active-space `write_recv_output`, a different copy class whose
validate-then-copy residual the doc explicitly does not claim to
close; they are not peer-vspace copies.

No serial logging runs under EDIT. At both sites the copy error is
captured into `copy_err` inside the span (`mod.rs:3333`, `:3715`)
and the no-VSpace outcome into `no_vspace` (`:3336`, `:3718`);
the `serial_println!` calls sit after the guard closes
(`:3367-3376`, `:3748-3757`). The shipped Lane 7 pin only checked
the window before the copy; the new pin checks
EDIT -> THREADS -> copy -> capture -> guard-drop -> serial and
asserts zero `serial_println` between EDIT acquisition and the
guard close at both sites. Frame writes and Ready publication are
unchanged and still unconditional after a failed copy, as before.

The copy core takes no lock (`kernel/src/mm/usercopy.rs:457-500`:
no `.lock()`, no serial, no EDIT re-take) and the helper leg builds
the output lock-free (`kernel/src/syscall/helpers.rs:331-360`,
core call at `:359`). `PageTableManager::new_for_process` and
`translate` are lock-free walks (`kernel/src/mm/vmm.rs:264`,
`:586`), so holding EDIT across them cannot re-enter the
non-re-entrant lock. The funnel editors take the same lock
directly (`map_page` `vmm.rs:506`, `unmap_page` `vmm.rs:566`; the
accessor at `vmm.rs:229-232` is the third and only other take), so
no funnel mutation can land between pass 2a and pass 2b. The
order matches the shootdown sweep edge: `mark_inactive_threads_stale`
takes THREADS slots under the funnel's EDIT hold
(`kernel/src/mm/tlb.rs:390`, `:493-502`), and taking EDIT while
holding THREADS would close the AB-BA cycle — the sites do not.

All-or-nothing is preserved inside the single EDIT span:
`validate_vspace_plan` (`usercopy.rs:485`) precedes the frozen-plan
execution loop (`:489-497`) in the same function body, with no
write before re-validation. The new behavioral pin injects a
remap/unmap between plan build and re-validation (second chunk:
`BufferOverrun`, destination untouched) and executes the stable
plan byte-exactly; the shipped Wave-9/10 plan tests pass in the
targeted filter below.

The residual doc is truthful. The old accepted-window text
("exact window", "Documented residual", "No sound mitigation",
"Until then this window is accepted") is gone from
`usercopy.rs` (grep-verified, pinned). The replacement
(`usercopy.rs:425-456`) claims only closure for the funnel-editor
class, keeps peer mutation/destruction/reuse excluded by the
THREADS hold, and scopes bypass editors to the sec7 audit
(`docs/validation/2026-12-09-page-table-edit-lock-audit.md:116-118`:
`map_page_no_flush` writers map direct-map kernel VAs only;
`destroy_vspace` is excluded by claim/quiescence and blocks on the
copier's THREADS slot). The MUST-hold-EDIT-before-THREADS
precondition is stated at `usercopy.rs:448-456`.

Pinned by `lane8_wave11_usercopy_edit_span_both_sites_pin`,
`lane8_wave11_usercopy_core_takes_no_lock_pin`,
`lane8_wave11_usercopy_residual_doc_truthful_pin`, and
`lane8_wave11_usercopy_all_or_nothing_between_passes_pin`.

## (2) Full-stack scenario + fs_mock hole fix — APPROVE

The scenario (`crates/veridian-vfs-core/src/wire_transport.rs:3604-3893`,
`wire_full_stack_d1_image_scenario`) composes
`VfsClient -> WireLoopbackTransport -> InProcessVfsTransport ->
VfsServer` seeded from a synthetic D1 image, a direct
`BlockVfsTransport` stack over the same sectors, persistence by
serializing the final server state to a fresh image and reopening
through both stacks, and a hostile data-plane leg. It is
non-vacuous: beyond the wire == direct record equality
(`wire_transport.rs:3630-3633`), the wire records are pinned to
expected bytes — seeded hello at full/mid/tail windows, the
200-byte pattern and its `/PATCHPATCHPATCH` patch, `size: 200`,
readdir counts 3 then 2, `NotFound` for both gone files, and
`fd_count_end=0` (`:3634-3679`); the block leg pins exact
stat/read windows, `ReadOnly` for every mutating op, and the
exact `(hello, data.txt)` listing (`:3680-3775`); the persistence
leg pins the snapshot `[(hello, E2E_HELLO), (renamed, patched)]`
and reopens byte-exact through block and wire stacks
(`:3777-3837`). Seed payloads are literal constants
(`E2E_HELLO`/`E2E_DATA`, `wire_transport.rs:3341-3342`), so a
scenario that merely compared two stacks to each other would fail
these assertions.

The hostile leg refuses before dispatch. The one-shot
`WireDataFault::CorruptDataByte` is injected at
`wire_transport.rs:3861-3866`; the write returns
`Err(VfsError::InvalidInput)` (`:3867-3870`), and size (200),
offset (`seek Cur` = 200), and bytes (`patched_expected`) are
asserted unchanged (`:3871-3878`), after which a clean append
lands in full (`:3880-3892`). In production the refusal precedes
dispatch by construction: `send_write` round-trips the payload
and returns `err_write` on decode failure at `:1685-1687`, before
the inner dispatch at `:1697` (`data_round_trip` itself refuses on
checksum mismatch at `:885-894`).

The `fs_mock` hole fix is minimal and correct.
`InMemoryMockFs::read_dir_entry` (`crates/veridian-vfs-core/src/fs_mock.rs:552-592`)
previously indexed `children` by slot; unlink/rmdir clear a slot
and decrement `children_len` (`remove_child`, `fs_mock.rs:937-945`),
so a hole surfaced as `NotFound` mid-enumeration. The fix counts
present children and returns the `index`-th present entry
(`:564-580`), with EOF still `None` via the `children_len` guard
(`:561-563`); `add_child` already reuses the first hole
(`:877-887`), and `find_child` already skips holes. The diff is
the read_dir_entry body only (18 lines). Regression coverage is
twofold: the scenario's post-unlink readdir (`readdir2_count=2`
after unlinking `data.txt`, `:3655-3678`) and the new lane pin,
which drives the production mock directly — unlinking the first,
middle, and last child in turn enumerates exactly the survivors
with `None` at EOF, never an error.

Pinned by `lane8_wave11_fs_mock_readdir_hole_counts_present_children_pin`
(behavioral, production `InMemoryMockFs`) and
`lane8_wave11_full_stack_scenario_nonvacuous_hostile_pin`
(source order + expected-byte needles + pre-dispatch refusal).
The scenario itself passes in the vfs-core suite below.

## (3) Initramfs GPA placement — APPROVE

Placement is single-sourced in `linux_guest_initramfs_load_gpa`
(`kernel/src/arch/x86_64/linux_boot.rs:495-527`):
`gpa = max(LINUX_GUEST_INITRAMFS_GPA, align_up(kernel_gpa + span,
LINUX_GUEST_INITRAMFS_ALIGN))`, with the floor preserved at
`0x0400_0000` (`linux_boot.rs:906`, `max` at `:515`) and the span
shared with the kernel load check via `linux_guest_kernel_span`
(`:464-469`): `span = max(protected_mode_size, init_size)`, so a
zero `init_size` falls back to the loaded bytes. Both span legs
are pinned independently in the new lane test (protected leg to
`0x0420_0000`, init_size leg to `0x0510_0000` from a kernel on the
old base), plus the exactly-aligned end (no rounding up) and
one-byte-past rounding to the next 1 MiB boundary, and an end
just under the floor aligning onto it. `LINUX_GUEST_INITRAMFS_ALIGN`
is 1 MiB (`linux_boot.rs:910`).

The RAM-end boundary is exact. The sole typed refusal is
`end > LINUX_GUEST_RAM_END` (`linux_boot.rs:521-525`, end =
`LINUX_GUEST_RAM_END` = 128 MiB at `:916`): an initramfs ending
exactly at RAM end fits at both the floor and a relocated GPA,
one byte more refuses `InvalidLinuxPayload`, and empty input,
kernel-GPA overflow, and align-up overflow all refuse typed
without wrapping (checked arithmetic at `:503-520`). The kernel
load check uses the same span and bound (`:434-442`).

The chosen GPA is threaded end to end. Guest preparation computes
it once (`kernel/src/arch/x86_64/vmx.rs:1583-1588`, shared by the
SVM path through `build_prepared_linux_guest`), the layout check
validates the initramfs range at the chosen GPA against the
genuinely fixed ranges (`vmx.rs:1444-1448`), the load uses it
(`vmx.rs:1601-1606`; no `load_at_gpa(LINUX_INITRAMFS_GPA` remains),
the layout struct carries it (`vmx.rs:1618`), and boot-params
population publishes it as `ramdisk_image`/`ramdisk_size` through
the shared helper (`vmx.rs:1293-1302` ->
`linux_boot.rs:614-627`). Payload validation runs the same fit
before VM-entry (`linux_boot.rs:665-673`), so a relocated kernel
that leaves no room refuses typed in validation and again in
preparation. The new pin drives `populate_linux_boot_params_fields`
with the helper-computed GPA for both the floor and a relocated
kernel and reads the fields back at `BZ_RAMDISK_IMAGE_OFF` /
`BZ_RAMDISK_SIZE_OFF`. The vmx-side `LINUX_INITRAMFS_GPA` mirror
(`vmx.rs:281`) is now only the floor mirror; the shipped Lane 4
pin asserts it stays value-equal and that no fixed-base load
remains — noted, not a defect.

Pinned by `lane8_wave11_initramfs_span_max_and_align_pin`,
`lane8_wave11_initramfs_ram_end_boundary_pin`, and
`lane8_wave11_initramfs_boot_params_carry_chosen_gpa_pin`; the
four shipped Lane 4 pins pass in the targeted filter below.

## (4) FUNC correlation — APPROVE

`dispatch` (`shared/src/vb_decide.rs:1087-1167`) checks state
before correlation: `AwaitingHello` and `Closed` refuse
bad-state/terminal-closed and `AwaitingByeAck` refuses bad-state
for every op including BYE_ACK handling (`:1091-1098`,
`:1154-1165`), so a reserved or duplicate FUNC id outside `Ready`
never reaches the correlation codes. Inside `Ready` the `FuncReq`
precedence is reserved-tag, then duplicate-id, then table-full
(`:1115-1136`): `VB_TAG_NONE` (0) refuses `InvalidRequestId`, an
outstanding id refuses `DuplicateRequest`, and only a fresh id on
a full table refuses `InflightFull`. The new pin fills the table
to the cap (8) and asserts exactly that precedence on a full
table — reserved and duplicate still refuse as themselves, not as
full.

No-match responses refuse `UnknownRequest`: a `FuncResp` whose id
matches no outstanding entry (never recorded, already completed,
or the reserved tag, which `VbFuncCorrelation` can never hold)
refuses at `vb_decide.rs:1137-1150`; a matching response completes
the entry, frees the slot, and carries the id on
`FuncRespCompleted`. The cap never evicts: `insert` takes the
first empty slot and `dispatch` refuses at
`len >= VB_FUNC_OUTSTANDING_CAP` (`vb_decide.rs:415`, `:1126-1131`)
without touching existing entries — pinned by asserting all eight
entries survive every refusal on a full table, the refused id is
not outstanding, and a freed slot is reusable. The cap of 8 is
deliberately stricter than the contract sender ceiling
`VB_MAX_INFLIGHT = 64` (`shared/src/vbridge_contract.rs:183`),
fail-closed rather than evicting.

`BYE` clears the table as it leaves `Ready` (`vb_decide.rs:1101-1106`,
into `AwaitingByeAck`); `BYE_ACK` clears again into `Closed`
(`:1154-1160`), and `close()` clears from any state. Outside
`Ready` the held table is always `EMPTY` — pinned for pre-HELLO,
awaiting-confirm, closed, and close-from-Ready, including that a
pre-HELLO refusal records nothing and still admits a later HELLO.

Codes match the contract constants literally:
`VB_ERR_REQ_UNKNOWN = 9` (`vbridge_contract.rs:211`),
`VB_ERR_BAD_STATE = 5` (`:203`, tag-reuse and reserved cases),
`VB_ERR_INFLIGHT_FULL = 10` (`:213`), `VB_TAG_NONE = 0` (`:186`).
The pins assert the literal values against the mounted contract
constants and the codes carried on each dispatch refusal, so a
drift in either the contract or the dispatch mapping fails here.

Pinned by `lane8_wave11_func_contract_codes_literal_pin`,
`lane8_wave11_func_precedence_reserved_duplicate_full_pin`, and
`lane8_wave11_func_bye_close_clear_state_first_pin`; the shipped
Lane 5 correlation test passes in the targeted filter below.

## Gates (exact commands, observed results)

All commands from `/tmp`, `CARGO_BUILD_JOBS=3`,
`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`,
`--manifest-path` into this worktree; r01a-host runs also used
`RUST_MIN_STACK=67108864`. Filtered r01a only (Lane 9 owns the
full matrix); no QEMU.

- `cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml --lib -- lane8_wave11`
  — **12 passed, 0 failed** (first run 11/12 after two test-only
  compile fixes; one doc-marker pin defect fixed test-only,
  rerun 12/12).
- `cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml --lib -- lane8_`
  — **95 passed, 0 failed** (83 pre-existing lane8 pins + 12 new;
  1522 filtered out).
- Targeted shipped wave-11 tests (`usercopy_`,
  `linux_boot_payload_tests::initramfs`, `::relocated`,
  `vb1_dispatch`) — **47 passed, 0 failed**.
- `cargo test --manifest-path …/crates/veridian-vfs-core/Cargo.toml`
  — **1324 passed, 0 failed**, +1 doctest. The lane ENV stated
  baseline 1318 on `4315da3a5`; observed on this branch's
  unmodified crate code is 1324 (delta +6 vs the stated baseline;
  the `#[test]` attribute count at the tip is exactly 1318 and
  rises by exactly 7 over `57765c2ca` — 4 block sweeps, 2 server
  sweeps, 1 wire scenario — so the observed cargo count is
  authoritative and the delta is a counting-method difference,
  the same phenomenon recorded in the wave-10 report).
- `cargo build -p veridian-kernel --target x86_64-unknown-none`
  (from the worktree root) — **rc 0**, `Finished dev profile`
  (501 pre-existing warnings).

Totals vs baselines: r01a-host collected 1605 at base
(1586 passed / 19 ignored per ENV; filtered runs corroborate
95 + 1522 = 1617 with the 12 new pins; full run not executed per
the filtered-only instruction, expected 1598 passed / 19 ignored).
vfs-core 1324 observed vs 1318 stated (+6, see above), 0 failed.
No shared-target residue was encountered; no `cargo clean` was
needed.
