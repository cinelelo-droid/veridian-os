#[path = "../src/shell_commands.rs"]
mod shell_commands;

use shell_commands::{
    CLEAR_SCROLL_LINES, COMMAND_LIST, INPUT_CAPACITY, INPUT_LIMIT_MESSAGE, InputInsert,
    PMEM_FRAMES_PER_MIB, PMEM_OUTPUT_CAPACITY, architecture, bytes_eq, format_pmem, format_u64,
    format_uname, format_uptime, has_whitespace, help_for, insert_input, parse_command_line,
    snapshot_name_is_safe, thread_state_label, trim_ascii,
};

#[test]
fn command_parser_trims_dispatch_whitespace() {
    let parsed = parse_command_line(b" \t uname \r\n\t");
    assert!(bytes_eq(parsed.name, b"uname"));
    assert!(trim_ascii(parsed.arguments).is_empty());
    assert!(bytes_eq(trim_ascii(b" \tmem\r\n"), b"mem"));
    assert!(parse_command_line(b" \t\r\n").name.is_empty());
}

#[test]
fn echo_payload_preserves_bytes_after_one_separator() {
    let parsed = parse_command_line(b" \techo  hello \t  ");
    assert!(bytes_eq(parsed.name, b"echo"));
    assert_eq!(parsed.arguments, b" hello \t  ");

    let tabbed = parse_command_line(b"echo\tpayload  ");
    assert_eq!(tabbed.arguments, b"payload  ");
    assert!(parse_command_line(b"echo").arguments.is_empty());
    assert!(parse_command_line(b"echo ").arguments.is_empty());
    assert_eq!(parse_command_line(b"echo  ").arguments, b" ");
}

#[test]
fn uname_formatting_is_exact_and_bounded() {
    let mut output = [0u8; 64];
    let length = format_uname(b"0.1.0", b"x86_64", &mut output).unwrap();
    assert_eq!(&output[..length], b"VeridianOS 0.1.0 x86_64\r\n");
    assert!(format_uname(b"0.1.0", b"x86_64", &mut [0u8; 8][..]).is_none());

    #[cfg(target_arch = "x86_64")]
    assert_eq!(architecture(), b"x86_64");
    #[cfg(target_arch = "aarch64")]
    assert_eq!(architecture(), b"aarch64");
    #[cfg(target_arch = "riscv64")]
    assert_eq!(architecture(), b"riscv64");
}

#[test]
fn uptime_formatting_labels_raw_ticks_without_conversion() {
    let mut output = [0u8; 64];
    let length = format_uptime(0, &mut output).unwrap();
    assert_eq!(
        &output[..length],
        b"Uptime: 0 ticks (frequency unavailable)\r\n"
    );

    let length = format_uptime(123, &mut output).unwrap();
    assert_eq!(
        &output[..length],
        b"Uptime: 123 ticks (frequency unavailable)\r\n"
    );

    let length = format_uptime(u64::MAX, &mut output).unwrap();
    assert_eq!(
        &output[..length],
        b"Uptime: 18446744073709551615 ticks (frequency unavailable)\r\n"
    );
    assert!(format_uptime(1, &mut [0u8; 8][..]).is_none());
}

#[test]
fn pmem_formatting_uses_whole_mib_and_is_bounded() {
    let mut output = [0u8; PMEM_OUTPUT_CAPACITY];
    let length = format_pmem(
        256 * PMEM_FRAMES_PER_MIB + 255,
        128 * PMEM_FRAMES_PER_MIB + 255,
        &mut output,
    )
    .unwrap();
    assert_eq!(
        &output[..length],
        b"Physical memory:\r\n  Total: 256 MiB\r\n  Free:  128 MiB\r\n"
    );
    assert!(format_pmem(0, 0, &mut [0u8; 8][..]).is_none());
    assert!(format_pmem(u64::MAX, u64::MAX, &mut output).is_some());
}

#[test]
fn decimal_formatting_handles_boundaries() {
    let mut output = [0xA5u8; 20];
    let length = format_u64(0, &mut output);
    assert_eq!(length, 1);
    assert_eq!(&output[..length], b"0");

    let length = format_u64(9, &mut output);
    assert_eq!(&output[..length], b"9");
    let length = format_u64(10, &mut output);
    assert_eq!(&output[..length], b"10");
    let length = format_u64(u64::MAX, &mut output);
    assert_eq!(length, 20);
    assert_eq!(&output[..length], b"18446744073709551615");
}

#[test]
fn input_capacity_rejects_extra_bytes_without_corruption() {
    let mut buffer = [0u8; 4];
    let mut length = 0usize;
    for byte in b"abcd" {
        assert_eq!(
            insert_input(&mut buffer, &mut length, *byte),
            InputInsert::Accepted
        );
    }
    assert_eq!(&buffer, b"abcd");
    assert_eq!(length, 4);
    assert_eq!(
        insert_input(&mut buffer, &mut length, b'x'),
        InputInsert::Full
    );
    assert_eq!(&buffer, b"abcd");
    assert_eq!(length, 4);
}

#[test]
fn native_shell_limits_and_clear_fallback_are_explicit() {
    assert_eq!(INPUT_CAPACITY, 128);
    assert_eq!(CLEAR_SCROLL_LINES, 50);
    assert!(
        INPUT_LIMIT_MESSAGE
            .windows(3)
            .any(|window| window == b"128")
    );
    assert!(
        !INPUT_LIMIT_MESSAGE
            .windows(4)
            .any(|window| window == b"\x1b[")
    );
}

#[test]
fn snapshot_names_reject_control_and_malformed_padding() {
    assert!(snapshot_name_is_safe(b"shell\0\0\0"));
    assert!(snapshot_name_is_safe(b"shell with spaces\0"));
    assert!(!snapshot_name_is_safe(b"shell\n\0"));
    assert!(!snapshot_name_is_safe(b"shell\0x"));
    assert!(!snapshot_name_is_safe(b"unterminated"));
}

#[test]
fn thread_state_labels_cover_kernel_discriminants() {
    let expected = [
        b"inactive".as_slice(),
        b"ready",
        b"running",
        b"send",
        b"recv",
        b"notif",
        b"susp",
        b"fault",
        b"except",
        b"switch",
    ];
    for (state, label) in expected.into_iter().enumerate() {
        assert_eq!(thread_state_label(state as u8), label);
    }
    assert_eq!(thread_state_label(255), b"unknown");
}

#[test]
fn command_list_and_detailed_help_cover_every_command() {
    for command in [
        b"help".as_slice(),
        b"echo",
        b"mem",
        b"pmem",
        b"ps",
        b"cap",
        b"uname",
        b"uptime",
        b"clear",
        b"history",
    ] {
        let help = help_for(command).expect("missing detailed help");
        assert!(!help.usage.is_empty());
        assert!(!help.description.is_empty());
        assert!(
            COMMAND_LIST
                .windows(command.len())
                .any(|window| window == command),
            "missing command-list entry for {command:?}"
        );
    }
    assert!(help_for(b"not-a-command").is_none());
    assert!(!has_whitespace(b"uname"));
    assert!(has_whitespace(b"uname extra"));
}
