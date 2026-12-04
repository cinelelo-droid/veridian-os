import re, collections, sys

L = 'kernel/logs/lane3/r01a-host-windows-run.log'
lines = open(L, encoding='utf-8', errors='replace').read().split('\n')
pat = re.compile(r"^thread '([^']+)'(?: \(\d+\))? panicked at ([^:]+:\d+:\d+):?$")
panics = collections.defaultdict(list)
for i, l in enumerate(lines):
    m = pat.match(l.strip())
    if not m:
        continue
    name, loc = m.group(1), m.group(2)
    msg = []
    for j in range(i + 1, min(i + 6, len(lines))):
        s = lines[j].strip()
        if (not s or s.startswith('thread ') or s.startswith('test ')
                or s.startswith('note:') or s == 'stack backtrace:'):
            break
        msg.append(s)
    panics[name].append((loc, ' | '.join(msg)))

failed = [re.match(r'^test (\S+) \.\.\. FAILED$', l).group(1)
          for l in lines if re.match(r'^test \S+ \.\.\. FAILED$', l)]

BS = chr(92)  # backslash


def pick(pred):
    out = []
    for t in failed:
        loc, msg = (panics.get(t) or [('<none>', '')])[0]
        if 'poison' in msg.lower():
            continue
        if pred(t, loc, msg):
            out.append((t, loc, msg))
    return out


sep = pick(lambda t, l, m: BS in m and not re.search(r'(?i)drif|census|window', m))
print('== path-separator-ish (%d) ==' % len(sep))
for t, l, m in sep[:10]:
    print('  %s\n     %s :: %s' % (t, l, m[:170]))

ex = pick(lambda t, l, m: re.search(r'(?i)permission|exec bit|executable|chmod|os error 5', m) is not None)
print('== posix-mode (%d) ==' % len(ex))
for t, l, m in ex[:12]:
    print('  %s\n     %s :: %s' % (t, l, m[:170]))

en = pick(lambda t, l, m: re.search(r'(?i)utf-?8|decode|invalid byte|char boundary|non-ascii', m) is not None)
print('== encoding (%d) ==' % len(en))
for t, l, m in en[:12]:
    print('  %s\n     %s :: %s' % (t, l, m[:170]))

io = pick(lambda t, l, m: re.search(r'os error 2|os error 3|No such file', m) is not None)
print('== io-not-found (%d) ==' % len(io))
for t, l, m in io[:10]:
    print('  %s\n     %s :: %s' % (t, l, m[:170]))
