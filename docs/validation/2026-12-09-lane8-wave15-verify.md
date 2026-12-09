# Lane 8 — Wave-15 independent verification (760849380)

Fresh verification of wave 15 (`2b097304f..760849380`): the
`spawn_agent` argv producer, 4097 layering, delivery race-contract
pins, empty RSDT, substate clearing completeness, markers14, and
serial quieting. Every diff was read directly and every claim below
was checked against the current production body it names. Pins live
in `kernel/tests/r01a-host/src/lane8_wave15_pins.rs` (13 tests,
registered in `lib.rs`); no production code was edited. QEMU is
absent: nothing here claims a boot or interactive validation.

## Verdicts

| # | Item | Verdict |
|---|------|---------|
| 1 | spawn_agent argv producer | APPROVE |
| 2 | 4097 layering | APPROVE |
| 3 | Race-contract pins truthfulness | APPROVE |
| 4 | Empty RSDT | APPROVE |
| 5 | Substate clearing audit | APPROVE |
| 6 | Markers14 | **REQUEST-CHANGES** |
| 7 | Serial quieting (7 sites) | APPROVE |

Item 6 is the only rejection, and it is narrow: the wave-14 marker
pattern no longer matches the current vmx layout literal. The fix
is a one-line pattern/fixture update for wave 16 (details below).
All other items hold as integrated.

## (1) spawn_agent argv producer — APPROVE

- `AGENT_ARGV` is the static block `b"agent\0"` at
  `init/src/loader.rs:73`, mirroring `VIRTIO_BLK_ARGV` (`:60`).
- Wiring: `spawn_agent` binds `arg_ptr`/`arg_len` variables from
  the static (`loader.rs:677-678`) and passes them as fields 6/7
  of `tcb_configure_with_args(tcb_slot, ehdr.e_entry, stack_top,
  vspace_phys, cnode_slot, arg_ptr, arg_len)` (`:679-687`), then
  starts the TCB. Six bytes fit the kernel gate
  (`MAX_ARG_BLOCK = 256`, 1..=256).
- Loader-wide: exactly two `tcb_configure_with_args(` sites and
  zero `tcb_configure(tcb_slot` legacy sites. The integrator's
  wave-12/wave-14 pin updates (commit `7a13982e5`) state the same
  end state and are quoted by the pin.
- `_start` ignores the pair: all three `spawn_agent` targets
  declare no parameters — `registry/src/main.rs:18`,
  `llm_agent/src/main.rs:63`, `vision_agent/src/main.rs:19` — so
  the delivered RDI/RSI sit in registers the callees never read.
  The virtio-blk driver underscore-binds them
  (`crates/virtio-blk-driver/src/main.rs:565`).
- Legacy wrapper intact: `libveridian/src/syscalls.rs:284-291`
  still delegates `tcb_configure` with the exact `(0, 0)` pair;
  the with-args wrapper (`:300-321`) forwards `arg_ptr`/`arg_len`
  by name in order with no zero literals. Caveat: pair-ignorance
  is verified by signature, not by execution (no QEMU).

## (2) 4097 layering — APPROVE

- Production consts still 4096 everywhere: `VFS_MAX_MOCK_REGION_SIZE
  = 4096` (`memory.rs:55`), `VFS_MOCK_MAX_FILE_SIZE` aliases it
  (`fs_mock.rs:77`), `WIRE_DATA_MAX_LEN` aliases it
  (`wire_transport.rs:150`). Asserted behaviorally in the r01a
  mount (all three equal 4096).
- Storage split semantics: `memory.rs:67-70` enlarges only the
  backing storage under `#[cfg(test)]` (8192); production storage
  aliases the 4096 const. Registration refuses past the *storage*
  size (`memory.rs:178`, `:195`). In the r01a mount the crate is a
  library dependency, so `cfg(test)` is false there: a 4097-byte
  registration refuses `InvalidInput` in both directions, an
  exactly-4096 registration succeeds, and a 4097 buffer against a
  4096 region still refuses `InvalidBuffer` at validation
  (`memory.rs:259-268`). That is the split, proven from both sides.
- Wire staging exact site: `wire_transport.rs:1661-1679` validates
  first (uncontained buffers keep `InvalidBuffer`), then refuses
  `len > WIRE_DATA_MAX_LEN` with `FileTooLarge` (`:1668`), then
  snapshot-reads. Nothing is dispatched or truncated on refusal;
  the fs layer likewise refuses `end > cap` before allocating or
  copying (`fs_mock.rs:670-672`). Codec framing keeps
  `InvalidMessageSize` (`encode_data`, `wire_transport.rs:205`).
- Note (by design, stated in the code): in a production build the
  staging `FileTooLarge` branch is unreachable because validation
  refuses first; it is reachable only in the vfs-core unit-test
  build where test storage exceeds the cap. The vfs-core matrix
  test (`wire_client_cap_boundary_matrix`) was run filtered and
  passes.

## (3) Race-contract pins truthfulness — APPROVE

Lane 3's eight source pins were re-derived independently against
`deliver_arg_block_at_start` (`kernel/src/sched/scheduler.rs:3417-3478`)
rather than trusted:

- Probe legs (`:3421-3426`) conjunct in order generation, dying,
  rip, state, len under one match guard; the probed `vspace_root`
  is captured on success and the sole fallback is
  `_ => return Ok(())`. The probe slice carries no `Err`, layout,
  copy, or clear.
- Recheck legs under EDIT (`:3440-3450`): the generation guard
  with its own refusal, then the combined
  dying/rip/state/vspace/len disjuncts — vspace compared against
  the probed local `vspace`, never the entry's own root — with
  one refusal. Lane 3's per-leg pins correctly point at this
  combined refusal and say so.
- Chain order is strictly admission < EDIT < generation guard <
  generation refusal < combined legs < refusal < layout (`:3452`)
  < copy (`:3460`) < frame rewrite (`:3462`) < block zero (`:3472`)
  < length clear (`:3473`). Exactly two
  `thread changed while starting` sites exist, and the pre-layout
  slice writes no frame, context, block byte, or length.
- Honest limit (stated by Lane 3 and confirmed here): the
  production scheduler is not host-mountable in r01a, so the
  behavioral race itself remains unpinned; these are source-order
  pins. No defect was found in the body.

## (4) Empty RSDT — APPROVE

- Bytes, independently recomputed (Rust pin plus a separate
  Python recomputation during this verification, agreeing):
  header-only 36-byte table, signature `RSDT`, length 36,
  revision 1, OEMID `VERIDN`, OEM table id `VERIDN  `, OEM
  revision 1, creator `VERD`, creator revision 1, checksum byte
  at offset 9 = **155**, whole table sums to 0 mod 256, payload
  zero with `% 4 == 0` (`linux_boot.rs:867` builder).
- Linkage: `LINUX_GUEST_RSDT_GPA = LINUX_GUEST_RSDP_GPA + 48 =
  0xE0030` (`linux_boot.rs:798`), 16-byte aligned, first slot
  after the 36-byte RSDP. The RSDP stamps `0xE0030` little-endian
  at offset `0x10` (`:830` builder); recomputed checksums are
  byte 8 = 217 and byte `0x20` = 220 (the integrator's wave-14 pin
  update to 217, plus the `u32` cast fix in `715954d4c`, are
  correct). XSDT stays zero.
- Parser justification holds against the in-tree parser:
  `sdt.rs` gates length >= 36 (`SDT_HEADER_LEN`), verifies the
  whole-table checksum, gates `payload % entry_size`, and
  enumerates zero entries for a 36-byte RSDT; `rsdp.rs` reads the
  RSDT address at offset 16 and maps zero XSDT to `None`;
  `discover_tables` enumerates the RSDT when non-zero. Caveat:
  this justifies the table against the in-tree host parser only;
  a guest kernel's ACPI parser is out-of-tree and, with QEMU
  absent, unverified.
- Placement is typed: `validate_linux_guest_rsdt_placement`
  (`linux_boot.rs:978`) refuses window/RAM overflow and
  kernel/initramfs overlap with `InvalidLinuxPayload`, is threaded
  through `validate_linux_payload` after the RSDP gate, and the
  vmx layout gate carries the `acpi rsdt` fixed range alongside
  the fixed low ranges (`vmx.rs:1429`); preparation loads the
  table at the shared GPA (`vmx.rs:1631`). Behaviorally pinned:
  disjoint ranges pass, both overlap directions refuse typed.

## (5) Substate clearing audit — APPROVE

Every Ready exit erases all three beside-states (flags, FUNC
table, ping) and every Ready entry starts fresh, verified in the
production arms of `shared/src/vb_decide.rs` and behaviorally
through the public API:

- Exits: the `Bye` row (`:1412-1417`), the confirming `ByeAck`
  row (`:1556-1562`), and `close()` from any state (`:808-814`)
  each clear all three. Closed never re-enters Ready: HELLO and
  non-HELLO return `Closed`, every dispatch refuses
  `TerminalClosed`, and `close()` is idempotent-erasing.
- Entries: both `on_hello` AwaitingHello arms reset all three
  (`:752-771`) — the accepting arm into Ready and the
  version-refusing arm into Closed. Non-exits preserve a dirty
  Ready exactly: refused second HELLO (both windows), non-HELLO
  traffic, and stray `BYE_ACK`/`ERR`/`HELLO_ACK`.
- Forged-dirty cells are honest: Lane 5 forged dirty
  `AwaitingHello`/`AwaitingByeAck` inside the shared crate
  (unreachable publicly — fields are private and `new()` starts
  erased). The forgeries are valid because the resets live in
  the arms themselves, not only in the rows that normally precede
  them; the pin above asserts each arm's three resets at source
  level, and Lane 5's two in-crate audit tests were run filtered
  and pass.

## (6) Markers14 — REQUEST-CHANGES

The pattern is stale against the current vmx literal:

- Wave-14's pattern (`tools/serial_log_markers.py:120-123`)
  anchors end-of-line immediately after `acpi_rsdp=0x...`.
- Wave-15's RSDT lane extended the literal with a trailing
  ` acpi_rsdt={:#x}` (`vmx.rs:1687`), so a real formatted line
  (`... acpi_rsdp=0xe0000 acpi_rsdt=0xe0030`) no longer matches.
  Verified directly in Python during this verification: the
  pattern matches the old rsdp-only line and does **not** match
  the current line.
- The Python suite still passes (26 tests OK) because its fixture
  line lacks the rsdt suffix and its source-literal expectation
  is substring-based (the old literal is a prefix of the new
  one). That masks the drift: in a real log the marker silently
  reads absent. Impact is low — the marker is advisory — but the
  vocabulary claim ("14 patterns cover the current literals") is
  currently false for this line.

Requested fix (wave 16): extend the pattern to require
` acpi_rsdt=0x[0-9a-fA-F]+` after the rsdp field (or accept either
suffix deliberately), update the fixture line and the
source-literal expectation in `tools/test_serial_log_markers.py`,
and add a both-suffixes line to the suffix test. The Rust pin
`lane8_wave15_markers14_layout_literal_drift_pin` asserts the
drift truthfully and will turn red when the pattern is fixed.

Excluded literals are genuinely non-serial (that half holds):
the RSDP/RSDT placement strings are `InvalidLinuxPayload`
payloads, `acpi rsdt` is a `LinuxPayloadRange` label flowing into
a typed error, and `RSDT`/`VERIDN  `/`VERD` are binary byte
constants copied into guest memory. None sits in a serial window.

## (7) Serial quieting — APPROVE

Seven sites, plain removals, nothing else:

- `kernel/src/cap/space.rs` `lookup_slot_cap` (`:396`): all six
  former `[DEBUG]` prints removed, zero `serial_println!` in the
  window, none of the six literals survives file-wide. All six
  explicit `return None;` sites plus the trailing depth `None`
  stand, and the caller-facing signature is unchanged.
- `kernel/src/arch/x86_64/syscall.rs:782`: the reply-chain
  `if !push_ready_checked_inner(...) { serial }` became
  `let _ = push_ready_checked_inner(...);` — same call, same
  arguments, evaluated once, result discarded as before. The
  `[FASTPATH]` literal is gone file-wide; the surrounding Ready
  transition and lock drop are untouched.
- No EDIT taken: neither window names
  `with_page_table_edit_locked`, and the lane diff adds no lock
  acquisition (only comments mention the prospective hold). No
  restructure: the diff is print-line removals plus the
  `let _ =` discard shape.

## Gates (run from /tmp unless noted)

- `lane8_wave15` filter: **13 passed**, 0 failed.
- `lane8_` filter: **162 passed**, 0 failed.
- `abi_gates` filter: **3 passed**, 0 failed.
- Kernel check from the repo root
  (`cargo check -p veridian-kernel --target x86_64-unknown-none`):
  **PASS**.
- Supporting filtered runs: vfs-core
  `wire_client_cap_boundary_matrix` 1 passed, `test_register_*`
  7 passed; shared `ready_exits`/`every_ready_entry` 1+1 passed;
  `tools/test_serial_log_markers.py` 26 tests OK (see item 6 for
  why this does not rescue the stale pattern).

## Count deltas vs baselines on 760849380

- r01a-host: 13 new pins (this file); discovered total 1740
  (baseline 1708 passed + 19 ignored = 1727, +13). `lane8_` filter:
  149 -> 162.
- veridian-vfs-core: 1344 discovered in filtered runs (baseline
  1339 passed; wave-15 added the four `test_register_*` memory
  tests and extended the wire matrix in place).
- shared vb_decide audit tests: 2 new (Lane 5), both pass filtered.
- No production files changed by this verification.

