import os
import sys

ROOT = 'kernel/tests/r01a-host/src'
INS = 'let _generator_turn = crate::source_pins::generator_turn();'
total = 0
unhandled = []
files = []
for base, _dirs, names in os.walk(ROOT):
    for n in sorted(names):
        if n.endswith('.rs'):
            files.append(os.path.join(base, n))

for path in sorted(files):
    raw = open(path, encoding='utf-8', newline='').read()
    if 'Command::new("python3")' not in raw:
        continue
    lines = raw.splitlines(keepends=True)
    out = []
    changed = False
    for line in lines:
        if 'Command::new("python3")' in line:
            stripped = line.lstrip()
            if not stripped.startswith('let '):
                unhandled.append((path, stripped[:80]))
                out.append(line)
                continue
            indent = line[: len(line) - len(stripped)]
            eol = '\r\n' if line.endswith('\r\n') else '\n'
            out.append(indent + INS + eol)
            total += 1
            changed = True
        out.append(line)
    if changed:
        open(path, 'w', encoding='utf-8', newline='').write(''.join(out))

print('inserted %d turnstiles' % total)
print('unhandled sites: %d' % len(unhandled))
for p, s in unhandled[:5]:
    print('  ', p, '::', s)
