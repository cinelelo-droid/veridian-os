PATH = 'init/src/main.rs'
data = open(PATH, 'rb').read().decode('utf-8')
def rep(old, new, n=1):
    global data
    c = data.count(old)
    assert c == n, 'expected %d got %d: %r' % (n, c, old[:60])
    data = data.replace(old, new)

rep('''    // Lane-01 svc page (see SPAWN_REPLY_DATA above): one frame at the
    // same vaddr in both spaces \u2014 init writes `ls`/`tasks` listings,
    // the shell reads them after the reply. Read-only on the shell side
    // so the console cannot corrupt a listing mid-format.
    if retype_phase6_frame(CPTR_SHELL_SVC_FRAME) == u64::MAX {
        con_fail!("[init] shell svc frame retype failed\\n");
    }
    shell_svc = true;
    if frame_map(CPTR_SHELL_SVC_FRAME, SVC_PAGE_VADDR, FRAME_MAP_WRITE) == u64::MAX {
        con_fail!("[init] shell svc frame init map failed\\n");
    }
    unsafe {
        core::ptr::write_bytes(SVC_PAGE_VADDR as *mut u8, 0, 4096);
    }
    if vspace_map_frame(CPTR_SHELL_SVC_FRAME, shell_vspace, SVC_PAGE_VADDR, 0) == u64::MAX {
        con_fail!("[init] map shell svc page to shell vspace failed\\n");
    }
    SVC_PAGE_LIVE.store(true, Ordering::Release);''',
'''    // Lane-01 svc span (see SPAWN_REPLY_DATA above): two contiguous
    // frames at the same vaddrs in both spaces \u2014 init writes
    // `ls`/`tasks`/`cat`/`hexdump` replies, the shell reads them after
    // the reply. Read-only on the shell side so the console cannot
    // corrupt a reply mid-format. 8 KiB because a `cat` reply is bulk
    // file data, not a few listing lines.
    if retype_phase6_frame(CPTR_SHELL_SVC_FRAME) == u64::MAX {
        con_fail!("[init] shell svc frame retype failed\\n");
    }
    shell_svc = true;
    if frame_map(CPTR_SHELL_SVC_FRAME, SVC_PAGE_VADDR, FRAME_MAP_WRITE) == u64::MAX {
        con_fail!("[init] shell svc frame init map failed\\n");
    }
    unsafe {
        core::ptr::write_bytes(SVC_PAGE_VADDR as *mut u8, 0, 4096);
    }
    if vspace_map_frame(CPTR_SHELL_SVC_FRAME, shell_vspace, SVC_PAGE_VADDR, 0) == u64::MAX {
        con_fail!("[init] map shell svc page to shell vspace failed\\n");
    }
    // Upper half of the span - same treatment, adjacent vaddr.
    if retype_phase6_frame(CPTR_SHELL_SVC_FRAME_HI) == u64::MAX {
        con_fail!("[init] shell svc hi frame retype failed\\n");
    }
    shell_svc_hi = true;
    if frame_map(CPTR_SHELL_SVC_FRAME_HI, SVC_PAGE_VADDR + 4096, FRAME_MAP_WRITE) == u64::MAX {
        con_fail!("[init] shell svc hi frame init map failed\\n");
    }
    unsafe {
        core::ptr::write_bytes((SVC_PAGE_VADDR + 4096) as *mut u8, 0, 4096);
    }
    if vspace_map_frame(CPTR_SHELL_SVC_FRAME_HI, shell_vspace, SVC_PAGE_VADDR + 4096, 0) == u64::MAX {
        con_fail!("[init] map shell svc hi page to shell vspace failed\\n");
    }
    SVC_PAGE_LIVE.store(true, Ordering::Release);''')

open(PATH, 'wb').write(data.encode('utf-8'))
print('G ok')
