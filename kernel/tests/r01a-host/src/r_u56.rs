//! U56 integration witnesses. Actual controller, packet and overlay bodies run in check-u56-host.py.
#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    #[test]
    fn mouse_uses_existing_ports_and_masks_an_unclaimed_interrupt() {
        let mouse = read_anchor("console/src/mouse.rs");
        assert!(mouse.contains("original & !0x22"));
        assert!(mouse.contains("response(io, true)? != 0"));
        assert!(mouse.contains("const WAIT_BOUND: usize = 16_384"));
        assert!(!mouse.contains("interrupt_bind"));
        let main = read_anchor("console/src/main.rs");
        assert!(main.contains("mouse::initialize(&mut Ports)"));
        assert!(main.contains("packet=3 polled irq12=disabled"));
        assert!(main.contains("fn data(&mut self) -> u8 {\n            inb(0x60)"));
    }

    #[test]
    fn click_and_key_intent_share_packet_admission_and_catalog_hit_regions() {
        let main = read_anchor("console/src/main.rs");
        assert!(main.contains("deliver_action(number, false)"));
        assert!(main.contains("deliver_action(action, true)"));
        assert!(main.contains("actions::hit_test(update.x, update.y)"));
        assert!(
            main.find("status & 0x20 != 0").unwrap() < main.find("KEYBOARD)).feed(raw)").unwrap()
        );
        let actions = read_anchor("console/src/actions.rs");
        // U80: input and painting share the provider-published visible identity order.
        let compact = |s: String| s.split_whitespace().collect::<String>();
        assert!(compact(actions.clone()).contains("desktop_style::dock_hit(crate::desktop_style::published(),x,y)"));
        let style = compact(read_anchor("console/src/desktop_style.rs"));
        for token in ["NATIVE.dock(count)", "NATIVE.dock_slot", "NATIVE.dock_padding",
            "INPUT_DOCK.store(pack(ids),Ordering::Release)", "INPUT_DOCK.load(Ordering::Acquire)"] {
            assert!(style.contains(token), "{token}");
        }
        assert!(compact(read_anchor("console/src/graphics.rs")).contains("desktop_style::publish(desktop.theme().dock_order)"));
        assert!(compact(read_anchor("console/src/components.rs")).contains("desktop_style::dock_actions(theme).enumerate()"));
        assert!(actions.contains("Effect::CycleTheme"));
    }

    #[test]
    fn provider_erases_the_overlay_before_mutation_and_restores_it_before_ipc() {
        let main = read_anchor("console/src/main.rs");
        // U60: both direct output and later composition have their own overlay
        // erase/restore pair; the acknowledged request is outside the paint leg.
        assert!(main.contains("graphics::begin_frame();"));
        assert!(main.contains("graphics::finish_frame();"));
        let cycle = read_anchor("console/src/provider.rs");
        let begin = cycle.find("service.begin();").unwrap();
        let dispatch = cycle.find("service.serve(request, out)").unwrap();
        let finish = cycle.find("service.finish();").unwrap();
        let reply = cycle.find("door.reply(reply)").unwrap();
        let paint = cycle.find("service.paint(request)").unwrap();
        let paint_begin = cycle[..paint].rfind("service.begin();").unwrap();
        let paint_finish = paint + cycle[paint..].find("service.finish();").unwrap();
        let receive = paint + cycle[paint..].find("door.receive(out)").unwrap();
        assert!(begin < dispatch && dispatch < finish && finish < reply);
        assert!(
            reply < paint_begin
                && paint_begin < paint
                && paint < paint_finish
                && paint_finish < receive
        );
        let pointer = read_anchor("console/src/pointer.rs");
        assert!(pointer.contains("surface.read_pixel("));
        assert!(pointer.contains("self.saved[y * SIZE.0 + x]"));
        let observer = read_anchor("tools/run-u56-tcg.py");
        for token in [
            "\"type\": \"rel\"",
            "\"type\": \"btn\"",
            "frame.getpixel",
            "desktop-mouse-live-output",
            "held_button_no_repeat",
        ] {
            assert!(observer.contains(token), "{token}");
        }
    }

    #[test]
    fn one_end_record_links_mouse_controls_and_native_evidence() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(
            ledger
                .lines()
                .filter(|line| line.starts_with("| U56 |"))
                .count(),
            1
        );
        assert!(
            ledger
                .lines()
                .skip_while(|line| !line.starts_with("| U56 |"))
                .skip(1)
                .all(|line| line.trim().is_empty() || crate::successor_admits(line.trim()))
        );
        assert!(read_anchor("docs/README.md").contains("U56_NATIVE_POINTER.md"));
        let sidecar = read_anchor("kernel/logs/solo-integration/u56.cmd.txt");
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
