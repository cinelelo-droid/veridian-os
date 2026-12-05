//! Source-order pin: the console claims Display before framebuffer retypes.

const PAYLOAD_CONSOLE: &str = "../../../bootcheck/src/payload_console.rs";

fn read_payload_console() -> String {
    std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(PAYLOAD_CONSOLE),
    )
    .expect("bootcheck/src/payload_console.rs")
}

fn console_server_main_body(src: &str) -> &str {
    let start = src
        .find("fn console_server_main() -> !")
        .expect("console_server_main");
    let tail = &src[start..];
    let end = tail
        .find("\n#[inline(never)]\n#[unsafe(no_mangle)]\n#[unsafe(link_section = \".console_srv.text\")]\nextern \"C\" fn console_server_entry")
        .expect("console_server_entry follows console_server_main");
    &tail[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_claim_precedes_framebuffer_retype() {
        let src = read_payload_console();
        let body = console_server_main_body(&src);

        assert!(
            src.contains("fn console_srv_claim_display_before_retype"),
            "missing Display claim helper"
        );
        assert!(
            src.contains("SYS_DEVICE_CLAIM"),
            "missing SYS_DEVICE_CLAIM syscall site"
        );
        assert!(
            src.contains("DISPLAY_DEVICE_CLAIM_TARGET"),
            "missing packed Display target"
        );

        let claim_call = body
            .find("console_srv_claim_display_before_retype()")
            .expect("claim call in console_server_main");
        let retype_loop = body
            .find("SYS_RETYPE")
            .expect("framebuffer retype loop in console_server_main");
        assert!(
            claim_call < retype_loop,
            "Display claim must run before the first SYS_RETYPE (claim @ {claim_call}, retype @ {retype_loop})"
        );

        assert!(
            src.contains("CON_ERR_DISPLAY_CLAIM"),
            "refused claim must print a hard error line"
        );
        let fail_fn = src
            .split("fn console_srv_display_claim_failed()")
            .nth(1)
            .and_then(|tail| tail.split("fn ").next())
            .expect("console_srv_display_claim_failed body");
        assert!(fail_fn.contains("loop {}"), "refused claim must halt");
        assert!(
            !fail_fn.contains("yield"),
            "refused claim must not yield-spin"
        );
    }
}