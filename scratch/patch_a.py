import sys
PATH = 'init/src/main.rs'
data = open(PATH, 'rb').read().decode('utf-8')

def rep(old, new, n=1):
    global data
    c = data.count(old)
    assert c == n, 'expected %d got %d: %r' % (n, c, old[:60])
    data = data.replace(old, new)

# 1. op constants
rep('''/// `kill <idx>`: SYS_TCB_DELETE the TCB of run-spawn row `out.words[1]`.
const SPAWN_OP_KILL: u64 = 4;''',
'''/// `kill <idx>`: SYS_TCB_DELETE the TCB of run-spawn row `out.words[1]`.
const SPAWN_OP_KILL: u64 = 4;
/// `cat <name>`: copy the named initramfs member's raw bytes into the
/// svc span (words[1..=7] carry the name, same wire format as `run`).
const SPAWN_OP_READ: u64 = 5;
/// `hexdump <name>`: same lookup, but the server formats a hex+ASCII
/// listing into the svc span - printable output even for binaries.
const SPAWN_OP_HEXDUMP: u64 = 6;''')

# 2. reply code
rep('''const SPAWN_REPLY_KILL_FAILED: u64 = 9;
/// Data-op reply tag: reply word0 = SPAWN_REPLY_DATA | page_byte_len.''',
'''const SPAWN_REPLY_KILL_FAILED: u64 = 9;
/// `cat <name>`: the member exists but its size exceeds the svc span -
/// the file is rejected whole rather than silently truncated
/// mid-content, so the shell can print a precise "too large" message.
const SPAWN_REPLY_TOO_BIG: u64 = 10;
/// Data-op reply tag: reply word0 = SPAWN_REPLY_DATA | page_byte_len.''')

open(PATH, 'wb').write(data.encode('utf-8'))
print('A ok')
