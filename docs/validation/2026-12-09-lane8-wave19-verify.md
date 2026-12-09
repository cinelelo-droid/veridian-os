# Lane 8 verification — wave 19 (`5cfb4d1f3..ce8c81aed`)

Verdict: **PASS (TESTED only)**. All seven assigned items verified
independently. No defect found; no REQUEST-CHANGES item.

Scope: wave-19 integration range `5cfb4d1f3..ce8c81aed` (tip
`ce8c81aed`), tests/docs plus two one-line production changes
(SVM CPUID EBX stamp; third guard-held EDIT span, read for the
funnel recount only). Every body cited below was read in full
before use. Nothing here claims a boot: QEMU is absent on this
host, so the grade is TESTED at most.

Deliverables: `kernel/tests/r01a-host/src/lane8_wave19_pins.rs`
(8 pins, registered in `kernel/tests/r01a-host/src/lib.rs`) and
this document. An independent Python recomputation probe was
run for items (1), (2), (3), (6) and (7); its literals are
cross-checked against the Rust pins and the wave-19 test
literals.

## 1. XSDT builder / RSDP stamp — VERIFIED

Python recomputation from the field layout in
`kernel/src/arch/x86_64/linux_boot.rs` (`build_linux_guest_rsdp`
:905, `build_linux_guest_rsdt` :944, `build_linux_guest_xsdt`
:1077) reproduces all checksums independently of the builders:

- GPA chain: RSDP `0xE0000`, RSDT `0xE0030` (+48), FADT
  `0xE0060` (+48), MADT `0xE0140` (+224), XSDT `0xE0180` (+64);
  XSDT is the first 16-byte slot after the 52-byte MADT
  (52 rounded up to 16 is 64). XSDT end `0xE01B4` is inside the
  BIOS window end `0x100000`.
- RSDP (36B, revision 2): first-20 sum 0 with checksum byte 217
  at offset 8; full-36 sum 0 with extended byte 77 at `0x20`;
  RSDT address `0xE0030` at `0x10`, length 36 at `0x14`, XSDT
  address `0xE0180` at `0x18`, reserved tail zero. Zeroing the
  XSDT field keeps the first-20 sum at 0 and breaks the
  full-36 sum, proving the stamp is outside the legacy
  checksum and inside the extended one, as documented.
- RSDT (44B): whole-table sum 0, checksum byte 214; entries
  `[0xE0060, 0xE0140]` (FADT, MADT) at 4-byte width.
- XSDT (52B, revision 1): whole-table sum 0, checksum byte 200;
  identical entries at 8-byte width; payload 16 % 8 == 0.

These literals match the wave-19 Rust test literals in
`linux_boot_payload_tests.rs` (217, 77, 200) and are re-pinned
by `lane8_wave19_xsdt_rsdp_checksums_recomputed_pin`, which
recomputes each checksum by the zero-and-negate method rather
than trusting the stamped byte.

Catalogue-preference claim re-read: `selected_root`
(`kernel/src/platform/adapters/acpi.rs:184`) returns XSDT only
when `revision >= 2` and the address is nonzero, else RSDT,
else `MissingAcpiRootTable`; the catalogue consumer
(`discover_acpi_tables` :496) reads 8-byte entries for the
XSDT root (width at :524, read at :565) and enforces FADT at
entry 0 (:588). `discover_tables`
(`kernel/src/acpi/sdt.rs:56`) tries `enumerate_root(xsdt,
XSDT)` first and reaches RSDT only on XSDT error;
`enumerate_root` (:103) uses entry size 8 for XSDT and refuses
a misaligned payload. Nuance, not a defect: the SDT fallback
is error-triggered, while the catalogue selection is
presence-triggered (a present-but-invalid XSDT errors in the
catalogue rather than falling back). The builder docs phrase
both as "falls back to the RSDT"; with this XSDT valid by
construction the distinction is unobservable for the guest.
Pinned by `lane8_wave19_catalogue_xsdt_preference_reread_pin`.

## 2. SVM CPUID EBX-0 fix — VERIFIED (complete for EBX)

The production change is one field (`svm.rs:3157`):
`ebx: host.ebx & 0x0000_FF00` became `ebx: 0`, matching VMX
leaf 1 (`vmx.rs:1904`). Full EBX inventory of both Linux CPUID
functions, independently grepped: SVM stamps EBX seven times
(leaf-0 vendor bytes of the constant `"GenuineIntel"`, leaf-1
`0`, leaf-7 `0`, leaf-`0x15` numerator `1`, `0x8000_0000` `0`,
`0x8000_0001` `0`, default `0`) plus the brand helper, whose
EBX derives from its constant string argument at each call
site (`b"VeridianOS Linux"`, `b" Guest CPU      "`). VMX is
the same shape with its own vendor/brand constants.
`host.ebx` occurs **zero** times in either function.

Leaf 7: both backends stamp the constant `ebx: 0` — there is
no host-derived mask on either side, so no topology or feature
leak through leaf-7 EBX exists to grade. The fix is complete
for EBX. Residual, pre-existing and out of this fix's scope:
leaf-1 EAX still passes `host.eax` (family/model/stepping) on
both backends, and the leaf-0 maximum differs (SVM `0x16`,
VMX `0x7`). Neither is an EBX leak.
Pinned by `lane8_wave19_svm_cpuid_ebx_zero_completeness_pin`.

## 3. CONFIGURE funnel enumeration — VERIFIED (7 exits)

Independent recount (Python, raw source) of the CONFIGURE arm
in `kernel/src/syscall/mod.rs`: the whole arm holds 24
`return u64::MAX;` exits; the argv funnel window
(`let arg_block_carried` to `let cspace_root_override`) holds
**exactly 7**, at strictly increasing offsets matching the
seven named exits E1–E7 (length gate, null pointer, caller
resolution, caller-found, caller-vspace, copy error,
door-form admission), each stage anchor occurring once. The
funnel contains no `tcb.arg_block` store; the whole arm holds
exactly one `tcb.arg_block = arg_block;` and one
`tcb.arg_block_len = arg_block_len;`, block before length,
both inside the identity-commit `Ok` branch, with no store in
the `Err` branch. The claimed enumeration is complete and the
store-pair uniqueness claim holds. Pinned by
`lane8_wave19_configure_funnel_recount_pin` (fresh recount;
the proc18 slice-table pin is not relied on).

## 4. `validate_arg_block_len` oracle independence — VERIFIED

`kernel/src/sched/spawn.rs:409` body re-read: empty check
(`if len == 0` → `EmptyArgBlock`), then over-limit check
(`if len > MAX_ARG_BLOCK` → `ArgBlockTooLarge`), then `Ok(())`;
`MAX_ARG_BLOCK` is the literal `256` (:202). The proc18 oracle
(empty first, then limit 256) matches this body order, and
the compiled constant is pinned against the oracle literal
before the sweep runs, so the sweep cannot silently agree
with a drifted bound. Honesty note: the two predicates are
disjoint (0 is never over-limit), so the order is
behaviorally irrelevant today — the order pin keeps the
oracle's stated derivation true if either leg changes, it
does not add behavioral coverage. Pinned by
`lane8_wave19_arg_block_len_body_order_spot_pin` (order +
representative spots 0, 1, 2, 255, 256, 257, 4096,
`usize::MAX`).

## 5. Long-file pins honesty — VERIFIED

Semantics re-derived from the bodies in
`crates/veridian-vfs-core/src/block_transport.rs`. `seed`
(:809) walks `entries[..entry_count]` in superblock order;
at the first entry with `byte_len > VFS_MOCK_MAX_FILE_SIZE`
(4096, `crates/veridian-vfs-core/src/fs_mock.rs:77`) it
returns `Err(FileTooLarge)` before creating that entry.
Consequences, all matching the wave-19 test claims: earlier
entries remain landed byte-identically, later entries are
never processed, nothing rolls back, and the refusal is
observable partial state — which is exactly what
"seeding stops at that entry" (the `seed` doc) says. The
standalone `send_read` (:342) computes
`count = min(available, buf.len)`, copies exact per-sector
chunks, advances the cursor by the copied count, and returns
an honest zero at EOF; its body contains no 4096 literal, so
5000-byte (10 sectors) and 8192-byte (16 sectors) entries
read back in full through that path while the writable seam
refuses them. No overclaim found. Pinned by
`lane8_wave19_block_seed_stops_at_oversize_reread_pin`
(source-order re-derivation; the behavioral reads are the
wave-19 `block_longfile_*` tests in the same file).

## 6. Substate grid independence — VERIFIED

Cell arithmetic from the compiled widths, not from the test's
own assertion text: `VbDispatchOp::ALL` has compiled length
14 (`shared/src/vb_decide.rs:1161`), `GRID_TRANSITIONS` is
declared `[(&str, fn(&mut VbSession)); 4]` (:5238), sequence
steps sum 3+2+4+4+6+3+12 = 34. Main grid: 12 states ×
(4+14+34) = **624** cells; companion: 5 origins × (4+14) =
**90** cells; total **714** asserted cells. Invariant form
re-read: `ready_sub_state`, `func_correlation` and
`outstanding_ping` are identity reads of held fields (:727,
:760, :775); `export_id` is Ready-gated to 0 outside Ready
(:749); the grid helper additionally pins held fields at
`EMPTY` in every non-Ready publicly reached state. The
invariant alone would pass under a co-moving fabrication;
wave-19's exact-value spots close that hole inside the
module, and my pin spot-checks the same invariant through
the public surface only (HELLO grant → ExportAck mints 1 →
BYE/BYE_ACK erases all held fields, `export_id()` 0). Pinned
by `lane8_wave19_substate_grid_arithmetic_spot_pin`.

## 7. llm/vision marker patterns — VERIFIED

Compiled-pattern probe (Python `re` over the real
`tools/serial_log_markers.py` patterns; inventory 22 boot
patterns) against the helper-composed shapes. The helper
(`libveridian/src/syscalls.rs:420`) prints `tag`, then
`" invalid argv pair\n"`, or `" argv="` + name, or
`" argv=<non-utf8>\n"`; delegations sit at
`llm_agent/src/main.rs:69` (`"[llm_agent]"`) and
`vision_agent/src/main.rs:25` (`"[vision_agent]"`), both
before heap setup. Probe results per tag: `argv=agent` and
`argv=<non-utf8>` match the argv pattern only; bare `argv=`
also matches and is reachable (a one-byte NUL block yields an
empty UTF-8 name); `invalid argv pair` matches only the
invalid pattern; negatives correctly rejected — prefixed
mentions (`note: [llm_agent] argv=agent`), double-space after
the tag, and cross-tag lines. `argv=agent extra` matches,
which is faithful: the delivered name is arbitrary UTF-8 and
may contain spaces. Patterns are advisory (healthy boots may
carry neither line), as documented. Pinned by
`lane8_wave19_llm_vision_marker_shapes_pin`.

## Gates run (this worktree, from `/tmp`)

All with `CARGO_BUILD_JOBS=3`,
`CARGO_TARGET_DIR=/home/leonardo/veridian-os/target`,
`RUST_MIN_STACK=67108864`, manifest-path invocation:

- `cargo test … lane8_wave19` — 8 passed, 0 failed
  (1812 filtered out).
- `cargo test … lane8_` — 198 passed, 0 failed
  (1622 filtered out).
- `cargo test … abi_gates` — 3 passed, 0 failed
  (1817 filtered out).
- `python3 -m unittest test_serial_log_markers` (in `tools/`)
  — 32 tests OK. (`pytest` is absent on this host; unittest
  is the suite's own runner form.)

Full-matrix ownership stays with Lane 9; no full run was made
here, per tasking. No QEMU run (absent): TESTED only.
