# Lane 8 — Wave-18 independent verification (5cfb4d1f3)

Fresh verification of wave 18 (`4654a6f7f..5cfb4d1f3`, integrated
tip `44679bd5e` + dashboard `5cfb4d1f3`). Every claim below was
checked against the current production body it names, read
directly (pre-wave shapes re-derived with `git show` where the
claim is an equivalence). Pins live in
`kernel/tests/r01a-host/src/lane8_wave18_pins.rs` (8 tests,
registered in `lib.rs`); no production code was edited. QEMU is
absent: nothing here claims a boot or interactive validation;
TESTED only.

## Verdicts

| # | Item | Verdict |
|---|------|---------|
| 1 | Guest MADT vs real parser + single-vCPU precondition | REQUEST-CHANGES (narrow) |
| 2 | Guard site-2 span at chained REPLY_RECV | APPROVE |
| 3 | llm/vision consumption placement vs heap init | APPROVE |
| 4 | Block pins honesty (ReadOnly / seed seam / short reads) | APPROVE |
| 5 | Bound census completeness | APPROVE |
| 6 | export_id grid spot-independence | APPROVE (notes) |
| 7 | Registry marker patterns vs real line shapes | APPROVE |

Item 1 splits in two. The builder/parser agreement approves
outright. The single-vCPU *launch* shape holds on both
backends. What fails is one sentence of the wave-18 wording:
the SVM CPUID leaf-1 mask does not do what the new payload
test and the builder doc say it does (details below). The
mask itself is pre-existing (phase 11.9, `e2ed4c5c7`; SVM is
untouched in the wave-18 range), so this is a claim defect
landed by wave 18, not a wave-18 production regression. Fix
either by reporting EBX 0 on SVM leaf 1 like VMX, or by
correcting the test and doc wording to state that bits 15:8
are preserved from the host.

## (1) MADT builder vs parser; single-vCPU precondition — REQUEST-CHANGES (narrow)

Bodies: builder constants and `build_linux_guest_madt`
(`kernel/src/arch/x86_64/linux_boot.rs:851-871,1008-1033`),
`build_linux_guest_rsdt` (`:802,921-941`); parser
`kernel/src/acpi/madt.rs:9` (`MADT_HEADER_LEN = 44`), `parse`
(`:187-318`), local-APIC arm (`:219-231`), `normalize`
(`:322+`); wave-18 test
`guest_madt_bytes_parse_to_single_lapic`
(`linux_boot_payload_tests.rs:3462`).

- Builder/parser agreement holds byte for byte. The built
  table is 52 bytes: `APIC`, declared length 52 equal to the
  slice (the parser's exact-length demand), revision 1, LAPIC
  address `0xFEE0_0000` at offset 36, flags 1 (PCAT_COMPAT) at
  offset 40, and one entry at offset 44 — type 0, length 8,
  UID 0, APIC ID 0, flags 1 (Enabled) — which is exactly the
  shape the parser's type-0 arm requires (length 8, UID/APIC
  bytes at +2/+3, flags u32 at +4). The checksum byte is 195
  by independent recompute (zero byte 9, sum, negate; whole
  table sums to 0). `parse` yields one XApic/Enabled CPU and
  nothing else (no I/O APIC, override, NMI, override-address
  or unknown entries); `normalize(…, 0)` selects it as the
  sole BSP (discovered/boot/selected all 1). RSDT is 44 bytes
  with entry[0] = FADT GPA `0xE0060` and entry[1] = MADT GPA
  `0xE0140` (= FADT GPA + 224, 16-byte aligned, clear of the
  220-byte FADT), checksum valid.
- Launch shape: VMX executes exactly one
  `vmlaunch_linux_entry` call (`vmx.rs:2565`, counted once);
  SVM reuses the shared preparation
  (`prepare_real_linux_guest_for_backend`) over one prepared
  VMCB. One launched vCPU per backend is true.
- CPUID leaf 1, VMX: `ebx: 0` (`vmx.rs:1897` in
  `emulate_linux_cpuid`). APIC-ID byte and logical-processor
  byte both zero, matching the one-entry table.
- CPUID leaf 1, SVM: `ebx: host.ebx & 0x0000_FF00`
  (`svm.rs:3157`, comment `// CLFLUSH line size`). Under the
  architectural leaf-1 EBX layout (7:0 CLFLUSH line size,
  15:8 logical processors per package, 23:16 initial APIC ID,
  31:24 max addressable IDs), this mask keeps bits 15:8 —
  the logical-processor byte — *from the host*, and zeroes
  the CLFLUSH byte. The wave-18 claim (payload test
  `guest_single_vcpu_shape_on_both_backends_is_pinned`,
  `linux_boot_payload_tests.rs:3646+`, and the builder doc at
  `linux_boot.rs:996-1001`) says the mask keeps "the CLFLUSH
  byte only" and zeroes "the APIC-ID and logical-ID fields".
  That is backwards on the kept byte and wrong on the zeroed
  logical byte: on a multi-logical-processor host the SVM
  guest sees a nonzero logical-processor count beside a
  one-entry MADT. The APIC-ID byte is zeroed on both
  backends, so APIC ID 0 itself is consistent.

Required change (either): set SVM leaf-1 EBX to 0 to match
VMX, or rewrite the payload-test and builder-doc claims to
"mask preserves the host logical-processor byte (bits 15:8)
and zeroes CLFLUSH/APIC-ID/max-ID bytes" and accept the
guest-visible inconsistency explicitly. The new lane-8 pin
freezes the as-found mask bytes with this discrepancy
recorded, so a fix on either side will (correctly) trip it.

## (2) Guard site-2 span at chained REPLY_RECV — APPROVE

Bodies: chained site `kernel/src/syscall/mod.rs:3951-3987`;
fault-snapshot site (site 1) `:2662-2671`;
`write_recv_output` `kernel/src/syscall/helpers.rs:301-329`;
guard/accessor in `kernel/src/mm/vmm.rs` (delegating accessor,
pinned in wave 17 and unchanged).

- Order holds exactly: destructure `Some((next_tid, msg,
  is_syscall))` (`:3951`), read `rx_out_ptr = frame.r14`
  (`:3969`), then take `<` copy `< drop(_edit)` `<` the
  `serial_println!` error log (`:3976-3986`). The span between
  take and drop contains only the single `write_recv_output`
  call: no `serial_println`, no `with_page_table_edit_locked`
  closure wrap, no `with_tcb_mut`, no `.lock()`.
- `next_tid` parameter claim verified: it is destructured
  before the take and passed as `write_recv_output`'s
  `sender_tid: u64` parameter (`helpers.rs:303`); `msg`,
  `cap_slots`, `cap_count` likewise predate the take. Nothing
  is looked up between take and drop, and the callee body is
  one `copy_to_user` with no lock or serial of its own.
- Equivalence to the former closure wrap holds: the accessor
  is `let _page_table_edit = lock_page_table_edit(); f()` with
  the guard dropping at accessor exit, i.e. the same hold span
  as take/copy/explicit-drop. Result capture and post-drop
  match/log are unchanged; no early return was introduced.
- Census: syscall/mod.rs accessor takes 7, guard takes 2
  (fault-snapshot + chained); scheduler.rs accessor takes 2
  and names no guard take. Matches the integrator pins.
- Minor note (non-blocking): the retained sec11 comment at
  `:3971-3972` ("no lock held here; logged after the guard
  drops") now sits directly above the sec16 take and reads
  stale; the sec16 comment below it is accurate.

## (3) llm/vision consumption placement — APPROVE

Bodies: `llm_agent/src/main.rs:63-78` (helper call `:69`,
`init_heap` `:77`), `vision_agent/src/main.rs:19-34` (helper
`:25`, `init_heap` `:33`), `print`
(`libveridian/src/syscalls.rs:392-398`), helper (`:420-447`).

- Both agents name the delivered pair, call
  `log_delivered_argv` under their own tag as the first
  statement of `_start`, before `init_heap` and before the
  first IPC call in the flow (llm's first IPC is inside
  `register_with_naming_server`/`wait_for_vision_agent`;
  vision's is the lookup `ipc_call` at `:57`). No local
  `MAX_ARG_BLOCK` mirror in either file.
- Tags match pre-existing print prefixes: every print in each
  file already used `[llm_agent]` / `[vision_agent]`
  (e.g. the pre-existing `print("[llm_agent] Booting...\n")`
  immediately after the new call, and the same line in
  vision). The helper composes tag + suffix, so the emitted
  lines keep the file's established shape.
- Heap safety verified from the print body, as tasked:
  `print` is a bare `syscall(SYS_PRINT, s.as_ptr(), s.len(),
  0,0,0)` — no allocation, formatting, or heap state. The
  helper window likewise contains no `alloc`/`Vec`/`format!`.
  Placement before heap init is additionally pre-proven by
  the agents' own pre-wave shape: both already printed
  "Booting..." before `init_heap` before this wave. The
  helper's one dereference is of the delivered block the
  loader mapped before START, bounded by the same validation
  legs pinned in wave 17.

## (4) Block pins honesty — APPROVE

Bodies: `BlockVfsTransport::send_read`
(`crates/veridian-vfs-core/src/block_transport.rs:342-410`),
`send_write` (`:412-421`), `D1BlockDriver::seed` (`:809-845`);
wave-18 pins in the same file's test module (`727cde7fa`).

- ReadOnly precedence re-derived: `send_write` is
  unconditional — readonly header, `bytes: 0`, no copy, and
  no cap check of any kind. An oversize contained write
  therefore refuses `ReadOnly` (never a truncated success,
  never `FileTooLarge` at this transport). The claim of
  precedence over the writable transports' staging refuse is
  accurate: there is no staging leg here to compete with.
- Seed seam re-derived: `entry.byte_len >
  VFS_MOCK_MAX_FILE_SIZE` (4096) refuses `FileTooLarge`
  before that entry's sector copy and before `create_file`;
  the post-refusal copy is `min(512, remaining)` exact chunking.
  Scope note: the refuse is per-entry in superblock order —
  seeding stops *at* the oversize entry, so earlier entries
  in the same image would already have landed. The pin's
  "no file landed" holds for its single-entry image and is
  not a general atomicity claim; neither the test nor its
  comment overclaims beyond that.
- Short-read counts re-derived: `available =
  byte_len.saturating_sub(offset)`, `count = min(available,
  buf.len)`, destination slice built from `count` only, loop
  fills exactly `count`, cursor advances by `copied`, reply
  returns `bytes: copied`. Hence a 4097-byte buffer over a
  4096-byte file returns 4096 prefix-identical with the byte
  past the count untouched, and over a 300-byte file returns
  300 (remainder-governed, no blind 4096 clamp — the read
  body never names `VFS_MOCK_MAX_FILE_SIZE`). The
  `count == 0` leg returns an OK zero-byte reply, so EOF
  re-reads are 0, not refusals. All four wave-18 behavioural
  pins were re-run for this verification (see Gates).

## (5) Bound census completeness — APPROVE

Independent grep over `kernel/src` (this verification, not
the wave-18 pin's file list): `USER_CANONICAL_TOP`
declarations are exactly four — `sched/spawn.rs:194`,
`mm/user_range.rs:4`, `syscall/abi.rs:127` (pub(crate)),
`syscall/sysarg.rs:27` — all spelled `0x0000_7FFF_FFFF_FFFF`.
`DIRECT_MAP_OFFSET` declarations are exactly two —
`sched/spawn.rs:198`, `mm/address.rs:21` — spelled
`0xFFFF_8000_0000_0000`. Every other occurrence of the
direct-map hex in `kernel/src` is a comment (`mm/vmm.rs:8`,
`:359-360`; `mm/mod.rs:16`) or the distinct kernel-base value
`0xFFFF_FFFF_8000_0000` (`sched/mod.rs:58`, `mm/vmm.rs:893`),
which is not a direct-map declaration. `MAX_ARG_BLOCK`
declarations are exactly two repo-wide in production sources:
`spawn.rs:202` and `libveridian/src/syscalls.rs:405`, both
256. No alternate spelling (ununderscored hex, decimal) of
either bound exists in `kernel/src`. The wave-18 pin set
(spawn/user_range/address/abi/sysarg/libveridian, one each,
plus compiled-constant equality and the dispatch
`const _` asserts at `syscall/mod.rs:24-27` tying sysarg to
abi and to mm top) is therefore complete for declarations.
Consumers without declarations (`vmm.rs` importing
`DIRECT_MAP_OFFSET` from `mm::address`) verified present.
Honest scope limit: spawn's own two copies are tied to the
mm/sysarg copies by the host pin's literal assertions, not by
a compile-time assert in production code; the literals
currently agree, so the census claim as made holds.

## (6) export_id grid spot-independence — APPROVE (notes)

Bodies: accessor `shared/src/vb_decide.rs:740-746`,
`VbDispatchOp::ALL` (`:1152`, 14 kinds), wave-18 grid
(`:5237+`, `:5392+`; cell asserts `:5328`, `:5456`).

- Cell arithmetic re-derived: main grid 6 states × (4
  transitions + 14 dispatch ops + 5 sequences) = 138;
  companion 5 origins × (4 + 14) = 90. Both grids assert
  their totals against the computed loop counts, and
  `ALL.len() == 14` is itself pinned elsewhere in the file,
  so a fifteenth op kind would break the totals rather than
  silently re-cell. Note: sequences count as one cell each
  although each step is invariant-checked (11 step-checks per
  state across the five sequences), so 138 understates the
  checks actually performed — the count is conservative, not
  inflated.
- Invariant form: Ready ⇒ accessor equals held sub-state
  `export_id`; non-Ready ⇒ accessor 0 *and* sub-state EMPTY.
  As the grid's own comment acknowledges, the invariant alone
  is an agreement check between two readings of the same
  production state — a fabrication moving both together would
  pass it. Independence therefore rests on the spot layer,
  which is real: per-builder pre-op literals (0/0/1/1/0/0,
  with the two non-Ready builders deliberately built from
  minted-then-exited sessions so a stale held 1 would show),
  exact-value spots (first Export and first ExportAck mint
  exactly 1, re-export/detach/re-attach/Ping/Pong/accepted
  FuncReq preserve 1, entering Ready starts at 0, BYE exit
  drops to 0), and the companion grid's five non-Ready entry
  origins (BYE from empty, refusal-close, BYE_ACK-close,
  close-from-AwaitingHello, close-from-AwaitingByeAck). The
  lane-8 pin re-asserts the spot literals and re-runs the
  mint/stability/exit spots behaviourally with hand values.
- Accessor shape verified: `Ready { .. } => sub_state.export_id`,
  `_ => 0`. No defect found; "no production defect" holds.

## (7) Registry marker patterns vs real shapes — APPROVE

Bodies: patterns `tools/serial_log_markers.py:190-196`
(count comment `:98-105`), helper legs
(`libveridian/src/syscalls.rs:420-447`), registry delegation
(`registry/src/main.rs:23`, before the initial
`ipc_receive`).

- Emitted shapes re-derived leg by leg: the OK leg composes
  `print(tag)` + `print(" argv=")` + `print(name)` +
  `print("\n")` → `[registry] argv=agent` for the delivered
  `b"agent\0"` block (one trailing NUL stripped); the
  non-UTF-8 leg composes `[registry] argv=<non-utf8>`; the
  invalid leg composes `[registry] invalid argv pair`. The
  patterns `^\[registry\] argv=.*[ \t]*$` and
  `^\[registry\] invalid argv pair[ \t]*$` match all three
  shapes (the `.*` also admits an empty name from a lone-NUL
  block, which the helper can emit). Verified directly
  against the compiled pattern set: all three real shapes
  match, the missing-space and unanchored-prefix variants do
  not, and the virtio pair is unaffected (distinct tag).
- Count: 18 boot-step patterns at runtime (the two registry
  patterns are the wave-18 addition closing the wave-17
  pinned gap; comments updated to the post-move helper line
  numbers, retiring the stale driver-line citations noted in
  wave 17).
- Advisory status unchanged: the legacy zero pair prints
  nothing, so absence on a healthy boot leaves the verdict
  GREEN; the python gate's negative legs (unanchored
  mentions, the unrelated `[registry] Received IPC!` line)
  pass. Patterns are close to the helper's concatenation
  contract by construction — any future helper-leg wording
  change must move these patterns with it, which the
  source-shape legs in both test suites now enforce.

## Gates (observed this verification)

Run from `/tmp` with `--manifest-path`, `CARGO_BUILD_JOBS=3`,
`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`,
`RUST_MIN_STACK=67108864` for the r01a runs:

- `cargo test … lane8_wave18` — 8 passed (this file's pins:
  MADT builder/parser, single-vCPU source shape, guard span,
  llm/vision placement, block honesty, bound census,
  export_id spots, registry markers).
- `cargo test … lane8_` — 190 passed, 0 failed.
- `cargo test … abi_gates` — 3 passed.
- `python3 -m unittest` on `tools/test_serial_log_markers.py`
  (full file; pytest is absent on this host) — 31 tests OK.
- Extra for item 4: `cargo test` on
  `crates/veridian-vfs-core` filtered `cap_boundary` —
  18 passed (includes the four wave-18 block pins).

Filtered gates only, per lane ownership; the full matrix
belongs to Lane 9. Evidence grade: TESTED only — no boot,
no interactive validation, QEMU absent.
