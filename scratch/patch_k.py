PATH = 'init/src/main.rs'
data = open(PATH, 'rb').read().decode('utf-8')
def rep(old, new, n=1):
    global data
    c = data.count(old)
    assert c == n, 'expected %d got %d: %r' % (n, c, old[:60])
    data = data.replace(old, new)

# help text - add cat/hexdump rows after the kill row
rep('''        shell_write_str(
            shell_shmem,
            &raw const *b"  kill <idx>    Terminate a run-spawned component\\r\\n" as *const u8,
            50,
        );''',
'''        shell_write_str(
            shell_shmem,
            &raw const *b"  kill <idx>    Terminate a run-spawned component\\r\\n" as *const u8,
            50,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  cat <name>    Print an initramfs text member\\r\\n" as *const u8,
            48,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  hexdump <name>  Dump an initramfs member as hex\\r\\n" as *const u8,
            51,
        );''')

# dispatch arms - between the `kill` arm and the `ver` arm
rep('''    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"kill" as *const u8, 4) {
        shell_kill_command(shell_shmem, cmd_ptr, 0);
    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"ver" as *const u8, 3)''',
'''    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"kill" as *const u8, 4) {
        shell_kill_command(shell_shmem, cmd_ptr, 0);
    } else if raw_starts_with(cmd_ptr, cmd_len, &raw const *b"cat " as *const u8, 4) {
        let arg_ptr = (cmd_ptr as usize + 4) as *const u8;
        let arg_len = if cmd_len > 4 { cmd_len - 4 } else { 0 };
        shell_read_command(shell_shmem, arg_ptr, arg_len, 5, &raw const *b"cat" as *const u8, 3);
    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"cat" as *const u8, 3) {
        shell_read_command(shell_shmem, cmd_ptr, 0, 5, &raw const *b"cat" as *const u8, 3);
    } else if raw_starts_with(cmd_ptr, cmd_len, &raw const *b"hexdump " as *const u8, 8) {
        let arg_ptr = (cmd_ptr as usize + 8) as *const u8;
        let arg_len = if cmd_len > 8 { cmd_len - 8 } else { 0 };
        shell_read_command(shell_shmem, arg_ptr, arg_len, 6, &raw const *b"hexdump" as *const u8, 7);
    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"hexdump" as *const u8, 7) {
        shell_read_command(shell_shmem, cmd_ptr, 0, 6, &raw const *b"hexdump" as *const u8, 7);
    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"ver" as *const u8, 3)''')

open(PATH, 'wb').write(data.encode('utf-8'))
print('K ok')
