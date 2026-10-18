#!/usr/bin/env python
# Lane-01 shell-UX patch: wire-erase, clear, help <topic>. Idempotent.
import sys

P = 'init/src/main.rs'
s = open(P, encoding='utf-8').read()
orig = s

def rep(old, new, tag):
    global s
    if new in s:
        print(f'  [skip] {tag} already applied')
        return
    n = s.count(old)
    if n != 1:
        print(f'  [FAIL] {tag}: anchor found {n} times')
        print('----anchor----')
        print(old)
        sys.exit(1)
    s = s.replace(old, new, 1)
    print(f'  [ok] {tag}')

# 1) shell_erase_char helper after shell_print_u64
rep(
'''        if !shell_write_char(shell_shmem, c) {
            return;
        }
        idx += 1;
    }
}

#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn raw_eq(''',
'''        if !shell_write_char(shell_shmem, c) {
            return;
        }
        idx += 1;
    }
}

/// Wire-erase one echoed character: BS SP BS. A bare BS only retreats
/// the terminal cursor — the deleted glyph stays on screen; the space
/// overwrites it and the second BS re-parks the cursor for the next
/// edit. Used by backspace/Delete and by Ctrl-U's kill-in-place.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_erase_char(shell_shmem: *mut SharedBuffer) {
    let _ = shell_write_char(shell_shmem, 0x08);
    let _ = shell_write_char(shell_shmem, b' ');
    let _ = shell_write_char(shell_shmem, 0x08);
}

#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn raw_eq(''',
'add shell_erase_char')

# 2) Ctrl-U arm: BS SP BS per char
rep(
'''                0x15 => {
                    // Ctrl-U: kill the line in place (erase the echo).
                    while cmd_len > 0 {
                        cmd_len -= 1;
                        let _ = shell_write_char(shell_shmem, 0x08);
                    }
                    last_eol = 0;
                }''',
'''                0x15 => {
                    // Ctrl-U: kill the line in place — same BS SP BS erase
                    // per buffered char so the killed text actually leaves
                    // the screen, not just the buffer.
                    while cmd_len > 0 {
                        cmd_len -= 1;
                        shell_erase_char(shell_shmem);
                    }
                    last_eol = 0;
                }''',
'Ctrl-U wire erase')

# 3) Backspace/DEL arm: BS SP BS
rep(
'''                0x08 | 0x7F => {
                    if cmd_len > 0 {
                        cmd_len -= 1;
                        let _ = shell_write_char(shell_shmem, 0x08);
                    }
                    last_eol = 0;
                }''',
'''                0x08 | 0x7F => {
                    // Backspace (BS or DEL byte): drop from the buffer and
                    // erase on the wire — BS SP BS, not bare BS, or the
                    // glyph stays visible over the retreated cursor.
                    if cmd_len > 0 {
                        cmd_len -= 1;
                        shell_erase_char(shell_shmem);
                    }
                    last_eol = 0;
                }''',
'backspace wire erase')

# 4) help table: help row + clear row + help <topic> dispatch arm
rep(
'''            &raw const *b"  help          Show this help message\\r\\n" as *const u8,
            40,''',
'''            &raw const *b"  help [cmd]    Show help (or detail for one command)\\r\\n" as *const u8,
            56,''',
'help table row')

rep(
'''            &raw const *b"  keys: ^C cancel line, ^U erase line, ^?/BS backspace\\r\\n" as *const u8,
            56,
        );
    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"ls" as *const u8, 2)''',
'''        shell_write_str(
            shell_shmem,
            &raw const *b"  clear         Clear the screen (ANSI erase + home)\\r\\n" as *const u8,
            55,
        );
        shell_write_str(
            shell_shmem,
            &raw const *b"  keys: ^C cancel line, ^U erase line, ^?/BS backspace\\r\\n" as *const u8,
            56,
        );
    } else if raw_starts_with(cmd_ptr, cmd_len, &raw const *b"help " as *const u8, 5) {
        let topic_ptr = (cmd_ptr as usize + 5) as *const u8;
        let topic_len = if cmd_len > 5 { cmd_len - 5 } else { 0 };
        shell_help_topic(shell_shmem, topic_ptr, topic_len);
    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"ls" as *const u8, 2)''',
'clear row + help<topic> arm')

# 5) clear/cls command before the unknown-command else
rep(
'''            &raw const *b"  Slot 12: Spawn Service Endpoint (WRITE)\\r\\n" as *const u8,
            43,
        );
    } else {
        shell_write_str(
            shell_shmem,
            &raw const *b"Unknown command: '" as *const u8,
            18,
        );''',
'''            &raw const *b"  Slot 12: Spawn Service Endpoint (WRITE)\\r\\n" as *const u8,
            43,
        );
    } else if raw_eq(cmd_ptr, cmd_len, &raw const *b"clear" as *const u8, 5)
        || raw_eq(cmd_ptr, cmd_len, &raw const *b"cls" as *const u8, 3)
    {
        // ANSI ED \\x1b[2J (erase whole display) + CUP \\x1b[H (cursor
        // home). The prompt is re-emitted by the main loop right after
        // dispatch returns, which doubles as the post-clear redraw.
        shell_write_str(
            shell_shmem,
            &raw const *b"\\x1b[2J\\x1b[H" as *const u8,
            7,
        );
    } else {
        shell_write_str(
            shell_shmem,
            &raw const *b"Unknown command: '" as *const u8,
            18,
        );''',
'clear/cls command')

# 6) shell_help_topic fn before execute_command
rep(
'''#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn execute_command(''',
'''/// `help <topic>`: per-command detail. Aliases fold into their primary
/// topic so `help lsinit` and `help ls` answer the same thing.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_help_topic(shell_shmem: *mut SharedBuffer, topic_ptr: *const u8, topic_len: usize) {
    if raw_eq(topic_ptr, topic_len, &raw const *b"help" as *const u8, 4) {
        shell_write_str(
            shell_shmem,
            &raw const *b"  help - show the command table or detail for one command\\r\\n  usage: help [command]\\r\\n" as *const u8,
            84,
        );
    } else if raw_eq(topic_ptr, topic_len, &raw const *b"echo" as *const u8, 4) {
        shell_write_str(
            shell_shmem,
            &raw const *b"  echo - echo the message back\\r\\n  usage: echo <message>\\r\\n" as *const u8,
            57,
        );
    } else if raw_eq(topic_ptr, topic_len, &raw const *b"mem" as *const u8, 3) {
        shell_write_str(
            shell_shmem,
            &raw const *b"  mem - memory and system telemetry (context switches, syscalls, faults)\\r\\n  usage: mem\\r\\n" as *const u8,
            88,
        );
    } else if raw_eq(topic_ptr, topic_len, &raw const *b"ps" as *const u8, 2) {
        shell_write_str(
            shell_shmem,
            &raw const *b"  ps - list system threads and per-core context switches\\r\\n  usage: ps\\r\\n" as *const u8,
            71,
        );
    } else if raw_eq(topic_ptr, topic_len, &raw const *b"cap" as *const u8, 3) {
        shell_write_str(
            shell_shmem,
            &raw const *b"  cap - show the shell capability slots layout\\r\\n  usage: cap\\r\\n" as *const u8,
            62,
        );
    } else if raw_eq(topic_ptr, topic_len, &raw const *b"run" as *const u8, 3) {
        shell_write_str(
            shell_shmem,
            &raw const *b"  run - spawn an initramfs component detached via the spawn service\\r\\n  usage: run <component-name>\\r\\n" as *const u8,
            100,
        );
    } else if raw_eq(topic_ptr, topic_len, &raw const *b"ls" as *const u8, 2)
        || raw_eq(topic_ptr, topic_len, &raw const *b"lsinit" as *const u8, 6)
    {
        shell_write_str(
            shell_shmem,
            &raw const *b"  ls - list initramfs contents (alias: lsinit)\\r\\n  usage: ls\\r\\n" as *const u8,
            61,
        );
    } else if raw_eq(topic_ptr, topic_len, &raw const *b"tasks" as *const u8, 5)
        || raw_eq(topic_ptr, topic_len, &raw const *b"threads" as *const u8, 7)
    {
        shell_write_str(
            shell_shmem,
            &raw const *b"  tasks - list components spawned via run (alias: threads)\\r\\n  usage: tasks\\r\\n" as *const u8,
            76,
        );
    } else if raw_eq(topic_ptr, topic_len, &raw const *b"kill" as *const u8, 4) {
        shell_write_str(
            shell_shmem,
            &raw const *b"  kill - terminate a run-spawned component by its task index\\r\\n  usage: kill <idx>\\r\\n" as *const u8,
            83,
        );
    } else if raw_eq(topic_ptr, topic_len, &raw const *b"cat" as *const u8, 3) {
        shell_write_str(
            shell_shmem,
            &raw const *b"  cat - print an initramfs file (streams via spawn service, 8 KiB cap)\\r\\n  usage: cat <name>\\r\\n" as *const u8,
            93,
        );
    } else if raw_eq(topic_ptr, topic_len, &raw const *b"hexdump" as *const u8, 7) {
        shell_write_str(
            shell_shmem,
            &raw const *b"  hexdump - hex+ASCII dump of an initramfs file\\r\\n  usage: hexdump <name>\\r\\n" as *const u8,
            74,
        );
    } else if raw_eq(topic_ptr, topic_len, &raw const *b"ver" as *const u8, 3)
        || raw_eq(topic_ptr, topic_len, &raw const *b"uname" as *const u8, 5)
    {
        shell_write_str(
            shell_shmem,
            &raw const *b"  ver - OS version and build info (alias: uname)\\r\\n  usage: ver\\r\\n" as *const u8,
            64,
        );
    } else if raw_eq(topic_ptr, topic_len, &raw const *b"uptime" as *const u8, 6)
        || raw_eq(topic_ptr, topic_len, &raw const *b"ticks" as *const u8, 5)
    {
        shell_write_str(
            shell_shmem,
            &raw const *b"  uptime - ticks since scheduler start (alias: ticks)\\r\\n  usage: uptime\\r\\n" as *const u8,
            72,
        );
    } else if raw_eq(topic_ptr, topic_len, &raw const *b"clear" as *const u8, 5)
        || raw_eq(topic_ptr, topic_len, &raw const *b"cls" as *const u8, 3)
    {
        shell_write_str(
            shell_shmem,
            &raw const *b"  clear - clear the screen, ANSI erase + cursor home (alias: cls)\\r\\n  usage: clear\\r\\n" as *const u8,
            83,
        );
    } else {
        shell_write_str(
            shell_shmem,
            &raw const *b"help: no help for '" as *const u8,
            19,
        );
        shell_echo_span(shell_shmem, topic_ptr, topic_len);
        shell_write_str(
            shell_shmem,
            &raw const *b"' - try 'help'\\r\\n" as *const u8,
            16,
        );
    }
}

#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn execute_command(''',
'shell_help_topic fn')

if s != orig:
    open(P, 'w', encoding='utf-8', newline='').write(s)
    print('written:', P)
else:
    print('no change')
