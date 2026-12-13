//! Lane 8 Wave-25 (fresh verification of integrated tip "8d7163eff"):
//! adversarial pins for four items. (1) destroy_cspace mapped-frame
//! refusal (Lane 3 prod24): provenance of the containment test
//! (partial-overlap miss is mirror-demonstrated but retype-unreachable,
//! LOW), IoMem candidate handling (never freed, safe), lock scope
//! across check..free (CAP_SPACE held; mapping adders take the same
//! lock, PASS), over-broad refusal when the object stays referenced
//! elsewhere (LOW-MED liveness), stale/sparse frame-id indexing
//! (consistent, PASS). (2) Submit sanitize census (Lane 1 shell23):
//! echo payload and Unknown loop use shell_write_display_byte; the
//! ls/cat emit closures still call raw shell_write_char but are fed
//! only literals today (empty path arg), so no stored-line bytes emit
//! raw on the submit path; the latent risk is recorded. (3) name_len
//! writer census recount (Lane 2 vfs23): independent crate-wide grep,
//! MockFsNode production writers stay 5, all other stores are test
//! only or belong to a different struct. (4) boot_params spot-check:
//! e820 count offset, cmdline_size, and initramfs max independently
//! recomputed from the builders (Lane 4 linuxboot24). Test-only: no
//! production code changed. QEMU absent: TESTED only.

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
// (1a) Lock scope: CAP_SPACE is held from destroy entry through the
//      mapped-frame refusal into Phase 3 frees, and both mapping
//      doors record mappings only under the same lock, so no mapping
//      can appear between candidate harvest and free.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave25_destroy_lock_scope_pin() {
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    let destroy = window(&space, "pub fn destroy_cspace(", "impl CapabilitySpace {");
    assert_eq!(
        count(destroy, "CAP_SPACE.lock()"),
        1,
        "destroy takes CAP_SPACE exactly once, at entry"
    );
    let lock_at = destroy.find("CAP_SPACE.lock()").expect("entry lock");
    assert!(
        lock_at < 200,
        "lock is the first statement of destroy_cspace"
    );
    assert!(
        !destroy.contains("drop(space)") && !destroy.contains("drop(cap_space)"),
        "the CAP_SPACE guard is never dropped inside destroy"
    );
    // Refusal sits BEFORE Phase 2 slot clearing (wave-26 proc25
    // pre-collect preflight) and before Phase 3 frees, all under
    // the entry guard. CDT is taken once (Phase 2); mapping
    // adders never take CDT.
    let phase2_at = destroy.find("Phase 2:").expect("phase 2 marker");
    let refusal_at = destroy
        .find("frame still mapped (unmap before cspace destroy)")
        .expect("mapped refusal");
    let phase3_at = destroy.find("Phase 3:").expect("phase 3 marker");
    assert!(
        refusal_at < phase2_at && refusal_at < phase3_at,
        "mapped refusal must sit before slot harvest and frees (wave-26 preflight)"
    );
    assert_eq!(count(destroy, "CDT.lock()"), 1, "CDT taken once in Phase 2");
    // The only mapping recorders run under CAP_SPACE via with_frame_mut.
    let helper_at = space.find("pub fn with_frame_mut").expect("with_frame_mut");
    let helper = &space[helper_at..helper_at + 400];
    assert!(
        helper.contains("CAP_SPACE.lock()") && helper.contains("space.frame_mut(frame_id)"),
        "with_frame_mut must hold CAP_SPACE while mutating the frame"
    );
    let arm = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    assert_eq!(
        count(&arm, "add_mapping("),
        2,
        "exactly two add_mapping call sites in syscall/mod.rs"
    );
    let map1 = window(&arm, "SYS_FRAME_MAP => {", "SYS_FRAME_UNMAP => {");
    assert!(map1.contains("with_frame_mut(frame_cap.object_ref"), "door 1 under with_frame_mut");
    let map2_at = arm.find("SYS_VSPACE_MAP_FRAME => {").expect("door 2");
    let map2 = &arm[map2_at..(map2_at + 14000).min(arm.len())];
    assert!(map2.contains("add_mapping(target_vspace, user_vaddr, map_flags, caller_root)"), "door 2 records under its with_frame_mut");
}

// ---------------------------------------------------------------------
// (1b) Partial overlap, FLIPPED wave-27 proc26: the production
//      predicate is now saturating overlap-form (wave-29 proc28:
//      phys < base.saturating_add(len) &&
//      base < phys.saturating_add(flen)), so head/tail-straddling mapped frames
//      are detected. Reachability was already blocked by retype
//      (child extent provably inside parent, parents disjoint);
//      the change is defense in depth with contained/disjoint
//      verdicts unchanged.
// ---------------------------------------------------------------------

fn prod_overlap_mirror(frame_phys: u64, frame_len: u64, base: u64, len: u64, mapped: bool) -> bool {
    // Textually bound to untyped_has_mapped_frame by the pin below.
    frame_phys < base.saturating_add(len)
        && base < frame_phys.saturating_add(frame_len)
        && mapped
}

#[test]
fn lane8_wave25_partial_overlap_now_detected_pin() {
    let (base, len) = (0x10_0000u64, 0x10_0000u64); // [1MiB, 2MiB)
    assert!(prod_overlap_mirror(0x18_0000, 0x1000, base, len, true), "contained mapped frame is caught");
    assert!(prod_overlap_mirror(0x1F_F800, 0x1000, base, len, true), "tail-straddling mapped frame detected (wave-27 overlap form)");
    assert!(prod_overlap_mirror(0x0F_F800, 0x1000, base, len, true), "head-straddling mapped frame detected (wave-27 overlap form)");
    assert!(!prod_overlap_mirror(0x20_0000, 0x1000, base, len, true), "adjacent-after frame correctly ignored");
    assert!(!prod_overlap_mirror(0x18_0000, 0x1000, base, len, false), "unmapped contained frame correctly ignored");
    // Production expression binding: overlap form present (wave-27),
    // strict-containment form absent.
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    let helper = window(&space, "fn untyped_has_mapped_frame(", "fn frame_has_live_mappings(");
    assert!(helper.contains("phys < base.saturating_add(len)")
        && helper.contains("base < phys.saturating_add(flen)"),
        "production overlap expression (wave-29 saturating)");
    assert!(!helper.contains("phys >= base"), "no strict-containment predicate remains");
    // Why reachable shapes cannot straddle: retype places the child
    // at base + aligned watermark and refuses end past parent size.
    let untyped = source_pins::read_anchor("kernel/src/cap/untyped.rs");
    let retype = window(&untyped, "pub fn retype(", "pub fn reset(");
    assert!(retype.contains("end > self.size()") && retype.contains("self.base.as_u64() + aligned_watermark"), "retype containment guarantee");
}

// ---------------------------------------------------------------------
// (1c) IoMem: a mapped IoMem frame inside a candidate device untyped
//      is caught by the all-frames scan (correct: the range free
//      would PMM-free it), while an IoMem-only candidate is never
//      freed at all (match falls through, no slot clear), so the
//      missing IoMem arm in the refusal cannot bypass a free.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave25_iomem_candidate_handling_pin() {
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    assert!(space.contains("IoMem can only be retyped from non-RAM memory"), "IoMem refused in usable RAM");
    assert!(space.contains("normal kernel objects can only be retyped from RAM memory"), "Frame refused outside RAM");
    let destroy = window(&space, "pub fn destroy_cspace(", "impl CapabilitySpace {");
    assert_eq!(count(destroy, "CapType::IoMem"), 0, "destroy never names IoMem: no free, no refusal needed");
    assert!(destroy.contains("CapType::Frame => space.frame_has_live_mappings(*obj_id)"), "Frame candidate checked by id");
    assert!(destroy.contains("_ => false,"), "all other candidate types skip the mapped check");
    // The untyped scan iterates every frame object regardless of the
    // cap type that minted it, so contained IoMem frames count.
    let helper = window(&space, "fn untyped_has_mapped_frame(", "fn frame_has_live_mappings(");
    assert!(helper.contains("self.frames.iter().flatten().any("), "scan covers all frame objects");
    // VSPACE_MAP_FRAME is the IoMem mapping door (MMIO requires IoMem).
    let arm = source_pins::read_anchor("kernel/src/syscall/mod.rs");
    assert!(arm.contains("frame_map_classification_refusal("), "MMIO mapping door uses classification helper");
    assert!(space.contains("MMIO page must be mapped with IoMem cap"), "MMIO mapping door requires IoMem cap");
}

// ---------------------------------------------------------------------
// (1d) Over-broad refusal: the mapped check never consults
//      object_referenced, while both free arms skip still-referenced
//      objects. A mapped frame (or untyped range) still referenced
//      from another cspace therefore refuses a destroy that would
//      have freed nothing. Wave-26 proc25 moved the refusal to a
//      read-only pre-collect preflight BEFORE Phase 2 clearing, so
//      slots now survive a refusal intact (recoverability fixed);
//      the over-breadth itself remains LOW-MED liveness only.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave25_mapped_refusal_overbroad_pin() {
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    let destroy = window(&space, "pub fn destroy_cspace(", "impl CapabilitySpace {");
    let check_at = destroy.find("let mapped_frame =").expect("mapped check");
    let refusal_at = destroy.find("frame still mapped").expect("refusal");
    let check_window = &destroy[check_at..refusal_at];
    assert!(
        !check_window.contains("object_referenced"),
        "mapped refusal must not consult remaining references (over-broad)"
    );
    // Free eligibility is reference-gated, in both arms.
    assert!(
        count(destroy, "if space.object_referenced(cap_type, obj_id) {") >= 2,
        "both free arms skip still-referenced objects"
    );
    // Wave-26 proc25: the refusal now precedes slot clearing
    // (read-only pre-collect preflight), so a refused destroy
    // leaves every slot intact and the owner can unmap + retry.
    let clear_at = destroy.find("cnode.remove(i)").expect("phase 2 clear");
    assert!(check_at < clear_at, "mapped refusal precedes slot clearing (wave-26 preflight)");
}

// ---------------------------------------------------------------------
// (1e) Stale/sparse ids: frames live in a fixed array addressed by
//      1-based first-fit ids, exactly like get_object. Holes read as
//      absent (false / skip-free), and destroy candidates exclude id
//      0, so the unchecked (id - 1) subtraction cannot underflow on
//      any destroy-reachable path.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave25_frame_id_indexing_pin() {
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    assert!(space.contains("frames: [Option<FrameObject>; MAX_REGISTRY_FRAMES]"), "fixed frame array");
    assert!(space.contains("return Ok((i + 1) as u64); // 1-based object IDs"), "first-fit 1-based ids");
    let getobj = window(&space, "fn get_object<T>", "fn get_object_mut<T>");
    assert!(getobj.contains("if id == 0") && getobj.contains("table.get((id - 1) as usize)"), "canonical 1-based lookup with zero guard");
    let helper = window(&space, "fn frame_has_live_mappings(", "fn object_referenced(");
    assert!(helper.contains(".get((frame_id - 1) as usize)"), "frame helper uses the same 1-based indexing");
    assert!(helper.contains(".unwrap_or(false)"), "sparse hole or stale id reads as unmapped");
    let destroy = window(&space, "pub fn destroy_cspace(", "impl CapabilitySpace {");
    assert!(destroy.contains("if cap.object_ref != 0 && !candidates.contains(&(cap.cap_type, cap.object_ref)) {"), "candidates exclude id 0 and dedupe aliases before the helper runs (wave-31 proc30)");
    // Free arm tolerates a missing extent the same way.
    assert!(destroy.contains(".get((obj_id - 1) as usize)"), "free arm extent lookup is bounds-checked");
}

// ---------------------------------------------------------------------
// (2) Submit sanitize census: every shell_write_char caller in the
//     submit paths of execute_command. Echo payload and Unknown line
//     go through shell_write_display_byte. The ls/cat emit closures
//     still emit raw chunk bytes, but their only guest callers are
//     write_conditional (literal cmd) and write_error with an empty
//     path argument, so no stored-line byte reaches them today.
//     write_ls_entry and run_cat (verbatim name/file bytes) are not
//     wired into the guest submit path; wiring them through the raw
//     closure unchanged is the recorded latent risk (LOW).
// ---------------------------------------------------------------------

#[test]
fn lane8_wave25_submit_raw_emit_census_pin() {
    let src = source_pins::read_anchor("init/src/main.rs");
    let exec_at = src.find("fn execute_command(").expect("execute_command");
    let exec = &src[exec_at..];
    assert_eq!(
        count(&exec[..exec.find("fn shell_main()").expect("shell_main")], "shell_write_display_byte(shell_shmem, unsafe { asm_read_u8(p) });"),
        2,
        "echo payload + Unknown loop are the two sanitized submit echoes"
    );
    assert_eq!(
        count(&exec, "shell_write_char(shell_shmem, chunk[i]);"),
        2,
        "ls/cat emit closures are the only raw chunk emitters in execute_command"
    );
    // Guest callers feed the closures literals only.
    assert_eq!(count(&exec, "shell_filecmds::write_conditional(&mut emit, b\"ls\")"), 1);
    assert_eq!(count(&exec, "shell_filecmds::write_conditional(&mut emit, b\"cat\")"), 1);
    // Wave-30 flip: error path arg is the shown token (second
    // space-split token), rendered sanitized by write_error.
    assert_eq!(count(&exec, "shell_filecmds::write_error(&mut emit, b\"ls\", shown, e)"), 1, "ls error path arg is the shown token (wave-30)");
    assert_eq!(count(&exec, "shell_filecmds::write_error(&mut emit, b\"cat\", shown, e)"), 1, "cat error path arg is the shown token (wave-30)");
    assert_eq!(count(&exec, "let shown: &[u8] = {"), 2, "shown token extracted in ls and cat branches");
    // Wave-26: write_error path emission is sanitized via
    // emit_display; no verbatim path embed remains in the writers.
    let fc = source_pins::read_anchor("init/src/shell_filecmds.rs");
    assert_eq!(count(&fc, "emit(path);"), 0, "write_error no longer embeds path verbatim (wave-26 emit_display)");
    assert_eq!(count(&fc, "pub fn write_ls_entry("), 1);
    assert_eq!(count(&fc, "pub fn run_cat<"), 1);
    assert!(
        !exec.contains("run_ls(") && !exec.contains("run_cat(") && !exec.contains("write_ls_entry("),
        "verbatim name/file writers are not wired into guest submit"
    );
    // Display helper shape: printable passes, else question mark.
    let disp = window(&src, "fn shell_write_display_byte(", "fn execute_command(");
    assert!(
        disp.contains("if c >= 0x20 && c <= 0x7E {") && disp.contains("shell_write_char(shell_shmem, b'?');"),
        "display byte gate shape"
    );
}

#[test]
fn lane8_wave25_submit_help_texts_clean_pin() {
    let src = source_pins::read_anchor("init/src/main.rs");
    let help = window(&src, "raw_eq(cmd_ptr, cmd_len, &raw const *b\"help\"", "raw_starts_with(cmd_ptr, cmd_len, &raw const *b\"echo \"");
    assert_eq!(count(&help, "shell_write_str("), 8, "help arm writes eight literal blocks");
    assert!(
        !help.contains("asm_read_u8") && !help.contains("chunk["),
        "help arm reads no stored-line bytes"
    );
    // HELP_LS / HELP_CAT are compile-time literals in shell_filecmds.
    let fc = source_pins::read_anchor("init/src/shell_filecmds.rs");
    for konst in ["HELP_LS", "HELP_CAT"] {
        let at = fc.find(&format!("pub const {konst}")).expect("help const");
        let line = &fc[at..fc[at..].find('\n').expect("line end") + at];
        assert!(line.contains("b\"  "), "help const is a plain byte literal: {konst}");
        assert!(!line.contains("\\x"), "help const holds no hex escapes: {konst}");
    }
}

// ---------------------------------------------------------------------
// (3) name_len writer census, independent recount: MockFsNode stores
//     in production code are exactly Default(0), make_root(1),
//     make_dir(len), make_file(len), rename(new len) = 5 writers.
//     Every other ".name_len =" store in fs_mock.rs is test-only
//     corruption setup, and the three in server.rs sit inside its
//     test module. Stores on VfsDirEntry or the block-transport
//     entry are a different field and out of this census.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave25_name_len_writer_census_pin() {
    let fs = source_pins::read_anchor("crates/veridian-vfs-core/src/fs_mock.rs");
    let test_at = fs.rfind("#[cfg(test)]").expect("test module gate");
    let prod = &fs[..test_at];
    assert_eq!(count(prod, "node.name_len = "), 4, "make_root/make_dir/make_file/rename stores");
    assert_eq!(count(prod, "name_len: 0,"), 1, "Default initialization");
    assert_eq!(count(prod, "node.name_len = name.len() as u16;"), 2, "make_dir + make_file copy-then-len");
    assert_eq!(count(prod, "node.name_len = 1;"), 1, "make_root literal");
    assert_eq!(count(prod, "node.name_len = new_name.len() as u16;"), 1, "rename store");
    // Rename copies the new bytes before storing the new length.
    let rename_at = prod.find("node.name[..new_name.len()].copy_from_slice(new_name);").expect("rename copy");
    let rename_len_at = prod[rename_at..].find("node.name_len = new_name.len() as u16;").expect("rename len") + rename_at;
    assert!(rename_at < rename_len_at, "rename rewrites bytes before the length");
    // Whole-file store count: 4 production + 5 test corruption stores.
    assert_eq!(count(&fs, ".name_len = "), 9, "fs_mock total name_len stores (4 prod + 5 test)");
    // Server-side stores are all inside the test module.
    let srv = source_pins::read_anchor("crates/veridian-vfs-core/src/server.rs");
    let srv_tests = srv.find("mod tests").expect("server test module");
    assert_eq!(count(&srv, ".name_len = "), 3, "server name_len stores");
    assert_eq!(count(&srv[srv_tests..], ".name_len = "), 3, "all server stores are test-only");
    assert_eq!(count(&srv[..srv_tests], ".name_len = "), 0, "no production server store");
}

// ---------------------------------------------------------------------
// (4) boot_params independent recompute of three stamped fields.
//     e820 count: offset parsed from the vmx constant, count derived
//     by counting literal entries in the writer window. cmdline_size:
//     offset constant cross-checked against linux_boot, byte length
//     recomputed from the LINUX_CMDLINE literal text in vmx.rs.
//     initrd max: RAM_END minus the 1-byte-probe initramfs GPA,
//     recomputed with builder arithmetic, then boundary-probed
//     through the real load-GPA builder (max fits, max+1 refuses).
// ---------------------------------------------------------------------

fn parse_hex_const(src: &str, name: &str) -> u64 {
    let at = src.find(name).expect("const anchor");
    let rest = &src[at..];
    let eq = rest.find('=').expect("const equals");
    let tail = &rest[eq + 1..];
    let hex_at = tail.find("0x").expect("hex value");
    let digits: String = tail[hex_at + 2..]
        .chars()
        .take_while(|c| c.is_ascii_hexdigit() || *c == '_')
        .collect();
    u64::from_str_radix(&digits.replace('_', ""), 16).expect("hex parse")
}

fn count_cmdline_literal_bytes(vmx: &str) -> usize {
    let at = vmx.find("const LINUX_CMDLINE: &[u8] =").expect("cmdline const");
    let start = vmx[at..].find("b\"").expect("literal open") + at + 2;
    let mut n = 0usize;
    let mut chars = vmx[start..].chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => break,
            '\\' => {
                chars.next();
                n += 1;
            }
            _ => n += 1,
        }
    }
    n
}

#[test]
fn lane8_wave25_boot_params_recompute_pin() {
    use crate::linux_boot::{
        linux_guest_initramfs_load_gpa, linux_guest_kernel_load_gpa, BzImageHeader,
        BZ_CMDLINE_SIZE_OFF, LINUX_GUEST_RAM_END, MOCK_BZIMAGE,
    };
    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    let lb = source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs");
    // e820 count offset + count.
    assert_eq!(parse_hex_const(&vmx, "BOOT_PARAMS_E820_ENTRIES_OFF"), 0x01e8, "e820 count offset");
    let e820win = window(&vmx, "let e820 = [", "page[BOOT_PARAMS_E820_ENTRIES_OFF] = e820.len() as u8;");
    assert_eq!(count(&e820win, "E820_TYPE_"), 3, "e820 literal carries three entries");
    // cmdline_size offset + length (NUL included).
    assert_eq!(parse_hex_const(&lb, "pub const BZ_CMDLINE_SIZE_OFF"), BZ_CMDLINE_SIZE_OFF as u64);
    assert_eq!(BZ_CMDLINE_SIZE_OFF, 0x0238, "cmdline_size offset value");
    assert_eq!(count_cmdline_literal_bytes(&vmx), 86, "LINUX_CMDLINE byte length incl NUL");
    assert!(lb.contains("write_u32_le(page, BZ_CMDLINE_SIZE_OFF, fields.cmdline_len as u32);"), "populate stamps cmdline_len");
    assert!(vmx.contains("cmdline_len: cmdline.len() as u64,"), "layout derives cmdline_len from the literal");
    // Initrd max boundary through the real builders.
    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock header parses");
    let kernel_gpa = linux_guest_kernel_load_gpa(&header).expect("kernel GPA");
    let probe_gpa = linux_guest_initramfs_load_gpa(&header, kernel_gpa, 1).expect("probe GPA");
    let recomputed_max = LINUX_GUEST_RAM_END - probe_gpa;
    assert_eq!(recomputed_max, 0x400_0000, "mock-shape initrd max is RAM_END minus the probe GPA");
    assert_eq!(
        linux_guest_initramfs_load_gpa(&header, kernel_gpa, recomputed_max),
        Ok(probe_gpa),
        "max initrd fits exactly at RAM end"
    );
    assert!(
        linux_guest_initramfs_load_gpa(&header, kernel_gpa, recomputed_max + 1).is_err(),
        "max+1 initrd refuses"
    );
    assert_eq!(LINUX_GUEST_RAM_END, 128 * 1024 * 1024, "guest RAM end cross-check");
    assert!(
        lb.contains(".map(|initramfs_gpa| LINUX_GUEST_RAM_END.saturating_sub(initramfs_gpa))"),
        "production max derivation matches the recompute shape"
    );
}

