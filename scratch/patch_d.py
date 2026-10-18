PATH = 'init/src/main.rs'
data = open(PATH, 'rb').read().decode('utf-8')
def rep(old, new, n=1):
    global data
    c = data.count(old)
    assert c == n, 'expected %d got %d: %r' % (n, c, old[:60])
    data = data.replace(old, new)

rep('''/// Resolve `<name>` or `<name>.elf` in the initramfs registry and spawn
/// it. Runs on the spawn-server thread (init VSpace/CSpace).
fn spawn_op_run(out: &RecvOutput) -> u64 {
    // Unpack the name: little-endian bytes across out.words[1..=7],
    // NUL- or boundary-terminated. out.words[0] duplicates word0.
    let mut name = [0u8; 64];
    let mut name_len = 0usize;
    'unpack: for w in 1..8usize {
        let word = out.words[w];
        for b in 0..8usize {
            let byte = ((word >> (b * 8)) & 0xFF) as u8;
            if byte == 0 {
                break 'unpack;
            }
            if name_len >= SPAWN_NAME_MAX {
                break 'unpack;
            }
            name[name_len] = byte;
            name_len += 1;
        }
    }

    // Sanitize: printable component names only \u2014 letters, digits, and
    // `_ . -`; no path separators, no leading dot, bounded length.
    if name_len == 0 || name_len > SPAWN_NAME_MAX || name[0] == b'.' {
        print("[spawn-srv] rejected empty/oversized/dot-leading name\\n");
        return SPAWN_REPLY_BAD_NAME;
    }
    // Snapshot the requested name length NOW for the task table: the
    // `<name>.elf` fallback below mutates `name`, and the row should
    // record what the user typed, not the resolved filename.
    let typed_name_len = name_len;
    for i in 0..name_len {
        let c = name[i];
        let ok = c.is_ascii_alphanumeric() || c == b'_' || c == b'.' || c == b'-';
        if !ok {
            print("[spawn-srv] rejected name with illegal byte\\n");
            return SPAWN_REPLY_BAD_NAME;
        }
    }

    let base = INITRAMFS_BASE.load(Ordering::Acquire);''',
'''/// Unpack and sanitize a `<name>` argument packed into request
/// words[1..=7] \u2014 little-endian bytes, NUL- or boundary-terminated;
/// out.words[0] duplicates word0. Shared by every name-bearing op
/// (`run`, `cat`, `hexdump`) so they all apply one rule set: printable
/// component names only \u2014 letters, digits, and `_ . -`; no path
/// separators, no leading dot, bounded length. Returns the name length;
/// 0 means the caller must answer SPAWN_REPLY_BAD_NAME.
fn spawn_unpack_name(out: &RecvOutput, name: &mut [u8; 64]) -> usize {
    let mut name_len = 0usize;
    'unpack: for w in 1..8usize {
        let word = out.words[w];
        for b in 0..8usize {
            let byte = ((word >> (b * 8)) & 0xFF) as u8;
            if byte == 0 {
                break 'unpack;
            }
            if name_len >= SPAWN_NAME_MAX {
                break 'unpack;
            }
            name[name_len] = byte;
            name_len += 1;
        }
    }

    // Sanitize: printable component names only \u2014 letters, digits, and
    // `_ . -`; no path separators, no leading dot, bounded length.
    if name_len == 0 || name_len > SPAWN_NAME_MAX || name[0] == b'.' {
        print("[spawn-srv] rejected empty/oversized/dot-leading name\\n");
        return 0;
    }
    for i in 0..name_len {
        let c = name[i];
        let ok = c.is_ascii_alphanumeric() || c == b'_' || c == b'.' || c == b'-';
        if !ok {
            print("[spawn-srv] rejected name with illegal byte\\n");
            return 0;
        }
    }
    name_len
}

/// Resolve `<name>` or `<name>.elf` in the initramfs registry and spawn
/// it. Runs on the spawn-server thread (init VSpace/CSpace).
fn spawn_op_run(out: &RecvOutput) -> u64 {
    let mut name = [0u8; 64];
    let name_len = spawn_unpack_name(out, &mut name);
    if name_len == 0 {
        return SPAWN_REPLY_BAD_NAME;
    }
    // Snapshot the requested name length NOW for the task table: the
    // `<name>.elf` fallback below mutates `name`, and the row should
    // record what the user typed, not the resolved filename.
    let typed_name_len = name_len;

    let base = INITRAMFS_BASE.load(Ordering::Acquire);''')

open(PATH, 'wb').write(data.encode('utf-8'))
print('D ok')
