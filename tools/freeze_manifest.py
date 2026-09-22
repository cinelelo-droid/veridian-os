#!/usr/bin/env python3
# freeze_manifest.py — Phase 40.4: derive the ABI-FREEZE-1.0 frozen surface.
#
# Derives a canonical text manifest from the frozen sources:
#   shared/src/syscall_abi.rs   — pub const twin + wire struct field lists
#   kernel/src/syscall/abi.rs   — kernel const twin + SyscallFrame family
#   kernel/src/syscall/mod.rs   — dispatch arm membership, cfg gates, reserved/
#                                 unknown return sentinels, cfg-block stubs
#   WIRE_SOURCES (§7)           — the §7 contract-internal wire files' pub
#                                 const surface (40-rev-corr watch extension:
#                                 the freeze doc quotes these values, so the
#                                 manifest now watches them — a drift FAILs;
#                                 versioning stays contract-internal, P40-R1)
#   docs/ring0/ABI-FREEZE-1.0.md — per-row freeze fields (§3), reserved rows
#                                 (§4), feature-conditional matrix (§5), wire
#                                 verdicts (§7), amendment record (§13)
#   docs/ring0/decisions/        — ARCH-DECISION-style amendment files
#
# The committed output is conformance/abi-freeze-1.0.manifest.txt; the gate is
# tools/check-abi-freeze.sh. Deterministic: fixed section order, file order for
# consts/arms, numeric order for rows, sorted decisions. No timestamps, no shas.
#
# Usage: freeze_manifest.py [--repo-root PATH] [-o OUTFILE]
#        (default: repo root = parent of this script; output = stdout)
import argparse
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
SHARED_ABI = "shared/src/syscall_abi.rs"
KERNEL_ABI = "kernel/src/syscall/abi.rs"
DISPATCH = "kernel/src/syscall/mod.rs"
FREEZE_DOC = "docs/ring0/ABI-FREEZE-1.0.md"
DECISIONS = "docs/ring0/decisions"

# §7 wire files — the contract-internal sources whose pub const surface the
# freeze doc's §7 verdicts quote (m-40rev-1 discharge, Phase 40-rev-corr).
# Order = the §7 table's; extraction is consts only (their own convention's
# versioning machinery stays contract-internal — the manifest watches values).
WIRE_SOURCES = [
    "shared/src/d3_contract.rs",
    "shared/src/d3_session.rs",
    "shared/src/spawn_contract.rs",
    "shared/src/assist_contract.rs",
    "shared/src/console_contract.rs",
    "shared/src/vbridge_contract.rs",
    "shared/src/ddenv.rs",
    "shared/src/inventory.rs",
    "shared/src/slot_layout.rs",
    "shared/src/g3_contract.rs",
    "shared/src/component_abi.rs",
    "shared/src/boot_info.rs",
]

CONST_RE = re.compile(r"^pub const ([A-Z0-9_]+)\s*:\s*(.+?)\s*=\s*(.*)$")
STRUCT_RE = re.compile(r"^pub struct ([A-Za-z0-9_]+)\s*\{")
FIELD_RE = re.compile(r"^\s*(pub(?:\([^)]*\))?\s+)?([a-z0-9_]+)\s*:\s*(.+?),")
ARM_RE = re.compile(r"^(.*?)\s*=>")
CFG_RE = re.compile(r"#\[cfg\((.*)\)\]")
SYS_TOK_RE = re.compile(r"SYS_[A-Z0-9_]+")
SENTINEL_RE = re.compile(r"^\s*(u64::MAX|SYS_ERR_[A-Z0-9_]+|0|1)\s*(?://.*)?$")


def norm(s):
    s = s.replace("\\|", "|")
    s = s.replace("`", "").replace("**", "")
    return re.sub(r"\s+", " ", s).strip()


def strip_comment(s):
    return s.split("//", 1)[0].strip()


def decl_end(parts):
    """The accumulated expr through its declaration-terminating `;` — a `;`
    at bracket depth 0 and outside a `//` comment — or None while incomplete.
    A `= v; // note` line completes on itself: the comment never makes the
    joiner swallow the next `pub const`."""
    depth, kept = 0, []
    for part in parts:
        j = 0
        while j < len(part):
            if part[j : j + 2] == "//":
                break  # comment runs to end of this line only
            ch = part[j]
            if ch in "([{":
                depth += 1
            elif ch in ")]}":
                depth -= 1
            elif ch == ";" and depth == 0:
                return " ".join(kept + [part[: j + 1]])
            j += 1
        kept.append(part[:j])
    return None


def collect_consts(text):
    """pub const NAME: TYPE = EXPR; — EXPR may span lines (array literals)."""
    out = []
    lines = text.splitlines()
    i = 0
    while i < len(lines):
        m = CONST_RE.match(lines[i].strip())
        if not m:
            i += 1
            continue
        name, ty, expr = m.groups()
        parts = [expr]
        while decl_end(parts) is None and i + 1 < len(lines):
            i += 1
            parts.append(lines[i].strip())
        expr = decl_end(parts) or " ".join(parts)
        expr = strip_comment(expr.rstrip(";").rstrip())
        expr = re.sub(r"\s+", " ", expr)
        out.append(f"{name}: {norm(ty)} = {expr}")
        i += 1
    return out


def collect_structs(text):
    """pub struct NAME { pub f: T, ... } — wire field lists."""
    out = []
    lines = text.splitlines()
    i = 0
    while i < len(lines):
        m = STRUCT_RE.match(lines[i].strip())
        if not m:
            i += 1
            continue
        name = m.group(1)
        fields = []
        i += 1
        while i < len(lines) and not lines[i].strip().startswith("}"):
            fm = FIELD_RE.match(lines[i])
            if fm:
                vis = (fm.group(1) or "").strip()
                suffix = "" if vis == "pub" else f" ({vis or 'private'})"
                fields.append(f"{fm.group(2)}: {norm(fm.group(3))}{suffix}")
            i += 1
        out.append(f"{name} {{{'; '.join(fields)}}}")
        i += 1
    return out


def block_tail(body, i):
    """`#[cfg(...)]` at body[i] followed by `{ ... }` → (sentinel|None, end_idx).
    Sentinel = the block's last bare expression (`u64::MAX`/`SYS_ERR_*`/`0`/`1`).
    Returns (None, i) when the attr is not followed by a block."""
    j = i + 1
    while j < len(body) and not body[j].strip():
        j += 1
    if j >= len(body) or body[j].strip() != "{":
        return None, i
    d, k, inner = 1, j + 1, []
    while k < len(body):
        d += body[k].count("{") - body[k].count("}")
        if d == 0:
            break
        inner.append(body[k])
        k += 1
    for il in reversed(inner):
        sm = SENTINEL_RE.match(il)
        if sm:
            return sm.group(1), k + 1
        if il.strip():
            break
    return None, k + 1


def collect_dispatch(text):
    """Parse the `let ret = match syscall_num` block in mod.rs.

    Per arm: pattern membership (SYS_* token chains incl. multi-line `|`
    chains), arm-level cfg attrs, cfg-block markers inside the body
    (`cfg-block`), sentinel-tailed stubs and bare cfg'd sentinel expressions
    (`stub`), and the body's tail sentinel (`tail`). Plus the reserved-typed
    and wildcard returns.
    """
    lines = text.splitlines()
    start = next(i for i, ln in enumerate(lines) if "match syscall_num" in ln)
    end = next(i for i in range(start, len(lines)) if lines[i].startswith("    };"))
    body = lines[start + 1 : end]

    arms = []          # (name, cfg_expr or None, body_range (lo, hi) or None)
    reserved_ret = unknown_ret = None
    pending_cfg = None
    pending_pat = []
    i = 0
    while i < len(body):
        ln = body[i]
        stripped = ln.strip()
        indent = len(ln) - len(ln.lstrip())
        cm = CFG_RE.search(stripped)
        if indent == 8 and cm:
            pending_cfg = cm.group(1)
            i += 1
            continue
        if indent == 8 and "=>" not in ln and "SYS_" in ln:
            pending_pat += SYS_TOK_RE.findall(ln)
            i += 1
            continue
        if indent == 8 and "=>" in ln:
            pat = strip_comment(ARM_RE.match(stripped).group(1))
            toks = pending_pat + SYS_TOK_RE.findall(pat)
            pending_pat = []
            j = i + 1
            while j < len(body) and not body[j].strip():
                j += 1
            # arm body = up to the first non-blank line at indent <= 8
            k = j
            while k < len(body):
                bl = len(body[k]) - len(body[k].lstrip())
                if bl <= 8 and body[k].strip():
                    break
                k += 1
            if stripped.startswith("_"):
                name = "_"
                for bl_ in body[j:k]:
                    sm = SENTINEL_RE.match(bl_)
                    if sm:
                        unknown_ret = sm.group(1)
            else:
                name = " | ".join(toks) if toks else pat
                arms.append((name, pending_cfg, (j, k)))
                if "SYS_DMA_RESERVED_67" in toks:
                    for bl_ in body[j:k]:
                        if "SYS_ERR_DMA_UNSUPPORTED" in bl_:
                            reserved_ret = "SYS_ERR_DMA_UNSUPPORTED"
                        elif "u64::MAX" in bl_:
                            reserved_ret = reserved_ret or "u64::MAX"
            pending_cfg = None
            i = k
            continue
        i += 1

    out = []
    for name, cfg, rng in arms:
        out.append(f"arm {name}" + (f" cfg({norm(cfg)})" if cfg else ""))
    for name, _cfg, rng in arms:
        if rng is None:
            continue
        lo, hi = rng
        j = lo
        while j < hi:
            cm = CFG_RE.search(body[j])
            if cm:
                sentinel, nxt = block_tail(body, j)
                if nxt != j:
                    if sentinel:
                        out.append(f"stub {name} cfg({norm(cm.group(1))}) -> {sentinel}")
                    else:
                        out.append(f"cfg-block {name} cfg({norm(cm.group(1))})")
                    j = nxt
                    continue
                # bare cfg'd sentinel expression (the success-shaped no-op)
                k = j + 1
                while k < hi and not body[k].strip():
                    k += 1
                if k < hi:
                    sm = SENTINEL_RE.match(body[k])
                    if sm:
                        out.append(f"stub {name} cfg({norm(cm.group(1))}) -> {sm.group(1)}")
            j += 1
        # tail sentinel: last bare expression before the arm's close
        for il in reversed(body[lo:hi]):
            if not il.strip() or il.strip() == "}":
                continue
            sm = SENTINEL_RE.match(il)
            if sm:
                out.append(f"tail {name} -> {sm.group(1)}")
            break
    if reserved_ret:
        out.append(f"reserved-typed-return {reserved_ret}")
    if unknown_ret:
        out.append(f"unknown-return {unknown_ret}")
    out.append(f"arms = {len(arms)}")
    out.append(f"members = {sum(len(a[0].split(' | ')) for a in arms)}")
    return out


def doc_sections(text):
    """Split freeze doc into {##-numbered heading: [lines]}."""
    secs, cur = {}, None
    for ln in text.splitlines():
        m = re.match(r"^## (\d+)\.", ln)
        if m:
            cur = m.group(1)
            secs[cur] = []
        elif cur is not None:
            secs[cur].append(ln)
    return secs


def table_rows(lines, first_cell_digit=True):
    """Yield '|'-table data rows (skip header `| --- |` / `| Name ...`)."""
    for ln in lines:
        if not ln.lstrip().startswith("|"):
            continue
        cells, cur, esc = [], "", False
        for ch in ln.strip().strip("|"):
            if ch == "|" and not esc:
                cells.append(norm(cur))
                cur = ""
            else:
                cur += ch
            esc = ch == "\\" and not esc
            if ch != "\\":
                esc = False
        cells.append(norm(cur))
        if not cells or cells[0].startswith("-") or cells[0] in ("#", "Record", "Wire", "Build profile"):
            continue
        if first_cell_digit and not cells[0].isdigit():
            continue
        yield cells


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo-root", default=str(REPO))
    ap.add_argument("-o", "--output", default="-")
    a = ap.parse_args()
    root = Path(a.repo_root)

    shared = (root / SHARED_ABI).read_text(encoding="utf-8")
    kern = (root / KERNEL_ABI).read_text(encoding="utf-8")
    disp = (root / DISPATCH).read_text(encoding="utf-8")
    doc = (root / FREEZE_DOC).read_text(encoding="utf-8")
    decisions = sorted(p.name for p in (root / DECISIONS).iterdir() if p.is_file())
    secs = doc_sections(doc)

    m = []
    m.append("# abi-freeze-1.0 manifest — derived, do not hand-edit")
    m.append(
        f"# sources: {SHARED_ABI} {KERNEL_ABI} {DISPATCH} "
        f"{' '.join(WIRE_SOURCES)} {FREEZE_DOC} {DECISIONS}/"
    )

    m.append("\n[consts shared/src/syscall_abi.rs]")
    m += collect_consts(shared)
    m.append("\n[consts kernel/src/syscall/abi.rs]")
    m += collect_consts(kern)
    m.append("\n[structs shared/src/syscall_abi.rs]")
    m += collect_structs(shared)
    m.append("\n[structs kernel/src/syscall/abi.rs]")
    m += collect_structs(kern)
    m.append("\n[dispatch kernel/src/syscall/mod.rs]")
    m += collect_dispatch(disp)

    for wire in WIRE_SOURCES:
        m.append(f"\n[consts {wire}]")
        m += collect_consts((root / wire).read_text(encoding="utf-8"))

    m.append("\n[rows docs/ring0/ABI-FREEZE-1.0.md §3]")
    for c in table_rows(secs["3"]):
        m.append(f"row {c[0]} = " + " | ".join(c[1:]))
    m.append("\n[reserved docs/ring0/ABI-FREEZE-1.0.md §4]")
    for c in table_rows(secs["4"]):
        m.append(f"reserved {c[0]} = " + " | ".join(c[1:]))
    m.append("\n[feature-matrix docs/ring0/ABI-FREEZE-1.0.md §5]")
    for c in table_rows(secs["5"], first_cell_digit=False):
        m.append(" | ".join(c))
    m.append("\n[wires docs/ring0/ABI-FREEZE-1.0.md §7]")
    for c in table_rows(secs["7"], first_cell_digit=False):
        m.append(" | ".join(c))

    m.append("\n[amendments docs/ring0/ABI-FREEZE-1.0.md §13]")
    for c in table_rows(secs["13"], first_cell_digit=False):
        m.append(" | ".join(c))
    m.append("\n[decisions docs/ring0/decisions]")
    m += decisions

    out = "\n".join(m) + "\n"
    if a.output == "-":
        sys.stdout.write(out)
    else:
        Path(a.output).write_text(out, encoding="utf-8")


if __name__ == "__main__":
    main()
