//! Allocation-free parsing and formatting shared by the native shell and its
//! host tests. Every helper is inlined so the native shell payload does not
//! need out-of-line slice or formatting routines from the init `.text` image.

pub const INPUT_CAPACITY: usize = 128;

/// Fixed output buffer used by the native `pmem` command.
pub const PMEM_OUTPUT_CAPACITY: usize = 128;
/// Managed frames are 4 KiB, so 256 frames make one whole MiB.
pub const PMEM_FRAMES_PER_MIB: u64 = 256;

/// The configured console is 1280x800 with 8x16 glyphs: 50 text rows.
/// Sending 50 supported CRLFs scrolls every old row out without relying on
/// ANSI escapes, which the console renderer does not implement.
pub const CLEAR_SCROLL_LINES: usize = 50;

pub const INPUT_LIMIT_MESSAGE: &[u8] =
    b"\r\nInput limit reached (128 bytes); extra keys ignored.\r\n";

pub const COMMAND_LIST: &[u8] = concat!(
    "Available commands:\r\n",
    "  help [command] Show all commands or detailed help\r\n",
    "  echo [msg]     Echo the message back\r\n",
    "  mem            Show system telemetry counters\r\n",
    "  pmem           Show total and free physical memory\r\n",
    "  ps             List active system threads\r\n",
    "  cap            Show capability slots layout\r\n",
    "  uname          Show OS name, version, and architecture\r\n",
    "  uptime         Show the raw telemetry tick count\r\n",
    "  clear          Scroll the console contents away\r\n",
    "  history        Show recent commands (newest first)\r\n",
)
.as_bytes();

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CommandLine<'a> {
    pub name: &'a [u8],
    /// Bytes after exactly one separator. This deliberately retains payload
    /// whitespace for `echo`; callers handling other commands trim it.
    pub arguments: &'a [u8],
}

#[inline(always)]
pub fn trim_ascii(bytes: &[u8]) -> &[u8] {
    let mut start = 0usize;
    while start < bytes.len() && bytes[start].is_ascii_whitespace() {
        start += 1;
    }
    let mut end = bytes.len();
    while end > start && bytes[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    &bytes[start..end]
}

#[inline(always)]
pub fn parse_command_line(input: &[u8]) -> CommandLine<'_> {
    let mut start = 0usize;
    while start < input.len() && input[start].is_ascii_whitespace() {
        start += 1;
    }
    let mut end = start;
    while end < input.len() && !input[end].is_ascii_whitespace() {
        end += 1;
    }
    let arguments = if end < input.len() {
        &input[end + 1..]
    } else {
        &[]
    };
    CommandLine {
        name: &input[start..end],
        arguments,
    }
}

#[inline(always)]
pub fn bytes_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut index = 0usize;
    while index < left.len() {
        if left[index] != right[index] {
            return false;
        }
        index += 1;
    }
    true
}

#[inline(always)]
pub fn has_whitespace(bytes: &[u8]) -> bool {
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index].is_ascii_whitespace() {
            return true;
        }
        index += 1;
    }
    false
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputInsert {
    Accepted,
    Full,
}

#[inline(always)]
pub fn insert_input(buffer: &mut [u8], length: &mut usize, byte: u8) -> InputInsert {
    if *length >= buffer.len() {
        return InputInsert::Full;
    }
    buffer[*length] = byte;
    *length += 1;
    InputInsert::Accepted
}

#[derive(Clone, Copy, Debug)]
pub struct HelpText {
    pub usage: &'static [u8],
    pub description: &'static [u8],
}

const HELP_HELP: HelpText = HelpText {
    usage: b"help [command]\r\n",
    description: b"  List every command, or show detailed help for one command.\r\n",
};
const HELP_ECHO: HelpText = HelpText {
    usage: b"echo [msg]\r\n",
    description: b"  Echo payload bytes after one separator; preserve payload whitespace.\r\n",
};
const HELP_MEM: HelpText = HelpText {
    usage: b"mem\r\n",
    description: b"  Show context switches, syscalls, page faults, and raw CPU ticks.\r\n",
};
const HELP_PMEM: HelpText = HelpText {
    usage: b"pmem\r\n",
    description: b"  Show live total and free physical memory in whole MiB.\r\n",
};
const HELP_PS: HelpText = HelpText {
    usage: b"ps\r\n",
    description: b"  Show a bounded live snapshot of active system threads.\r\n",
};
const HELP_CAP: HelpText = HelpText {
    usage: b"cap\r\n",
    description: b"  Show the shell process capability slot layout.\r\n",
};
const HELP_UNAME: HelpText = HelpText {
    usage: b"uname\r\n",
    description: b"  Show VeridianOS, the build version, and target architecture.\r\n",
};
const HELP_UPTIME: HelpText = HelpText {
    usage: b"uptime\r\n",
    description: b"  Show TelemetryData cpu_ticks without assuming a tick frequency.\r\n",
};
const HELP_CLEAR: HelpText = HelpText {
    usage: b"clear\r\n",
    description: b"  Scroll the console clear using supported CRLFs (no ANSI escapes).\r\n",
};
const HELP_HISTORY: HelpText = HelpText {
    usage: b"history\r\n",
    description: b"  Show up to eight recent non-empty commands, newest first.\r\n",
};

#[inline(always)]
pub fn help_for(command: &[u8]) -> Option<HelpText> {
    if bytes_eq(command, b"help") {
        Some(HELP_HELP)
    } else if bytes_eq(command, b"echo") {
        Some(HELP_ECHO)
    } else if bytes_eq(command, b"mem") {
        Some(HELP_MEM)
    } else if bytes_eq(command, b"pmem") {
        Some(HELP_PMEM)
    } else if bytes_eq(command, b"ps") {
        Some(HELP_PS)
    } else if bytes_eq(command, b"cap") {
        Some(HELP_CAP)
    } else if bytes_eq(command, b"uname") {
        Some(HELP_UNAME)
    } else if bytes_eq(command, b"uptime") {
        Some(HELP_UPTIME)
    } else if bytes_eq(command, b"clear") {
        Some(HELP_CLEAR)
    } else if bytes_eq(command, b"history") {
        Some(HELP_HISTORY)
    } else {
        None
    }
}

#[inline(always)]
pub fn snapshot_name_is_safe(name: &[u8]) -> bool {
    let mut terminated = false;
    for &byte in name {
        if terminated {
            if byte != 0 {
                return false;
            }
        } else if byte == 0 {
            terminated = true;
        } else if !(byte.is_ascii_graphic() || byte == b' ') {
            return false;
        }
    }
    terminated
}

#[inline(always)]
pub fn thread_state_label(state: u8) -> &'static [u8] {
    match state {
        0 => b"inactive",
        1 => b"ready",
        2 => b"running",
        3 => b"send",
        4 => b"recv",
        5 => b"notif",
        6 => b"susp",
        7 => b"fault",
        8 => b"except",
        9 => b"switch",
        _ => b"unknown",
    }
}

#[inline(always)]
pub fn architecture() -> &'static [u8] {
    #[cfg(target_arch = "x86_64")]
    {
        b"x86_64"
    }
    #[cfg(target_arch = "aarch64")]
    {
        b"aarch64"
    }
    #[cfg(target_arch = "riscv64")]
    {
        b"riscv64"
    }
    #[cfg(not(any(
        target_arch = "x86_64",
        target_arch = "aarch64",
        target_arch = "riscv64"
    )))]
    {
        b"unknown"
    }
}

#[inline(always)]
fn write_parts(output: &mut [u8], parts: &[&[u8]]) -> Option<usize> {
    let mut required = 0usize;
    let mut part_index = 0usize;
    while part_index < parts.len() {
        required = required.checked_add(parts[part_index].len())?;
        part_index += 1;
    }
    if required > output.len() {
        return None;
    }

    let mut offset = 0usize;
    part_index = 0;
    while part_index < parts.len() {
        let part = parts[part_index];
        let mut index = 0usize;
        while index < part.len() {
            output[offset + index] = part[index];
            index += 1;
        }
        offset += part.len();
        part_index += 1;
    }
    Some(required)
}

#[inline(always)]
pub fn format_uname(
    version: &[u8],
    target_architecture: &[u8],
    output: &mut [u8],
) -> Option<usize> {
    write_parts(
        output,
        &[b"VeridianOS ", version, b" ", target_architecture, b"\r\n"],
    )
}

#[inline(always)]
fn decimal_len(mut value: u64) -> usize {
    let mut length = 1usize;
    while value >= 10 {
        value /= 10;
        length += 1;
    }
    length
}

#[inline(always)]
fn write_decimal(mut value: u64, output: &mut [u8]) {
    let mut index = output.len();
    loop {
        index -= 1;
        output[index] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
}

#[inline(always)]
pub fn format_u64(value: u64, output: &mut [u8; 20]) -> usize {
    let length = decimal_len(value);
    write_decimal(value, &mut output[..length]);
    length
}

#[inline(always)]
pub fn format_uptime(ticks: u64, output: &mut [u8]) -> Option<usize> {
    let prefix = b"Uptime: ";
    let suffix = b" ticks (frequency unavailable)\r\n";
    let digits_len = decimal_len(ticks);
    let required = prefix
        .len()
        .checked_add(digits_len)?
        .checked_add(suffix.len())?;
    if required > output.len() {
        return None;
    }

    let mut index = 0usize;
    while index < prefix.len() {
        output[index] = prefix[index];
        index += 1;
    }
    let digits_end = prefix.len() + digits_len;
    write_decimal(ticks, &mut output[prefix.len()..digits_end]);
    index = digits_end;
    let mut suffix_index = 0usize;
    while suffix_index < suffix.len() {
        output[index + suffix_index] = suffix[suffix_index];
        suffix_index += 1;
    }
    Some(required)
}

#[inline(always)]
pub fn format_pmem(total_frames: u64, free_frames: u64, output: &mut [u8]) -> Option<usize> {
    let mut total_digits = [0u8; 20];
    let mut free_digits = [0u8; 20];
    let total_len = format_u64(total_frames / PMEM_FRAMES_PER_MIB, &mut total_digits);
    let free_len = format_u64(free_frames / PMEM_FRAMES_PER_MIB, &mut free_digits);
    write_parts(
        output,
        &[
            b"Physical memory:\r\n  Total: ",
            &total_digits[..total_len],
            b" MiB\r\n  Free:  ",
            &free_digits[..free_len],
            b" MiB\r\n",
        ],
    )
}
