import io, re, sys

path = sys.argv[1]
src = io.open(path, encoding='utf-8').read()
pat = re.compile(r'\*b"((?:[^"\\]|\\.)*)"\s*(?:as \*const u8\s*,)?\s*(\d+)\s*,', re.S)

def dec(b):
    out = 0
    i = 0
    while i < len(b):
        if b[i] != '\\':
            out += 1
            i += 1
            continue
        n = b[i+1]
        if n in 'rtn0' or n in "\\'\"":
            out += 1
            i += 2
        elif n == 'x':
            out += 1
            i += 4
        else:
            out += 1
            i += 2
    return out

bad = []
for m in pat.finditer(src):
    body, count = m.group(1), int(m.group(2))
    r = dec(body)
    if r != count:
        line = src[:m.start()].count('\n') + 1
        bad.append((line, r, count, body[:60]))
print(f'{len(bad)} mismatches in {path}')
for x in bad:
    print(' ', x)
