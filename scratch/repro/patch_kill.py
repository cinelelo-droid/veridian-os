p = 'init/src/main.rs'
d = open(p, 'r', encoding='utf-8', newline='').read()
old = (
    "    let tcb_slot = 251 + idx * 10;\n"
    "    if tcb_delete(tcb_slot) == u64::MAX {\n"
    "        print(\"[spawn-srv] kill refused (thread busy/mid-switch)\\n\");\n"
    "        return SPAWN_REPLY_KILL_FAILED;\n"
    "    }\n"
)
new = (
    "    let tcb_slot = 251 + idx * 10;\n"
    "    // Bounded kill (lane-07's tcb_kill_bounded): suspend first, then\n"
    "    // retry TCB_DELETE across yields. A one-shot delete landing in the\n"
    "    // target's mid-switch window refuses (\"thread busy\"), which the\n"
    "    // shell reports as a transient — the faster post-prio-140 shell\n"
    "    // now reaches `kill` inside that window reliably, so the retry\n"
    "    // the reply contract always promised is driven server-side.\n"
    "    if !tcb_kill_bounded(tcb_slot) {\n"
    "        print(\"[spawn-srv] kill refused (thread busy/mid-switch)\\n\");\n"
    "        return SPAWN_REPLY_KILL_FAILED;\n"
    "    }\n"
)
assert d.count(old) == 1, d.count(old)
open(p, 'w', encoding='utf-8', newline='').write(d.replace(old, new))
print('patched')
