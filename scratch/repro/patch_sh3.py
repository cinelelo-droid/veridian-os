import io

p = 'init/src/main.rs'
s = io.open(p, encoding='utf-8', newline='').read()
CRLF = chr(13) + chr(10)

def rep(old, new, tag):
    global s
    old = old.replace('\n', CRLF)
    new = new.replace('\n', CRLF)
    assert s.count(old) == 1, f'{tag}: count={s.count(old)}'
    s = s.replace(old, new)

# 1. bare-help listing entry — after the mkdir|rmdir line, before tasks.
old = '''            &raw const *b"  mkdir|rmdir   (refuses: VRD1FS is flat - no directories)\\r\\n"
                as *const u8,
            60,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  tasks         List components spawned via run (alias: threads)\\r\\n"'''
new = '''            &raw const *b"  mkdir|rmdir   (refuses: VRD1FS is flat - no directories)\\r\\n"
                as *const u8,
            60,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  sh <name>     Run a script file's lines as commands\\r\\n"
                as *const u8,
            55,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  tasks         List components spawned via run (alias: threads)\\r\\n"'''
rep(old, new, 'listing')

# 2. help-topic arm — before the tasks/threads topic.
old = '''    } else if raw_eq(topic_ptr, topic_len, &raw const *b"tasks" as *const u8, 5)
        || raw_eq(topic_ptr, topic_len, &raw const *b"threads" as *const u8, 7)
    {
        shell_write_str(
            shell_shmem,
            &raw const *b"  tasks - list components spawned via run (alias: threads)\\r\\n  usage: tasks\\r\\n" as *const u8,'''
new = '''    } else if raw_eq(topic_ptr, topic_len, &raw const *b"sh" as *const u8, 2) {
        shell_write_str(
            shell_shmem,
            &raw const *b"  sh - run a script file's lines as shell commands\\r\\n  usage: sh <name>  (file lookup like 'cat': mounted volume,\\r\\n  initramfs when vfs is absent; 'sh' does not nest; a line's\\r\\n  error never aborts the rest; lines >128 bytes are skipped)\\r\\n" as *const u8,
            238,
        );
    } else if raw_eq(topic_ptr, topic_len, &raw const *b"tasks" as *const u8, 5)
        || raw_eq(topic_ptr, topic_len, &raw const *b"threads" as *const u8, 7)
    {
        shell_write_str(
            shell_shmem,
            &raw const *b"  tasks - list components spawned via run (alias: threads)\\r\\n  usage: tasks\\r\\n" as *const u8,'''
rep(old, new, 'topic')

# 3. TAB completion: sh completes file names like the other file verbs.
old = '''        || raw_eq(cmd_buf_ptr, sp, &raw const *b"cp" as *const u8, 2)
        || raw_eq(cmd_buf_ptr, sp, &raw const *b"mv" as *const u8, 2);'''
new = '''        || raw_eq(cmd_buf_ptr, sp, &raw const *b"cp" as *const u8, 2)
        || raw_eq(cmd_buf_ptr, sp, &raw const *b"mv" as *const u8, 2)
        || raw_eq(cmd_buf_ptr, sp, &raw const *b"sh" as *const u8, 2);'''
rep(old, new, 'tab')

io.open(p, 'w', encoding='utf-8', newline='').write(s)
print('ok')
