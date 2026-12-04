"""Add encoding="utf-8" to every Path.read_text()/write_text() call under
docs/verification — the generators slice UTF-8 kernel sources and emit
box-drawing characters, so a Windows default cp1252 codec both mis-reads
the sources and writes non-UTF-8 Rust that rustc then refuses.

Mechanical, platform-neutral: explicit UTF-8 is what the scripts already
got on a Linux host.
"""
import glob
import py_compile

BACKSLASH = chr(92)


def add_encoding(src, needle):
    out, i, n = [], 0, 0
    while True:
        j = src.find(needle, i)
        if j < 0:
            out.append(src[i:])
            break
        out.append(src[i:j])
        k = j + len(needle)
        depth, quote, esc = 1, None, False
        while k < len(src) and depth:
            c = src[k]
            if quote:
                if esc:
                    esc = False
                elif c == BACKSLASH:
                    esc = True
                elif c == quote:
                    quote = None
            else:
                if c in ('"', "'"):
                    quote = c
                elif c in "([{":
                    depth += 1
                elif c in ")]}":
                    depth -= 1
            k += 1
        close = k - 1
        inner = src[j + len(needle):close].strip()
        ins = ', encoding="utf-8"' if inner else 'encoding="utf-8"'
        out.append(src[j:close] + ins)
        out.append(src[close])
        i = close + 1
        n += 1
    return "".join(out), n


changed = []
for p in sorted(glob.glob("docs/verification/*.py")):
    s = open(p, encoding="utf-8").read()
    total = 0
    for needle in (".read_text(", ".write_text("):
        s, c = add_encoding(s, needle)
        total += c
    if total:
        open(p, "w", encoding="utf-8", newline="\n").write(s)
        changed.append((p, total))
for p, _ in changed:
    py_compile.compile(p, doraise=True)
print(changed)
print("py_compile: ok")
