/// Assemble a complete serial marker before issuing SYS_PRINT. A short
/// destination is left untouched, so callers never print a partial report.
pub(crate) fn format_spawn_report<'a>(
    buffer: &'a mut [u8],
    name: &str,
    result: Result<(), &'static str>,
) -> Result<&'a str, ()> {
    let (status, reason) = match result {
        Ok(()) => (" spawned", ""),
        Err(reason) => (" skipped: ", reason),
    };
    let pieces = ["[INIT] agent ", name, status, reason, "\n"];
    let length = pieces.iter().try_fold(0usize, |length, piece| {
        length.checked_add(piece.len()).ok_or(())
    })?;
    if length > buffer.len() {
        return Err(());
    }
    let mut offset = 0;
    for piece in pieces {
        let end = offset + piece.len();
        buffer[offset..end].copy_from_slice(piece.as_bytes());
        offset = end;
    }
    core::str::from_utf8(&buffer[..length]).map_err(|_| ())
}

#[cfg(test)]
mod tests {
    use super::format_spawn_report;

    #[test]
    fn success_reports_have_one_complete_line_and_preserve_the_tail() {
        for name in [
            "registry",
            "llm_agent",
            "vision_agent",
            "virtio_blk_driver",
            "vfs_server",
            "virtio_net_claimer",
        ] {
            let mut buffer = [0xA5; 128];
            let line = format_spawn_report(&mut buffer, name, Ok(())).unwrap();
            let length = line.len();
            assert_eq!(line, format!("[INIT] agent {name} spawned\n"));
            assert!(buffer[length..].iter().all(|&byte| byte == 0xA5));
        }
    }

    #[test]
    fn failure_keeps_the_reason_and_utf8_intact() {
        let mut buffer = [0; 128];
        assert_eq!(
            format_spawn_report(&mut buffer, "visión", Err("registry lookup timed out")).unwrap(),
            "[INIT] agent visión skipped: registry lookup timed out\n",
        );
    }

    #[test]
    fn every_short_capacity_is_rejected_without_partial_output() {
        let expected = "[INIT] agent llm_agent skipped: insufficient agent-memory pages\n";
        for capacity in 0..expected.len() {
            let mut buffer = [0xA5; 128];
            assert_eq!(
                format_spawn_report(&mut buffer[..capacity], "llm_agent", Err("insufficient agent-memory pages")),
                Err(()),
            );
            assert!(buffer.iter().all(|&byte| byte == 0xA5));
        }
        let mut buffer = [0xA5; 128];
        assert_eq!(
            format_spawn_report(&mut buffer[..expected.len()], "llm_agent", Err("insufficient agent-memory pages")).unwrap(),
            expected,
        );
    }
}
