"""Wrap the first argument of every `Path.write_text(...)` call in
`rust_paths(...)` and add the shim import, across docs/verification/*.py.

The transform is a no-op for JSON writes (they carry no path
attributes); it exists so every generated Rust file gets forward-slash
`#[path="..."]` attributes on a Windows host, which is what the Linux
CI already produced.
"""
import glob
import py_compile

BACKSLASH = chr(92)
IMPORT = "from _wincompat import rust_paths"


def wrap_simple(src):
    """Wrap the first argument of each `.write_text(...)` call."""
    needle = ".write_text("
    res, i, n = [], 0, 0
    while True:
        j = src.find(needle, i)
        if j < 0:
            res.append(src[i:])
            return "".join(res), n
        res.append(src[i:j + len(needle)])
        k = j + len(needle)
        depth, quote, esc = 0, None, False
        while k < len(src):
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
                    if depth == 0:
                        break
                    depth -= 1
                elif c == "," and depth == 0:
                    break
            k += 1
        arg = src[j + len(needle):k]
        if arg.lstrip().startswith("rust_paths("):
            res.append(arg)
        else:
            res.append("rust_paths(" + arg + ")")
            n += 1
        i = k


changed = []
for p in sorted(glob.glob("docs/verification/*.py")):
    if p.endswith("_wincompat.py"):
        continue
    s = open(p, encoding="utf-8").read()
    s2, n = wrap_simple(s)
    if n:
        if IMPORT not in s2:
            lines = s2.split("\n")
            inserted = False
            for idx, line in enumerate(lines):
                if line.startswith("import ") or line.startswith("from "):
                    lines.insert(idx, IMPORT)
                    inserted = True
                    break
            if not inserted:
                lines.insert(0, IMPORT)
            s2 = "\n".join(lines)
        open(p, "w", encoding="utf-8", newline="\n").write(s2)
        changed.append((p, n))
for p, _ in changed:
    py_compile.compile(p, doraise=True)
print(changed)
print("py_compile: ok")
