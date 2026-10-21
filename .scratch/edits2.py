import io
p = 'init/src/main.rs'
s = io.open(p, encoding='utf-8').read()

# ---- 1. execute_command dispatch arms (before the `ver`/`uname` arm) ----
old = '''    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"ver" as *const u8, 3)
        || raw_eq(cmd_ptr, cmd_len, &raw const *b"uname" as *const u8, 5)
    {'''
assert s.count(old) == 1, ('dispatch anchor', s.count(old))
new = '''    } else if raw_starts_with(cmd_ptr, cmd_len, &raw const *b"cp " as *const u8, 3) {
        let arg_ptr = (cmd_ptr as usize + 3) as *const u8;
        let arg_len = if cmd_len > 3 { cmd_len - 3 } else { 0 };
        // SPAWN_OP_VFS_COPY — client-side read+write through the svc.
        shell_cp_mv_command(
            shell_shmem,
            &raw const *b"cp" as *const u8,
            2,
            16,
            arg_ptr,
            arg_len,
        );
    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"cp" as *const u8, 2) {
        shell_cp_mv_command(shell_shmem, &raw const *b"cp" as *const u8, 2, 16, cmd_ptr, 0);
    } else if raw_starts_with(cmd_ptr, cmd_len, &raw const *b"mv " as *const u8, 3) {
        let arg_ptr = (cmd_ptr as usize + 3) as *const u8;
        let arg_len = if cmd_len > 3 { cmd_len - 3 } else { 0 };
        // SPAWN_OP_VFS_RENAME — the format-level rename (metadata only).
        shell_cp_mv_command(
            shell_shmem,
            &raw const *b"mv" as *const u8,
            2,
            17,
            arg_ptr,
            arg_len,
        );
    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"mv" as *const u8, 2) {
        shell_cp_mv_command(shell_shmem, &raw const *b"mv" as *const u8, 2, 17, cmd_ptr, 0);
    } else if raw_starts_with(cmd_ptr, cmd_len, &raw const *b"mkdir" as *const u8, 5)
        && (cmd_len == 5
            || unsafe { asm_read_u8((cmd_ptr as usize + 5) as *const u8) } == b' ')
    {
        // VRD1FS is flat — a documented refusal, never an emulation.
        shell_mkdir_command(shell_shmem, &raw const *b"mkdir" as *const u8, 5);
    } else if raw_starts_with(cmd_ptr, cmd_len, &raw const *b"rmdir" as *const u8, 5)
        && (cmd_len == 5
            || unsafe { asm_read_u8((cmd_ptr as usize + 5) as *const u8) } == b' ')
    {
        shell_mkdir_command(shell_shmem, &raw const *b"rmdir" as *const u8, 5);
    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"ver" as *const u8, 3)
        || raw_eq(cmd_ptr, cmd_len, &raw const *b"uname" as *const u8, 5)
    {'''
s = s.replace(old, new)

# ---- 2. TAB completion verb list ----
old = '''        || raw_eq(cmd_buf_ptr, sp, &raw const *b"append" as *const u8, 6)
        || raw_eq(cmd_buf_ptr, sp, &raw const *b"stat" as *const u8, 4);'''
assert s.count(old) == 1, ('tab anchor', s.count(old))
new = '''        || raw_eq(cmd_buf_ptr, sp, &raw const *b"append" as *const u8, 6)
        || raw_eq(cmd_buf_ptr, sp, &raw const *b"stat" as *const u8, 4)
        || raw_eq(cmd_buf_ptr, sp, &raw const *b"cp" as *const u8, 2)
        || raw_eq(cmd_buf_ptr, sp, &raw const *b"mv" as *const u8, 2);'''
s = s.replace(old, new)

# ---- 3. help table rows (after the `rm` row, before `tasks`) ----
old = '''        shell_write_str(
            shell_shmem,
            &raw const *b"  rm <name>     Delete a file (busy if a handle is open)\\r\\n"
                as *const u8,
            58,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  tasks         List components spawned via run (alias: threads)\\r\\n"'''
assert s.count(old) == 1, ('help table anchor', s.count(old))
new = '''        shell_write_str(
            shell_shmem,
            &raw const *b"  rm <name>     Delete a file (busy if a handle is open)\\r\\n"
                as *const u8,
            58,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  cp <src> <dst>  Copy a file on the mounted volume\\r\\n"
                as *const u8,
            52,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  mv <src> <dst>  Rename a file (metadata only, no copy)\\r\\n"
                as *const u8,
            60,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  mkdir         (refuses: VRD1FS is flat - no directories)\\r\\n"
                as *const u8,
            60,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  tasks         List components spawned via run (alias: threads)\\r\\n"'''
s = s.replace(old, new)

# ---- 4. help topics (after the `rm` topic arm, before `tasks`) ----
old = '''    } else if raw_eq(topic_ptr, topic_len, &raw const *b"rm" as *const u8, 2) {
        shell_write_str(
            shell_shmem,
            &raw const *b"  rm - delete a file on the mounted volume\\r\\n  usage: rm <name>  (busy-delete is reported)\\r\\n"
                as *const u8,
            91,
        );
    } else if raw_eq(topic_ptr, topic_len, &raw const *b"tasks" as *const u8, 5)'''
assert s.count(old) == 1, ('help topic anchor', s.count(old))
new = '''    } else if raw_eq(topic_ptr, topic_len, &raw const *b"rm" as *const u8, 2) {
        shell_write_str(
            shell_shmem,
            &raw const *b"  rm - delete a file on the mounted volume\\r\\n  usage: rm <name>  (busy-delete is reported)\\r\\n"
                as *const u8,
            91,
        );
    } else if raw_eq(topic_ptr, topic_len, &raw const *b"cp" as *const u8, 2) {
        shell_write_str(
            shell_shmem,
            &raw const *b"  cp - copy a file on the mounted volume\\r\\n  usage: cp <src> <dst>  (read+write via the vfs service; dst must not exist)\\r\\n"
                as *const u8,
            114,
        );
    } else if raw_eq(topic_ptr, topic_len, &raw const *b"mv" as *const u8, 2) {
        shell_write_str(
            shell_shmem,
            &raw const *b"  mv - rename a file on the mounted volume\\r\\n  usage: mv <src> <dst>  (metadata only; dst must not exist)\\r\\n"
                as *const u8,
            105,
        );
    } else if raw_eq(topic_ptr, topic_len, &raw const *b"mkdir" as *const u8, 5)
        || raw_eq(topic_ptr, topic_len, &raw const *b"rmdir" as *const u8, 5)
    {
        shell_write_str(
            shell_shmem,
            &raw const *b"  mkdir - refuses: VRD1FS is a flat layout, no directory node type\\r\\n  usage: mkdir  (file ops: 'help cp', 'help mv', 'help write')\\r\\n"
                as *const u8,
            141,
        );
    } else if raw_eq(topic_ptr, topic_len, &raw const *b"tasks" as *const u8, 5)'''
s = s.replace(old, new)

io.open(p, 'w', encoding='utf-8', newline='').write(s)
print('all applied')
