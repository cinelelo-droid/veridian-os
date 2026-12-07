//! SEC02-NARROW-1 step 1 pins: init claims Display for the console;
//! the kernel claim gate stays SystemManager-only.

const PAYLOAD_CONSOLE: &str = "../../../bootcheck/src/payload_console.rs";
const GAUNTLET: &str = "../../../bootcheck/src/gauntlet.rs";
const SPACE_RS: &str = "../../../kernel/src/cap/space.rs";

// SEC02-NARROW-1 step 1a: the production page-count derivation, compiled
// from the very file the console payload links (path is relative to src/).
#[path = "../../../../bootcheck/src/fb_geometry.rs"]
mod fb_geometry;

fn read_at(manifest_relative: &str) -> String {
    std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(manifest_relative),
    )
    .unwrap_or_else(|_| panic!("read {manifest_relative}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sec02_step1_init_claim_before_console_start() {
        let space = read_at(SPACE_RS);
        assert!(
            !space.contains("display_self_claim"),
            "kernel must not carry a display self-claim exception"
        );
        assert!(
            space.contains("claim caller root lacks the SystemManager profile"),
            "SystemManager-only device_claim gate string missing"
        );

        let gauntlet = read_at(GAUNTLET);
        let claim = gauntlet
            .find("device_claim_target(DEVICE_NS_PLATFORM as u64, 1)")
            .expect("gauntlet Display device_claim");
        let claim_block = gauntlet[claim..claim + 800].replace("\r\n", "\n");
        assert!(
            claim_block.contains("CPTR_CON_CSPACE_ROOT"),
            "Display claim must target the console root CNode"
        );
        assert!(
            claim_block.contains("CPTR_CON_CSPACE_ROOT,\n                22,"),
            "Display claim must use base slot 22 in the console cspace"
        );
        assert!(
            claim_block.contains("CLAIM_ACCESS_EXCLUSIVE as u64"),
            "Display claim must request exclusive access"
        );
        assert!(
            claim_block.contains("CLAIM_ACCESS_EXCLUSIVE as u64,\n                464,"),
            "Display claim anchor must live at init-root slot 464"
        );
        let claim_warn = gauntlet
            .find("framebuffer claim for console failed")
            .expect("failed init-side claim must be visible on serial");
        let console_start = gauntlet
            .find("tcb_start(CPTR_CON_TCB)")
            .expect("console thread start");
        assert!(
            claim < console_start && claim_warn < console_start,
            "init Display claim block must finish before the console thread starts"
        );

        let payload = read_at(PAYLOAD_CONSOLE);
        assert!(
            !payload.contains("SYS_DEVICE_CLAIM"),
            "console payload must not syscall device_claim without SystemManager"
        );
        assert!(
            !payload.contains("console_srv_claim_display_before_retype"),
            "console payload must not run a payload-side claim on the retype path"
        );
    }

    #[test]
    fn sec02_step1a_page_count_is_geometry_derived() {
        // Functional check of the same pure function the payload links.
        assert_eq!(fb_geometry::framebuffer_pages(1280, 800, 1280), Some(1000));
        assert_eq!(fb_geometry::framebuffer_pages(512, 1024, 512), Some(512));
        assert_eq!(fb_geometry::framebuffer_pages(0, 800, 1280), None);
        assert_eq!(fb_geometry::framebuffer_pages(1280, 800, 0), None);
        assert_eq!(fb_geometry::framebuffer_pages(1280, 800, 1279), None);
        // The draw clamp: the canonical 2 MiB carve maps 409 of 800 rows.
        assert_eq!(fb_geometry::drawable_rows(800, 1280, 512), 409);
        assert_eq!(fb_geometry::drawable_rows(800, 1280, 1000), 800);
        assert_eq!(fb_geometry::drawable_rows(800, 1280, 0), 0);
    }

    #[test]
    fn sec02_step1a_payload_has_no_blind_count_and_no_busy_spin() {
        let payload = read_at(PAYLOAD_CONSOLE);
        assert!(
            !payload.contains("let fb_pages = 1000usize;"),
            "blind 1000-page retype must be gone"
        );
        assert!(
            payload.contains("framebuffer_pages(width as u32, height as u32, stride as u32)"),
            "page count must come from the geometry derivation"
        );
        // F2: the marker states only the observed admission.
        assert!(
            payload.contains("[console-srv] slot-21 retype 0 admitted"),
            "observed retype-0 marker missing"
        );
        assert!(
            !payload.contains("Display verified"),
            "marker must not assert Display ownership the console cannot check"
        );
        assert!(
            payload.contains("console_stop(1)") && payload.contains("console_stop(2)"),
            "zero-mapped retype/map failure must take the typed stop"
        );
        assert!(
            !payload.contains("loop {\n                console_srv_yield_now();"),
            "the old busy-spin failure path must be gone"
        );
    }

    /// F1: a refusal with pages already mapped must break into the draw loop
    /// (clamped), not exit the domain. Source-text pin only: the payload is
    /// bare-metal code and cannot execute host-side.
    #[test]
    fn sec02_step1a_refusal_keeps_the_mapped_prefix() {
        let payload = read_at(PAYLOAD_CONSOLE);
        for (needle, stop) in [
            ("con_print!(CON_ERR_RETYPE)", "console_stop(1)"),
            ("con_print!(CON_ERR_MAP)", "console_stop(2)"),
        ] {
            let at = payload.find(needle).unwrap_or_else(|| panic!("{needle} missing"));
            let end = (at + 900).min(payload.len());
            let block = &payload[at..end];
            assert!(
                block.contains("if page_idx == 0"),
                "{needle} arm must gate the stop on zero mapped pages"
            );
            assert!(
                block.contains("-- drawing the mapped prefix") || block.contains("CON_DRAW_PREFIX"),
                "{needle} arm must report the mapped-prefix draw"
            );
            assert!(block.contains("break;"), "{needle} arm must break, not exit");
            let stop_at = block.find(stop).expect("stop call");
            let break_at = block.find("break;").expect("break");
            assert!(break_at > stop_at, "{needle}: stop must precede break (zero-page arm)");
        }
        assert!(
            payload.contains("drawable_rows(height as u32, stride as u32, page_idx)"),
            "draw region must be clamped to the mapped prefix"
        );
    }
}