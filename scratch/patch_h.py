PATH = 'init/src/main.rs'
data = open(PATH, 'rb').read().decode('utf-8')
def rep(old, new, n=1):
    global data
    c = data.count(old)
    assert c == n, 'expected %d got %d: %r' % (n, c, old[:60])
    data = data.replace(old, new)

rep('''const SPAWN_REPLY_TOO_BIG: u64 = 10;
/// Data-op reply tag: reply word0 = SPAWN_REPLY_DATA | page_byte_len.''',
'''const SPAWN_REPLY_TOO_BIG: u64 = 10;
/// `cat <name>`: the member holds non-printable bytes. `cat` is a text
/// viewer - a raw binary dump would spray the console queue with
/// control codes, so the server refuses and the shell points the user
/// at `hexdump` instead.
const SPAWN_REPLY_BINARY: u64 = 11;
/// Data-op reply tag: reply word0 = SPAWN_REPLY_DATA | page_byte_len.''')

rep('''    if data.len() > SVC_SPAN_SIZE {
        print("[spawn-srv] read: member exceeds span cap\\n");
        return SPAWN_REPLY_TOO_BIG;
    }
    if data.is_empty() {''',
'''    if data.len() > SVC_SPAN_SIZE {
        print("[spawn-srv] read: member exceeds span cap\\n");
        return SPAWN_REPLY_TOO_BIG;
    }
    // `cat` is a text viewer: scan the source slice for non-printable
    // bytes (TAB/LF/CR are the only tolerated control codes) so an
    // accidental `cat registry.elf` cannot pump the console queue full
    // of unprintable garbage. Binary members go through `hexdump`.
    let mut bi = 0usize;
    while bi < data.len() {
        let b = data[bi];
        let ok = (0x20..0x7F).contains(&b) || b == b'\t' || b == b'\n' || b == b'\r';
        if !ok {
            print("[spawn-srv] read: binary member refused for cat\\n");
            return SPAWN_REPLY_BINARY;
        }
        bi += 1;
    }
    if data.is_empty() {''')

open(PATH, 'wb').write(data.encode('utf-8'))
print('H ok')
