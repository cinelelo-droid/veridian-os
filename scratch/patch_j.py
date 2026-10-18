PATH = 'init/src/main.rs'
data = open(PATH, 'rb').read().decode('utf-8')
def rep(old, new, n=1):
    global data
    c = data.count(old)
    assert c == n, 'expected %d got %d: %r' % (n, c, old[:60])
    data = data.replace(old, new)

rep('''#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn execute_command(shell_shmem: *mut SharedBuffer, cmd_ptr: *const u8, cmd_len: usize) {''',
'''/// `cat <name>` / `hexdump <name>` shared transport: the same
/// argument packing and request channel as `run`, but a successful
/// reply carries SPAWN_REPLY_DATA|len - the server staged the member's
/// bytes (cat, printable text only) or a rendered hex+ASCII listing
/// (hexdump) in the svc span. `op` selects SPAWN_OP_READ or
/// SPAWN_OP_HEXDUMP; `verb_*` carries the command name for messages so
/// one body serves both.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_read_command(
    shell_shmem: *mut SharedBuffer,
    mut name_ptr: *const u8,
    mut name_len: usize,
    op: u64,
    verb_ptr: *const u8,
    verb_len: usize,
) {
    // Trim leading spaces after `cat `/`hexdump `.
    while name_len > 0 && unsafe { asm_read_u8(name_ptr) } == b' ' {
        name_ptr = (name_ptr as usize + 1) as *const u8;
        name_len -= 1;
    }
    if name_len == 0 {
        shell_write_str(shell_shmem, &raw const *b"usage: " as *const u8, 7);
        shell_echo_span(shell_shmem, verb_ptr, verb_len);
        shell_write_str(
            shell_shmem,
            &raw const *b" <member-name>\r\n" as *const u8,
            16,
        );
        return;
    }
    if name_len > 48 {
        shell_echo_span(shell_shmem, verb_ptr, verb_len);
        shell_write_str(
            shell_shmem,
            &raw const *b": name too long (max 48 chars)\r\n" as *const u8,
            32,
        );
        return;
    }
    // Same client-side scan as `run` (see shell_run_command): fail
    // fast instead of paying an IPC round-trip for a reject. A space
    // means extra arguments - a usage error, not a bad name.
    let mut illegal = false;
    let mut i = 0usize;
    while i < name_len {
        let c = unsafe { asm_read_u8((name_ptr as usize + i) as *const u8) };
        if c == b' ' {
            shell_write_str(shell_shmem, &raw const *b"usage: " as *const u8, 7);
            shell_echo_span(shell_shmem, verb_ptr, verb_len);
            shell_write_str(
                shell_shmem,
                &raw const *b" <member-name>\r\n" as *const u8,
                16,
            );
            return;
        }
        let ok = (c >= b'a' && c <= b'z')
            || (c >= b'A' && c <= b'Z')
            || (c >= b'0' && c <= b'9')
            || c == b'_'
            || c == b'.'
            || c == b'-';
        if !ok {
            illegal = true;
            break;
        }
        i += 1;
    }
    if illegal {
        shell_echo_span(shell_shmem, verb_ptr, verb_len);
        shell_write_str(
            shell_shmem,
            &raw const *b": illegal character in name (allowed: A-Z a-z 0-9 _ . -)\r\n"
                as *const u8,
            58,
        );
        return;
    }

    // Pack name bytes little-endian into message words - identical to
    // shell_run_command: integer address math + casts only, because
    // `ptr.add()` lowers to a call into .text, which is not mapped in
    // this VSpace.
    let mut words_raw = core::mem::MaybeUninit::<[u64; 7]>::uninit();
    let words_ptr = words_raw.as_mut_ptr() as *mut u64;
    let mut wi = 0usize;
    while wi < 7 {
        unsafe { asm_write_u64((words_ptr as usize + wi * 8) as *mut u64, 0) };
        wi += 1;
    }
    let mut i = 0usize;
    while i < name_len {
        let c = unsafe { asm_read_u8((name_ptr as usize + i) as *const u8) };
        let w = i / 8;
        let shift = (i % 8) * 8;
        let wptr = (words_ptr as usize + w * 8) as *mut u64;
        let cur = unsafe { asm_read_u64(wptr) };
        unsafe { asm_write_u64(wptr, cur | ((c as u64) << shift)) };
        i += 1;
    }

    // Writable reply buffer in the shell VSpace (RecvOutput-sized).
    let mut out_raw = core::mem::MaybeUninit::<[u64; 16]>::uninit();
    let out_ptr = out_raw.as_mut_ptr() as *mut u64;
    let mut oi = 0usize;
    while oi < 16 {
        unsafe { asm_write_u64((out_ptr as usize + oi * 8) as *mut u64, 0) };
        oi += 1;
    }
    // 10s reply deadline: read/hexdump do a tar walk plus at most one
    // 8 KiB copy or a ~5 KiB format - a timeout means the service is
    // dead, not merely slow.
    let reply = shell_ipc_call(
        12,          // SHELL_CSPACE_SPAWN_SLOT
        op,
        0x5255_4E00, // SPAWN_LABEL
        ((name_len + 7) / 8) as u64,
        words_ptr as u64,
        out_ptr as u64,
        10_000_000,
    );
    if reply == SYS_ERR_IPC_TIMEOUT || reply == u64::MAX {
        shell_echo_span(shell_shmem, verb_ptr, verb_len);
        shell_write_str(
            shell_shmem,
            &raw const *b": spawn service unavailable\r\n" as *const u8,
            29,
        );
    } else if (reply >> 63) != 0 {
        // SPAWN_REPLY_DATA|len - tested only after the u64::MAX-class
        // sentinels, which also carry bit 63.
        let len = (reply & !(1u64 << 63)) as usize;
        shell_svc_stream(shell_shmem, len);
    } else if reply == 1 {
        // SPAWN_REPLY_NOT_FOUND
        shell_echo_span(shell_shmem, verb_ptr, verb_len);
        shell_write_str(shell_shmem, &raw const *b": '" as *const u8, 3);
        shell_echo_span(shell_shmem, name_ptr, name_len);
        shell_write_str(
            shell_shmem,
            &raw const *b"' not found in initramfs\r\n" as *const u8,
            26,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  hint: 'ls' lists initramfs entries\r\n" as *const u8,
            38,
        );
    } else if reply == 4 {
        // SPAWN_REPLY_BAD_NAME
        shell_echo_span(shell_shmem, verb_ptr, verb_len);
        shell_write_str(
            shell_shmem,
            &raw const *b": invalid member name\r\n" as *const u8,
            23,
        );
    } else if reply == 10 {
        // SPAWN_REPLY_TOO_BIG
        shell_echo_span(shell_shmem, verb_ptr, verb_len);
        shell_write_str(shell_shmem, &raw const *b": '" as *const u8, 3);
        shell_echo_span(shell_shmem, name_ptr, name_len);
        shell_write_str(
            shell_shmem,
            &raw const *b"' exceeds the 8192-byte read cap\r\n" as *const u8,
            33,
        );
    } else if reply == 11 {
        // SPAWN_REPLY_BINARY
        shell_echo_span(shell_shmem, verb_ptr, verb_len);
        shell_write_str(shell_shmem, &raw const *b": '" as *const u8, 3);
        shell_echo_span(shell_shmem, name_ptr, name_len);
        shell_write_str(
            shell_shmem,
            &raw const *b"' is binary (not printable text)\r\n" as *const u8,
            34,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  hint: 'hexdump <name>' shows a hex dump\r\n" as *const u8,
            43,
        );
    } else if reply == 2 {
        // SPAWN_REPLY_SPAWN_FAILED - svc span or initramfs absent.
        shell_echo_span(shell_shmem, verb_ptr, verb_len);
        shell_write_str(
            shell_shmem,
            &raw const *b": read unavailable (svc span or initramfs absent)\r\n"
                as *const u8,
            52,
        );
    } else {
        shell_echo_span(shell_shmem, verb_ptr, verb_len);
        shell_write_str(
            shell_shmem,
            &raw const *b": unexpected reply\r\n" as *const u8,
            20,
        );
    }
}

#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn execute_command(shell_shmem: *mut SharedBuffer, cmd_ptr: *const u8, cmd_len: usize) {''')

open(PATH, 'wb').write(data.encode('utf-8'))
print('J ok')
