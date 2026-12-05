//! SEC02-NARROW-1 step 1 pins: init claims Display for the console;
//! the kernel claim gate stays SystemManager-only.

const PAYLOAD_CONSOLE: &str = "../../../bootcheck/src/payload_console.rs";
const GAUNTLET: &str = "../../../bootcheck/src/gauntlet.rs";
const SPACE_RS: &str = "../../../kernel/src/cap/space.rs";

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
        let claim_target = gauntlet
            .find("CPTR_CON_CSPACE_ROOT,")
            .expect("claim into console cspace");
        assert!(
            gauntlet[claim..claim + 800].contains("CPTR_CON_CSPACE_ROOT"),
            "Display claim must target the console root CNode"
        );
        assert!(
            gauntlet.contains("framebuffer claim for console failed"),
            "failed init-side claim must be visible on serial"
        );
        let console_start = gauntlet
            .find("tcb_start(CPTR_CON_TCB)")
            .expect("console thread start");
        assert!(
            claim < console_start && claim_target < console_start,
            "init must claim Display before the console thread starts"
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
}