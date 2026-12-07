#!/usr/bin/env python3
"""Migrate duplicated census literals in kernel/tests/r01a-host to pins::*.

Dry-run by default; --apply writes. Only plain exact-count shapes are
rewritten (a literal compared with == against a live computation);
everything else is reported with a reason.
"""
import argparse
import re
import sys
from pathlib import Path

PINS_FILE = "pins.rs"

# (repo-relative path, kind) -> expression in the new pins module.
FILE_PINS = {
    ("kernel/src/cap/space.rs", "loc"): "crate::pins::SPACE_RS_LOC",
    ("kernel/src/cap/space.rs", "unsafe"): "crate::pins::SPACE_RS_UNSAFE",
    ("kernel/src/cap/space.rs", "lock"): "crate::pins::SPACE_RS_CDT_LOCKS",
    ("kernel/src/cap/cdt.rs", "loc"): "crate::pins::CDT_RS_LOC",
    ("kernel/src/cap/untyped.rs", "loc"): "crate::pins::UNTYPED_RS_LOC",
    ("kernel/src/cap/mod.rs", "loc"): "crate::pins::CAP_MOD_RS_LOC",
    ("kernel/src/cap/capability.rs", "loc"): "crate::pins::CAPABILITY_RS_LOC",
    ("kernel/src/cap/cnode.rs", "loc"): "crate::pins::CNODE_RS_LOC",
    ("kernel/src/cap/transfer_policy.rs", "loc"): "crate::pins::TRANSFER_POLICY_RS_LOC",
    ("init/src/loader.rs", "loc"): "crate::pins::INIT_LOADER_RS_LOC",
    ("libveridian/src/syscalls.rs", "loc"): "crate::pins::LIBVERIDIAN_SYSCALLS_RS_LOC",
    ("kernel/tests/r01a-host/src/lib.rs", "loc"): "crate::pins::R01A_LIB_RS_LOC",
}
CENSUS_4 = [
    "crate::pins::KERNEL_SRC_FILES",
    "crate::pins::KERNEL_SRC_LOC",
    "crate::pins::KERNEL_SRC_UNSAFE",
    "crate::pins::KERNEL_SRC_ASM",
]
CENSUS_2 = ["crate::pins::KERNEL_SRC_FILES", "crate::pins::KERNEL_SRC_LOC"]

SCOPE = re.compile(r'join\(\s*"kernel/src"\s*\)|recount_kernel_src|fn\s+kernel_census')
NUM = re.compile(r'[0-9][0-9_]*')
SUFFIX = re.compile(r'(?:usize|u64|u32|u16|u8|i64|i32)')
CONST = re.compile(r'const\s+([A-Za-z0-9_]+)\s*:\s*&str\s*=\s*"([^"]+)"')
LETVAR = re.compile(r'let\s+(?:mut\s+)?([A-Za-z0-9_]+)\s*=\s*(?:flat\()?&?read_anchor\(([A-Za-z0-9_]+)\)')


def states(text, pos, end):
    """Yield (i, c) for code characters after pos, skipping comments/strings.

    Also yields ('#', i, n) markers for comment starts so callers can tell
    code from trivia.  Simpler: yield (i, c, in_code) for every index.
    """
    in_block = in_str = False
    i = pos
    while i < end:
        c = text[i]
        n = text[i + 1] if i + 1 < end else ""
        if in_block:
            if c == "*" and n == "/":
                in_block = False
                i += 2
                continue
            i += 1
            continue
        if in_str:
            if c == "\\":
                i += 2
                continue
            if c == '"':
                in_str = False
            i += 1
            continue
        if c == "/" and n == "/":
            j = text.find("\n", i)
            i = end if j < 0 else j
            continue
        if c == "/" and n == "*":
            in_block = True
            i += 2
            continue
        if c == '"':
            in_str = True
            i += 1
            continue
        yield i, c
        i += 1


def value_numbers(text, lhs_pos, end):
    """Numeric tokens of the value tuple that follows a `(files, ...)` LHS."""
    depth = 0
    phase = 0
    nums = []
    last = -1
    for i, c in states(text, lhs_pos, end):
        if c == "(":
            depth += 1
            if phase == 1:
                phase = 2
            continue
        if c == ")":
            if phase == 2 and depth == 1:
                depth -= 1
                break
            depth -= 1
            if phase == 0 and depth == 0:
                phase = 1
            continue
        if phase == 0 and depth == 0 and c == ",":
            phase = 1
            continue
        if phase == 2 and depth == 1 and c.isdigit() and i > last:
            m = NUM.match(text, i)
            j = m.end()
            s = SUFFIX.match(text, j)
            if s:
                j = s.end()
            nums.append((i, j, m.group(0)))
            last = j - 1
    return nums


def code_at(text, pos):
    """True when pos is plain code (not comment/string)."""
    for i, c in states(text, 0, pos):
        pass
    # states() does not report the final position; re-scan the last char
    # class by asking whether any trivia covers pos.
    in_block = in_str = False
    i = 0
    while i < pos:
        c = text[i]
        n = text[i + 1] if i + 1 < len(text) else ""
        if in_block:
            if c == "*" and n == "/":
                in_block = False
                i += 2
                continue
            i += 1
            continue
        if in_str:
            if c == "\\":
                i += 2
                continue
            if c == '"':
                in_str = False
            i += 1
            continue
        if c == "/" and n == "/":
            j = text.find("\n", i)
            i = len(text) if j < 0 else j
            continue
        if c == "/" and n == "*":
            in_block = True
            i += 2
            continue
        if c == '"':
            in_str = True
        i += 1
    return not in_block and not in_str


def line_of(text, pos):
    return text.count("\n", 0, pos) + 1


def migrate(root, apply, only_matching, canonical):
    files = sorted(p for p in (root / "kernel/tests/r01a-host/src").rglob("*.rs"))
    edits = {}          # path -> list of (start, end, expr, old, line)
    skipped = []
    for path in files:
        rel = path.relative_to(root).as_posix()
        if path.name == PINS_FILE:
            continue
        text = path.open(encoding="utf-8", newline="").read()
        consts = dict(CONST.findall(text))
        var_list = []
        for ln0, l in enumerate(text.split("\n"), 1):
            mv = LETVAR.search(l)
            if mv:
                var_list.append((mv.group(1), ln0, mv.group(2)))
        local = []

        # 1) kernel/src census tuples.
        for m in re.finditer(r'\(files(?:\.len\(\))?,\s*(?:loc|unsafe)', text):
            if not code_at(text, m.start()):
                skipped.append((rel, line_of(text, m.start()), "comment/string mention"))
                continue
            window_end = min(len(text), m.start() + 6000)
            nums = value_numbers(text, m.start(), window_end)
            if len(nums) not in (2, 4):
                skipped.append((rel, line_of(text, m.start()), f"tuple arity {len(nums)}"))
                continue
            fn_start = text.rfind("\n    fn ", 0, m.start())
            if fn_start < 0:
                fn_start = text.rfind("\nfn ", 0, m.start())
            fn_text = text[fn_start if fn_start > 0 else 0:m.start()]
            paths = re.findall(r'join\(\s*"([^"]+)"\s*\)', fn_text)
            paths += [consts[x] for x in re.findall(r'rs_files\(([A-Za-z0-9_]+)\)', fn_text) if x in consts]
            sub = [p for p in paths if p.startswith("kernel/src/")]
            if sub:
                skipped.append((rel, line_of(text, m.start()), f"sub-scope {sub[-1]}"))
                continue
            if "kernel/src" not in paths and not SCOPE.search(fn_text):
                nums0 = value_numbers(text, m.start(), min(len(text), m.start() + 6000))
                plausible = len(nums0) >= 2 and 240 <= int(nums0[0][2].replace("_", "")) <= 260 and \
                    int(nums0[1][2].replace("_", "")) > 140_000
                if not plausible:
                    skipped.append((rel, line_of(text, m.start()), "scope not kernel/src"))
                    continue
                skipped.append((rel, line_of(text, m.start()), "NOTE scope assumed by value shape"))
                continue
            names = CENSUS_2 if len(nums) == 2 else CENSUS_4
            for (s, e, old), name in zip(nums, names):
                local.append((s, e, name, old, line_of(text, s)))

        # 2) per-file LoC / unsafe / lock pins.
        for ln, line in enumerate(text.split("\n"), 1):
            base = sum(len(x) + 1 for x in text.split("\n")[:ln - 1])
            kind = None
            if "lines().count()" in line and not line.lstrip().startswith("let "):
                kind = "loc"
            elif '"unsafe {"' in line:
                kind = "unsafe"
            elif '"CDT.lock()"' in line:
                kind = "lock"
            if not kind:
                continue
            anchor = None
            mm = re.search(r'read_anchor\(([A-Za-z0-9_]+)\)', line)
            if mm and mm.group(1) in consts:
                anchor = consts[mm.group(1)]
            if anchor is None:
                mv = re.search(r'([A-Za-z0-9_]+)\.(?:lines|matches)|(?:count_occurrences|count)\(\s*&([A-Za-z0-9_]+)', line)
                vn = mv.group(1) or mv.group(2) if mv else None
                if vn:
                    # nearest binding before this line (shadowing-safe)
                    binds = [b for b in var_list if b[0] == vn and b[1] < ln]
                    if binds and binds[-1][2] in consts:
                        anchor = consts[binds[-1][2]]
            expr = FILE_PINS.get((anchor, kind)) if anchor else None
            if not expr:
                continue
            # first number token after the counted expression, before the
            # statement's `;`; reject relational (non-exact) shapes.
            marker = "lines().count()" if kind == "loc" else ('"unsafe {"' if kind == "unsafe" else '"CDT.lock()"')
            pos = base + line.index(marker) + len(marker)
            chunk = ""
            for i, c in states(text, base, min(len(text), base + 1200)):
                if i < pos:
                    chunk += c
                    continue
                if c == ";":
                    break
                if c.isdigit():
                    m = NUM.match(text, i)
                    j = m.end()
                    s = SUFFIX.match(text, j)
                    if s:
                        j = s.end()
                    if ">=" in chunk or ">" in chunk.replace("=>", "") or "<" in chunk:
                        break
                    local.append((i, j, expr, m.group(0), line_of(text, i)))
                    break
                chunk += c
        # 3) loop-table rows: (CONST, N) under a lines().count() assert.
        if "lines().count()" in text:
            for m in re.finditer(r'\(([A-Z][A-Z0-9_]+),\s*([0-9][0-9_]*)(usize)?\)', text):
                anchor = consts.get(m.group(1))
                expr = FILE_PINS.get((anchor, "loc")) if anchor else None
                if not expr:
                    continue
                s = m.start(2)
                e = m.end(2)
                if m.group(3):
                    e = m.end(3)
                local.append((s, e, expr, m.group(2), line_of(text, s)))

        if local:
            edits[rel] = local

    changed_lines = 0
    per_file = []
    samples = []
    for rel, items in edits.items():
        lines = sorted({it[4] for it in items})
        changed_lines += len(lines)
        per_file.append((rel, len(lines), len(items)))
        if len(samples) < 2:
            text = (root / rel).open(encoding="utf-8", newline="").read().split("\n")
            for it in items[:2]:
                ln = it[4]
                samples.append(f"--- {rel}:{ln}\n- {text[ln-1]}\n+ {text[ln-1].replace(it[3], it[2], 1)}")
        if apply:
            text = (root / rel).open(encoding="utf-8", newline="").read()
            for s, e, expr, old, ln in sorted(items, key=lambda x: -x[0]):
                text = text[:s] + expr + text[e:]
            with (root / rel).open("w", encoding="utf-8", newline="") as fh: fh.write(text)

    mode = "APPLIED" if apply else "DRY-RUN"
    print(f"[{mode}] files touched: {len(edits)}  changed lines: {changed_lines}  "
          f"insertions: {changed_lines}  deletions: {changed_lines}")
    for rel, nl, nt in sorted(per_file, key=lambda x: -x[1]):
        print(f"  {nl:4d} lines ({nt} tokens)  {rel}")
    print("--- first 2 samples ---")
    for s in samples:
        print(s)
    print(f"--- skipped sites: {len(skipped)} ---")
    from collections import Counter
    for why, n in Counter(w for _, _, w in skipped).most_common():
        print(f"  [{n:3d}] {why}")
    for rel, ln, why in skipped:
        print(f"  {rel}:{ln}  {why}")


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", type=Path, required=True)
    ap.add_argument("--apply", action="store_true")
    ap.add_argument("--only-matching", action="store_true")
    ap.add_argument("--canonical", default="")
    a = ap.parse_args()
    migrate(a.repo.resolve(), a.apply, a.only_matching, a.canonical)


