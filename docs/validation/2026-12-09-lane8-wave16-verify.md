# Lane 8 — Wave-16 independent verification (3565bb746)

Fresh verification of wave 16 (`760849380..3565bb746`): the first
virtio-blk argv consumer, the inprocess truncation fix, the
delivery admission/atomicity pins, the FADT verify-first STOP,
the `export_id` skeleton mint, the markers regex update, and
the page-table EDIT guard API. Every diff was read directly
and every claim below was checked against the current
production body it names (pre-fix shapes re-derived with
`git show`). Pins live in
`kernel/tests/r01a-host/src/lane8_wave16_pins.rs` (12 tests,
registered in `lib.rs`); no production code was edited. QEMU
is absent: nothing here claims a boot or interactive
validation, and driver consumption is verified by source
order plus `cargo check`, never by execution.

## Verdicts

| # | Item | Verdict |
|---|------|---------|
| 1 | Virtio argv consumer | APPROVE (doc-drift note) |
| 2 | Inprocess truncation fix | APPROVE |
| 3 | Admission/atomicity pins | APPROVE |
| 4 | FADT STOP honesty | APPROVE |
| 5 | `export_id` mint semantics | APPROVE |
| 6 | Markers regex vs vmx literal | APPROVE |
| 7 | EDIT guard API | APPROVE |

The wave-15 markers REQUEST-CHANGES is closed: the pattern
now matches the current vmx literal (item 6, behavioural
Python probe below). Item 1 carries one non-blocking note:
two producer comments in `init/src/loader.rs` still describe
the driver as ignoring the pair. Behaviour is correct; the
comments are stale.

## (1) Virtio argv consumer — APPROVE

Body: `crates/virtio-blk-driver/src/main.rs:564-641`.

- Validation order (`log_delivered_argv`, `:578-600`): legacy
  zero-pair check first (`:579`), then non-null/length-bound
  (`:582`, `arg_len > MAX_ARG_BLOCK` with `MAX_ARG_BLOCK = 256`
  at `:567`, mirroring `kernel/src/sched/spawn.rs:202`), only
  then the single dereference `from_raw_parts` (`:590`). An
  invalid pair logs only `[virtio-blk] invalid argv pair`
  (`:583`) and returns — never dereferenced.
- Zero pair untouched: the `arg_ptr == 0 && arg_len == 0` leg
  is a bare `return` (`:579-581`) — no print, no dereference —
  so legacy `(0, 0)` spawns behave exactly as before.
- Exactly-one NUL strip: `let name_len = if bytes[len - 1] == 0
  { len - 1 } else { len };` (`:591`). No loop: `b"a\0\0"`
  keeps its inner NUL, `b"\0"` logs the empty name. `len >= 1`
  is guaranteed by the validation leg, so `len - 1` is safe.
- Non-UTF-8 fallback: `Err(_) => print("[virtio-blk]
  argv=<non-UTF8>` marker (`:598`); the happy path prints
  prefix, name, newline through the existing `libveridian`
  `print` import (`:6`, `:594-596`). Logging is the only
  effect; `_start` then continues driver startup identically.
- Wiring: `_start(arg_ptr: u64, arg_len: u64)` (`:603`) calls
  the consumer at `:627`, after the provisioned-device probe
  (`:615-622`, silent park/yield when unprovisioned) and the
  active/alive prints (`:623-626`). Producer side unchanged
  and still correct: `VIRTIO_BLK_ARGV = b"virtio-blk\0"`
  (`init/src/loader.rs:60`, bound at `:229-230`), delivered
  as RDI/RSI by `scheduler.rs:3470-3471`.
- Residual assumption (documented in the safety comment,
  `:587-589`): a non-null, in-bound pointer is trusted
  because the producer copies the block into this address
  space before START. That matches the delivery body above.
- Note (doc drift, non-blocking): `init/src/loader.rs:57`
  ("currently ignores the pair") and `:69` ("exactly as the
  virtio-blk driver does") predate shell14 and are now false
  for the driver. Recommend a comment flip in a cleanup wave;
  no pin asserted the old text after the integrator flip.

## (2) Inprocess truncation fix — APPROVE

Body: `send_write` in
`crates/veridian-vfs-core/src/inprocess_transport.rs:301-386`.

- Guard order is validate < cap < staging: region validation
  (`:303`), then the single oversize check `req.buf.len >
  VFS_MOCK_MAX_FILE_SIZE` refusing `FileTooLarge` (`:313-319`),
  then the cap-sized staging copy (`:322-331`), then the
  driver write (`:368`). Uncontained buffers still refuse
  `InvalidBuffer` at validation first; within-cap crossing
  writes still refuse `FileTooLarge` at the filesystem.
- Pre-fix defect re-derived from `git show
  3a46f8699^:…/inprocess_transport.rs`: validation, then
  `max_len = min(len, cap)` staging with
  `read_bytes(ptr, len, &mut temp[..max_len])`, then
  `driver.write(…, &temp[..max_len])`. `MockUserMemory::
  read_bytes` copies `min(len, dest.len())` and returns `Ok`
  (`memory.rs:291-294`), so a contained 4097-byte write
  staged 4096 bytes and the write reported `Ok(4096)` — a
  silent truncation. The commit claim is honest.
- Mirror check: wire staging states the same order
  (validate, then `len > WIRE_DATA_MAX_LEN` → `FileTooLarge`)
  at `wire_transport.rs:1664-1669`. Reads need no refusal:
  `send_read` short-reads at the cap (`inprocess_transport.rs:
  259`), pinned by the oversize-read test.
- Pins honesty: the five owned tests
  (`inprocess_transport.rs:4743,4758,4773,4792,4813`) assert
  typed refusal/error identity plus unchanged size and
  offset, exact-4096 byte identity, oversize short-read, and
  crossing refusal. Filtered suite observed: 14 passed
  (`cap_boundary`, wire + inprocess matrices).

## (3) Admission-balance/atomicity pins — APPROVE

Lane 3 pins (`spawn_validation_tests.rs`, commit `ff3c363d8`)
re-read against both bodies; every order/count claim holds.

- Delivery body `kernel/src/sched/scheduler.rs:3417-3478`:
  probe `_ => return Ok(())` (`:3430`) sits before the single
  `vspace_thread_admission_begin(vspace)` (`:3433`); the
  begin-failure `return Err("VSpace is being destroyed")`
  (`:3434`) is the only pre-result return; the three closure
  refusals (`:3441,3449,3457`) plus the copy `?` (`:3461`)
  flow into the captured `result` (`:3436-3475`); the single
  `vspace_thread_admission_end(vspace)` (`:3476`) follows the
  closure close with no intervening `return`, and the tail
  expression is `result` (`:3477`). Probe leg never begins
  admission; held leg ends exactly once. (Source-order
  claim, as pinned: panic exits are out of scope.)
- CONFIGURE store `kernel/src/syscall/mod.rs:2192-2209`: on
  the commit `Ok` branch, `tcb.arg_block = arg_block;` and
  `tcb.arg_block_len = arg_block_len;` (`:2207-2208`) are
  adjacent inside the single `with_tcb_mut` closure, the
  generation+dying guard (`:2193`) precedes them in the same
  hold, and no drop/lock/alloc/copy sits between the stores.
  `with_tcb_mut` (`scheduler.rs:1875-1882`) locks the target
  THREAD slot exactly once (`:1879`) and runs the closure
  under it (`:1881`).
- Frame rewrite (`scheduler.rs:3460-3473`): copy `?` first,
  then switch rebuild (`:3462`), rsp/rdi/rsi (`:3469-3471`),
  block zero (`:3472`), length clear (`:3473`) — all inside
  the one EDIT closure under one THREAD lock (`:3438`), no
  drop/relock/admission/return inside the rewrite window;
  admission ends after close. The pins' forbidden-token and
  single-site counts match the bodies verbatim.

## (4) FADT STOP honesty — APPROVE

Parser demand re-read in `kernel/src/acpi/fadt.rs`:
min lengths 80/116/220 (`:14-18`), offsets PM_TMR_BLK 76 /
PM_TMR_LEN 91 / FLAGS 112 / X_PM_TMR_BLK 208 (`:20-23`);
`parse_fadt_pm_timer` (`:116-195`) requires slice length
≥ 80 with declared length equal (`:117-130`), valid checksum
(`:131-133`), nonzero revision (`:136-138`), PM_TMR_LEN 0 or
4 (`:146-148`), and a nonzero block — legacy port zero
returns `None` (`:211-213`), all-zero GAS returns `None`
(`:240-242`), both absent is `Err(NoPmTimerBlock)` (`:193`).
The honest zero candidate therefore passes generic shape
(`sdt.rs:7,21`) but is refused by the real parser; Lane 4's
three pins run it behaviourally (zero refused at 80 and 116,
nonzero controls parse, revision/length floors typed), and
my pin re-runs the same demand independently.

Divergence re-read: VMX `emulate_linux_pio` (`vmx.rs:2104`)
whitelists PIC/PIT/CMOS/PS2/PCI stubs only; unknown ports
return `false` (`:2193`) and the caller stops
(`record_bad_io` + `VmExitAction::Stop`, `:3185-3186`); no
`acpi_pm`/`ACPI_PM` text exists in `vmx.rs`. SVM keeps its
stub backend-local: `ACPI_PM_BASE 0xc000` (`svm.rs:202`),
default `acpi_pm_base: 0xc100` (`:1922`), heuristic port
acceptance (`:1926` ff.), increment-per-read timer (`:1949`).
Neither is part of shared `build_prepared_linux_guest`;
`linux_boot.rs`/`vmx.rs` hold no FADT builder/GPA/load and
vmx still loads only the empty RSDT (`vmx.rs:1631`). The
STOP (build nothing, stamp no invented port) is the honest
disposition; B3 correctly remains open for a shared device
or an explicit absent-block design decision.

## (5) `export_id` mint semantics — APPROVE

Body: `shared/src/vb_decide.rs` (commit `ef1f6a07d`).

- Mint-once guard: in `dispatch`, `Export | ExportAck` mints
  only under `if !session.sub_state.exported { … }`
  (`:1519-1523`); the held id takes the counter value and the
  counter advances with `saturating_add(1)`. Re-export while
  exported accepts without reminting.
- Counter rearm: `next_export_id` beside `Ready` (`:681-687`),
  initialised to `1` in `VbSession::new` (`:699`) and re-armed
  `= 1` on entering `Ready` with the `EMPTY` reset (`:806`).
- Detach stands: `Detach | DetachAck` clears only `attached`
  and `attach_acknowledged` (`:1564-1565`); `exported` and
  the minted id survive, so re-attach needs no new export.
- Exits clear: BYE (`:1504`), confirming BYE_ACK (`:1663`),
  `close()` (`:857`), and the version-refusal entry (`:811`)
  all reset the sub-state to `EMPTY` (id `0`); `Closed`
  never re-enters `Ready`.
- Skeleton-local doc honesty: field doc (`:448-465`) and
  dispatch note (`:1008-1012`) state the value is NOT a wire
  value yet — no payload or event carries it; the contract's
  `u32` EXPORT_ACK payload stays deferred. Behavioural pins
  (Lane 5's `vb1_dispatch_export_id_mints_once_host_side`
  plus my machine pin) cover mint/stable/detach/exits/
  pre-HELLO/refusal legs over the mounted machine.

## (6) Markers regex vs current vmx literal — APPROVE

Current literal (`vmx.rs:1687`):
`[HYP-LINUX] layout boot_params={:#x} cmdline={:#x}+{}
kernel={:#x}+{} initramfs={:?}+{} acpi_rsdp={:#x}
acpi_rsdt={:#x}`. The `boot_vmx_linux_layout_acpi_rsdp`
pattern (`tools/serial_log_markers.py:128-133`, wave-14 key
retained) now requires both suffixes with `acpi_rsdt`
anchored at end-of-line.

Behavioural probe (run in this verification, Python imports
the shipped pattern directly; `[HYP-LINUX] layout …` lines
built from the vmx format):

```text
current None (initramfs=None+0 … acpi_rsdp … acpi_rsdt): match
current Some(4194304)+999 arm:                            match
stale wave-14 line (rsdp only, no rsdt):                  no match
stale pre-wave-14 line (neither suffix):                  no match
unanchored mention (note: prefix):                        no match
```

The drift that drove the wave-15 REQUEST-CHANGES is closed.
Suite observed: `test_serial_log_markers.py` — 28 tests OK
(includes the source-literal leg pinning the vmx format
verbatim and the wave-15 removed-prints absence pins).

## (7) EDIT guard API — APPROVE

Body: `kernel/src/mm/vmm.rs:214-276` (commit `5ffe11a6f`).

- Same lock: `PAGE_TABLE_EDIT_LOCK` stays the private static
  (`:217`); both ctors take it (`lock` `:244`, `try_lock`
  `:257`), and the closure accessor now delegates —
  `let _page_table_edit = lock_page_table_edit(); f()` with
  no direct take (`:273-276`) — so lock and hold span are
  unchanged for existing callers.
- Private field, no duplication: `PageTableEditGuard`
  (`:233-235`) is `pub(crate)` holding
  `_guard: spin::MutexGuard<'static, ()>` with no `pub`, no
  lifetime parameter, and no `Copy`/`Clone` derive — the hold
  cannot be forged or duplicated under the non-re-entrant
  mutex. The only constructors are the two crate-private
  takes.
- Zero new takes: census holds at three blocking takes
  (guard ctor, `map_page`, `unmap_page`) plus one try-take;
  `syscall/mod.rs` keeps nine accessor takes and
  `scheduler.rs` two, and neither file names the guard (no
  guard users anywhere under `kernel/src/` outside `vmm.rs`).
  The integrator's flipped wave-9/10/13/14 legs state the
  same end state and pass in the `lane8_` run below.
- Try ctor dead code: `try_page_table_edit_locked` (`:256`)
  carries `#[allow(dead_code)]` (`:255`) — honest for an
  API-only landing whose first bail-path site is deferred.

## Gates (observed in this verification)

Host tests run from `/tmp` via `--manifest-path` with
`CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target` and
`RUST_MIN_STACK=67108864`; kernel check from the repo root.
Full suites were not run (Lane 9 owns the full matrix).

```text
cargo test … lane8_wave16            → 12 passed; 0 failed (new pins)
cargo test … lane8_                  → 174 passed; 0 failed
cargo test … abi_gates               → 3 passed; 0 failed
cargo test … cap_boundary (vfs-core) → 14 passed; 0 failed
python3 tools/test_serial_log_markers.py → 28 tests OK
cargo check -p veridian-kernel --target x86_64-unknown-none
  --features hypervisor-linux-smoke  → Finished (warnings only)
cargo check --manifest-path crates/virtio-blk-driver/Cargo.toml
                                     → Finished (1 pre-existing warning)
```

Measured deltas: r01a discovers 1766 tests with the 12 new
pins (1754 at base = 1735 passed + 19 ignored per the wave
baseline; full-suite recount is Lane 9's). No production
delta: this branch adds only the pin file, its `lib.rs`
registration, and this report. No QEMU run exists or is
claimed (no QEMU binary); BOOTED/INTERACTIVELY-VALIDATED are
not asserted anywhere above.

## Overall verdict: APPROVE

All seven wave-16 items hold as integrated. The sole
follow-up is cosmetic: flip the two stale driver-ignore
comments in `init/src/loader.rs` (`:57`, `:69`) when next
touched.
