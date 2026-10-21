import io
p = 'init/src/main.rs'
s = io.open(p, encoding='utf-8').read()

# 1) Constants next to the spawn-srv stack defs.
anchor = """const CPTR_SPAWN_STACK_FRAME_BASE: u64 = 2100;
const SPAWN_SRV_STACK_PAGES: u64 = 16;
const SPAWN_SRV_STACK_VADDR: u64 = 0x9500_0000;"""
print('anchor count:', s.count(anchor))
if s.count(anchor) == 1:
    new = anchor + """

/// Explicit interactive-thread stacks (lane-02 r5). The console and
/// shell threads used to ride the kernel's auto-provisioned single
/// 4 KiB stack page + guard (SYS_TCB_CONFIGURE with stack_top = 0):
/// the deepest measured shell chain - `shell_main -> execute_command
/// -> shell_dmesg -> shell_syscall` - ran the guard over twice on this
/// branch (deterministic ring-3 #PF with fault_addr == RSP parking
/// the thread; the console's c2p drain wedged behind it), and the
/// earlier `dmesg` fix's own comment records the same signature. Give
/// both threads an explicit 8-page (32 KiB) stack mapped into their
/// OWN VSpace before configure - the spawn service's 64 KiB pattern -
/// with the page below left unmapped as the natural guard. VADDRs sit
/// above the SVC span (0x9400_0000) inside each thread's private
/// VSpace, so the same constant is safe for both.
const CPTR_CON_STACK_FRAME_BASE: u64 = 2150;
const CON_STACK_PAGES: u64 = 8;
const CON_STACK_VADDR: u64 = 0x9800_0000;
const CPTR_SHELL_STACK_FRAME_BASE: u64 = 2160;
const SHELL_STACK_PAGES: u64 = 8;
const SHELL_STACK_VADDR: u64 = 0x9800_0000;"""
    s = s.replace(anchor, new)

# 2) Console TCB configure - find by anchors, then splice.
i = s.find('let con_stack = tcb_configure(')
j = s.find('if con_stack == u64::MAX {', i)
k = s.find('}', s.find('con_fail!', j))  # end of if-block '{'
# locate the closing '}' of the if-block: find '    }' after con_fail line
end = s.find('\n    }\n', j)
seg = s[i:end+6]
print('CON BLOCK:', repr(seg[:80]), '...', repr(seg[-60:]))
new_con = '''// Explicit 8-page console stack (see CPTR_CON_STACK_FRAME_BASE):
    // the auto-provisioned 4 KiB page was measured under 0x60 bytes
    // from its guard on the deepest shell chain, and the console's
    // c2p drain shares the same one-page budget.
    let mut con_spi = 0u64;
    while con_spi < CON_STACK_PAGES {
        let slot = CPTR_CON_STACK_FRAME_BASE + con_spi;
        let vaddr = CON_STACK_VADDR + con_spi * 4096;
        if retype_phase6_frame(slot) == u64::MAX
            || vspace_map_frame(slot, con_vspace, vaddr, FRAME_MAP_WRITE) == u64::MAX
        {
            con_fail!("[init] console stack frame map failed\\n");
        }
        con_spi += 1;
    }
    let con_stack = tcb_configure(
        CPTR_CON_TCB,
        console_server_entry_addr(),
        CON_STACK_VADDR + CON_STACK_PAGES * 4096,
        con_vspace,
        CPTR_CON_CSPACE_ROOT,
    );
    if con_stack == u64::MAX {
        con_fail!("[init] console TCB configure failed\\n");
    }'''
s = s.replace(seg, new_con, 1)

# 3) Shell TCB configure - same splice.
i = s.find('let shell_stack = tcb_configure(')
j = s.find('if shell_stack == u64::MAX {', i)
end = s.find('\n    }\n', j)
seg = s[i:end+6]
print('SHELL BLOCK:', repr(seg[:80]), '...', repr(seg[-60:]))
new_shell = '''// Explicit 8-page shell stack (see CPTR_SHELL_STACK_FRAME_BASE):
    // `dmesg`'s render chain overflowed the 4 KiB auto-provision
    // twice - fault_addr == RSP inside shell_syscall - so the stack
    // is provisioned here, not by the kernel's default page.
    let mut shell_spi = 0u64;
    while shell_spi < SHELL_STACK_PAGES {
        let slot = CPTR_SHELL_STACK_FRAME_BASE + shell_spi;
        let vaddr = SHELL_STACK_VADDR + shell_spi * 4096;
        if retype_phase6_frame(slot) == u64::MAX
            || vspace_map_frame(slot, shell_vspace, vaddr, FRAME_MAP_WRITE) == u64::MAX
        {
            con_fail!("[init] shell stack frame map failed\\n");
        }
        shell_spi += 1;
    }
    let shell_stack = tcb_configure(
        CPTR_SHELL_TCB,
        shell_entry_addr(),
        SHELL_STACK_VADDR + SHELL_STACK_PAGES * 4096,
        shell_vspace,
        CPTR_SHELL_CSPACE_ROOT,
    );
    if shell_stack == u64::MAX {
        con_fail!("[init] shell TCB configure failed\\n");
    }'''
s = s.replace(seg, new_shell, 1)

io.open(p, 'w', encoding='utf-8', newline='').write(s)
print('written')
