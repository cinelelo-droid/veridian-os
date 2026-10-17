//! U58 integration witnesses. Model/raster/mailbox bodies execute in check-u58-host.py.
#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    #[test]
    fn reader_uses_the_existing_validated_sdk_on_the_existing_worker() {
        let worker = read_anchor("console/src/file_worker.rs");
        assert!(worker.contains("crate::file_read::read(path,"));
        let bridge = read_anchor("console/src/file_read.rs");
        assert!(bridge.contains("userland_rt::services::read_file(path, sink)"));
        assert!(bridge.contains("#[inline(never)]"));
        assert!(worker.contains("capture.append(bytes)"));
        assert!(worker.contains("capture.finish(result)"));
        assert!(worker.contains("Content::Preview(data)"));
        assert!(!worker.contains("tcb_create"));
        let stream = read_anchor("userland_rt/src/streams.rs");
        for token in [
            "D3_VFS_FSTAT",
            "D3_VFS_READ_TAGGED",
            "D3_VFS_NEXT_TAGGED",
            "transport.revoke(ep)",
        ] {
            assert!(stream.contains(token), "{token}");
        }
    }

    #[test]
    fn content_is_bounded_stamped_and_never_injected_as_terminal_input() {
        let reader = read_anchor("console/src/file_preview.rs");
        assert!(reader.contains("pub const CAPACITY: usize = 1024"));
        assert!(reader.contains("pub const READ_MAX: u64 = 64 * 1024"));
        assert!(reader.contains("Err(error) => Data::failed(error)"));
        assert!(!reader.contains("rx_push"));
        let model = read_anchor("console/src/files.rs");
        assert!(model.contains("pub fn complete_preview"));
        assert!(model.contains("token != self.token"));
        assert!(model.contains("self.preview.take()"));
        let exchange = read_anchor("console/src/file_exchange.rs");
        assert!(exchange.contains("pub enum Job"));
        assert!(read_anchor("console/src/exchange.rs").contains("Err(Busy)"));
    }

    #[test]
    fn native_observer_requires_real_contents_and_extended_keyboard_navigation() {
        let observer = read_anchor("tools/run-u58-tcg.py");
        for token in [
            "verify_text",
            "terminal-mono",
            "actual_content_glyphs_verified",
            "reader-binary-page",
            "reader-ram-text",
            "Reader-Retained",
            "tap(\"pgdn\")",
        ] {
            assert!(observer.contains(token), "{token}");
        }
        let keyboard = read_anchor("console/src/keyboard.rs");
        for key in [
            "Navigation::Up",
            "Navigation::Down",
            "Navigation::PageUp",
            "Navigation::PageDown",
        ] {
            assert!(keyboard.contains(key), "{key}");
        }
        assert!(
            read_anchor("console/src/main.rs").contains("desktop_events::Event::Navigate(key)")
        );
    }

    #[test]
    fn one_end_record_links_the_native_reader_and_evidence() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(
            ledger
                .lines()
                .filter(|line| line.starts_with("| U58 |"))
                .count(),
            1
        );
        assert!(
            ledger
                .lines()
                .skip_while(|line| !line.starts_with("| U58 |"))
                .skip(1)
                .all(|line| line.trim().is_empty() || crate::successor_admits(line.trim()))
        );
        assert!(read_anchor("docs/README.md").contains("U58_NATIVE_FILE_READER.md"));
        let sidecar = read_anchor("kernel/logs/solo-integration/u58.cmd.txt");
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
