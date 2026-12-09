//! Lane 8 Wave-17 (fresh verification of integrated tip `4654a6f7f`,
//! wave range `3565bb746..4654a6f7f`): independent pins for the seven
//! Wave-17 items in scope — (1) the shared libveridian argv helper
//! (validation order, driver delegation, byte-identical serial
//! lines vs the pre-wave driver body, registry second consumer),
//! (2) truncation-sweep completeness re-audited over
//! `block_transport.rs` and the client paths (no missed silent
//! `min` staging), (3) `arg_delivery_layout` oracle-grid
//! independence (own literals and check order vs production),
//! (4) the guest FADT: VMX PM-timer arm vs SVM `handle_acpi_pm_io`
//! semantics line by line, and builder-vs-parser agreement
//! (220B `FACP`, offsets 76/91/208, checksums, `PM_TMR_LEN`,
//! RSDT entry[0]), (5) the `VbSession::export_id` accessor
//! Ready gate against the sub-state machine, (6) serial markers
//! (virtio argv patterns, the optional `acpi_fadt` layout anchor,
//! and the unpatterned `[registry]` lines) against the real
//! literal shapes, and (7) the first guard-held EDIT use at the
//! fault-snapshot site (take/copy/drop span vs the former closure
//! wrap). Test-only: these pins observe production sources and
//! exercise mounted production APIs; they change no production
//! code. QEMU is absent: nothing here claims a boot.

use crate::source_pins;
use crate::vb_decide::{
    dispatch, VbDispatchOp, VbHello, VbHelloNegotiated, VbReadySubState, VbSession,
    VbSessionEvent, VbSessionState,
};

fn find_after(src: &str, from: usize, needle: &str) -> usize {
    src[from..]
        .find(needle)
        .unwrap_or_else(|| panic!("anchor {needle:?} must exist after offset {from}"))
        + from
}

/// Window of `src` starting at `start_anchor` up to (excluding) the
/// first `end_anchor` after it.
fn window<'a>(src: &'a str, start_anchor: &str, end_anchor: &str) -> &'a str {
    let start = src.find(start_anchor).expect("window start anchor");
    let end = find_after(src, start, end_anchor);
    &src[start..end]
}

/// Count of non-overlapping occurrences of `needle`.
fn count(src: &str, needle: &str) -> usize {
    src.matches(needle).count()
}

/// Whitespace-normalised copy (order needles must not depend on
/// CRLF or aligned spacing).
fn normalized(src: &str) -> String {
    src.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------------
// (1) Shared argv helper + driver/registry delegation (Lane 1 shell15)
// ---------------------------------------------------------------------

/// Helper order and byte-identical legs: zero pair < invalid pair <
/// dereference < single-NUL strip < UTF-8, exactly one dereference,
/// and the print legs concatenate (tag + suffix) to the former
/// single-literal driver lines verified against `272a3eadf^`.
#[test]
fn lane8_wave17_shared_helper_order_and_byte_identical_legs_pin() {
    let lib = source_pins::read_anchor("libveridian/src/syscalls.rs");
    assert!(
        lib.contains("pub const MAX_ARG_BLOCK: usize = 256;"),
        "helper owns the single 256 mirror (wave-17)"
    );
    let w = window(&lib, "pub fn log_delivered_argv(", "pub fn virtio_setup_queue(");
    let zero_at = w.find("if arg_ptr == 0 && arg_len == 0 {").expect("zero-pair check");
    let invalid_at = w
        .find("if arg_ptr == 0 || arg_len == 0 || arg_len > MAX_ARG_BLOCK as u64 {")
        .expect("ptr/length validation");
    let deref_at = w
        .find("core::slice::from_raw_parts(arg_ptr as *const u8, len)")
        .expect("single dereference");
    let strip_at = w
        .find("let name_len = if bytes[len - 1] == 0 { len - 1 } else { len };")
        .expect("exactly-one NUL strip");
    let utf8_at = w.find("core::str::from_utf8(&bytes[..name_len])").expect("utf8 check");
    assert!(
        zero_at < invalid_at && invalid_at < deref_at && deref_at < strip_at && strip_at < utf8_at,
        "validation order zero < invalid < deref < strip < utf8"
    );
    assert_eq!(count(w, "from_raw_parts"), 1, "exactly one dereference site");
    // Byte-identical legs (vs pre-wave driver single literals):
    // print(tag) + suffix concatenates to the former line bytes.
    for needle in [
        "print(tag);",
        "print(\" invalid argv pair\\n\");",
        "print(\" argv=\");",
        "print(name);",
        "print(\"\\n\");",
        "print(\" argv=<non-utf8>\\n\");",
    ] {
        assert!(w.contains(needle), "helper leg must stay: {needle}");
    }
    // Invalid leg logs and returns before the dereference anchor.
    let inv_log = w.find("print(\" invalid argv pair\\n\");").expect("invalid log");
    assert!(inv_log < deref_at, "invalid marker precedes any dereference");

    // Driver delegates under its tag and dereferences nothing.
    let drv = source_pins::read_anchor("crates/virtio-blk-driver/src/main.rs");
    assert!(
        drv.contains("libveridian::syscalls::log_delivered_argv(\"[virtio-blk]\", arg_ptr, arg_len);"),
        "driver must delegate to the shared helper with its tag (wave-17)"
    );
    assert!(!drv.contains("from_raw_parts"), "driver must not dereference (wave-17)");
    assert!(!drv.contains("const MAX_ARG_BLOCK"), "driver must not redeclare the bound (wave-17)");

    // Registry is the second consumer: pair-taking _start, helper
    // call first inside _start, before the initial ipc_receive.
    let reg = source_pins::read_anchor("registry/src/main.rs");
    assert!(
        reg.contains("pub extern \"C\" fn _start(arg_ptr: u64, arg_len: u64) -> ! {"),
        "registry _start must name the delivered pair (wave-17)"
    );
    let start = reg.find("pub extern \"C\" fn _start(").expect("registry _start");
    let call_at = find_after(&reg, start, "log_delivered_argv(\"[registry]\", arg_ptr, arg_len);");
    let recv_at = find_after(&reg, start, "ipc_receive(endpoint, &mut out);");
    assert!(call_at < recv_at, "registry argv consumption precedes the receive loop");
}

// ---------------------------------------------------------------------
// (2) Truncation sweep completeness (Lane 2 vfs15 + re-audit)
// ---------------------------------------------------------------------

/// Re-audit beyond the wave-17 sweep scope (inprocess + wire):
/// `block_transport.rs` reads honestly (`min(available, len)` with
/// the copied count returned and the offset advanced by that
/// count), writes refuse read-only with zero bytes (no staging
/// copy exists to truncate), and `client.rs` carries no `min`
/// staging at all (single dispatch, count validated against the
/// caller buffer). The inprocess/wire guard order stands.
#[test]
fn lane8_wave17_truncation_sweep_block_and_client_pin() {
    let block = source_pins::read_anchor("crates/veridian-vfs-core/src/block_transport.rs");
    let rd = window(&block, "fn send_read(&mut self, req: &ReadRequest)", "fn send_write(&mut self, req: &WriteRequest)");
    assert!(
        rd.contains("let count = core::cmp::min(available, u64::from(req.buf.len)) as usize;"),
        "block read clamps to available/len (honest short read)"
    );
    let adv = rd.find(".offset += copied as u64;").expect("offset advances by copied count");
    let ret = rd.find("bytes: copied as u64,").expect("copied count returned");
    assert!(adv < ret, "block read: offset += copied before the copied count is returned");
    let bwr = window(&block, "fn send_write(&mut self, req: &WriteRequest)", "fn send_seek(&mut self, req: &SeekRequest)");
    assert!(
        bwr.contains("readonly_header") && bwr.contains("bytes: 0,") && !bwr.contains("copy_from_slice"),
        "block write refuses read-only: zero bytes, no staging copy"
    );

    let client = source_pins::read_anchor("crates/veridian-vfs-core/src/client.rs");
    assert_eq!(count(&client, ".min("), 0, "client paths stage nothing: zero min() sites");
    for needle in ["pub fn read(&mut self, fd: FileDescriptor, buffer: BufferRef)",
                   "pub fn write(&mut self, fd: FileDescriptor, buffer: BufferRef)"] {
        assert!(client.contains(needle), "client single-dispatch surface must stay: {needle}");
    }

    // Inprocess guard order validate < cap refuse < staging copy.
    let inp = source_pins::read_anchor("crates/veridian-vfs-core/src/inprocess_transport.rs");
    let iw = window(&inp, "fn send_write(&mut self, req: &WriteRequest)", "fn send_seek");
    let v = iw.find("validate_buffer_access(req.buf, false)").expect("inprocess validate");
    let c = iw.find("if req.buf.len as usize > VFS_MOCK_MAX_FILE_SIZE").expect("inprocess cap refuse");
    let s = iw.find("let max_len = core::cmp::min(req.buf.len as usize, VFS_MOCK_MAX_FILE_SIZE);").expect("inprocess staging");
    assert!(v < c && c < s, "inprocess write: validate < cap refuse < staging");
    let ir = window(&inp, "fn send_read(&mut self, req: &ReadRequest)", "fn send_write");
    assert!(
        ir.contains("let max_len = core::cmp::min(req.buf.len as usize, VFS_MOCK_MAX_FILE_SIZE);")
            && ir.contains("bytes: n as u64,"),
        "inprocess read clamps honestly with the count returned"
    );

    // Wire staging refuse precedes the exact-length snapshot copy;
    // peek clamps to the cap and restores the offset by the count.
    let wire = source_pins::read_anchor("crates/veridian-vfs-core/src/wire_transport.rs");
    let ww = window(&wire, "fn send_write(&mut self", "fn send_seek(&mut self");
    let refuse = ww.find("if len > WIRE_DATA_MAX_LEN").expect("wire staging refuse");
    let snap = ww.find("&mut snap[..len]").expect("wire exact snapshot copy");
    assert!(refuse < snap, "wire write: staging refuse < exact-length snapshot");
    let peek = window(&wire, "fn peek_read_bytes(", "// -- reply finishers");
    assert!(
        peek.contains("let cap = (req.buf.len as usize).min(VFS_MOCK_MAX_FILE_SIZE);"),
        "wire peek clamps to the cap (honest count re-delivered by dispatch)"
    );
}

// ---------------------------------------------------------------------
// (3) Oracle grid independence (Lane 3 proc16)
// ---------------------------------------------------------------------

/// The wave-17 oracle restates literals and check order on its own
/// side: kernel-half before generic non-canonical, `len > top`
/// underflow rather than `checked_sub`. Production folds the top
/// checks into one condition. The union (`Option`) agrees; the
/// grid's 100 cells / 40 deliveries are asserted inside the grid
/// test itself. Hand-literal spot cells re-derive delivery here.
#[test]
fn lane8_wave17_oracle_grid_independence_pin() {
    let tests = source_pins::read_anchor("kernel/tests/r01a-host/src/spawn_validation_tests.rs");
    for lit in [
        "const ORACLE_MAX_ARG_BLOCK: usize = 256;",
        "const ORACLE_USER_TOP: u64 = 0x0000_7FFF_FFFF_FFFF;",
        "const ORACLE_DIRECT_MAP: u64 = 0xFFFF_8000_0000_0000;",
    ] {
        assert!(tests.contains(lit), "oracle literal must stay independent: {lit}");
    }
    let oracle = window(&tests, "fn oracle_arg_delivery(", "#[test]\nfn arg_block_delivery_layout_oracle_grid");
    let kh = oracle.find("if stack_top >= ORACLE_DIRECT_MAP").expect("oracle kernel-half arm");
    let nc = oracle.find("if stack_top > ORACLE_USER_TOP").expect("oracle non-canonical arm");
    let uf = oracle.find("if len as u64 > stack_top").expect("oracle underflow arm");
    assert!(kh < nc && nc < uf, "oracle order: kernel-half < non-canonical < underflow");
    assert!(oracle.contains("let base = (stack_top - len as u64) & !15u64;"), "oracle aligned base");
    assert!(tests.contains("assert_eq!(cells, 100"), "grid must cover 100 cells");
    assert!(tests.contains("assert_eq!(deliveries, 40"), "hand-derived 40 deliveries must hold");

    let spawn = source_pins::read_anchor("kernel/src/sched/spawn.rs");
    assert!(
        spawn.contains("if stack_top == 0 || stack_top > USER_CANONICAL_TOP || stack_top >= DIRECT_MAP_OFFSET {"),
        "production folds the top refusal into one condition (order differs from oracle)"
    );
    assert!(spawn.contains("stack_top.checked_sub(len as u64)"), "production underflow via checked_sub");

    // Behavioural spot cells against hand literals (no oracle reuse).
    let layout = crate::spawn::arg_delivery_layout(0x1000, 16).expect("page top len 16 delivers");
    assert_eq!((layout.block_ptr, layout.new_rsp), (0xFF0, 0xFF0));
    let canon = crate::spawn::arg_delivery_layout(0x0000_7FFF_FFFF_FFFF, 1).expect("canonical-max delivers");
    assert_eq!(canon.block_ptr, 0x0000_7FFF_FFFF_FFF0);
    assert!(crate::spawn::arg_delivery_layout(0x0000_7FFF_FFFF_FFFF + 1, 1).is_none(), "canonical-max+1 refuses");
    assert!(crate::spawn::arg_delivery_layout(0x1000, 257).is_none(), "over-limit len refuses");
    assert!(crate::spawn::arg_delivery_layout(0x100, 255).is_none(), "aligned-zero base refuses");
}

// ---------------------------------------------------------------------
// (4) Guest FADT + shared PM timer (Lane 4 linuxboot16)
// ---------------------------------------------------------------------

/// VMX arm vs SVM handler, line by line: increment-before-extract,
/// `& 0x00ffffff` mask, `(lane) * 8` shift, size mask (`4 -> all
/// bits, else (1 << size*8) - 1`), sizes 1/2/4 only, writes ignored
/// (no state change, no RAX write on the write path), and
/// string/rep refused before dispatch on both backends.
#[test]
fn lane8_wave17_vmx_pm_timer_mirrors_svm_pin() {
    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    let arm = window(&vmx, "LINUX_GUEST_ACPI_PM_TIMER_PORT..=LINUX_GUEST_ACPI_PM_TIMER_PORT_LAST", "PCI_CONFIG_ADDRESS if io.size == 4");
    assert!(arm.contains("if io.size == 1 || io.size == 2 || io.size == 4"), "VMX arm admits sizes 1/2/4 only");
    let is_in = arm.find("if io.is_input {").expect("VMX input gate");
    let inc = arm.find("state.linux_pio.acpi_pm_timer.wrapping_add(1) & 0x00ffffff").expect("VMX increment+24-bit mask");
    let shift = arm.find("let val_shift = (io.port - LINUX_GUEST_ACPI_PM_TIMER_PORT) * 8;").expect("VMX lane shift");
    let mask4 = arm.find("0xffffffffu32").expect("VMX size-4 mask");
    let write = arm.find("io.write_rax(&mut frame.rax, val);").expect("VMX RAX write");
    assert!(is_in < inc && inc < shift && shift < mask4 && mask4 < write, "VMX order input<increment<shift<mask<write");
    assert_eq!(count(&arm, "io.write_rax"), 1, "VMX arm writes RAX only on the input path");
    assert!(arm.contains("(1u32 << (io.size * 8)) - 1"), "VMX sub-dword mask formula");

    let svm = source_pins::read_anchor("kernel/src/arch/x86_64/svm.rs");
    let hw = window(&svm, "if offset >= 0x08 && offset <= 0x0b {", "} else {\n            if io.is_input {");
    let sinc = hw.find("self.acpi_pm_timer.wrapping_add(1) & 0x00ffffff").expect("SVM increment+mask");
    let sshift = hw.find("let val_shift = (offset - 0x08) * 8;").expect("SVM lane shift");
    let swrite = hw.find("io.write_rax(&mut frame.rax, val);").expect("SVM RAX write");
    assert!(sinc < sshift && sshift < swrite, "SVM order increment<shift<write (mirrors VMX)");
    assert!(hw.contains("(1u32 << (io.size * 8)) - 1"), "SVM sub-dword mask formula identical");
    assert!(svm.contains("acpi_pm_base: super::linux_boot::LINUX_GUEST_ACPI_PM_TIMER_BLOCK_BASE_PORT,"), "SVM base from the shared const");
    let gate = window(&svm, "fn emulate_pio(&mut self, io: SvmIoioExit", "match io.port {");
    assert!(gate.contains("if io.size == 1 || io.size == 2 || io.size == 4"), "SVM dispatch admits sizes 1/2/4 only");

    // String/rep refusal pre-dispatch on both backends.
    let vstart = vmx.find("fn handle_port_io_exit(").expect("VMX handle_port_io_exit");
    let vrep = find_after(&vmx, vstart, "io.is_string || io.is_rep");
    let vdisp = find_after(&vmx, vstart, "match io.port {");
    assert!(vrep < vdisp, "VMX string/rep refused before dispatch");
    let sh = window(&svm, "if io.is_string || io.is_rep {", "let mut stop_after_emulation = false;");
    assert!(sh.contains("unsupported string/rep IO"), "SVM string/rep refusal before emulate_pio");
    assert!(svm.contains("self.pio.handle_acpi_pm_io(base, offset, io, frame);"), "SVM timer handler wired");
}

/// Builder vs parser agreement on the real mounted code: 220B
/// `FACP` (the parser's `X_PM_TMR_BLK` floor), declared length,
/// whole-table checksums, revision 2, legacy `PM_TMR_BLK` at 76,
/// `PM_TMR_LEN` 4 at 91, Flags 0 at 112 (24-bit), GAS at 208
/// (System I/O, 32-bit, offset 0, dword, port 0xc108), and the
/// RSDT entry[0] pointing at the FADT GPA. Mutations refuse typed.
#[test]
fn lane8_wave17_fadt_builder_parser_agreement_pin() {
    use crate::fadt::{
        FADT_MIN_LEN_X_PM, FadtError, PmTimerAddressSpace, PmTimerSourceKind, PmTimerWidth,
        parse_fadt_pm_timer,
    };
    use crate::linux_boot::{
        LINUX_GUEST_ACPI_PM_TIMER_BLOCK_BASE_PORT, LINUX_GUEST_ACPI_PM_TIMER_PORT,
        LINUX_GUEST_ACPI_PM_TIMER_PORT_LAST, LINUX_GUEST_FADT_GPA, LINUX_GUEST_FADT_LEN,
        LINUX_GUEST_RSDP_GPA, LINUX_GUEST_RSDT_GPA, LINUX_GUEST_RSDT_LEN, build_linux_guest_fadt,
        build_linux_guest_rsdt,
    };
    assert_eq!(LINUX_GUEST_ACPI_PM_TIMER_BLOCK_BASE_PORT, 0xc100);
    assert_eq!(LINUX_GUEST_ACPI_PM_TIMER_PORT, 0xc108);
    assert_eq!(LINUX_GUEST_ACPI_PM_TIMER_PORT_LAST, 0xc10b);
    assert_eq!(LINUX_GUEST_FADT_LEN, 220);
    assert_eq!(LINUX_GUEST_FADT_LEN, FADT_MIN_LEN_X_PM);
    assert_eq!(LINUX_GUEST_RSDT_LEN, 44, "wave-18: RSDT carries FADT + MADT entries");
    assert_eq!(LINUX_GUEST_RSDP_GPA, 0xe0000);
    assert_eq!(LINUX_GUEST_RSDT_GPA, 0xe0030);
    assert_eq!(LINUX_GUEST_FADT_GPA, 0xe0060);

    let fadt = build_linux_guest_fadt();
    assert_eq!(fadt.len(), 220);
    assert_eq!(&fadt[0..4], b"FACP");
    assert_eq!(u32::from_le_bytes(fadt[4..8].try_into().unwrap()), 220, "declared == slice length");
    assert_eq!(fadt[8], 2, "revision 2 (parser refuses only 0)");
    assert_eq!(u32::from_le_bytes(fadt[76..80].try_into().unwrap()), 0xc108, "legacy PM_TMR_BLK @76");
    assert_eq!(fadt[91], 4, "PM_TMR_LEN @91");
    assert_eq!(u32::from_le_bytes(fadt[112..116].try_into().unwrap()), 0, "Flags @112 zero: 24-bit");
    assert_eq!((fadt[208], fadt[209], fadt[210], fadt[211]), (1, 32, 0, 3), "GAS @208 IO/32/0/dword");
    assert_eq!(u64::from_le_bytes(fadt[212..220].try_into().unwrap()), 0xc108, "GAS address @212");
    let sum: u8 = fadt.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    assert_eq!(sum, 0, "FADT whole-table checksum");

    let d = parse_fadt_pm_timer(&fadt).expect("built FADT must parse");
    assert_eq!(d.address_space, PmTimerAddressSpace::SystemIo);
    assert_eq!(d.address, 0xc108);
    assert_eq!(d.width, PmTimerWidth::Bits24);
    assert_eq!(d.access_size, 3);
    assert_eq!(d.source, PmTimerSourceKind::ExtendedGas);
    assert_eq!(d.pm_tmr_len, 4);

    let rsdt = build_linux_guest_rsdt();
    assert_eq!(rsdt.len(), 44, "wave-18: RSDT grew by the MADT entry");
    assert_eq!(&rsdt[0..4], b"RSDT");
    assert_eq!(u32::from_le_bytes(rsdt[4..8].try_into().unwrap()), 44, "RSDT declared length");
    assert_eq!(u32::from_le_bytes(rsdt[36..40].try_into().unwrap()), 0xe0060, "RSDT entry[0] = FADT GPA");
    assert_eq!(u32::from_le_bytes(rsdt[40..44].try_into().unwrap()), 0xe0140, "RSDT entry[1] = MADT GPA (wave-18)");
    let rsum: u8 = rsdt.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    assert_eq!(rsum, 0, "RSDT whole-table checksum");
    assert!(LINUX_GUEST_RSDT_GPA + LINUX_GUEST_RSDT_LEN as u64 <= LINUX_GUEST_FADT_GPA, "FADT clear of RSDT");

    // Mutations refuse typed (checksum fixed where the leg isolates
    // a later parser check).
    let fix = |b: &mut [u8; 220]| {
        b[9] = 0;
        let s: u8 = b.iter().fold(0u8, |a, &x| a.wrapping_add(x));
        b[9] = 0u8.wrapping_sub(s);
    };
    let mut bad_len = fadt;
    bad_len[91] = 5;
    fix(&mut bad_len);
    assert_eq!(parse_fadt_pm_timer(&bad_len), Err(FadtError::InvalidPmTmrLen));
    let mut bad_sum = fadt;
    bad_sum[9] ^= 0xff;
    assert_eq!(parse_fadt_pm_timer(&bad_sum), Err(FadtError::InvalidChecksum));
}

// ---------------------------------------------------------------------
// (5) export_id accessor Ready gate (Lane 5 bridge16)
// ---------------------------------------------------------------------

fn wave17_ready_session() -> VbSession {
    let granted = VbHelloNegotiated { version: 1, features: 0 };
    let mut s = VbSession::new();
    assert_eq!(s.on_hello(VbHello::new(1, 1, u32::MAX)), VbSessionEvent::HelloAccepted(granted));
    s
}

/// Accessor vs machine: `0` in AwaitingHello (refused Export mints
/// nothing), held value in Ready (mint once on first Export or
/// ExportAck, stable through re-export/detach/re-attach), `0` again
/// in AwaitingByeAck and Closed (every Ready exit resets the
/// sub-state to EMPTY; the accessor's non-Ready arm is the belt).
#[test]
fn lane8_wave17_export_id_accessor_ready_gate_pin() {
    let mut fresh = VbSession::new();
    assert_eq!(fresh.state(), VbSessionState::AwaitingHello);
    assert_eq!(fresh.export_id(), 0);
    assert!(dispatch(&mut fresh, VbDispatchOp::Export).is_err());
    assert_eq!(fresh.export_id(), 0, "refused pre-HELLO Export mints nothing");

    let mut s = wave17_ready_session();
    assert_eq!(s.export_id(), 0, "Ready pre-export reports 0");
    assert_eq!(s.export_id(), s.ready_sub_state().export_id);
    let _ = dispatch(&mut s, VbDispatchOp::Export);
    assert_eq!(s.export_id(), 1, "first Export mints 1");
    let _ = dispatch(&mut s, VbDispatchOp::ExportAck);
    assert_eq!(s.export_id(), 1, "re-export does not remint");
    for op in [VbDispatchOp::Attach, VbDispatchOp::Detach, VbDispatchOp::DetachAck, VbDispatchOp::Attach] {
        let _ = dispatch(&mut s, op);
        assert_eq!(s.export_id(), 1, "{op:?} leaves the minted id standing");
        assert_eq!(s.export_id(), s.ready_sub_state().export_id);
    }
    let _ = dispatch(&mut s, VbDispatchOp::Bye);
    assert_eq!(s.state(), VbSessionState::AwaitingByeAck { version: 1, features: 0 });
    assert_eq!(s.export_id(), 0, "AwaitingByeAck reports 0");
    assert_eq!(s.ready_sub_state(), VbReadySubState::EMPTY, "BYE clears the sub-state");
    let _ = dispatch(&mut s, VbDispatchOp::ByeAck);
    assert_eq!(s.state(), VbSessionState::Closed);
    assert_eq!(s.export_id(), 0, "Closed reports 0");

    let mut ack_first = wave17_ready_session();
    let _ = dispatch(&mut ack_first, VbDispatchOp::ExportAck);
    assert_eq!(ack_first.export_id(), 1, "first ExportAck also mints 1");
    assert_eq!(ack_first.close(), VbSessionEvent::Closed);
    assert_eq!(ack_first.export_id(), 0, "close() clears to 0");

    // Source gate: the accessor matches on Ready, else 0.
    let vb = source_pins::read_anchor("shared/src/vb_decide.rs");
    let acc = window(&vb, "pub fn export_id(&self) -> u64 {", "/// The outstanding FUNC request table.");
    assert!(acc.contains("VbSessionState::Ready { .. } => self.sub_state.export_id"), "Ready arm reads the held value");
    assert!(acc.contains("_ => 0,"), "non-Ready arm reports 0");
}

// ---------------------------------------------------------------------
// (6) Serial markers vs real literal shapes (Lane 6 boot16 + integrator)
// ---------------------------------------------------------------------

/// Sixteen boot-step patterns; the virtio argv pair matches the
/// helper's emitted shapes (`[virtio-blk] argv=...` incl. the
/// `<non-utf8>` suffix, `invalid argv pair`); the layout pattern's
/// optional `acpi_fadt` group anchors both the current VMX line
/// and the pre-wave-17 line. Honest gap pinned as-is: the
/// `[registry]` argv lines the second consumer now emits match
/// no pattern (advisory audit blind spot, verdict unaffected).
#[test]
fn lane8_wave17_markers_virtio_layout_registry_pin() {
    let markers = source_pins::read_anchor("tools/serial_log_markers.py");
    let pats = window(&markers, "BOOT_STEP_PATTERNS = {", "\nWX_HEADER");
    assert_eq!(count(&pats, ": re.compile("), 22, "exactly 22 boot-step patterns (wave-19: +4 llm/vision argv)");
    assert!(pats.contains("\"boot_virtio_blk_argv\": re.compile("), "virtio argv pattern name");
    assert!(pats.contains(r"^\[virtio-blk\] argv=.*[ \t]*$"), "virtio argv pattern covers name and <non-utf8>");
    assert!(pats.contains(r"^\[virtio-blk\] invalid argv pair[ \t]*$"), "virtio invalid-pair pattern");
    assert!(
        pats.contains("acpi_rsdt=0x[0-9a-fA-F]+ acpi_fadt=0x[0-9a-fA-F]+ ") && pats.contains("acpi_madt=0x[0-9a-fA-F]+ acpi_xsdt=0x[0-9a-fA-F]+ ") && pats.contains("acpi_dsdt=0x[0-9a-fA-F]+ ") && pats.contains("acpi_facs=0x[0-9a-fA-F]+[ \\t]*$"),
        "layout anchor requires the full acpi chain incl facs (wave-24)"
    );
    assert!(markers.contains("\"boot_registry_argv\": re.compile("), "registry argv pattern present (wave-18, closes wave-17 pinned gap)");
    assert!(markers.contains("\"boot_registry_invalid_argv_pair\": re.compile("), "registry invalid-pair pattern present (wave-18)");

    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    let lit = "[HYP-LINUX] layout boot_params={:#x} cmdline={:#x}+{} kernel={:#x}+{} initramfs={:?}+{} acpi_rsdp={:#x} acpi_rsdt={:#x} acpi_fadt={:#x} acpi_madt={:#x} acpi_xsdt={:#x} acpi_dsdt={:#x} acpi_facs={:#x}";
    assert!(vmx.contains(lit), "VMX layout literal carries the full acpi chain incl facs in order (wave-24)");
    let rsdt_at = vmx.find("acpi_rsdt={:#x}").expect("rsdt placeholder");
    assert!(vmx[rsdt_at..].starts_with("acpi_rsdt={:#x} acpi_fadt={:#x} acpi_madt={:#x} acpi_xsdt={:#x} acpi_dsdt={:#x}"), "full acpi chain follows rsdt (wave-21)");

    // Real emitted shapes: helper legs + both delegations.
    let lib = source_pins::read_anchor("libveridian/src/syscalls.rs");
    for needle in ["print(\" argv=\");", "print(\" argv=<non-utf8>\\n\");", "print(\" invalid argv pair\\n\");"] {
        assert!(lib.contains(needle), "helper literal behind the virtio patterns: {needle}");
    }
    let drv = source_pins::read_anchor("crates/virtio-blk-driver/src/main.rs");
    assert!(drv.contains("log_delivered_argv(\"[virtio-blk]\", arg_ptr, arg_len);"), "virtio tag delegation");
    let reg = source_pins::read_anchor("registry/src/main.rs");
    assert!(reg.contains("log_delivered_argv(\"[registry]\", arg_ptr, arg_len);"), "registry tag delegation (unpatterned)");
}

// ---------------------------------------------------------------------
// (7) First guard-held EDIT use span equivalence (Lane 7 sec15)
// ---------------------------------------------------------------------

/// Fault-snapshot site: take < copy < explicit drop < match/log,
/// no serial under the guard, former closure wrap absent from the
/// span. Census: syscall 8 accessor takes + 1 guard take,
/// scheduler 2 accessor takes and no guard take; the accessor
/// itself delegates to the same blocking take (identical span).
#[test]
fn lane8_wave17_guard_first_use_span_equivalence_pin() {
    let sys = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let site = window(&sys, "tcb.fault_snapshot", "SYS_TCB_FAULT_REPLY => {");
    let take = site.find("let _edit = crate::mm::vmm::lock_page_table_edit();").expect("guard take");
    let copy = site.find("write_fault_snapshot_output(frame.rsi, snapshot)").expect("fault-snapshot copy");
    let drop_at = site.find("drop(_edit);").expect("explicit guard drop");
    let log_at = find_after(&site, drop_at, "[SYSCALL] SYS_TCB_FAULT_GET_SNAPSHOT:");
    assert!(take < copy && copy < drop_at && drop_at < log_at, "span take < copy < drop < log");
    let span = &site[take..drop_at];
    assert!(!span.contains("serial_println"), "no serial may run under the guard");
    assert!(!span.contains("with_page_table_edit_locked"), "former closure wrap gone from the span");
    assert!(site.contains("let copy_result = write_fault_snapshot_output(frame.rsi, snapshot);"), "direct copy under the guard");

    assert_eq!(count(&sys, "with_page_table_edit_locked"), 7, "syscall accessor takes (fault + chained + pending + received + wave36 REPLY_RECV completion sites, wave-20+36)");
    assert_eq!(count(&sys, "lock_page_table_edit()"), 4, "exactly four guard takes in syscall/mod.rs (wave-20)");
    assert!(!sys.contains("PageTableEditGuard"), "syscall must not name the guard type");

    let sched = source_pins::read_anchor("kernel/src/sched/scheduler.rs");
    assert_eq!(count(&sched, "with_page_table_edit_locked"), 2, "scheduler accessor takes unchanged");
    assert_eq!(count(&sched, "lock_page_table_edit()"), 0, "scheduler names no guard take");

    let vmm = source_pins::read_anchor("kernel/src/mm/vmm.rs");
    let guard = window(&vmm, "pub(crate) struct PageTableEditGuard {", "pub(crate) fn try_page_table_edit_locked");
    assert!(guard.contains("_guard: spin::MutexGuard<'static, ()>,"), "guard wraps the same spin mutex guard");
    assert!(!guard.contains("pub _guard"), "guard field stays private");
    let acc = normalized(&window(&vmm, "pub(crate) fn with_page_table_edit_locked", "pub struct PageTableManager"));
    let take_at = acc.find("let _page_table_edit = lock_page_table_edit();").expect("accessor delegates to the take");
    let call_at = acc.find("f()").expect("accessor runs the closure");
    assert!(take_at < call_at, "accessor: same take, closure runs under it, guard drops on exit");
}
