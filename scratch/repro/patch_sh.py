import io

p = 'init/src/main.rs'
s = io.open(p, encoding='utf-8', newline='').read()

def rep(old, new, tag):
    global s
    assert s.count(old) == 1, f'{tag}: count={s.count(old)}'
    s = s.replace(old, new)

# 1. module decl
rep('mod registry_srv;\r\nmod shellkeys;\r\nmod spawn_report;',
    'mod registry_srv;\r\nmod shellkeys;\r\nmod shellscript;\r\nmod spawn_report;',
    'mod')

# 2. signature gains script-depth
rep('fn execute_command(shell_shmem: *mut SharedBuffer, cmd_ptr: *const u8, cmd_len: usize) {',
    'fn execute_command(\r\n    shell_shmem: *mut SharedBuffer,\r\n    cmd_ptr: *const u8,\r\n    cmd_len: usize,\r\n    sh_depth: u64,\r\n) {',
    'sig')

# 3. interactive submit dispatches at depth 0
rep('execute_command(shell_shmem, eff_ptr, eff_len);',
    'execute_command(shell_shmem, eff_ptr, eff_len, 0);',
    'callsite')

# 4. sh dispatch arms after df/vfsfree
old = '        shell_svc_dump(shell_shmem, 15);\r\n    } else if shell_pair_command(shell_shmem, cmd_ptr, cmd_len) {'
new = '''        shell_svc_dump(shell_shmem, 15);
    } else if raw_starts_with(cmd_ptr, cmd_len, &raw const *b"sh " as *const u8, 3) {
        let arg_ptr = (cmd_ptr as usize + 3) as *const u8;
        let arg_len = if cmd_len > 3 { cmd_len - 3 } else { 0 };
        // SPAWN_OP_VFS_READ — the exact lookup 'cat' performs (mounted
        // volume, initramfs fallback when no vfs service exists); the
        // staged script's lines re-enter THIS dispatcher at depth+1.
        shell_sh_command(shell_shmem, arg_ptr, arg_len, sh_depth);
    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"sh" as *const u8, 2) {
        shell_sh_command(shell_shmem, cmd_ptr, 0, sh_depth);
    } else if shell_pair_command(shell_shmem, cmd_ptr, cmd_len) {'''
new = new.replace('\n', '\r\n')
rep(old, new, 'df')

io.open(p, 'w', encoding='utf-8', newline='').write(s)
print('ok')
