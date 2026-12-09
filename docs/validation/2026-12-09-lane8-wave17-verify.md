# Lane 8 — Wave-17 independent verification (4654a6f7f)

Fresh verification of wave 17 (`3565bb746..4654a6f7f`, integrated
tip `21b072572` + dashboard `4654a6f7f`): the shared libveridian
argv helper and registry consumer, the truncation-sweep pins,
the `arg_delivery_layout` oracle grid, the guest FADT with the
shared VMX/SVM PM timer, the `VbSession::export_id` accessor,
the virtio-blk serial markers, and the first guard-held EDIT
copy site. Every diff was read directly and every claim below
was checked against the current production body it names
(pre-wave shapes re-derived with `git show`). Pins live in
`kernel/tests/r01a-host/src/lane8_wave17_pins.rs` (8 tests,
registered in `lib.rs`); no production code was edited. QEMU
is absent: nothing here claims a boot or interactive
validation; TESTED only.

## Verdicts

| # | Item | Verdict |
|---|------|---------|
| 1 | Shared helper + delegation | APPROVE |
| 2 | Truncation sweep completeness | APPROVE |
| 3 | Oracle grid independence | APPROVE |
| 4 | Guest FADT + PM-timer mirror | APPROVE |
| 5 | `export_id` accessor Ready gate | APPROVE |
| 6 | Markers vs real literal shapes | APPROVE (notes) |
| 7 | Guard first-use span equivalence | APPROVE |

Two non-blocking follow-ups on item 6: the `[registry]` argv
lines the new second consumer emits match no marker pattern
(advisory audit blind spot; the verdict is marker-based and
advisory patterns never affect it), and the marker comments in
`tools/serial_log_markers.py` still cite pre-move driver line
numbers. Item 4 carries one scoped observation: the VMX/SVM
mirror holds for the stamped timer register; SVM's wider
PM-block status offsets and per-access serial logging have no
VMX counterpart (the guest FADT stamps only the timer
register, so nothing guest-visible diverges).

## (1) Shared helper + delegation — APPROVE

Bodies: helper `libveridian/src/syscalls.rs:405` (`MAX_ARG_BLOCK
= 256`) and `:420-446` (`log_delivered_argv`); driver wrapper
`crates/virtio-blk-driver/src/main.rs:573-574`; registry
`registry/src/main.rs:18-23`; pre-wave driver re-derived from
`git show 272a3eadf^:crates/virtio-blk-driver/src/main.rs`.

- Validation order is preserved leg for leg against the
  pre-wave body: legacy zero pair first (`arg_ptr == 0 &&
  arg_len == 0`, bare return, no print and no dereference),
  then `arg_ptr == 0 || arg_len == 0 || arg_len >
  MAX_ARG_BLOCK` with only the invalid marker logged, only
  then the single `from_raw_parts` dereference, the
  exactly-one trailing-NUL strip (`len - 1` safe because the
  validation leg guarantees `len >= 1`), and the UTF-8 log
  with its `<non-utf8>` fallback. Commit `272a3eadf`.
- Byte-identical serial lines: the former single literals
  (`"[virtio-blk] invalid argv pair\n"`, `"[virtio-blk]
  argv="`, `"[virtio-blk] argv=<non-utf8>\n"`) are now
  `print(tag)` plus suffix legs (`" invalid argv pair\n"`,
  `" argv="`, name, `"\n"`, `" argv=<non-utf8>\n"`). `print`
  (`:394-398`) is a bare `SYS_PRINT` of the given bytes with
  no separator, so the concatenated byte stream is identical
  for the `[virtio-blk]` tag. The happy path was already
  three prints pre-wave; the invalid/non-UTF-8 paths go from
  one print to two — same bytes, one extra syscall boundary
  (interleaving exposure is unchanged in kind).
- The driver delegates exactly
  (`log_delivered_argv("[virtio-blk]", arg_ptr, arg_len)`),
  dereferences nothing itself, and no longer redeclares the
  bound: the helper constant is the single userspace mirror.
- Registry is a real second consumer: `_start(arg_ptr,
  arg_len)` calls the helper under `[registry]` before the
  initial `ipc_receive`, and the producer side exists
  (`AGENT_ARGV = b"agent\0"` in `init/src/loader.rs:73`,
  `spawn_agent` generic over registry/agents, registry spawn
  at `init/src/main.rs:2582`). Legacy zero-pair spawns stay
  untouched; llm/vision `_start`s stay no-arg.

## (2) Truncation sweep completeness — APPROVE

Wave-17 sweep claim (commit `f79dcf45e`): no remaining silent
`min(buf.len, CAP)` staging truncation in `inprocess_transport.rs`
or `wire_transport.rs`. Re-audit extended to the two scopes the
sweep did not name — `block_transport.rs` and the client paths:

- `block_transport.rs` `send_read` (`:365`): `count =
  min(available, buf.len)`, then a 512-byte sector-chunk loop
  (`min(count - copied, sector room)`) that fills exactly
  `count`, advances the offset by `copied`, and returns
  `bytes: copied` — an honest short read, never a blind cap.
  `send_write` refuses read-only (`readonly_header`, `bytes:
  0`): there is no staging copy to truncate. `seed()` refuses
  an entry over the 4096 file cap with `FileTooLarge` before
  copying, and its `min(512, remaining)` is exact chunking.
  The one `min(1024)` at `:3509` is test-only request capping.
- `client.rs` carries zero `.min(` sites (counted): `read`
  (`:228`) and `write` (`:271`) are single dispatches whose
  returned count is validated against the caller buffer
  (`rsp.bytes > buffer.len` refuses `InvalidInput`). No
  client-side staging exists to truncate silently.
- Sweep scope re-checked in place: inprocess `send_write`
  keeps validate < `len > cap` `FileTooLarge` refuse < staging
  order with the staging `min` now exact; inprocess
  `send_read` returns the staged count `n`; wire write
  refuses `len > WIRE_DATA_MAX_LEN` before the exact-length
  snapshot copy; wire `peek_read_bytes` clamps to the cap,
  seeks back by the peeked count, and the inner dispatch
  re-delivers with the count. Path staging `min`s stay dead:
  `normalize_path_bytes` refuses input over `VFS_MAX_PATH_LEN`
  before any staging copy. No missed min-staging found.

## (3) Oracle grid independence — APPROVE

Bodies: production `arg_delivery_layout`
(`kernel/src/sched/spawn.rs:456-475`, constants at `:194`
`USER_CANONICAL_TOP = 0x0000_7FFF_FFFF_FFFF`, `:198`
`DIRECT_MAP_OFFSET = 0xFFFF_8000_0000_0000`, `:202`
`MAX_ARG_BLOCK = 256`); oracle grid
(`kernel/tests/r01a-host/src/spawn_validation_tests.rs:3521+`,
commit `5201f0677`).

- The oracle restates its own literals (`ORACLE_MAX_ARG_BLOCK
  256`, `ORACLE_USER_TOP`, `ORACLE_DIRECT_MAP`) and ties them
  to production with equality assertions, so a typo on either
  side fails loudly instead of silently agreeing.
- Check order genuinely differs: the oracle checks
  kernel-half (`>= DIRECT_MAP`) before generic non-canonical
  (`> USER_TOP`) so its refusal classes stay distinguishable,
  and underflow as `len as u64 > stack_top`. Production folds
  the top checks into one condition (`stack_top == 0 ||
  stack_top > USER_CANONICAL_TOP || stack_top >=
  DIRECT_MAP_OFFSET`, where the direct-map arm is subsumed)
  and underflow via `checked_sub`. The union — hence the
  `Option` — is identical for every input; only the internal
  classification differs. Agreement is therefore evidence,
  not transcription.
- Grid shape re-derived: 10 lens × 10 tops = 100 cells, all
  8 oracle classes exercised, hand-derived 40 deliveries
  asserted in the test, plus hand-literal spot cells
  (`0x1000`/16 → `0xFF0`, canonical-max → `…FFF0`,
  canonical-max+1 and aligned-zero refuse). The grid test
  passes in this verification's filtered run below.

## (4) Guest FADT + PM-timer mirror — APPROVE

Bodies: builders `kernel/src/arch/x86_64/linux_boot.rs`
(constants `:802/:819/:827/:831/:836/:840/:846`, RSDT
`:893-912`, FADT `:930-956`, placement `:1122+`); VMX arm
`kernel/src/arch/x86_64/vmx.rs:2199-2216`; SVM
`kernel/src/arch/x86_64/svm.rs` (`is_acpi_pm_port :1934`,
`handle_acpi_pm_io :1948`, dispatch `:2128`); parser
`kernel/src/acpi/fadt.rs` (`parse_fadt_pm_timer :116`,
floors `:13-23`). Commit `cb3e0f5de`.

VMX arm vs SVM handler, line by line (timer register only):

- Increment: both pre-increment per input read —
  `wrapping_add(1) & 0x00ffffff` — then extract. Initial
  state is 0 on both (`LinuxPioState::new`,
  `SvmLinuxPioState::new`), so first reads agree.
- Mask/shift: VMX `(port - TIMER_PORT) * 8` vs SVM
  `(offset - 0x08) * 8` with `offset = port - base` and
  `TIMER_PORT = base + 8` — identical lanes. Size mask is
  textually identical: size 4 → `0xffffffff`, else
  `(1u32 << (io.size * 8)) - 1`. Byte/word extracts at lane 3
  read the zero top byte on both (24-bit counter).
- Sizes: both admit exactly 1/2/4 (VMX arm guard; SVM
  dispatch gate before `handle_acpi_pm_io`). Other sizes
  refuse on both paths (fall-through stop / decode refusal).
- Writes: accepted and ignored on both — no counter change,
  no RAX write (VMX has exactly one `write_rax`, inside
  `if io.is_input`; SVM logs an ignored write and changes
  nothing). Guest-visible state agrees; only SVM's serial
  logging differs.
- String/rep: refused pre-dispatch on both — VMX
  `handle_port_io_exit` (`io.is_string || io.is_rep` →
  Stop) before its match, SVM handler (`:2915`) before
  `emulate_pio`. The VMX arm is therefore only ever reached
  by plain IN/OUT.
- Scope note: SVM also services PM-block status offsets
  0..7 (read 0) and any `0xcxx0` fallback page; VMX services
  exactly `0xc108..=0xc10b` and stops on the rest. The FADT
  stamps only the timer register (below), so no
  guest-visible divergence arises from the stamped
  description.

Builder vs parser agreement (`build_linux_guest_fadt` bytes
fed to the real `parse_fadt_pm_timer` in the pins):

- 220 bytes total and declared (`fadt[4..8] = 220` equals the
  slice length — the parser's `DeclaredLengthMismatch`
  demand), exactly the parser floor `FADT_MIN_LEN_X_PM`
  (GAS at 208 + 12). Signature `FACP`, revision 2 (parser
  refuses only 0), whole-table checksum byte 9 folds to 0.
- Legacy `PM_TMR_BLK` at offset 76 and `X_PM_TMR_BLK` GAS at
  208 stamp the same port `0xc108` (block base `0xc100` + 8):
  GAS is System I/O (1), bit width 32, bit offset 0, access
  size 3 (dword), address `0xc108` — so the parser's
  legacy/extended compatibility check passes and it reports
  `ExtendedGas`. `PM_TMR_LEN` at 91 is the architectural 4.
  `Flags` at 112 is zero (`TMR_VAL_EXT` clear), so the parser
  reports `Bits24`, matching both backends' `& 0x00ffffff`
  mask. DSDT/FACS/PM1/GPE fields stay zero — no fabricated
  pointers. Mutations (PM_TMR_LEN 5 with checksum fixed,
  corrupted checksum) refuse `InvalidPmTmrLen` /
  `InvalidChecksum` in the pins.
- RSDT is 40 bytes (36-byte header + entry[0]) with a valid
  checksum; entry[0] at offset 36 is `0xE0060`
  (`LINUX_GUEST_FADT_GPA`, 16-aligned, clear of the RSDT
  range, inside the BIOS window). The platform catalogue
  requires a FADT as entry[0] (`AcpiFadtNotFirst` otherwise,
  `MissingAcpiFadt` on an empty root), which this satisfies;
  the old empty-RSDT shape would have failed it. Placement
  is gated three ways: the FADT placement validator (window
  + kernel/initramfs overlap, threaded through
  `validate_linux_payload`), the VMX fixed-range pairwise
  overlap gate carrying rsdp/rsdt/fadt ranges, and the
  loads in the shared `build_prepared_linux_guest` that the
  SVM backend inherits via
  `prepare_real_linux_guest_for_backend`.

## (5) `export_id` accessor Ready gate — APPROVE

Bodies: accessor `shared/src/vb_decide.rs:740-745`; mint and
exits in `dispatch` (`:1518+`), `on_hello` (`:815+`), `close`
(`:885+`). Commits `ba89245ae` (accessor) over the wave-16 mint.

- The gate is exact: `Ready { .. } => self.sub_state.export_id`,
  `_ => 0`. It agrees with `ready_sub_state().export_id` in
  Ready at every pinned step (pre-export 0, minted 1, stable
  through Attach/Detach/DetachAck/re-Attach).
- The machine invariant behind the belt: the sub-state is held
  at `VbReadySubState::EMPTY` (export_id 0) in every non-Ready
  state — `new()`, hello acceptance (which also re-arms
  `next_export_id` to 1), hello refusal, `Bye` (clears on the
  way to AwaitingByeAck), `ByeAck`, and `close()` from any
  state all reset it. So `_ => 0` is redundant unless the
  invariant is broken by construction.
- Mint-once holds through the accessor: first accepted
  `Export` or `ExportAck` in Ready issues the counter value
  and sets `exported`; re-export while exported does not
  remint; detach leaves `exported` and the id standing (only
  `attached`/`attach_acknowledged` clear); refused ops
  (pre-HELLO Export → `BadState`, Attach before export)
  mint nothing. Closed never reopens into a minted Ready.
  The value stays skeleton-local (`u64`, no wire payload) as
  documented.

## (6) Markers vs real literal shapes — APPROVE (notes)

Bodies: `tools/serial_log_markers.py` (`BOOT_STEP_PATTERNS`),
`tools/test_serial_log_markers.py`, VMX layout literal
(`vmx.rs`, wave-17 `acpi_fadt={:#x}` suffix), helper legs
(item 1). Commits `605982854` + integrator `21b072572`.

- Count holds at 16 boot-step patterns. Behavioural probe
  (this verification, python `re` against real shapes):
  `[virtio-blk] argv=virtio-blk` matches `boot_virtio_blk_argv`;
  `[virtio-blk] argv=<non-utf8>` matches the same pattern;
  `[virtio-blk] invalid argv pair` matches
  `boot_virtio_blk_invalid_argv_pair`; the current layout line
  (`… acpi_rsdt=0xe0030 acpi_fadt=0xe0060`) and the
  pre-wave-17 line (ending at `acpi_rsdt=…`) both match the
  layout pattern, while a no-`0x` fadt value or trailing junk
  field do not — the optional group
  `( acpi_fadt=0x[0-9a-fA-F]+)?[ \t]*$` anchors exactly the
  two real shapes, and the VMX literal carries the suffixes
  in rsdp → rsdt → fadt order.
- Gap (non-blocking, pinned as-is): `[registry] argv=agent`
  and `[registry] invalid argv pair` match no pattern — there
  are zero registry patterns, though the second consumer now
  emits those lines on every registry spawn. Boot-step
  patterns are advisory (found/missing only, never the GREEN
  verdict), so this is an audit blind spot, not a false
  verdict. Follow-up: add the two registry patterns (or fold
  the tag into the virtio patterns) in a cleanup wave.
- Doc drift (non-blocking): the pattern comments still cite
  `crates/virtio-blk-driver/src/main.rs:578/:583/:594/:598`
  and "same file" — the bodies moved to
  `libveridian/src/syscalls.rs` in wave 17 (the python tests
  were flipped; the production comments were not).

## (7) Guard first-use span equivalence — APPROVE

Bodies: site `kernel/src/syscall/mod.rs:2660-2673` (take
`:2662`, copy `:2663`, `drop(_edit)` `:2664`, match/log after);
former closure via `git show 49a1a4ddf^:kernel/src/syscall/mod.rs`;
guard/accessor `kernel/src/mm/vmm.rs:233-276`. Commit
`49a1a4ddf`.

- Span equivalence holds: formerly
  `with_page_table_edit_locked(|| write_fault_snapshot_output(..))`
  where the accessor body is `let _page_table_edit =
  lock_page_table_edit(); f()` — guard drops when the accessor
  returns, before the `match` and its serial log. Now: named
  `_edit` binding (live until the explicit `drop(_edit)`, not
  a bare `_` that would drop immediately), direct copy, drop,
  then the same `match`. Take < copy < drop < log is pinned,
  with no `serial_println` and no closure wrap inside the span.
  `frame.rsi`/`snapshot` are read inside the copy call on both
  shapes, and the snapshot was extracted before the take
  (THREADS lock already released) on both — EDIT-before-copy
  with nothing held is preserved. Panic unwinding drops the
  guard either way (RAII).
- Census re-counted: syscall/mod.rs carries 8
  `with_page_table_edit_locked` takes (fault site migrated)
  plus exactly 1 `lock_page_table_edit()` guard take;
  scheduler.rs keeps 2 accessor takes and 0 guard takes; the
  guard type is named only in `vmm.rs`. The accessor still
  delegates to the same blocking take over the same
  `spin::MutexGuard<'static, ()>`, so existing callers' spans
  are unchanged.

## Gates (observed in this verification)

Host tests run from `/tmp` via `--manifest-path` with
`CARGO_BUILD_JOBS=3
CARGO_TARGET_DIR=/home/leonardo/veridian-os/target` and
`RUST_MIN_STACK=67108864` for the r01a runs. Full suites were
not run (Lane 9 owns the full matrix).

```text
cargo test … lane8_wave17     → 8 passed; 0 failed (new pins)
cargo test … lane8_           → 182 passed; 0 failed
cargo test … abi_gates        → 3 passed; 0 failed
cargo test … arg_block_delivery_layout_oracle_grid → 1 passed
cargo test … guest_fadt       → 4 passed; 0 failed
cargo test … cap_boundary (vfs-core) → 18 passed; 0 failed
python3 tools/test_serial_log_markers.py → Ran 29 tests, OK
```

Measured delta: r01a discovers 1784 tests with the 8 new pins
(1776 at the integrated tip = 1757 passed + 19 ignored per
the dashboard; full-suite recount is Lane 9's). No production
delta: this branch adds only the pin file, its `lib.rs`
registration, and this report. No QEMU run exists or is
claimed (no QEMU binary); BOOTED/INTERACTIVELY-VALIDATED are
not asserted anywhere above.

## Overall verdict: APPROVE

All seven wave-17 items hold as integrated. Non-blocking
follow-ups for a cleanup wave: pattern (or fold in) the two
`[registry]` argv lines, and refresh the stale driver
line-number comments in `tools/serial_log_markers.py`.

