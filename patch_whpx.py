p = 'kernel/logs/lane03/wait-all-storm-session.py'
text = open(p, 'rb').read().decode('utf-8')
old = '''        "-display", "none", "-cpu", "qemu64,+nx", "-smp", "1",
        # Capture guest resets / triple faults / exception storms —
        # QEMU exits silently under -no-reboot when the guest resets.
        "-d", "int,guest_errors", "-D", LOG + ".qemu-dbg",
    ])'''
new = '''        "-display", "none", "-smp", "1",
        # WHPX when the host has it — TCG under multi-VM host
        # contention repeatedly killed QEMU mid-session; whpx is
        # stable and ~10x faster. Fall back to qemu64-TCG otherwise.
        "-accel", "whpx,kernel-irqchip=off", "-cpu", "max,+nx",
    ] if os.environ.get("LANE03_NO_WHPX") != "1" else [
        "-display", "none", "-cpu", "qemu64,+nx", "-smp", "1",
    ])'''
for e in ('\r\n', '\n'):
    o = old.replace('\n', e)
    n = new.replace('\n', e)
    if text.count(o) == 1:
        text = text.replace(o, n)
        open(p, 'wb').write(text.encode('utf-8'))
        print('whpx toggle added')
        break
else:
    raise AssertionError('no match')
