PATH = 'init/src/main.rs'
data = open(PATH, 'rb').read().decode('utf-8')
def rep(old, new, n=1):
    global data
    c = data.count(old)
    assert c == n, 'expected %d got %d: %r' % (n, c, old[:60])
    data = data.replace(old, new)

rep('''/// `ls`/`tasks` shared transport: SYS_CALL the spawn service with a
/// data op; on a SPAWN_REPLY_DATA reply, stream `len` bytes of the
/// listing the server formatted into the shared svc page
/// (SVC_PAGE_VADDR, mapped read-only into this VSpace at spawn time).''',
'''/// Stream `len` bytes of the svc span (SVC_PAGE_VADDR, mapped
/// read-only into this VSpace at spawn time) out the console queue -
/// the shared tail of every data-op reply (`ls`/`tasks`/`cat`/
/// `hexdump`). The length is clamped at the mapped span: two pages =
/// 8192 bytes, and a bare `& 0xFFF` mask would wrap a full 4096 to 0
/// while an out-of-span read would fault on the unmapped page above
/// the channel.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
fn shell_svc_stream(shell_shmem: *mut SharedBuffer, len: usize) {
    let len = if len > 8192 { 8192 } else { len };
    let page = 0x9400_0000 as *const u8; // SVC_PAGE_VADDR
    let mut i = 0usize;
    while i < len {
        let c = unsafe { asm_read_u8((page as usize + i) as *const u8) };
        if !shell_write_char(shell_shmem, c) {
            return;
        }
        i += 1;
    }
}

/// `ls`/`tasks` shared transport: SYS_CALL the spawn service with a
/// data op; on a SPAWN_REPLY_DATA reply, stream `len` bytes of the
/// listing the server formatted into the shared svc span
/// (SVC_PAGE_VADDR, mapped read-only into this VSpace at spawn time).''')

rep('''    } else if (reply >> 63) != 0 {
        // SPAWN_REPLY_DATA|len \u2014 the tag bit is also set in the
        // u64::MAX-class error sentinels, which is why they are tested
        // first (see SPAWN_REPLY_DATA's comment init-side). Strip the
        // tag bit, then clamp: a full page is 4096 bytes and a bare
        // `& 0xFFF` mask would wrap that to 0.
        let len = (reply & !(1u64 << 63)) as usize;
        let len = if len > 4096 { 4096 } else { len };
        let page = 0x9400_0000 as *const u8; // SVC_PAGE_VADDR
        let mut i = 0usize;
        while i < len {
            let c = unsafe { asm_read_u8((page as usize + i) as *const u8) };
            if !shell_write_char(shell_shmem, c) {
                return;
            }
            i += 1;
        }
    } else {''',
'''    } else if (reply >> 63) != 0 {
        // SPAWN_REPLY_DATA|len \u2014 the tag bit is also set in the
        // u64::MAX-class error sentinels, which is why they are tested
        // first (see SPAWN_REPLY_DATA's comment init-side). Strip the
        // tag bit; the stream helper clamps at the mapped span.
        let len = (reply & !(1u64 << 63)) as usize;
        shell_svc_stream(shell_shmem, len);
    } else {''')

open(PATH, 'wb').write(data.encode('utf-8'))
print('I ok')
