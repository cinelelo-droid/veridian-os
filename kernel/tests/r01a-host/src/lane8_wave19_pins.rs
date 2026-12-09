//! Lane 8 Wave-19 (fresh verification of integrated tip `ce8c81aed`,
//! wave range `5cfb4d1f3..ce8c81aed`): independent pins for the
//! seven Wave-19 items — (1) the guest XSDT builder and revised
//! RSDP stamp, checksums and entry bytes independently recomputed
//! plus the catalogue-preference claim re-read from the real
//! bodies; (2) the SVM CPUID leaf-1 EBX-0 fix, both backends, with
//! no other host-derived EBX field in either Linux CPUID path;
//! (3) the CONFIGURE argv funnel enumeration recount (refusal
//! exits and store-pair uniqueness) from the raw source;
//! (4) `validate_arg_block_len` oracle independence spot-check
//! (body order re-read against the pin oracle); (5) long-file
//! read-pin honesty (seed stops-at-oversize semantics re-derived
//! from the production body); (6) the substate accessor grid
//! cell arithmetic and invariant form spot-checked through the
//! public surface; (7) llm/vision serial-marker patterns against
//! the helper-composed line shapes. Test-only: these pins observe
//! production sources and exercise mounted production APIs; they
//! change no production code. QEMU is absent: nothing here claims
//! a boot. TESTED only.

use crate::source_pins;

fn find_after(src: &str, from: usize, needle: &str) -> usize {
    src[from..]
        .find(needle)
        .unwrap_or_else(|| panic!("anchor {needle:?} must exist after offset {from}"))
        + from
}

fn window<'a>(src: &'a str, start_anchor: &str, end_anchor: &str) -> &'a str {
    let start = src.find(start_anchor).expect("window start anchor");
    let end = find_after(src, start, end_anchor);
    &src[start..end]
}

fn count(src: &str, needle: &str) -> usize {
    src.matches(needle).count()
}

fn le_u32(b: &[u8]) -> u32 {
    u32::from_le_bytes(b[..4].try_into().unwrap())
}

fn le_u64(b: &[u8]) -> u64 {
    u64::from_le_bytes(b[..8].try_into().unwrap())
}

// ---------------------------------------------------------------------
// (1) Guest XSDT builder + revised RSDP stamp: independent recompute
// ---------------------------------------------------------------------

/// Both checksums and every entry byte recomputed from the field
/// layout, not copied from the builders: zeroing the checksum
/// byte and negating the wrapping sum must reproduce the stamped
/// bytes (RSDP byte 8 = 217 and extended byte 0x20 = 77, RSDT
/// byte 9 = 214, XSDT byte 9 = 200 — the values an independent
/// Python recomputation of the same layout produces, so the
/// literals below are cross-checked by two derivations). The
/// XSDT stamp at offset 0x18 lies outside the first 20 bytes, so
/// the legacy checksum is provably stamp-independent.
#[test]
fn lane8_wave19_xsdt_rsdp_checksums_recomputed_pin() {
    use crate::linux_boot::{
        build_linux_guest_rsdp, build_linux_guest_rsdt, build_linux_guest_xsdt,
        LINUX_GUEST_FADT_GPA, LINUX_GUEST_MADT_GPA, LINUX_GUEST_RSDP_GPA, LINUX_GUEST_RSDT_GPA,
        LINUX_GUEST_XSDT_GPA,
    };

    // GPA chain literals: each table at the first 16-byte slot
    // after its predecessor, inside the BIOS scan window.
    assert_eq!(LINUX_GUEST_RSDP_GPA, 0x000E_0000, "RSDP GPA literal");
    assert_eq!(LINUX_GUEST_RSDT_GPA, 0x000E_0030, "RSDT GPA literal");
    assert_eq!(LINUX_GUEST_FADT_GPA, 0x000E_0060, "FADT GPA literal");
    assert_eq!(LINUX_GUEST_MADT_GPA, 0x000E_0140, "MADT GPA literal");
    assert_eq!(LINUX_GUEST_XSDT_GPA, 0x000E_0180, "XSDT GPA literal");
    assert_eq!(LINUX_GUEST_XSDT_GPA, LINUX_GUEST_MADT_GPA + 64, "XSDT slot step");
    assert_eq!(LINUX_GUEST_XSDT_GPA % 16, 0, "XSDT GPA 16-byte aligned");
    assert!(
        LINUX_GUEST_MADT_GPA + 52 <= LINUX_GUEST_XSDT_GPA,
        "XSDT slot clear of the 52B MADT extent"
    );

    // RSDP: revision 2, length 36, RSDT and XSDT addresses exact.
    let rsdp = build_linux_guest_rsdp();
    assert_eq!(rsdp.len(), 36);
    assert_eq!(&rsdp[0..8], b"RSD PTR ", "RSDP signature");
    assert_eq!(rsdp[15], 2, "RSDP revision 2 (extended fields present)");
    assert_eq!(le_u32(&rsdp[0x10..0x14]), 0x000E_0030, "RSDT address field");
    assert_eq!(le_u32(&rsdp[0x14..0x18]), 36, "RSDP declared length");
    assert_eq!(le_u64(&rsdp[0x18..0x20]), 0x000E_0180, "XSDT address field");
    assert_eq!(&rsdp[0x21..0x24], &[0, 0, 0], "reserved tail zero");
    // Independent recompute of both checksums.
    let mut zeroed8 = rsdp;
    zeroed8[8] = 0;
    let want8 = 0u8.wrapping_sub(zeroed8[..20].iter().fold(0u8, |a: u8, &b| a.wrapping_add(b)));
    assert_eq!(want8, 217, "recomputed legacy checksum byte");
    assert_eq!(rsdp[8], want8, "builder stamps the recomputed legacy checksum");
    let mut zeroed32 = rsdp;
    zeroed32[0x20] = 0;
    let want32 = 0u8.wrapping_sub(zeroed32.iter().fold(0u8, |a: u8, &b| a.wrapping_add(b)));
    assert_eq!(want32, 77, "recomputed extended checksum byte");
    assert_eq!(rsdp[0x20], want32, "builder stamps the recomputed extended checksum");
    assert_eq!(rsdp[..20].iter().fold(0u8, |a: u8, &b| a.wrapping_add(b)), 0);
    assert_eq!(rsdp.iter().fold(0u8, |a: u8, &b| a.wrapping_add(b)), 0);
    // Stamp independence: zeroing the XSDT field keeps the
    // first-20 sum at zero but breaks the full-36 sum.
    let mut unstamped = rsdp;
    unstamped[0x18..0x20].copy_from_slice(&[0u8; 8]);
    assert_eq!(
        unstamped[..20].iter().fold(0u8, |a: u8, &b| a.wrapping_add(b)),
        0,
        "legacy checksum covers no XSDT byte (offset 0x18 > 20)"
    );
    assert_ne!(
        unstamped.iter().fold(0u8, |a: u8, &b| a.wrapping_add(b)),
        0,
        "extended checksum must cover the XSDT stamp"
    );

    // RSDT and XSDT: whole-table checksums recomputed, entry
    // sets identical (FADT first, MADT second) at 4- and 8-byte
    // widths; 52B XSDT payload is 8-byte aligned (16 % 8 == 0).
    let rsdt = build_linux_guest_rsdt();
    assert_eq!(rsdt.len(), 44);
    assert_eq!(&rsdt[0..4], b"RSDT");
    assert_eq!(le_u32(&rsdt[4..8]), 44, "RSDT declared length");
    let mut zr = rsdt;
    zr[9] = 0;
    let want_r = 0u8.wrapping_sub(zr.iter().fold(0u8, |a: u8, &b| a.wrapping_add(b)));
    assert_eq!(want_r, 214, "recomputed RSDT checksum byte");
    assert_eq!(rsdt[9], want_r);
    assert_eq!(rsdt.iter().fold(0u8, |a: u8, &b| a.wrapping_add(b)), 0);

    let xsdt = build_linux_guest_xsdt();
    assert_eq!(xsdt.len(), 52);
    assert_eq!(&xsdt[0..4], b"XSDT");
    assert_eq!(le_u32(&xsdt[4..8]), 52, "XSDT declared length");
    assert_eq!(xsdt[8], 1, "XSDT header revision 1");
    let mut zx = xsdt;
    zx[9] = 0;
    let want_x = 0u8.wrapping_sub(zx.iter().fold(0u8, |a: u8, &b| a.wrapping_add(b)));
    assert_eq!(want_x, 200, "recomputed XSDT checksum byte");
    assert_eq!(xsdt[9], want_x);
    assert_eq!(xsdt.iter().fold(0u8, |a: u8, &b| a.wrapping_add(b)), 0);
    assert_eq!((52usize - 36) % 8, 0, "XSDT payload holds whole 8-byte entries");

    let rsdt_entries = [le_u32(&rsdt[36..40]), le_u32(&rsdt[40..44])];
    let xsdt_entries = [le_u64(&xsdt[36..44]), le_u64(&xsdt[44..52])];
    assert_eq!(rsdt_entries, [0x000E_0060, 0x000E_0140], "RSDT entry bytes");
    assert_eq!(xsdt_entries, [0x000E_0060, 0x000E_0140], "XSDT entry bytes");
    assert_eq!(
        xsdt_entries,
        [LINUX_GUEST_FADT_GPA, LINUX_GUEST_MADT_GPA],
        "both roots carry the identical entry set, FADT first"
    );
}

/// Catalogue-preference claim re-read from the real bodies:
/// `selected_root` selects a nonzero XSDT first only at
/// revision >= 2, else RSDT; `discover_tables` tries the XSDT
/// root first and falls back to the RSDT only on error, with
/// 8-byte XSDT entries in `enumerate_root`. Order is pinned by
/// byte position, not mere presence.
#[test]
fn lane8_wave19_catalogue_xsdt_preference_reread_pin() {
    let acpi = source_pins::read_anchor("kernel/src/platform/adapters/acpi.rs");
    let sel = window(&acpi, "pub fn selected_root", "pub fn parse_acpi_rsdp");
    let rev_at = sel.find("self.revision >= 2").expect("revision gate");
    let xsdt_at = sel
        .find("return Ok((AcpiRootKind::Xsdt, xsdt));")
        .expect("XSDT selection");
    let rsdt_at = sel
        .find("return Ok((AcpiRootKind::Rsdt, u64::from(self.rsdt_address)));")
        .expect("RSDT selection");
    assert!(
        rev_at < xsdt_at && xsdt_at < rsdt_at,
        "selected_root must gate on revision >= 2, prefer XSDT, then fall back to RSDT"
    );
    assert!(sel.contains("xsdt != 0"), "XSDT preference requires a nonzero address");
    // The catalogue consumer reads 8-byte entries for the XSDT
    // root and applies the FADT-first rule to entry 0.
    let cat = window(&acpi, "pub fn discover_acpi_tables", "fn map_acpi_table");
    let w_at = cat.find("AcpiRootKind::Xsdt => 8,").expect("8-byte XSDT width");
    let u_at = cat.find("AcpiRootKind::Xsdt => {").expect("8-byte entry read");
    let f_at = cat
        .find("if i == 0 && envelope.header().signature() != AcpiSignature::FADT {")
        .expect("FADT-first rule");
    assert!(w_at < u_at && u_at < f_at, "catalogue width/read/FADT-first order");

    let sdt = source_pins::read_anchor("kernel/src/acpi/sdt.rs");
    let disc = window(&sdt, "pub fn discover_tables", "pub fn read_descriptor");
    let x_at = disc
        .find("enumerate_root(xsdt, Signature::XSDT)")
        .expect("XSDT enumeration attempt");
    let r_at = disc
        .find("enumerate_root(rsdp.rsdt_address as u64, Signature::RSDT)")
        .expect("RSDT enumeration attempt");
    assert!(x_at < r_at, "discover_tables must try XSDT before RSDT");
    assert!(
        disc.contains("trying RSDT"),
        "RSDT is reached only as the XSDT-error fallback"
    );
    let enumr = &sdt[sdt.find("fn enumerate_root").expect("enumerate_root")..];
    assert!(
        enumr.contains("let entry_size = if expected == Signature::XSDT { 8 } else { 4 };"),
        "enumerate_root must read 8-byte XSDT entries"
    );
    assert!(
        enumr.contains("if payload_len % entry_size != 0 {"),
        "enumerate_root must refuse a misaligned root payload"
    );
}

// ---------------------------------------------------------------------
// (2) SVM CPUID leaf-1 EBX-0 fix: both backends, full EBX inventory
// ---------------------------------------------------------------------

/// The fix is one field: SVM leaf 1 now stamps `ebx: 0` where it
/// stamped `host.ebx & 0xFF00` (host CLFLUSH/logical-processor
/// byte). Re-reading both emulate bodies: neither references
/// `host.ebx` anywhere, leaf 7 stamps `ebx: 0` in both (no host
/// mask exists to leak topology), and every other EBX field is a
/// constant (vendor bytes, brand-string bytes, leaf-0x15
/// numerator 1) or zero. The single remaining host-derived
/// register in leaf 1 is EAX (family/model/stepping), unchanged
/// by this fix and out of its scope.
#[test]
fn lane8_wave19_svm_cpuid_ebx_zero_completeness_pin() {
    let svm = source_pins::read_anchor("kernel/src/arch/x86_64/svm.rs");
    let svm_fn = window(&svm, "fn svm_emulate_linux_cpuid", "fn svm_cpuid_brand_chunk");
    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    let vmx_fn = window(&vmx, "fn emulate_linux_cpuid", "fn cpuid_brand_chunk");

    for (name, f) in [("SVM", svm_fn), ("VMX", vmx_fn)] {
        assert!(
            !f.contains("host.ebx"),
            "{name} Linux CPUID path must reference no host EBX field at all"
        );
        assert!(
            !f.contains("0x0000_FF00") && !f.contains("0x0000_ff00"),
            "{name} must not retain the old CLFLUSH-line EBX mask"
        );
    }
    // Leaf 1 in both: EBX zero, ECX hypervisor bit forced, EDX
    // masked — the shapes the fix claims to match.
    assert!(
        svm_fn.contains("ebx: 0, // single-vCPU guest: no host logical-processor byte leaks (matches VMX)"),
        "SVM leaf-1 EBX-0 stamp with its rationale comment"
    );
    assert!(vmx_fn.contains("ebx: 0,"), "VMX leaf-1 EBX zero (the matched shape)");
    // Leaf 7 in both: whole result zero in EBX — no host-derived
    // topology/feature mask survives on either backend.
    assert!(
        svm_fn.contains("0x0000_0007 => SvmCpuidResult {\n            eax: 0,\n            ebx: 0,"),
        "SVM leaf-7 EBX is the constant 0, never a host mask"
    );
    assert!(
        vmx_fn.contains("0x0000_0007 => CpuidResult {\n            eax: 0,\n            ebx: 0,"),
        "VMX leaf-7 EBX is the constant 0, never a host mask"
    );
    // Remaining EBX fields are constants: vendor string bytes
    // (leaf 0), the leaf-0x15 numerator 1, and literal zeros.
    // Brand-chunk EBX derives from the constant string argument
    // at each call site, never from a host CPUID read.
    assert!(svm_fn.contains("ebx: 1,"), "SVM leaf-0x15 EBX numerator is the constant 1");
    assert!(
        svm.contains("fn svm_cpuid_brand_chunk(bytes: &[u8; 16])"),
        "SVM brand EBX derives from its constant string parameter"
    );
    assert!(
        svm_fn.contains("svm_cpuid_brand_chunk(b\"VeridianOS Linux\")")
            && svm_fn.contains("svm_cpuid_brand_chunk(b\" Guest CPU      \")"),
        "SVM brand call sites pass constant literals"
    );
    // The one host passthrough left in leaf 1 is EAX, in both
    // backends alike; the fix scope is EBX only.
    assert!(svm_fn.contains("eax: host.eax,"), "SVM leaf-1 EAX host passthrough (out of fix scope)");
    assert!(vmx_fn.contains("eax: host.eax,"), "VMX leaf-1 EAX host passthrough (out of fix scope)");
}

// ---------------------------------------------------------------------
// (3) CONFIGURE funnel enumeration: independent recount
// ---------------------------------------------------------------------

/// Fresh recount from the raw source, independent of the proc18
/// pin's slice table: the argv funnel window (carriage guard to
/// cspace override) holds exactly seven `return u64::MAX;`
/// exits, no `tcb.arg_block` store, and the whole arm holds
/// exactly one block store and one length store, block first,
/// both inside the identity-commit Ok branch.
#[test]
fn lane8_wave19_configure_funnel_recount_pin() {
    let syscall = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    let arm = window(&syscall, "SYS_TCB_CONFIGURE =>", "SYS_TCB_START =>");
    let funnel = window(&arm, "let arg_block_carried", "let cspace_root_override");

    assert_eq!(
        count(&funnel, "return u64::MAX;"),
        7,
        "argv funnel must hold exactly the seven named refusal exits"
    );
    assert!(
        !funnel.contains("tcb.arg_block"),
        "no refusal exit in the funnel may store into the target TCB"
    );
    // Each named stage anchor appears exactly once in the
    // funnel, so no stage can hide a second, unenumerated exit
    // behind a duplicate.
    for (name, needle) in [
        ("E1 len gate", "spawn::validate_arg_block_len(frame.r12 as usize)"),
        ("E2 null ptr", "arg-block ptr is null with non-zero length"),
        ("E3 caller", "scheduler::current_thread_idx()"),
        ("E4 caller-found", "if !caller_thread_found {"),
        ("E5 caller-vspace", "if caller_no_vspace {"),
        ("E6 copy-err", "if let Some(err) = copy_err {"),
        ("E7 door-form", "spawn::validate_entry_args_and_caps("),
    ] {
        assert_eq!(count(&funnel, needle), 1, "{name} anchor must occur once");
    }
    // Store-pair uniqueness over the whole arm.
    assert_eq!(count(&arm, "tcb.arg_block = arg_block;"), 1, "one block store site");
    assert_eq!(
        count(&arm, "tcb.arg_block_len = arg_block_len;"),
        1,
        "one length store site"
    );
    let block_at = arm.find("tcb.arg_block = arg_block;").unwrap();
    let len_at = arm.find("tcb.arg_block_len = arg_block_len;").unwrap();
    let commit_at = arm.find("configure_user_thread_identity_checked(").unwrap();
    assert!(
        commit_at < block_at && block_at < len_at,
        "both stores follow the identity commit, block before length"
    );
    let ok_at = find_after(&arm, commit_at, "Ok(()) => {");
    let err_at = find_after(&arm, ok_at, "Err(err) => {");
    assert!(
        ok_at < block_at && len_at < err_at,
        "both stores sit inside the commit Ok branch"
    );
    assert!(
        !arm[err_at..].contains("tcb.arg_block"),
        "commit Err branch stores no arg block"
    );
}

// ---------------------------------------------------------------------
// (4) validate_arg_block_len: body-order oracle spot-check
// ---------------------------------------------------------------------

/// The pin oracle's derivation assumption re-read from the body:
/// the compiled bound is the literal 256, the empty check and
/// its error precede the over-limit check and its error, and
/// `Ok(())` closes the body. (The two checks are disjoint —
/// 0 is never over-limit — so the order is behaviorally
/// irrelevant today; the pin keeps the oracle's stated
/// derivation honest if either leg ever changes.)
#[test]
fn lane8_wave19_arg_block_len_body_order_spot_pin() {
    use crate::spawn::{validate_arg_block_len, SpawnError, MAX_ARG_BLOCK};

    assert_eq!(MAX_ARG_BLOCK, 256, "compiled bound literal");
    let spawn = source_pins::read_anchor("kernel/src/sched/spawn.rs");
    assert!(
        spawn.contains("pub const MAX_ARG_BLOCK: usize = 256;"),
        "bound must be spelled as the literal 256 in source"
    );
    let body = window(&spawn, "pub const fn validate_arg_block_len(", "pub fn validate_args(");
    let pos = [
        body.find("if len == 0").expect("empty leg"),
        body.find("SpawnError::EmptyArgBlock").expect("empty error"),
        body.find("if len > MAX_ARG_BLOCK").expect("over-limit leg"),
        body.find("SpawnError::ArgBlockTooLarge").expect("over-limit error"),
        body.find("Ok(())").expect("admit"),
    ];
    assert!(
        pos.windows(2).all(|w| w[0] < w[1]),
        "body order must be empty leg, empty error, over-limit leg, over-limit error, Ok"
    );
    // Oracle spots at the representatives, oracle re-derived
    // here from the body order above (empty first, then limit).
    let oracle = |len: usize| -> Result<(), SpawnError> {
        if len == 0 {
            Err(SpawnError::EmptyArgBlock)
        } else if len > 256 {
            Err(SpawnError::ArgBlockTooLarge)
        } else {
            Ok(())
        }
    };
    for len in [0usize, 1, 2, 255, 256, 257, 4096, usize::MAX] {
        assert_eq!(validate_arg_block_len(len), oracle(len), "spot len {len}");
    }
}

// ---------------------------------------------------------------------
// (5) Long-file pins honesty: seed stops-at-oversize, re-derived
// ---------------------------------------------------------------------

/// Semantics re-derived from the `seed` and `send_read` bodies:
/// `seed` walks entries in superblock order and returns
/// `FileTooLarge` at the first entry over the 4096 server cap
/// *before* creating that entry — earlier entries stay landed,
/// later entries are never processed, and nothing rolls back.
/// The standalone `send_read` clamps only by
/// `min(available, buf.len)` with exact sector copies, so a
/// >4096 entry reads back in full there; no 4096 literal exists
/// in its body.
#[test]
fn lane8_wave19_block_seed_stops_at_oversize_reread_pin() {
    let block = source_pins::read_anchor("crates/veridian-vfs-core/src/block_transport.rs");
    let fs_mock = source_pins::read_anchor("crates/veridian-vfs-core/src/fs_mock.rs");
    assert!(
        fs_mock.contains("pub const VFS_MOCK_MAX_FILE_SIZE: usize = crate::memory::VFS_MAX_MOCK_REGION_SIZE;"),
        "server cap constant must exist (fs_mock, aliased from memory)"
    );
    assert!(
        block.contains("VFS_MOCK_MAX_FILE_SIZE as u64"),
        "seed must compare entry lengths against the server cap"
    );
    let seed = window(&block, "pub fn seed(&self, fs: &mut InMemoryMockFs)", "pub fn flush");
    let cap_at = seed
        .find("if entry.byte_len > VFS_MOCK_MAX_FILE_SIZE as u64 {")
        .expect("oversize check");
    let err_at = seed.find("return Err(VfsError::FileTooLarge);").expect("typed refusal");
    let create_at = seed.find("fs.create_file(").expect("entry creation");
    assert!(
        cap_at < err_at && err_at < create_at,
        "seed must refuse the oversize entry before creating it (stops-at-oversize, in order)"
    );
    assert!(
        seed.contains("for entry in &entries[..entry_count]"),
        "seed walks superblock order, so earlier entries land before the stop"
    );

    let read = window(&block, "fn send_read(&mut self, req: &ReadRequest)", "fn send_write");
    assert!(
        read.contains("core::cmp::min(available, u64::from(req.buf.len))"),
        "standalone read count is min(available, buf.len) — no server-cap clamp"
    );
    assert!(
        !read.contains("4096"),
        "send_read body must carry no 4096 (or any cap) literal"
    );
    assert!(
        read.contains("destination[copied..copied + chunk]"),
        "send_read copies exact chunks per sector"
    );
    assert!(
        read.contains("self.handles[handle_index].as_mut().unwrap().offset += copied as u64;"),
        "cursor advances by the copied count"
    );
    // Guide arithmetic for the pinned sizes: 5000B spans
    // ceil(5000/512) = 10 data sectors, 8192B exactly 16; both
    // exceed the 4096 writable-seam cap by construction.
    assert_eq!(5000usize.div_ceil(512), 10);
    assert_eq!(8192usize.div_ceil(512), 16);
    assert!(5000 > 4096 && 8192 > 4096, "pinned long sizes exceed the cap");
}

// ---------------------------------------------------------------------
// (6) Substate grid: cell arithmetic + invariant form spot-check
// ---------------------------------------------------------------------

/// Cell arithmetic re-derived: 12 states x (4 transitions + 14
/// dispatch ops + 34 sequence steps) = 624, plus the 5-origin
/// companion x (4 + 14) = 90, total 714 asserted cells. The
/// 14 is the compiled `VbDispatchOp::ALL` length and the 4 the
/// declared `GRID_TRANSITIONS` width, both re-pinned here so
/// the arithmetic cannot agree with itself after a silent
/// width change. The invariant form (ungated accessors equal
/// held fields; gated `export_id` 0 outside Ready) is then
/// spot-checked through the public surface only.
#[test]
fn lane8_wave19_substate_grid_arithmetic_spot_pin() {
    use crate::vb_decide::{
        dispatch, VbDispatchOp, VbHello, VbReadySubState, VbSession,
    };

    assert_eq!(VbDispatchOp::ALL.len(), 14, "compiled dispatch-op width");
    let vb = source_pins::read_anchor("shared/src/vb_decide.rs");
    assert!(
        vb.contains("const GRID_TRANSITIONS: [(&str, fn(&mut VbSession)); 4]"),
        "transition width must stay the declared 4"
    );
    assert!(
        vb.contains("assert_eq!(cells, 12 * (4 + 14 + 34));"),
        "main grid cell assertion must stay 12 x (4+14+34)"
    );
    assert!(
        vb.contains("assert_eq!(cells, 5 * (4 + 14));"),
        "companion grid cell assertion must stay 5 x (4+14)"
    );
    assert_eq!(12 * (4 + 14 + 34), 624, "main grid cells");
    assert_eq!(5 * (4 + 14), 90, "companion grid cells");
    assert_eq!(3 + 2 + 4 + 4 + 6 + 3 + 12, 34, "sequence-step sum");
    // Invariant form: the three ungated accessors are identity
    // reads of the held fields; export_id is Ready-gated.
    let acc = window(&vb, "pub const fn ready_sub_state", "pub const fn negotiated");
    for (name, needle) in [
        ("ready_sub_state", "pub const fn ready_sub_state(self) -> VbReadySubState {\n        self.sub_state\n    }"),
        ("func_correlation", "pub const fn func_correlation(self) -> VbFuncCorrelation {\n        self.func_correlation\n    }"),
        ("outstanding_ping", "pub const fn outstanding_ping(self) -> Option<VbPingOutstanding> {\n        self.ping_outstanding\n    }"),
    ] {
        assert!(acc.contains(needle), "{name} must be an identity read of its held field");
    }
    assert!(
        acc.contains("VbSessionState::Ready { .. } => self.sub_state.export_id,\n            _ => 0,"),
        "export_id must be the Ready-gated accessor"
    );

    // Public-surface spot-check of the same invariant: a Ready
    // session mints export_id 1 on ExportAck; the BYE/BYE_ACK
    // exit erases every held field and gates export_id to 0.
    let mut s = VbSession::new();
    assert_eq!(s.ready_sub_state(), VbReadySubState::EMPTY);
    assert_eq!(s.export_id(), 0);
    let _ = s.on_hello(VbHello::new(1, 1, 0));
    assert!(s.is_ready(), "granted HELLO must enter Ready");
    let _ = dispatch(&mut s, VbDispatchOp::ExportAck);
    assert_eq!(s.export_id(), 1, "first accepted export mints 1");
    assert!(s.ready_sub_state().exported, "exported flag set with the mint");
    assert_eq!(s.export_id(), s.ready_sub_state().export_id, "Ready gate agrees");
    let _ = dispatch(&mut s, VbDispatchOp::Bye);
    let _ = dispatch(&mut s, VbDispatchOp::ByeAck);
    assert!(s.is_closed(), "BYE_ACK must close");
    assert_eq!(s.ready_sub_state(), VbReadySubState::EMPTY, "exit erases held sub-state");
    assert_eq!(s.export_id(), 0, "non-Ready export_id gated to 0");
    assert!(s.func_correlation().is_empty(), "exit erases held func table");
    assert_eq!(s.outstanding_ping(), None, "exit erases held ping slot");
}

// ---------------------------------------------------------------------
// (7) llm/vision markers vs helper-composed shapes
// ---------------------------------------------------------------------

/// The four wave-18 patterns must spell exactly the lines the
/// shared helper composes under each agent tag: `print(tag)`
/// plus `" argv="` + name / `" argv=<non-utf8>\n"` and
/// `" invalid argv pair\n"`, delegated at llm_agent:69 and
/// vision_agent:25. Anchored at line start, single space after
/// the tag, trailing blanks only — the compiled-pattern probe
/// (Python, in the verification doc) exercises the same shapes
/// including the cross-tag and double-space negatives.
#[test]
fn lane8_wave19_llm_vision_marker_shapes_pin() {
    let markers = source_pins::read_anchor("tools/serial_log_markers.py");
    for needle in [
        r#""boot_llm_agent_argv": re.compile(
        r"^\[llm_agent\] argv=.*[ \t]*$"
    )"#,
        r#""boot_llm_agent_invalid_argv_pair": re.compile(
        r"^\[llm_agent\] invalid argv pair[ \t]*$"
    )"#,
        r#""boot_vision_agent_argv": re.compile(
        r"^\[vision_agent\] argv=.*[ \t]*$"
    )"#,
        r#""boot_vision_agent_invalid_argv_pair": re.compile(
        r"^\[vision_agent\] invalid argv pair[ \t]*$"
    )"#,
    ] {
        assert!(markers.contains(needle), "marker pattern must stay exact: {needle:?}");
    }
    // Helper composition: tag print + each suffix print.
    let lib = source_pins::read_anchor("libveridian/src/syscalls.rs");
    let helper = window(&lib, "pub fn log_delivered_argv", "\n/// Setup VirtIO queue parameters");
    for needle in [
        "print(tag);",
        "print(\" invalid argv pair\\n\");",
        "print(\" argv=\");",
        "print(\" argv=<non-utf8>\\n\");",
    ] {
        assert!(helper.contains(needle), "helper must compose via {needle:?}");
    }
    // Delegations under each agent tag, before heap setup.
    let llm = source_pins::read_anchor("llm_agent/src/main.rs");
    assert!(
        llm.contains("libveridian::syscalls::log_delivered_argv(\"[llm_agent]\", arg_ptr, arg_len);"),
        "llm_agent must delegate under [llm_agent]"
    );
    let vision = source_pins::read_anchor("vision_agent/src/main.rs");
    assert!(
        vision.contains("libveridian::syscalls::log_delivered_argv(\"[vision_agent]\", arg_ptr, arg_len);"),
        "vision_agent must delegate under [vision_agent]"
    );
    // Inventory: the wave-19 count is 22 boot patterns; the
    // marker test-suite fixture asserts the same total.
    let mtest = source_pins::read_anchor("tools/test_serial_log_markers.py");
    assert!(
        mtest.contains("boot_markers_found=22/22"),
        "marker inventory must stay 22/22"
    );
}
