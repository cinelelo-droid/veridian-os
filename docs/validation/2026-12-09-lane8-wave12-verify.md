# Lane 8 Wave-12 verification — integrated tip `cb3f1bc83`

Fresh verification (this lane changed no Wave-12 production code):
test-only additions plus this report, on branch
`orch2/lane8-verify12` from `cb3f1bc83` in worktree
`/home/leonardo/wt/lane8w3`. Worktree was clean at start
(`orch2/lane8-verify11` at `73b44e9b2`, checked out to the new
branch from `cb3f1bc83`). No QEMU run (QEMU absent); no BOOTED or
INTERACTIVELY-VALIDATED claim anywhere in this report. All host
gate commands ran from `/tmp` with `CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target` (shared target)
via `--manifest-path`; the r01a-host runs also used
`RUST_MIN_STACK=67108864`. The kernel check ran from the worktree
root (rustflags discovery).

Scope: the four Wave-12 changes named in the lane task over base
`4315da3a5` — Lane 3 argv carriage (commit `72cf48954`, merge
`d5b00f8b9`), Lane 1 `D1BlockDriver` composition (commit
`73402806e`, merge `eb776b012`), Lane 2 `CREATE|EXCL` semantics
(commit `31fe52b39`, merge `519af6f85`), and Lane 4 build-cap
alignment (commit `4d31e7ebd`, merge `19445aefb`), plus the
integration pin update `d12e1acd5`. New machine pins live in
`kernel/tests/r01a-host/src/lane8_wave12_pins.rs` (17 tests),
registered in `kernel/tests/r01a-host/src/lib.rs`.

## Verdicts

| Item | Verdict |
|---|---|
| (1) Argv carriage (proc11) | **REQUEST-CHANGES** |
| (2) D1BlockDriver (shell10) | **APPROVE** |
| (3) EXCL (vfs10) | **APPROVE** |
| (4) Caps alignment (linuxboot11) | **APPROVE** |

Items (2)–(4) have no production defect found and no production
edits were made. Item (1) has one production defect, documented
in its section: the init payload's own CONFIGURE wrapper still
leaves R12 unspecified, so zero-pair legacy is not exact for the
init call sites. Per lane discipline no production edit was made
for it; the required fix is stated there. Test-only defects in
this lane's own pins were found on first runs and fixed (a
closure borrow, ABI-parser comment/name/phrase handling, a
seven-entry D1 fixture that overflowed the sector in the test
builder, a flush-refusal count, and a doc-marker strip);
production code was not touched. Rerun: 17/17 pass.

## (1) Argv carriage — REQUEST-CHANGES

The kernel carriage sequence itself is correct and source-pinned
end to end in the `SYS_TCB_CONFIGURE` arm
(`kernel/src/syscall/mod.rs:1910-2148`): the zero-pair guard
`!(frame.r9 == 0 && frame.r12 == 0)` (`:1910`) with zeroed locals,
then inside the carried block the length gate
`validate_arg_block_len(frame.r12 as usize)` (`:1914`), the
null-ptr refusal `if frame.r9 == 0` (`:1919`), the exact-length
copy-in `copy_from_user(frame.r9, &mut arg_block[..arg_block_len])`
(`:1926-1929`), and full door-form admission
`validate_entry_args_and_caps(entry_point, &arg_block[..], &[tcb_cap], windows)`
(`:1933-1938`) — all before the auto-provision stack allocation
`pmm.allocate(0)` (`:1967`) and before the identity commit
`configure_user_thread_identity_checked` (`:2113`). The TCB store
`tcb.arg_block = arg_block; tcb.arg_block_len = arg_block_len;`
(`:2147-2148`) sits on the commit `Ok(())` branch only, outside
the carried block, so a zero-pair reconfigure stores the zeroed
locals and clears any previously carried block. Oversized and
fruitless pairs refuse before the copy by construction: the
length leg (`kernel/src/sched/spawn.rs:390-399`, `MAX_ARG_BLOCK`
= 256) rejects 0 as `EmptyArgBlock` and >256 as
`ArgBlockTooLarge` before any byte is copied (never
truncate-copied), and a null ptr with an in-range length rejects
next, also before the copy. The behavioral pin drives the
mounted production legs at 0 / 1 / 256 / 257 through both the
length gate and the full door-form.

The libveridian wrapper is fixed correctly:
`libveridian/src/syscalls.rs:284-320` makes plain
`tcb_configure` delegate to `tcb_configure_with_args(..., 0, 0)`,
which issues `syscall7(SYS_TCB_CONFIGURE, ...)` (`:310`), and
`syscall7` binds `inout("r9") arg6` / `inout("r12") arg7`
(`:50-51`). The older `syscall` helper binds only `inout("r9")
0u64` (`:19`) and has no R12 operand at all — precisely the
garbage-R12 asymmetry proc11 set out to close. Callers of the
libveridian wrapper (e.g. `llm_agent/src/main.rs:11-14`) get the
exact legacy zero pair.

**The defect:** the init payload does not use that wrapper. Its
own `tcb_configure` at `init/src/runtime.rs:529-545` still calls
the R12-less `syscall(SYS_TCB_CONFIGURE, ...)` with five
arguments and no explicit pair, and every init call site
resolves to it: `init/src/main.rs:19` has `use runtime::*;`
(17 call sites) and `init/src/loader.rs:1` has
`use crate::runtime::*;` (2 call sites). The kernel syscall
entry pushes user R12 verbatim into the frame
(`kernel/src/arch/x86_64/syscall.rs:82`, `"push r12"`), so the
guard at `mod.rs:1910` reads whatever live value R12 holds: a
nonzero garbage R12 (with R9=0 from `syscall()`) turns a
legacy no-args CONFIGURE into a carried block and refuses it —
`ArgBlockTooLarge` when the garbage exceeds 256, null-ptr when
it lands in 1..=256. This is not merely theoretical in the
shipped init binary: a disassembly scan of the baseline init
ELF (305384 B in the shared target, not rebuilt by this lane)
finds 19 true CONFIGURE syscall sites (nearest preceding
`mov $0x11,%eax`), none of which zeroes R12 in its setup
sequence, and three sites that read live R12 into an argument
register in the same sequence (`0x4008ee: mov %r12,%r10` feeding
the vspace argument of the echo CONFIGURE at `0x4008f6`,
`0x409681`, `0x40e187: mov %r12,%rdi`). At the echo site the
source argument is `echo_vspace` (`init/src/main.rs:1499-1505`,
from `vspace_create()` at `:1382`/`:1587`), a nonzero physical
root — so that CONFIGURE would refuse at runtime on this kernel
where it succeeded before the extension. Compile/link gates
cannot see this; only a boot would, and no boot was run.

Required fix (Lane 3 proc11 follow-up, production — not made
here): make `init/src/runtime.rs::tcb_configure` establish the
pair, e.g. issue `syscall7(SYS_TCB_CONFIGURE, ..., 0, 0)` or
delegate to `libveridian::syscalls::tcb_configure`, and flip
`lane8_wave12_argv_init_runtime_r12_exposure_pin` (which
characterizes the current defective shape) in the same change.
Until then the spawn doc's "exact pre-extension behavior for all
existing callers" (`kernel/src/sched/spawn.rs:57-66`) overclaims
for the init payload even though it holds for the kernel arm,
boot doors, and libveridian callers.

ABI twins and freeze are green: both
`kernel/src/syscall/abi.rs:35-42` and
`shared/src/syscall_abi.rs:54,71-86` document the R9/R12
extension with no renumbering (`SYS_TCB_CONFIGURE = 17` both);
the independent re-parse pin finds identical 53-name sets with
identical values and dense numbering 0..=50, the freeze script
passes (Gates), and `abi_gates` passes 3/3.

The START-consumption gap is documented honestly, not claimed
delivered: `kernel/src/sched/spawn.rs:78-85` states consumption
at START "is not yet wired" and the block is "retained in the
TCB, not yet delivered to user memory"; the `SYS_TCB_START`
arm (`kernel/src/syscall/mod.rs:2168-2211`) contains no
`arg_block` reference at all, and the TCB fields
(`kernel/src/sched/tcb.rs:205-214`, zero-init `:371-372`) are
storage only.

Pinned by `lane8_wave12_argv_ordering_guard_len_copy_door_alloc_store_pin`,
`lane8_wave12_argv_len_gate_boundaries_pin`,
`lane8_wave12_argv_libveridian_zero_pair_and_r12_asymmetry_pin`,
`lane8_wave12_argv_init_runtime_r12_exposure_pin` (defect
characterization — flip on fix),
`lane8_wave12_argv_start_consumption_gap_honest_pin`, and
`lane8_wave12_abi_twins_freeze_shape_pin`; the shipped
`spawn_validation_tests` carriage pin passes in the targeted
filter below.

## (2) D1BlockDriver — APPROVE

Composition is at the registration seam as designed:
`VfsServer::register_block_driver`
(`crates/veridian-vfs-core/src/server.rs:3997-4046`) constructs
`D1BlockDriver` (validating via the shared
`parse_d1_superblock`, `block_transport.rs:81-165`), registers a
mock driver, seeds the pool filesystem, and only then attaches
the backing to the driver (`set_block_backing`), so both the
handler path and the in-process transport's direct driver path
flush through `MockFsDriver`'s mutating ops. On seed failure it
unregisters the half-registered driver and clears the slot flag
before returning the typed error: the behavioral pin proves an
oversize (257-byte) seed refuses `FileTooLarge`, leaves no block
image registered, and the same driver id then registers cleanly
with exact seeded bytes (no leaked id, no half-seeded pool
state); bad magic likewise consumes nothing, and a duplicate
registration refuses `AlreadyExists` with the live backing
intact. Source order construct -> register -> seed -> rollback
-> attach is pinned.

Flush is collect-then-write
(`block_transport.rs:860-931`): the collect loop validates and
copies every root entry into a local `files` vec first — all
four `Unsupported` refusals (non-file entry, empty/overlong
name, non-ASCII/`/`/NUL name byte, seventh file) sit before
`let sectors = &mut self.sectors;` (`:906`), after which the
image is resized, data sectors are written, and the superblock
sector is assigned last (`sectors[0] = sector0;`, `:927`).
Behaviorally, a subdirectory flush and a seven-file flush both
refuse `Unsupported` with the driver's sectors byte-identical
before/after, and a subsequent valid flush reseeds byte-exactly.
(One documented nuance, not a sector-atomicity violation: a
refused flush leaves the in-memory mutation applied while the
operation reports the error — stated at
`crates/veridian-vfs-core/src/server.rs:497-506`.)

`Send` is satisfied by ownership
(`block_transport.rs:739` `pub type D1SectorImage =
Vec<[u8; D1_SECTOR_SIZE]>`, struct field at `:773-775`): the
production region of `block_transport.rs` contains no `Rc<`
(the `Rc` uses are `#[cfg(test)]` helpers only), the pin
compile-asserts `Send` for `D1BlockDriver`, `D1SectorImage`,
and `VfsServer`, and a behavioral clone pin shows `Clone`
deep-copies sectors (flushing a clone does not move the
original).

Limits are enforced typed at seeding: entry count over 6
refuses `InvalidInput` in the shared parse
(`block_transport.rs:88`, `D1_MAX_ENTRIES` = 6 at `:28`) before
any entry is read; a file over 256 bytes constructs (valid D1)
but refuses `FileTooLarge` at seed (`:812`,
`VFS_MOCK_MAX_FILE_SIZE` = 256), with exactly 256 admitted and
exactly 6 files admitted; an extent outside the image refuses
`IoError` at seed; bad-magic and empty images refuse
`InvalidInput` at construction.

The standalone `BlockVfsTransport` is unchanged in behavior:
its constructor now delegates to the same
`parse_d1_superblock(&sector)?` (`block_transport.rs:173`) the
writable driver shares — the Wave-12 diff touches no other
`BlockVfsTransport` method — and `send_open` (`:212-298`) still
refuses every mutating flag with `ReadOnly` (pinned below in
(3)), serves plain reads, refuses missing names `NotFound`,
and never mutates the caller's sectors, all re-pinned
behaviorally over the flushed image shape.

Pinned by `lane8_wave12_d1_flush_collect_then_write_atomic_pin`,
`lane8_wave12_d1_send_and_no_rc_pin`,
`lane8_wave12_d1_seed_limits_typed_pin`,
`lane8_wave12_d1_seed_rollback_reuses_slot_pin`, and
`lane8_wave12_d1_standalone_transport_unchanged_pin`; the full
vfs-core suite (including the shipped block-driver scenario and
registration pins) passes below.

## (3) EXCL — APPROVE

Precedence is exactly as claimed, at the driver
(`crates/veridian-vfs-core/src/server.rs:540-575`): admission
first (`next_handle == 0` / handle-table-full ->
`TooManyOpenFilesGlobal`, `:544-550`), then inside the
exists branch `CREATE|EXCL` refuses `AlreadyExists` (`:556-558`)
before `lookup`, the directory/type checks (`IsDirectory` /
`NotDirectory`), and before truncation (`:569`). The behavioral
driver pin proves each arm against the production driver:
existing file with `CREATE|EXCL|TRUNC|RDWR` refuses
`AlreadyExists` with bytes intact and `open_count` 0; existing
directory with `CREATE|EXCL` refuses `AlreadyExists`, not
`IsDirectory`; existing file with
`CREATE|EXCL|DIRECTORY` refuses `AlreadyExists`, not
`NotDirectory`. The admission pin fills all 128 driver handles
(`VFS_MAX_DRIVER_HANDLES`) and shows `CREATE|EXCL` on an
existing path then refuses `TooManyOpenFilesGlobal` — admission
still wins, as documented.

Missing-path and alone legs pin at both layers. Driver-direct
and through `VfsClient -> InProcessVfsTransport -> VfsServer ->
driver`: plain `CREATE` on an existing path still opens;
`CREATE|EXCL` on a missing path creates it and a repeat refuses
`AlreadyExists` (client allocates no FD on refusal);
`EXCL` without `CREATE` is ignored on an existing path (opens)
and stays `NotFound` on a missing path. On the D1 transport,
`ReadOnly`-before-exists holds by construction
(`block_transport.rs:222-230`: `can_write || is_create ||
is_truncate || is_append` refuses before path validation and
before the entry lookup): `CREATE|EXCL` on both an existing and
a missing name refuses `ReadOnly` (never `AlreadyExists`, never
a creation), `EXCL` alone opens the existing file read-only and
refuses `NotFound` on a missing name, and the sectors are
byte-identical throughout. `VfsServer::handle_open`
(`server.rs:4121+`) delegates to the same driver `open` after
its validate/namespace/authz pre-checks, so the client-layer
pin exercises the handler path end to end.

Pinned by `lane8_wave12_excl_driver_precedence_pin`,
`lane8_wave12_excl_admission_before_exists_pin`, and
`lane8_wave12_excl_client_and_d1_layers_pin`; the shipped
driver/server/client/D1 EXCL tests pass in the vfs-core suite
below.

## (4) Caps alignment — APPROVE

One shared composed bound serves both legs:
`linux_guest_payload_load_gpas`
(`kernel/src/arch/x86_64/linux_boot.rs:942-949`) is the single
definition, composing kernel-GPA leg
(`linux_guest_kernel_load_gpa(header)?`) then initramfs leg
(`linux_guest_initramfs_load_gpa(header, kernel_gpa,
initramfs_bytes)?`) in that order. Preparation composes it in
`validate_linux_payload` (`:675`); build-time caps compose it
in `validate_linux_payload_sizes` (`:1092`), mapping kernel-
stage refusal to `OversizeBzImage { protected_bytes,
span_bytes }` (span = `max(protected, init_size)`) and
initramfs-stage refusal to `OversizeInitramfs {
initramfs_bytes, max_initramfs_bytes }` with the maximum
re-derived from a 1-byte probe at the chosen GPA. The deleted
fixed-window constants (`LINUX_PAYLOAD_MAX_PROTECTED_BYTES`,
`LINUX_PAYLOAD_MAX_INITRAMFS_BYTES`) exist in neither
`linux_boot.rs` nor `build.rs` (pinned absent).

`build.rs` forwards the header with no re-parse:
`#[path = "src/arch/x86_64/linux_boot.rs"] mod linux_boot;`
includes the vocabulary verbatim, `validate_bzimage` returns
`(u64, BzImageHeader)` (`kernel/build.rs:217`) from its single
`BzImageHeader::parse(&bytes)` in the whole file (count-pinned)
plus the shared entry-alignment gate, and `main` passes
`&header` straight to `validate_linux_payload_sizes(&header,
initramfs_size)` (`:78`) — no protected-offset arithmetic
remains in the script.

Equivalence covers both former drift directions. The new pin
re-derives expectations from layout arithmetic written in the
test (align-up kernel GPA, `max(protected, init_size)` span,
1 MiB-aligned initramfs GPA past the span, 128 MiB RAM end,
empty/non-power-of-two specials) rather than from either
production function, then asserts caps and preparation agree
with the expectation and with each other across 20 rows:
old-caps-accepted shapes now refusing (relocated kernel with a
64 MiB initramfs, window shrunk to 48 MiB), old-caps-refused
shapes now accepting (60 MiB protected payload exact-fitting
with a 52 MiB initramfs at the base GPA, and with 4 MiB after a
relocated span), alignment-rounding and `init_size`-dominated
windows, exact-at-RAM-end and one-byte-past rows in both
stages, huge GPA, absent alignment, empty initramfs
(`InvalidLinuxPayload("initramfs is empty")` at prep), and
non-power-of-two alignment. Stage vocabularies match on every
refusal row.

The exit-101 spot-check re-derives from code. Lane 4's
disposition claims a mutated repo bzImage (`kernel_alignment
0x0400_0000`, `init_size 0x03F0_0000`) with a 1048577-byte
initramfs fails the build at exit 101 with the
1048576-byte-maximum message. From the constants: kernel GPA
= align_up(16 MiB, 64 MiB) = 64 MiB; span = max(repo protected
~9.9 MiB, 63 MiB) = 63 MiB; span end 127 MiB; initramfs GPA =
max(align_up(127 MiB, 1 MiB), 64 MiB) = 127 MiB; RAM end =
134217728, leaving exactly 1048576 bytes. The pin asserts the
composed GPAs `(0x0400_0000, 0x07F0_0000)`, acceptance at
exactly 1 MiB, and refusal at 1 MiB+1 as
`OversizeInitramfs { initramfs_bytes: 1048577,
max_initramfs_bytes: 1048576 }`; `build.rs` formats that
variant into the disposition's message ("exceeding the
{}-byte maximum that fits at its load GPA after the relocated
kernel span inside the {}-byte guest RAM") and `fail()`
(`kernel/build.rs:256-259`) emits `cargo:error=` and panics —
the standard cargo build-script failure exit 101. The build
itself was not re-run for this spot-check; the claim is
re-derived at the shared-bound and message level, as tasked.

Pinned by `lane8_wave12_caps_single_shared_bound_pin`,
`lane8_wave12_caps_equivalence_both_directions_pin`, and
`lane8_wave12_caps_exit101_spot_rederive_pin`; the shipped
Lane 4 caps tests pass in the targeted filter below.

## Gates (exact commands, observed results)

All commands from `/tmp`, `CARGO_BUILD_JOBS=3`,
`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`,
`--manifest-path` into this worktree; r01a-host runs also used
`RUST_MIN_STACK=67108864`. Filtered r01a only (Lane 9 owns the
full matrix); no QEMU.

- `cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml --lib -- lane8_wave12`
  — **17 passed, 0 failed** (first run 13/17: four test-only pin
  defects in this lane's pins, all fixed test-only; two further
  ABI-pin defects on reruns, also fixed test-only; final rerun
  17/17).
- `cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml --lib -- lane8_`
  — **112 passed, 0 failed** (95 pre-existing lane8 pins + 17
  new; 1531 filtered out; collected total 1643).
- `cargo test --manifest-path …/kernel/tests/r01a-host/Cargo.toml --lib -- abi_gates`
  — **3 passed, 0 failed**.
- `tools/check-abi-freeze.sh` — **PASS** (53 SYS_* rows,
  numbering dense 0..50, INV-POSIX clean; 26 wrapper refs
  resolve).
- Targeted shipped wave-12 tests (`spawn_validation_tests::`,
  `arg_block_carriage`, `payload_fit`) — **63 passed, 0 failed**.
- `cargo test --manifest-path …/crates/veridian-vfs-core/Cargo.toml --lib`
  — **1332 passed, 0 failed**. The lane ENV stated baseline
  1328 on `cb3f1bc83`; the `#[test]` attribute count at the tip
  is exactly 1328 and the collected cargo count is 1332, so the
  observed count is authoritative and the delta is a
  counting-method difference (macro-collected tests), the same
  phenomenon recorded in the wave-11 report.
- `cargo check -p veridian-kernel --target x86_64-unknown-none`
  (from the worktree root) — **rc 0**, `Finished dev profile`
  (500 pre-existing warnings).

Totals vs baselines: r01a-host collected 1643 at this branch
(1626 filtered out + 17 new in the lane8_wave12 run; base
collected 1626 = 1607 passed / 19 ignored per ENV, so expected
full-run equivalent is 1624 passed / 19 ignored; full run not
executed per the filtered-only instruction). vfs-core 1332
observed vs 1328 stated (+4, see above), 0 failed. No
shared-target residue was encountered; no `cargo clean` was
needed.


