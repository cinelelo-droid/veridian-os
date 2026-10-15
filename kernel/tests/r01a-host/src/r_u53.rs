//! U53 integration witnesses; executable production-body tests: check-u53-host.py.
#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    #[test]
    fn metadata_addition_preserves_the_original_boot_and_syscall_wire() {
        let source = read_anchor("shared/src/boot_info.rs");
        assert!(source.contains("pub struct DisplayBootInfo"));
        assert!(source.contains("pub const DISPLAY_BOOT_INFO_VERSION: u32 = 1;"));
        let adr = read_anchor("docs/ring0/decisions/ADR-0023-GRAPHICAL-CONSOLE-HANDOFF.md");
        for token in ["56-byte", "SYS_VSPACE_MAP_FRAME", "2MiB", "ring3", "IRQ1"] {
            assert!(adr.contains(token), "{token}");
        }
        assert!(read_anchor("docs/ring0/ABI-FREEZE-1.0.md").contains("ADR-0023"));
    }

    #[test]
    fn kernel_only_publishes_initialized_readonly_display_metadata() {
        let source = read_anchor("kernel/src/loader/display_info.rs");
        assert!(source.contains("core::ptr::write_bytes"));
        assert!(source.contains("DisplayBootInfo::absent()"));
        assert!(source.contains("PageFlags::PRESENT | PageFlags::USER | PageFlags::NO_EXECUTE"));
        assert!(!source.contains("PageFlags::WRITABLE"));
        assert!(!source.contains("asm!"));
        let loader = read_anchor("kernel/src/loader/mod.rs");
        assert!(loader.contains("display_info::publish"));
    }

    #[test]
    fn claim_and_geometry_precede_exact_graphics_delegation() {
        let source = read_anchor("init/src/console_graphics.rs");
        let backing = source.find("if backing_admitted(&original)").unwrap();
        let claim = source.find("libveridian::syscalls::device_claim(").unwrap();
        let mint = source.find("if cnode_mint(").unwrap();
        assert!(backing < claim && claim < mint);
        assert!(source.contains("rec.mmio[0].len == 4096"));
        assert!(source.contains("check_window("));
        assert!(source.contains("generation != 0 && generation <= u64::from(u32::MAX)"));
        assert!(source.contains("frame_unmap(INFO_FRAME)"));
        let loader = read_anchor("init/src/loader.rs");
        assert!(loader.contains("console_graphics::provision"));
        assert!(loader.contains("console_graphics::INFO_FRAME"));
    }

    #[test]
    fn renderer_and_physical_input_are_owned_by_existing_console_workers() {
        let source = read_anchor("console/src/main.rs");
        assert!(source.contains("graphics::initialize(DOMAIN_SERVICE_PROVIDER_TCB_SLOT)"));
        assert!(source.contains("KEYBOARD_READY.load(Ordering::Acquire)"));
        assert!(
            source.contains("INPUT_DRAIN.compare_exchange")
                || source.contains("INPUT_DRAIN\n        .compare_exchange")
        );
        assert!(source.contains("rx_push_batch(bytes)"));
        assert!(source.contains("graphics::echo(byte, TOOLBAR_ACTION.load(Ordering::Acquire))"));
        assert!(source.contains("GRAPHICAL_USER_SESSION.store(true, Ordering::Release)"));
        let backend = read_anchor("console/src/graphics.rs");
        assert!(backend.contains("vspace_map_frame_into("));
        assert!(backend.contains("CAP_TYPE_IOMEM"));
        assert!(backend.contains("prior mode restored"));
        // U55 re-aim: the shared action catalog now owns the command packets.
        let keys = read_anchor("console/src/actions.rs");
        // U57: Files is a typed graphical intent over the native SDK.
        assert!(keys.contains("effect: Effect::Files"));
        assert!(keys.contains("Effect::Open(App::Processes)"));
    }

    #[test]
    fn native_observer_requires_pixels_key_events_and_real_service_results() {
        let source = read_anchor("tools/run-u53-tcg.py");
        for token in [
            "input-send-event",
            "screendump",
            "frame.getpixel",
            "visible_terminal",
            "required_visible_text",
            "run stat blk:hello.txt",
            "run cat blk:hello.txt",
            "run bye 7",
            "backspace",
            "SHOULD-NOT-RUN",
            "terminal_clear_and_prompt_redraw",
        ] {
            assert!(source.contains(token), "{token}");
        }
        assert!(source.contains("response = bytes(session.data[last_echo + 1:at])"));
        assert!(source.contains("native exit status absent"));
        assert!(read_anchor("tools/check-u53-host.py").contains("rx_push_batch"));
    }

    #[test]
    fn one_end_record_links_the_native_user_instructions_and_gate_record() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(
            ledger
                .lines()
                .filter(|line| line.starts_with("| U53 |"))
                .count(),
            1
        );
        assert!(
            ledger
                .lines()
                .skip_while(|line| !line.starts_with("| U53 |"))
                .skip(1)
                .all(|line| line.trim().is_empty() || crate::successor_admits(line.trim()))
        );
        assert!(read_anchor("docs/README.md").contains("tracku/U53_GRAPHICAL_CONSOLE.md"));
        assert!(read_anchor("docs/QUICKSTART.md").contains("--interactive --show-display"));
        let sidecar = read_anchor("kernel/logs/solo-integration/u53.cmd.txt");
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "COMMITS:",
            "SCOPE:",
            "GATES:",
            "never_touched:",
        ] {
            assert!(sidecar.contains(field), "{field}");
        }
    }
}
