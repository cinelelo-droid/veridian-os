# Lane 8 verification — wave 20 (`ce8c81aed..3d7840357`)

Verdict: **PASS (TESTED only), with one comment-cite hygiene
defect and two honesty clarifications**. No behavioral defect
found in any assigned item. The hygiene defect is the stale
`vmx.rs:1711` cite in item 6 (actual line 1716 at this tip);
the pattern it annotates is unaffected. The clarifications
(item 5) narrow what two wave-20 test comments claim: the
flush shortening path is unreachable in the current mock, and
the 65-char leg pins a 64-byte-prefix image, not an encoder
truncation. Neither changes any test assertion, all of which
pass. No other REQUEST-CHANGES item.

Scope: wave-20 integration range `ce8c81aed..3d7840357` (tip
`3d7840357`): Lane 4 DSDT/FADT (`2581cf2a9`), Lane 1 entry
census (`d6fbf5e20`), Lane 3 SpawnTable pins (`ba4a2208a`),
Lane 5 hello matrix (`617ce1753`), Lane 2 flush/readdir pins
(`ae40309e8`), Lane 6 markers hygiene (`2e26119be`), Lane 7
fourth guard-held EDIT site (`bf0aeb6de`, scope recount only),
Lane 9 matrix doc (`4c978367c`, doc-only), Lane 8 wave-19
verification merged in (`14b7bfe4d`, verified last wave),
integrator EDIT pins (`36e9440e7`), dashboard (`3d7840357`).
Every body cited below was read in full before use. Nothing
here claims a boot: QEMU is absent on this host, so the grade
is TESTED at most.

Deliverables: `kernel/tests/r01a-host/src/lane8_wave20_pins.rs`
(8 pins, registered in `kernel/tests/r01a-host/src/lib.rs`)
and this document. An independent Python probe (spec-level
DSDT/FADT recomputation plus raw-source recounts for items
1–3, 5 and 6) was run against this worktree; its literals are
cross-checked against the Rust pins and the wave-20 test
literals.

## 1. Guest DSDT AML / FADT stamp — VERIFIED

Python walk from the layout spec in
`kernel/src/arch/x86_64/linux_boot.rs` (GPA chain from the
literals: RSDP `0xE0000`, RSDT `0xE0030`, FADT `0xE0060`, MADT
`0xE0140`, XSDT `0xE0180`, DSDT `0xE01C0` = XSDT + 64, the
first 16-byte slot after the 52-byte XSDT) independently
decodes the built tables:

- DSDT header (36B, `build_linux_guest_dsdt` :1150): signature
  `DSDT`, declared length 65, revision 1, OEMID `VERIDN`,
  TableID `VERIDN␣␣`, OEM revision 1, CreatorID `VERD`,
  Creator revision 1. Whole-table sum 0 with checksum byte
  **211** (recomputed by zero-and-negate in both the Python
  probe and the Rust pin; matches the wave-20 payload-test
  literal at `linux_boot_payload_tests.rs:4104`).
- AML at offset 36: `DefBlockOp` `0x5B 0x41`, PkgLength byte
  26 (follow-count 0, value 26). The walk 36 + 2 + 1 + 26
  lands at **65, exactly the table end** — empty TermList,
  no trailing byte. AML identity fields repeat the header
  identity (`VERIDN` / `VERIDN␣␣` / 1 / `VERD` / 1) at
  offsets 39..65.
- FADT (220B, `build_linux_guest_fadt` :1008): offset 40
  stamps `0xE01C0` (`LINUX_GUEST_DSDT_GPA`, :1022, before the
  checksum solve), offset 36 (FIRMWARE_CTRL/FACS) is still
  **zero**, whole-table sum 0 with checksum byte **124**
  recomputed (75 with the stamp zeroed — both derivations
  agree with the payload-test literals :4147/:4167).
- The DSDT is not a root entry: neither RSDT nor XSDT entry
  carries `0xE01C0` (both carry FADT then MADT), so the FADT
  field is the only channel to it, as documented.

Pinned by `lane8_wave20_dsdt_aml_decode_recomputed_pin`.

## 2. Userland entry census — VERIFIED (9 = 5 + 4)

Independent Python recount of `fn _start(` over every `.rs`
file in the tree: 36 raw matches, of which 26 are string
literals inside host-test pins (not entries), 1 is the
kernel's own `_start(boot_info: &'static BootInfo)` at
`kernel/src/main.rs:749` (counted apart, never userland),
and exactly **9 are userland binary entries, one per
main.rs**:

- Pair-taking (5): `init` (:2497, initramfs ptr/size pair),
  `crates/virtio-blk-driver` (:578), `registry` (:18),
  `llm_agent` (:63), `vision_agent` (:19) — the last four
  spelled `fn _start(arg_ptr: u64, arg_len: u64)`.
- No-arg (4): `provider_svc` (:42), `roottask` (:42),
  `roottask_exit` (:42), `ipc_timeout` (:38).

Bytes doors recounted: `tcb_configure_with_args(` occurs
exactly **2 times as calls in `init/src/loader.rs`** (:236
driver, :683 generic agent, driver first), 0 times in
`init/src/main.rs`, once in `init/src/runtime.rs` (the
definition, :571), and twice in `libveridian/src/syscalls.rs`
(the definition :300 plus the legacy wrapper's one call
:291 with the exact `(0, 0)` pair). No other production
occurrence exists; the rest of the tree-wide matches are
test literals. The Lane 1 census lists are complete.
Pinned by `lane8_wave20_entry_census_recount_pin` (the
authored `census_*` tests also pass: 8 filtered tests).

## 3. SpawnTable oracle independence — VERIFIED

Mutation-site recount in `kernel/src/sched/spawn.rs`
(struct at :644 to end of file; whole-file counts identical,
verified by both the Python probe and the Rust pin): reset
`used: 0,` ×1, `self.used += 1;` ×1, `self.used -= 1;` ×1,
claim `self.occupied[slot] = true;` ×1, free store ×1,
`N - self.used` ×1, `self.used >= N` ×1, and `self.used =`
×**0** — no assignment outside `new`. Order re-read:
`validate_request(req)?` < claim < increment <
`Err(TableFull)`; release guard (`slot >= N ||
!occupied[slot]`) < free store < decrement. The Lane 3
oracle derivation (validate first, lowest-free claim,
guarded release) matches the body, and the N=0 boundary
spot (already full, releases refuse, ledger unmoved) holds
through the mounted API. The behavioral ledger pins
themselves (`admission_accounting_*`, 7 tests) pass filtered.
Pinned by `lane8_wave20_spawntable_mutation_sites_recount_pin`.

## 4. Hello matrix oracle — VERIFIED

Oracle source re-read from the contract file, not the decide
module: `shared/src/vbridge_contract.rs:93-97` spells
`VB_VERSION_MIN: u16 = 1`, `VB_VERSION_MAX: u16 = 1`,
`VB_FEATURES_V1: u32 = 0` (compiled values match; refusal
codes 2 and 5 confirmed). Body order in
`negotiate_version_in` (`vb_decide.rs:148`) is inverted →
no-overlap → peer-below → peer-above → `Ok(hi)`, and
`negotiate_features` (:190) is the bare intersection
`offered & VB_FEATURES_V1` — exactly the Lane 5 oracle's
stated derivation (no-overlap is unreachable under [1,1] but
the order is pinned), so the 200-cell matrix oracle is
independent of the code under test in the way claimed.
Terminality re-read from `on_hello` (:824): the `Closed` arm
answers first, the AwaitingHello Err arm stamps
`self.state = Closed` (:849) before answering
`HelloRefused` with `VB_ERR_UNSUPPORTED_VERSION`, and no arm
reopens a closed session; the Ready/AwaitingByeAck arm
refuses bad-state with state unchanged (negotiation not
re-run). Behavioral spots through the public surface agree
(accept → Ready with grant intact through a refused second
HELLO; refuse → Closed and stays Closed; all 32 single-bit
offers mask to 0). The authored matrix tests pass filtered
(2 + 1 + 1). Pinned by
`lane8_wave20_hello_oracle_contract_spots_pin`.

## 5. Flush / readdir pins honesty — VERIFIED with clarifications

`truncate(got)` reachability, re-derived from the bodies:
`flush` (`block_transport.rs:862`) allocates `entry.size`
bytes (:890, size from `read_dir_entry` = node size,
`fs_mock.rs:621`), reads with `read_data` (:891; effective
size `min(file_size, slot_size)`, :641), truncates to `got`
(:892), then records `data.len()` (:927) — the code order
the wave-20 comment claims. **But the shortening case is
unreachable in the current mock**: every size mutator moves
node size and slot size together at exactly three paired
sites — create (:511/:513, equal because oversize is refused
beforehand at :496), truncate-to-zero (:553/:557), and
write (:693/:698, both grow to the same end) — so
`got == entry.size` for every reachable file and
`truncate(got)` is a defensive no-op. The partial-seed test
proves what its assertions say (actual seeded length 4
recorded, no phantom, clean reseed); it does not exercise a
shortening truncation, and the comment should not be read
as claiming that coverage. The exact-4096 round-trip leg
stands as written (9-sector image, length 4096 at LBA 1).

65-char boundary semantics, re-read: `D1_NAME_LEN` is 64
(:33); parsing yields `name_len <= 64` always (first NUL or
the full field, :96); `flush` refuses `name_len > 64` with
`Unsupported` (:871) before any read; the standalone
readdir copy (:578) is bounded by the same 64
(`VFS_DIRENT_NAME_MAX`, `ipc.rs:435`). There is therefore
**no production encoder that truncates 65 → 64**: the
wave-20 test's 65-char leg builds its image from the
explicit 64-byte prefix (`&intended65[..64]`) and pins the
prefix identity returning with an honest `name_len == 64`,
the full 65-char path refusing `NotFound`. That is the
truthful boundary behavior for the format; the 64-char leg
(whole name, empty NUL, openable 65-byte `/`-path) also
stands. Both authored tests pass filtered (2 + 1 in
veridian-vfs-core). Pinned by
`lane8_wave20_flush_truncate_reachability_reread_pin` and
`lane8_wave20_readdir_64_65_boundary_reread_pin`.

## 6. Markers hygiene — premise VERIFIED, cite STALE (defect)

Reading the lines directly: the Lane 6 refresh set the
cite in `tools/serial_log_markers.py:91` to `vmx.rs:1711`,
which was correct on its pre-DSDT base (verified at
`ce8c81aed`: the layout format string sat at line 1711).
At this tip the DSDT vmx edits shifted the print block by
five lines: line **1711 now opens the preceding
payload-validated print** (`vmx.rs:1711-1713`), the layout
macro is at :1715 and its format string at **:1716**, args
ending at `layout.acpi_fadt_gpa` (:1726). The cite is stale
by five lines — a comment-only defect introduced by the
wave-20 integration itself (Lane 6 and Lane 4 were both
correct on their own bases). Refresh `:1711` → `:1716`
when convenient; the pin below fails until the cite and
the pin are updated together, which is the intended forcing
function.

The unprinted-suffix premise itself still holds, extended
by the DSDT: `LinuxGuestLayout` carries `acpi_madt_gpa`,
`acpi_xsdt_gpa` and now `acpi_dsdt_gpa` (:1491-1493, all
populated), but the layout format ends at `acpi_fadt={:#x}`
with no madt/xsdt/dsdt field printed or passed, and the
marker pattern admits only an optional fadt suffix before
end-of-line — so a suffixed line still does not count, as
the new Python test pins. The full marker suite passes
(33 tests). Pinned by
`lane8_wave20_markers_layout_line_unprinted_suffix_pin`.

## Scope recount — EDIT census 5 + 4 VERIFIED

Outside the six assigned items, the sec18 flip: fresh
recount of `kernel/src/syscall/mod.rs` gives exactly 5
`with_page_table_edit_locked` accessor takes, 4
`lock_page_table_edit()` guard takes (each a `let _edit =`
take), 0 `PageTableEditGuard` mentions, and 2 takes in the
scheduler — matching the integrator's wave11/16/17/18 pin
updates (`36e9440e7`). Pinned by
`lane8_wave20_edit_census_recount_pin`.

## Gates run (this worktree, from `/tmp`)

All with `CARGO_BUILD_JOBS=3`,
`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`,
`RUST_MIN_STACK=67108864`, manifest-path invocation:

- `cargo test … lane8_wave20` — 8 passed, 0 failed
  (1839 filtered out).
- `cargo test … lane8_` — 206 passed, 0 failed
  (1641 filtered out).
- `cargo test … abi_gates` — 3 passed, 0 failed
  (1844 filtered out).
- `python3 -m unittest test_serial_log_markers` (in
  `tools/`) — 33 tests OK.
- Corroborating filtered runs of the wave-20 authors'
  tests (not substitutes for the gates above):
  `hello_matrix` 2 passed, `hello_single_bit` 1,
  `hello_in_wrong` 1, `census_` 8, `admission_accounting`
  7, `guest_dsdt` 3 + `guest_fadt_dsdt` 1 (r01a-host);
  `block_flush` 2 and `block_readdir_64char` 1
  (veridian-vfs-core). All passed.

Full-matrix ownership stays with Lane 9; no full run was
made here, per tasking. No QEMU run (absent): TESTED only.
