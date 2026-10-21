p = 'init/src/main.rs'
d = open(p, 'r', encoding='utf-8', newline='').read()
old = (
    "/// `kill <idx>`: full teardown of a run-spawn row. Order:\n"
    "///   1. SYS_TCB_DELETE on the row's TCB cap — the kernel unbinds the\n"
)
new = (
    "/// `kill <idx>`: full teardown of a run-spawn row. Order:\n"
    "///   1. SYS_TCB_DELETE on the row's TCB cap (bounded-retry via\n"
    "///      `tcb_kill_bounded` — a mid-switch refusal is transient, so\n"
    "///      the op retries across yields before ever reporting\n"
    "///      KILL_FAILED) — the kernel unbinds the\n"
)
assert d.count(old) == 1, d.count(old)
open(p, 'w', encoding='utf-8', newline='').write(d.replace(old, new))
print('patched')
