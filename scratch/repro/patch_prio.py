p = 'init/src/main.rs'
d = open(p, 'r', encoding='utf-8', newline='').read()
old = (
    '    if shell_stack == u64::MAX {\n'
    '        con_fail!("[init] shell TCB configure failed\\n");\n'
    '    }\n'
    '\n'
    '    // 9. Start Keyboard Driver IPC bridge'
)
new = (
    '    if shell_stack == u64::MAX {\n'
    '        con_fail!("[init] shell TCB configure failed\\n");\n'
    '    }\n'
    '\n'
    '    // LANE-01 shell starvation (the producer half of the LANE-04\n'
    '    // console-starvation fix): the shell rides the same default\n'
    '    // 128-priority band as the CPU-bound agent/yield floods, and every\n'
    '    // c2p push retry is a yield - a saturated ready queue hands it ~one\n'
    '    // slice per ~8 s under TCG, so a >128 B response (the 768 B dmesg\n'
    "    // window + trailer + prompt) takes ~a minute to flush and the\n"
    "    // scripted-shell gate's 48 s per-step budget expires mid-write.\n"
    "    // 140 sits above the flood band but below the console's 144, so the\n"
    '    // drain side still wins a tie and the pipe never inverts; the\n'
    "    // shell's work is short input-driven bursts, so the boost cannot\n"
    '    // starve the pool.\n'
    '    if tcb_set_priority(CPTR_SHELL_TCB, 140) == u64::MAX {\n'
    '        con_fail!("[init] shell TCB set-priority failed\\n");\n'
    '    }\n'
    '\n'
    '    // 9. Start Keyboard Driver IPC bridge'
)
assert d.count(old) == 1, d.count(old)
open(p, 'w', encoding='utf-8', newline='').write(d.replace(old, new))
print('patched')
