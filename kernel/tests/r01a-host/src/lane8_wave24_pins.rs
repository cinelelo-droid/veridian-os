//! Lane 8 Wave-24 (fresh verification of integrated tip `e64619a43`,
//! wave range `c80d67fe9..e64619a43`): adversarial pins for the four
//! falsification items — (1) guest repaint display-sanitize (Lane 1,
//! `acb3a0698`): the 1-byte-to-1-column mapping keeps tail-erase and
//! cursor-reposition math exact even with the cursor past a sanitized
//! byte; per-char emission is failure-equivalent to the old bulk
//! `shell_write_str` because that helper always delegated per char to
//! `shell_write_char`. The Lane 1 host mirror pin binds only token
//! presence (`b'?'`, `0x20`, `0x7E` substrings), so branch-swapped or
//! off-by-one guest drift would pass it silently — the structure pin
//! below closes that gap (REQUEST-CHANGES for Lane 1's pin strength;
//! no production defect demonstrated). (2) FACS print (Lane 4):
//! source shape of the `vmx.rs:1730` (wave47) layout literal and the markers
//! pattern tail, pattern census (BOOT_STEP 22); the regex semantics
//! were probed independently in python (see wave-24 verify doc).
//! (3) Frame-mint census recount (Lane 3): `Capability::new(
//! CapType::Frame` = 1 in `cap/space.rs`, 0 in syscall/loader/
//! consumer, `alloc_frame(FrameObject {` = 2 — plus the one global
//! textual extra the lane-3 prose omits: the boot self-test's local
//! dummy cap in `cap/mod.rs`, characterized here as non-escaping.
//! (4) push_recv census recount (Lane 7): exactly 3 arch sites;
//! site B (REPLY_RECV Err arm) drops client+current guards before
//! pushing, with no entry borrow touched in between. Test-only:
//! no production code changed. QEMU absent: TESTED only.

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

// ---------------------------------------------------------------------
// (1a) Repaint column math: sanitized stored bytes still occupy
//      exactly one column each, so tail-erase count and the final
//      cursor column are byte-index exact (behavioral, real editor)
// ---------------------------------------------------------------------

/// Mirror of the guest emission contract stated in
/// `shell_repaint_line`'s doc comment: printable passes, else '?'.
/// The guest text itself is bound by the two source pins below.
fn emitted24(line: &[u8]) -> Vec<u8> {
    line.iter()
        .map(|&c| {
            if (0x20..=0x7Eu8).contains(&c) {
                c
            } else {
                b'?'
            }
        })
        .collect()
}

#[test]
fn lane8_wave24_repaint_sanitize_column_math_pin() {
    use crate::init_shell_lineedit::LineEditor;
    let mut ed = LineEditor::new();
    ed.feed(b"ab");
    // Fallback storage: TAB and 0x80 land at end of line verbatim.
    assert!(matches!(
        ed.route_byte(0x09),
        crate::init_shell_lineedit::KeyRoute::FallbackAppended
    ));
    assert!(matches!(
        ed.route_byte(0x80),
        crate::init_shell_lineedit::KeyRoute::FallbackAppended
    ));
    ed.feed(b"c");
    // Move the cursor past both sanitized bytes (CSI RIGHT x2).
    for &b in b"\x1b[C" {
        ed.route_byte(b);
    }
    for &b in b"\x1b[C" {
        ed.route_byte(b);
    }
    let line = ed.line().to_vec();
    let cursor = ed.cursor();
    assert!(ed.check_invariant());
    // Sanitized bytes sit strictly before the cursor.
    let sanitized_at: Vec<usize> = line
        .iter()
        .enumerate()
        .filter(|&(_, &c)| !(0x20..=0x7Eu8).contains(&c))
        .map(|(i, _)| i)
        .collect();
    assert!(
        !sanitized_at.is_empty() && sanitized_at.iter().all(|&i| i < cursor),
        "setup: cursor {cursor} must sit past sanitized bytes at {sanitized_at:?} in {line:02x?}"
    );
    let emitted = emitted24(&line);
    assert_eq!(
        emitted.len(),
        line.len(),
        "1 stored byte : 1 emitted column, sanitize included"
    );
    assert!(emitted.iter().all(|&c| (0x20..=0x7Eu8).contains(&c)));
    // Simulated repaint column walk: prompt, emitted line, tail-erase
    // spaces to prev_len, prompt again, cursor spaces. Final column
    // must be prompt_width + cursor (byte index == column offset).
    for prev_len in [line.len(), line.len() + 3] {
        let tail = prev_len.saturating_sub(ed.len());
        assert_eq!(tail, prev_len - line.len(), "tail-erase count is len-based");
        // Incremental column walk of the guest repaint sequence.
        let mut col = 11usize; // first "\rveridian> "
        col += emitted.len(); // sanitized line: 1 byte : 1 column
        assert_eq!(col, 11 + line.len(), "line end column is len-based");
        assert_eq!(col + tail, 11 + prev_len, "tail-erase reaches prev_len");
        col = 11; // "\rveridian> " again: CR + prompt rewrite
        col += cursor; // cursor reposition spaces
        assert_eq!(col, 11 + cursor, "prev_len {prev_len}: final prompt+cursor");
    }
    // Display-only: stored line byte-identical after the mirror walk.
    assert_eq!(
        ed.line(),
        line.as_slice(),
        "stored line untouched by display"
    );
}

// ---------------------------------------------------------------------
// (1b) Partial-failure equivalence + branch-structure binding:
//      the old bulk write was never batched, and the guest sanitize
//      branch shape is pinned exactly (Lane 1 pin checks less)
// ---------------------------------------------------------------------

fn guest_fn_body<'a>(src: &'a str, anchor: &str) -> &'a str {
    let start = src.find(anchor).expect("guest fn anchor");
    match src[start..].find("\nfn ") {
        Some(end) => &src[start..start + end],
        None => &src[start..],
    }
}

/// `shell_write_str` was always a per-char loop over
/// `shell_write_char` (push-retry-with-yield, then a discarded-result
/// signal) — there is no batching to diverge from. The new repaint
/// loop calls the same `shell_write_char` once per stored byte, with
/// no early exit: a full queue yields-and-retries identically, and a
/// signal failure is ignored identically. Pin the delegation, the
/// retry loop, and the absence of any bail-out token in repaint.
#[test]
fn lane8_wave24_repaint_write_path_failure_equivalence_pin() {
    let src = source_pins::read_anchor("init/src/main.rs");
    let write_str = guest_fn_body(&src, "fn shell_write_str(");
    assert_eq!(
        count(write_str, "shell_write_char(shell_shmem, c);"),
        1,
        "old bulk write delegated per char to shell_write_char"
    );
    assert!(
        !write_str.contains("shell_shmem_push"),
        "shell_write_str never pushed directly (no batch door)"
    );
    let write_char = guest_fn_body(&src, "fn shell_write_char(");
    assert!(
        write_char.contains("while !shell_shmem_push(shell_c2p, c as u64)")
            && write_char.contains("shell_yield_now();")
            && write_char.contains("let _ = shell_signal("),
        "per-char path: blocking push retry + yielded backoff + discarded signal"
    );
    let repaint = guest_fn_body(&src, "fn shell_repaint_line(");
    assert!(
        !repaint.contains("shell_shmem_push")
            && !repaint.contains("return")
            && !repaint.contains("break"),
        "repaint emits only via shell_write_char/str, no partial-failure exit"
    );
    assert_eq!(
        count(
            repaint,
            "shell_write_str(shell_shmem, &raw const *b\"\\rveridian> \" as *const u8, 11);"
        ),
        2,
        "prompt written exactly twice (head + cursor reposition)"
    );
}

/// Stronger mirror binding than Lane 1's token-presence pin: the
/// exact gate, the exact branch order (printable byte passes in the
/// `if` arm, `'?'` in the `else` arm), and the len/cursor loops.
/// Lane 1's pin (`wave24_repaint_source_sanitizes_stored_line`)
/// checks only that `b'?'`, `0x20`, `0x7E` appear somewhere in the
/// body — a branch-swapped guest (printables as '?', controls raw)
/// or `c > 0x20` would pass it while the host mirror diverges
/// silently. This pin fails on both shapes.
#[test]
fn lane8_wave24_repaint_branch_structure_binding_pin() {
    let src = source_pins::read_anchor("init/src/main.rs");
    let repaint = guest_fn_body(&src, "fn shell_repaint_line(");
    let gate = repaint
        .find("if c >= 0x20 && c <= 0x7E {")
        .expect("exact printable gate (not > / < variants)");
    let pass = find_after(repaint, gate, "shell_write_char(shell_shmem, c);");
    let els = find_after(repaint, pass, "} else {");
    let subst = find_after(repaint, els, "shell_write_char(shell_shmem, b'?');");
    assert!(
        gate < pass && pass < els && els < subst,
        "branch order: printable passes c, else substitutes '?'"
    );
    // Wave47: cursor reposition rewrites prompt + line[..cursor]
    // through a second identical sanitize branch, so each arm
    // appears twice (head walk + cursor walk), never raw.
    let gate2 = find_after(repaint, subst, "if c >= 0x20 && c <= 0x7E {");
    let pass2 = find_after(repaint, gate2, "shell_write_char(shell_shmem, c);");
    let els2 = find_after(repaint, pass2, "} else {");
    let subst2 = find_after(repaint, els2, "shell_write_char(shell_shmem, b'?');");
    assert!(
        subst < gate2 && gate2 < pass2 && pass2 < els2 && els2 < subst2,
        "second branch order: printable passes c, else substitutes '?' (wave47)"
    );
    assert_eq!(count(repaint, "shell_write_char(shell_shmem, b'?');"), 2);
    assert_eq!(count(repaint, "shell_write_char(shell_shmem, c);"), 2);
    assert!(
        repaint.contains("while tail < prev_len")
            && repaint.contains("while col < editor.cursor() && col < line.len()"),
        "tail-erase and cursor loops stay len/cursor based"
    );
    assert!(
        !repaint.contains("shell_write_str(shell_shmem, line.as_ptr(), line.len())"),
        "no raw bulk write of the stored line"
    );
}

// ---------------------------------------------------------------------
// (2) FACS print: vmx literal ends at facs (arg order), markers tail
//     requires dsdt then facs EOL-anchored, census still 22 (+3)
// ---------------------------------------------------------------------

/// Source half of the facs shape verdict (the regex semantics —
/// dsdt-ending rejected, facs-without-dsdt rejected, reordered
/// rejected, full line matched, trailing space tolerated — were
/// probed independently in python over the imported pattern; see
/// the wave-24 verify doc for the verbatim probe output).
#[test]
fn lane8_wave24_facs_print_source_shape_pin() {
    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    assert!(
        vmx.contains("acpi_dsdt={:#x} acpi_facs={:#x}\""),
        "layout format must end at the FACS field (wave-24)"
    );
    assert!(
        !vmx.contains("acpi_dsdt={:#x}\""),
        "stale wave-21 dsdt-ending literal must be gone"
    );
    let layout = window(
        &vmx,
        "\"[HYP-LINUX] layout boot_params=",
        "Ok(PreparedLinuxGuest {",
    );
    let dsdt_arg = layout.find("layout.acpi_dsdt_gpa,").expect("dsdt GPA arg");
    let facs_arg = layout.find("layout.acpi_facs_gpa").expect("facs GPA arg");
    assert!(
        dsdt_arg < facs_arg,
        "dsdt GPA arg precedes final facs GPA arg"
    );
    // Wave47: vmx shifted +2; format string now on vmx.rs:1730.
    let line_no = vmx
        .lines()
        .position(|l| l.contains("[HYP-LINUX] layout boot_params="))
        .expect("layout line");
    assert_eq!(line_no + 1, 1730, "layout literal cite vmx.rs:1730 (wave47)");

    let markers = source_pins::read_anchor("tools/serial_log_markers.py");
    let pat_start = markers
        .find("\"boot_vmx_linux_layout_acpi_rsdp\": re.compile(")
        .expect("layout pattern");
    let pat_end = find_after(&markers, pat_start, "acpi_facs=0x[0-9a-fA-F]+[ \\t]*$\"")
        + "acpi_facs=0x[0-9a-fA-F]+[ \\t]*$\"".len();
    let pat = &markers[pat_start..pat_end];
    let dsdt_at = pat
        .find("acpi_dsdt=0x[0-9a-fA-F]+ ")
        .expect("dsdt required");
    let facs_at = pat
        .find("acpi_facs=0x[0-9a-fA-F]+[ \\t]*$")
        .expect("facs EOL anchor");
    assert!(
        dsdt_at < facs_at,
        "pattern requires dsdt then facs, EOL-anchored"
    );
    assert!(
        !pat.contains("acpi_dsdt=0x[0-9a-fA-F]+[ \\t]*$"),
        "dsdt must no longer anchor end-of-line by itself"
    );
}

/// Pattern census recount: wave-24 tightened one pattern's tail and
/// added none — MARKER_PATTERNS stays 3, BOOT_STEP_PATTERNS stays 22.
#[test]
fn lane8_wave24_markers_pattern_census_pin() {
    let markers = source_pins::read_anchor("tools/serial_log_markers.py");
    let marker_win = window(&markers, "MARKER_PATTERNS = {", "BOOT_STEP_PATTERNS = {");
    assert_eq!(
        count(marker_win, "re.compile("),
        3,
        "MARKER_PATTERNS stays 3"
    );
    let boot_win = window(&markers, "BOOT_STEP_PATTERNS = {", "\nWX_HEADER");
    assert_eq!(
        count(boot_win, "re.compile("),
        22,
        "BOOT_STEP_PATTERNS stays 22"
    );
    assert_eq!(
        count(boot_win, "\"boot_vmx_linux_layout_acpi_rsdp\""),
        1,
        "layout pattern key appears once (tightened, not added)"
    );
}

// ---------------------------------------------------------------------
// (3) Frame-mint census recount: 1 / 0 / 2 in the named files,
//     plus characterization of the boot self-test's local dummy
// ---------------------------------------------------------------------

#[test]
fn lane8_wave24_frame_mint_census_recount_pin() {
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    assert_eq!(
        count(&space, "Capability::new(CapType::Frame"),
        1,
        "space.rs Frame constructions"
    );
    assert_eq!(
        count(&space, "alloc_frame(FrameObject {"),
        2,
        "space.rs FrameObject allocations (Frame+IoMem pair)"
    );
    assert_eq!(
        count(&space, "fn alloc_frame("),
        1,
        "single alloc_frame definition"
    );
    // Wave47 lane3 rollback: insert is now an if-let whose Err
    // arm frees the retyped object before returning the error
    // (watermark rollback in the caller); window runs to Ok.
    let mint = window(
        &space,
        "let frame_id = self.alloc_frame(FrameObject {",
        "Ok(new_cap)",
    );
    assert!(
        mint.contains("Capability::new(CapType::Frame, CapRights::ALL, frame_id)")
            && mint.contains("Capability::new(CapType::IoMem, CapRights::ALL, frame_id)"),
        "the pair mints Frame+IoMem sharing one frame_id"
    );
    assert!(
        mint.contains("if let Err(err) = self.insert_cap_slot(root_cnode_id, dest_slot, new_cap.clone()) {")
            && mint.contains("self.free_retyped_object(new_cap.cap_type, new_cap.object_ref);")
            && mint.contains("return Err(err);"),
        "insert refusal frees the minted object and returns Err (wave47 rollback)"
    );
    for rel in [
        "kernel/src/syscall/mod.rs",
        "kernel/src/loader/mod.rs",
        "kernel/src/component/consumer.rs",
        "init/src/loader.rs",
    ] {
        let src = source_pins::read_anchor(rel);
        assert_eq!(
            count(&src, "Capability::new(CapType::Frame"),
            0,
            "{rel} constructs no Frame cap"
        );
        assert_eq!(
            count(&src, "alloc_frame(FrameObject"),
            0,
            "{rel} allocates no FrameObject"
        );
    }
    // Global textual extra Lane 3's prose omits: the boot self-test
    // builds one dummy Frame cap into a stack-local CNode. It never
    // enters a live cspace (no insert_cap_slot in cap/mod.rs, object
    // ref is the literal 0x1000, the CNode is dropped at fn end), so
    // it cannot name any provisioned page — pinned, not assumed.
    let cap_mod = source_pins::read_anchor("kernel/src/cap/mod.rs");
    assert_eq!(
        count(&cap_mod, "Capability::new(CapType::Frame"),
        1,
        "cap/mod.rs self-test dummy"
    );
    let test_cnode = window(&cap_mod, "fn test_cnode() {", "fn test_rights() {");
    assert!(
        test_cnode.contains("CNode::new(4, 0, 0)")
            && test_cnode.contains("Capability::new(CapType::Frame, CapRights::RW, 0x1000)"),
        "self-test dummy: local CNode, literal object ref"
    );
    assert!(
        !cap_mod.contains("insert_cap_slot") && !cap_mod.contains("alloc_frame"),
        "cap/mod.rs never installs caps into a live space"
    );
}

// ---------------------------------------------------------------------
// (4) push_recv census recount: 3 arch sites; site B (REPLY_RECV
//     Err arm) guard-table spot-check — drops precede the push
// ---------------------------------------------------------------------

#[test]
fn lane8_wave24_push_recv_census_and_site_b_pin() {
    let arch = source_pins::read_anchor("kernel/src/arch/x86_64/syscall.rs");
    let body_at = arch.find("fn try_fastpath_lookup").expect("fastpath def");
    let body = &arch[body_at..];
    assert_eq!(
        count(body, "ep.push_recv("),
        3,
        "arch push_recv census stays 3"
    );
    assert_eq!(
        count(body, "ep.push_recv(receiver_idx);"),
        1,
        "site A pushes receiver"
    );
    assert_eq!(
        count(body, "ep.push_recv(current_idx);"),
        2,
        "sites B/C push current"
    );

    // Site B: first REPLY_RECV Err arm. From its `Err(_) => {` to the
    // first `ep.push_recv(current_idx);`, both guards drop (in client,
    // current order) and nothing touches the entry borrows after the
    // drops.
    let err_b = find_after(
        body,
        body.find("frame.rax == 34").expect("REPLY_RECV arm"),
        "Err(_) => {",
    );
    let push_b = find_after(body, err_b, "ep.push_recv(current_idx);");
    let arm_b = &body[err_b..push_b];
    let drop_client = arm_b
        .find("drop(client_lock);")
        .expect("site B client drop");
    let drop_current = arm_b
        .find("drop(current_thread_lock);")
        .expect("site B current drop");
    assert!(
        drop_client < drop_current,
        "site B drops client before current"
    );
    let after_drops = &arm_b[drop_current + "drop(current_thread_lock);".len()..];
    for tok in ["current_entry", "client_entry", "receiver"] {
        assert!(
            !after_drops.contains(tok),
            "site B touches no entry borrow after the drops: {tok} in {after_drops:?}"
        );
    }
    // Endpoint side unchanged: one definition, one internal requeue.
    let ep = source_pins::read_anchor("kernel/src/ipc/endpoint.rs");
    assert_eq!(
        count(&ep, "pub fn push_recv("),
        1,
        "single push_recv definition"
    );
    assert_eq!(
        count(&ep, "self.push_recv(receiver_idx);"),
        1,
        "single internal receive() requeue"
    );
}
