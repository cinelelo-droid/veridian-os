PATH = 'init/src/main.rs'
data = open(PATH, 'rb').read().decode('utf-8')
def rep(old, new, n=1):
    global data
    c = data.count(old)
    assert c == n, 'expected %d got %d: %r' % (n, c, old[:60])
    data = data.replace(old, new)

rep('''    shell_shmem: bool,
    shell_svc: bool,
    shell_code: usize,
    shell_rodata: usize,
) {''',
'''    shell_shmem: bool,
    shell_svc: bool,
    shell_svc_hi: bool,
    shell_code: usize,
    shell_rodata: usize,
) {''')

rep('''    if shell_svc {
        SVC_PAGE_LIVE.store(false, Ordering::Release);
        let _ = frame_unmap(CPTR_SHELL_SVC_FRAME);
        let _ = cnode_revoke(CPTR_SHELL_SVC_FRAME);
    }''',
'''    if shell_svc || shell_svc_hi {
        SVC_PAGE_LIVE.store(false, Ordering::Release);
    }
    if shell_svc {
        let _ = frame_unmap(CPTR_SHELL_SVC_FRAME);
        let _ = cnode_revoke(CPTR_SHELL_SVC_FRAME);
    }
    if shell_svc_hi {
        let _ = frame_unmap(CPTR_SHELL_SVC_FRAME_HI);
        let _ = cnode_revoke(CPTR_SHELL_SVC_FRAME_HI);
    }''')

rep('''    let mut shell_svc = false;''',
'''    let mut shell_svc = false;
    let mut shell_svc_hi = false;''')

rep('''                shell_shmem,
                shell_svc,
                shell_code,''',
'''                shell_shmem,
                shell_svc,
                shell_svc_hi,
                shell_code,''')

open(PATH, 'wb').write(data.encode('utf-8'))
print('F ok')
