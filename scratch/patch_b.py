# -*- coding: utf-8 -*-
PATH = 'init/src/main.rs'
data = open(PATH, 'rb').read().decode('utf-8')
def rep(old, new, n=1):
    global data
    c = data.count(old)
    assert c == n, 'expected %d got %d: %r' % (n, c, old[:60])
    data = data.replace(old, new)

rep('''const CPTR_SHELL_SVC_FRAME: u64 = 2004;
const SVC_PAGE_VADDR: u64 = 0x9400_0000;
const SVC_PAGE_SIZE: usize = 4096;''',
'''const CPTR_SHELL_SVC_FRAME: u64 = 2004;
/// Second svc-page frame (the upper half of the span). Slot 2005 sits
/// in the free gap between the shell control caps (2000..2004) and the
/// shell code-frame window (2010+).
const CPTR_SHELL_SVC_FRAME_HI: u64 = 2005;
const SVC_PAGE_VADDR: u64 = 0x9400_0000;
const SVC_PAGE_SIZE: usize = 4096;
/// Total writable span behind SVC_PAGE_VADDR (both pages, contiguous).
/// `cat` accepts members up to this size; `ls`/`tasks` simply get more
/// listing headroom than the original single page.
const SVC_SPAN_SIZE: usize = SVC_PAGE_SIZE * 2;
/// `hexdump` input cap: at 80 bytes per 16-byte output line this keeps
/// a full dump inside the span (64 lines ~ 5 KiB) with room for the
/// truncation trailer.
const HEXDUMP_MAX_BYTES: usize = 1024;''')

rep('''/// Lane-01 bulk-output channel: one 4 KiB frame shared between init
/// (spawn-srv formats `ls`/`tasks` listings here, RW) and the shell''',
'''/// Lane-01 bulk-output channel: two contiguous 4 KiB frames shared
/// between init (spawn-srv formats `ls`/`tasks`/`cat`/`hexdump`
/// replies here, RW) and the shell''')

open(PATH, 'wb').write(data.encode('utf-8'))
print('B ok')
