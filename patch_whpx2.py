p = 'kernel/logs/lane03/wait-all-storm-session.py'
text = open(p, 'rb').read().decode('utf-8')
# find whatever current qemu-args tail looks like
old = '''        "-display", "none", "-smp", "1",
        # WHPX when the host has it — TCG under multi-VM host
        # contention repeatedly killed QEMU mid-session; whpx is
        # stable and ~10x faster. Fall back to qemu64-TCG otherwise.
        "-accel", "whpx,kernel-irqchip=off", "-cpu", "max,+nx",
    ] if os.environ.get("LANE03_NO_WHPX") != "1" else [
        "-display", "none", "-cpu", "qemu64,+nx", "-smp", "1",
    ])'''
new = '''    ] + accel_args())'''
for e in ('\r\n', '\n'):
    o = old.replace('\n', e)
    n = new.replace('\n', e)
    if text.count(o) == 1:
        text = text.replace(o, n)
        break
else:
    raise AssertionError('tail not found')

old2 = '''def main():'''
new2 = '''def accel_args():
    # WHPX when the host has it — TCG under multi-VM host contention
    # repeatedly killed QEMU mid-session; whpx is stable and ~10x
    # faster. LANE03_NO_WHPX=1 falls back to the original TCG args.
    if os.environ.get("LANE03_NO_WHPX") != "1":
        return ["-accel", "whpx,kernel-irqchip=off", "-cpu", "max,+nx"]
    return ["-cpu", "qemu64,+nx"]


def main():'''
for e in ('\r\n', '\n'):
    o = old2.replace('\n', e)
    n = new2.replace('\n', e)
    if text.count(o) == 1:
        text = text.replace(o, n)
        open(p, 'wb').write(text.encode('utf-8'))
        print('accel_args wired')
        break
else:
    raise AssertionError('main not found')
