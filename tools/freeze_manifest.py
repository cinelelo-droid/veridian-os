#!/usr/bin/env python3
# freeze_manifest.py — Phase 40.4: derive the ABI-FREEZE-1.0 frozen surface.
#
# Derives a canonical text manifest from the frozen sources:
#   shared/src/syscall_abi.rs   — pub const twin + wire struct field lists
#   kernel/src/syscall/abi.rs   — kernel const twin + SyscallFrame family
#   kernel/src/syscall/mod.rs   — dispatch arm membership, cfg gates, reserved/
#                                 unknown return sentinels, cfg-block stubs,
#                                 per-arm body hashes, match-site count
#   WIRE_SOURCES (§7)           — the §7 contract-internal wire files
#   docs/ring0/ABI-FREEZE-1.0.md — per-row freeze fields (§3), reserved rows
#                                 (§4), feature-conditional matrix (§5), wire
#                                 verdicts (§7), amendment record (§13); every
#                                 other numbered section is content-hashed, and
#                                 the extracted sections' non-table prose too
#   docs/ring0/decisions/        — ARCH-DECISION-style amendment files, hashed
#
# a-evid-corr (F-EVID-1-2): the watch set is no longer const-only. Every
# watched .rs source is enumerated for `pub`/`pub(...)` consts, type aliases,
# structs (named/tuple/unit, with `#[repr]` attrs), enums (variants +
# discriminants + reprs), fns (impl-qualified signatures), statics and trait
# names; dispatch arms carry a normalized-body sha256; doc sections outside
# the row-extracted tables carry a prose sha256; decision files carry a
# content sha256 (filenames were unobservable to edits — F-EVID-1-1's
# fabricated-marker escape). The diff gate treats every new section as normal
# rows: identical→PASS, drift without a naming marker→FAIL (check_abi_scope.py).
# Named residual bounds: implementation-private decls (no pub marker),
# macro-generated items, `use` decls, fn-local items, `derive`/`doc` attr
# content, and comment-only body edits (bodies hash normalized).
# evid-rev-1 census additions (F-EVID-REV-1-3): `pub union`s, lowercase
# `pub const`/`pub static` names (the regex wants [A-Z0-9_]+), `pub
# extern` blocks, `impl` heads spanning lines or carrying generics/where
# clauses (the impl never registers, so members are skipped wholesale),
# and `pub struct`/`pub enum` heads whose `{` lands on a later line
# (emitted as `NAME ;` unit rows — fields invisible). None is live in
# the watched set today — the bound is named, not unsafe.
#
# The committed output is conformance/abi-freeze-1.0.manifest.txt; the gate is
# tools/check-abi-freeze.sh. Deterministic: fixed section order, file order for
# decls/arms, numeric order for rows, sorted decisions. No timestamps.
#
# Usage: freeze_manifest.py [--repo-root PATH] [-o OUTFILE]
#        (default: repo root = parent of this script; output = stdout)
import argparse
import hashlib
import re
import subprocess
import sys
import tempfile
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

ITEM_VIS = r"pub(?:\((?P<vis>[^)]*)\))?\s+"
# a-conf-corr/F-CONF-1-11: const/static names widen to the full ident
# alphabet — a lowercase `pub const foo` was invisible to the freeze.
CONST_RE = re.compile(r"^" + ITEM_VIS + r"const\s+([A-Za-z_][A-Za-z0-9_]*)\s*:\s*(.+?)\s*=\s*(.*)$")
STRUCT_RE = re.compile(r"^" + ITEM_VIS + r"struct\s+([A-Za-z0-9_]+)")
ENUM_RE = re.compile(r"^" + ITEM_VIS + r"enum\s+([A-Za-z0-9_]+)")
FN_RE = re.compile(
    r"^" + ITEM_VIS + r"(?:(?:const|async|unsafe)\s+|extern\s+\"[^\"]*\"\s+)*fn\s+([A-Za-z0-9_]+)"
)
STATIC_RE = re.compile(r"^" + ITEM_VIS + r"static\s+([A-Za-z_][A-Za-z0-9_]*)\s*:\s*(.+?)\s*=\s*(.*)$")
TYPEALIAS_RE = re.compile(r"^" + ITEM_VIS + r"type\s+([A-Za-z0-9_]+)")
TRAIT_RE = re.compile(r"^" + ITEM_VIS + r"trait\s+([A-Za-z0-9_]+)")
FIELD_RE = re.compile(r"^\s*(pub(?:\([^)]*\))?\s+)?([a-z0-9_]+)\s*:\s*(.+?),")
# a-conf-corr/F-CONF-1-11: the LAST field of a braced body may carry no
# trailing comma — a comma-less `name: ty` still emits a field row.
FIELD_TAIL_RE = re.compile(r"^\s*(pub(?:\([^)]*\))?\s+)?([a-z0-9_]+)\s*:\s*(.+?)$")
ARM_RE = re.compile(r"^(.*?)\s*=>")
CFG_RE = re.compile(r"#\[cfg\((.*)\)\]")
SYS_TOK_RE = re.compile(r"SYS_[A-Z0-9_]+")
SENTINEL_RE = re.compile(r"^\s*(u64::MAX|SYS_ERR_[A-Z0-9_]+|0|1)\s*(?://.*)?$")
IMPL_RE = re.compile(r"^(?:unsafe\s+)?impl(?:<[^>]*>)?\s+(.+?)\s*\{")
ATTR_RE = re.compile(r"^#\[(.+?)\]\s*$")
REPR_INNER_RE = re.compile(r"^repr\(([^)]*)\)")
CFG_INNER_RE = re.compile(r"^cfg\((.*)\)")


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


def strip_noise(line):
    """Line minus `//` comment, string and char literals — for delimiter math
    only (emitted rows keep the original text)."""
    s = line.split("//", 1)[0]
    s = re.sub(r'"(?:[^"\\]|\\.)*"', '""', s)
    s = re.sub(r"'(?:[^'\\]|\\.)'", "' '", s)
    return s


def bd(line):
    s = strip_noise(line)
    return s.count("{") - s.count("}")


def vis_sfx(vis):
    """Visibility marker for a row: bare `pub` records nothing, every other
    visibility records ` (pub(vis))` — same convention as FIELD_RE's field
    suffix."""
    return "" if vis is None else f" (pub({vis}))"


def sig_norm(sig):
    """Signature whitespace: ` ( ` / ` ,` / ` )` tighten to `(`, `,`, `)`."""
    sig = norm(sig)
    sig = re.sub(r"\(\s+", "(", sig)
    sig = re.sub(r"\s+\)", ")", sig)
    sig = re.sub(r"\s+,", ",", sig)
    return sig


def attr_sfx(attrs):
    """`#[repr(...)]`/`#[cfg(...)]` markers on an item, in source order. Other
    attrs (derive, doc, must_use...) are unenumerated — named bound."""
    out = ""
    for a in attrs:
        rm = REPR_INNER_RE.match(a)
        if rm:
            out += f" repr({norm(rm.group(1))})"
        cm = CFG_INNER_RE.match(a)
        if cm:
            out += f" cfg({norm(cm.group(1))})"
    return out


def impl_self_name(body):
    """`impl Foo {` / `impl<T> Foo<T> {` -> `Foo`; `impl Tr for Foo` -> `Foo`."""
    if " for " in body:
        body = body.split(" for ", 1)[1]
    m = re.match(r"([A-Za-z_][A-Za-z0-9_]*)", body.strip())
    return m.group(1) if m else body.strip()


def sig_end(parts):
    """The accumulated signature through its `;` or `{` — a terminator at
    `()[]` depth 0 and outside a `//` comment — or None while incomplete."""
    depth, kept = 0, []
    for part in parts:
        j = 0
        while j < len(part):
            if part[j : j + 2] == "//":
                break
            ch = part[j]
            if ch in "([":
                depth += 1
            elif ch in ")]":
                depth -= 1
            elif ch in ";{" and depth == 0:
                return " ".join(kept + [part[:j]]), ch
            j += 1
        kept.append(part[:j])
    return None, None


def split_top(text, sep=","):
    """Split joined decl text at separators sitting at `()[]{}` depth 0 —
    a `,` inside `Option<(T, U)>` or `V { f: T, g: U }` is not a boundary."""
    out, cur, depth = [], "", 0
    i = 0
    while i < len(text):
        if text[i : i + 2] == "//":
            j = text.find("\n", i)
            if j < 0:
                break
            i = j
            continue
        ch = text[i]
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
        elif ch == sep and depth == 0:
            out.append(cur)
            cur = ""
            i += 1
            continue
        cur += ch
        i += 1
    out.append(cur)
    return out


def field_done(acc):
    """A field decl is complete when its text ends at a `,` sitting at
    `()[]{}<>` depth 0 — `f: Option<(A, B)>,` is one field, not two."""
    if not acc.endswith(","):
        return False
    d = 0
    for ch in acc:
        if ch in "([{<":
            d += 1
        elif ch in ")]}>":
            d -= 1
    return d == 0


def field_row(acc, fattrs, tail=False):
    """Emit a `name: ty (vis)(attrs)` field row for completed decl text, or
    None when the text is not a `name: ty` field. tail=True accepts the
    comma-less last field of a braced body (F-CONF-1-11)."""
    fm = (FIELD_TAIL_RE if tail else FIELD_RE).match(acc)
    if not fm:
        return None
    vis = (fm.group(1) or "").strip()
    ty = norm(acc[fm.end(2) :].lstrip(":").rstrip(","))
    suffix = "" if vis == "pub" else f" ({vis or 'private'})"
    return f"{fm.group(2)}: {ty}{suffix}{attr_sfx(fattrs)}"


def collect_fields(lines, i):
    """Inside a `struct {` body: `f: T,` fields, `,` split at depth 0 so
    tuple/generic types stay whole; a `#[cfg]`/`#[repr]` on the field rides
    the row; the closing field may carry no trailing comma (F-CONF-1-11).
    Returns (fields, index_of_closing_brace)."""
    fields, acc, fattrs = [], "", []
    while i < len(lines) and not lines[i].strip().startswith("}"):
        s = lines[i].strip()
        if s.startswith("#["):
            inner = s[s.index("[") + 1 :]
            if "]" in inner:
                inner = inner[: inner.rindex("]")]
            fattrs.append(inner)
            i += 1
            continue
        acc = (acc + " " + strip_comment(s)).strip()
        if field_done(acc):
            row = field_row(acc, fattrs)
            if row:
                fields.append(row)
            acc, fattrs = "", []
        i += 1
    # flush a comma-less last field — `f: T` before `}` never satisfied
    # field_done's trailing-comma rule and silently dropped from the row.
    if acc.strip():
        row = field_row(acc.strip(), fattrs, tail=True)
        if row:
            fields.append(row)
    return fields, i


def collect_variants(lines, i):
    """Inside an `enum {` body: variants `,`-split at depth 0 — `V`, `V = 1`,
    `V(T1, T2)`, `V { f: T, g: U }`. Returns (variants, closing index)."""
    buf = []
    while i < len(lines) and not lines[i].strip().startswith("}"):
        s = lines[i].strip()
        if not s or s.startswith("//") or s.startswith("#["):
            i += 1
            continue
        buf.append(lines[i])
        i += 1
    out = []
    for v in split_top("\n".join(buf)):
        v = norm(strip_comment(v))
        if v:
            out.append(v)
    return out, i


def brace_line(lines, i):
    """A braced body's `{` may ride a later line than the `struct`/`enum`
    head (a where-clause, or a plain newline — F-CONF-1-11). Scan forward
    for it; None when a `;`, `(` or another item boundary lands first."""
    j = i + 1
    while j < len(lines) and j - i <= 24:
        t = strip_noise(lines[j]).strip()
        if not t or t.startswith(("//", "#", "where", ">", ",", "<", ":")):
            j += 1
            continue
        if t.startswith("{"):
            return j
        return None
    return None


def collect_items(text):
    """One pass over a watched .rs source: every `pub`/`pub(...)` const, type
    alias, struct (named/tuple/unit, repr-tagged), enum (variants +
    discriminants + reprs), fn (impl-qualified signature), static and trait
    name at item position (module level or an `impl` block's first level).
    Returns {kind: [rows]}. Private decls, `use`s, `mod`s, macro bodies and
    fn-local items are the named residual — F-EVID-1-2's post-extension bound.
    """
    rows = {k: [] for k in ("consts", "types", "structs", "enums", "fns", "statics", "traits")}
    lines = text.splitlines()
    n = len(lines)
    depth = 0
    impls = []   # (self-name, brace depth at which the impl opened)
    attrs = []   # pending `#[...]` inners
    i = 0
    while i < n:
        raw = lines[i]
        s = raw.strip()
        while impls and depth <= impls[-1][1]:
            impls.pop()
        if not s or s.startswith("//"):
            depth += bd(raw)
            i += 1
            continue
        if s.startswith("#["):
            attr = s
            j = i
            while "]" not in attr and j + 1 < n:
                j += 1
                attr += " " + lines[j].strip()
            inner = attr[attr.index("[") + 1 :]
            if "]" in inner:
                inner = inner[: inner.rindex("]")]
            attrs.append(inner)
            for k in range(i, j + 1):
                depth += bd(lines[k])
            i = j + 1
            continue
        at_item = depth == 0 or (impls and depth == impls[-1][1] + 1)
        im = IMPL_RE.match(s) if at_item else None
        if not im and at_item and re.match(r"^(?:unsafe\s+)?impl\b", s):
            # a-conf-corr/F-CONF-1-11: an impl head whose `{` rides a
            # later line (`impl Foo\nwhere …\n{`) never matched IMPL_RE
            # and its members never qualified — join until the `{`.
            parts = [s]
            j = i
            while j + 1 < n:
                j += 1
                nxt = strip_noise(lines[j]).strip()
                parts.append(lines[j].strip())
                if "{" in nxt or ";" in nxt:
                    break
            im = IMPL_RE.match(" ".join(parts))
            if im:
                impls.append((impl_self_name(im.group(1)), depth))
                attrs = []
                for k in range(i, j + 1):
                    depth += bd(lines[k])
                i = j + 1
                continue
        if im:
            impls.append((impl_self_name(im.group(1)), depth))
            attrs = []
            depth += bd(raw)
            i += 1
            continue
        qual = (impls[-1][0] + "::") if (impls and depth == impls[-1][1] + 1) else ""
        if not at_item or not s.startswith("pub"):
            # a non-item line between attr(s) and the next decl clears the
            # pending list — attrs bind only to the decl they precede.
            attrs = []
            depth += bd(raw)
            i += 1
            continue
        m = STRUCT_RE.match(s)
        if m:
            name, vis = m.group(2), m.group("vis")
            head = f"{qual}{name}{vis_sfx(vis)}{attr_sfx(attrs)}"
            attrs = []
            open_i = brace_line(lines, i) if "{" not in strip_noise(s) else None
            if "{" in strip_noise(s):
                fields, i = collect_fields(lines, i + 1)
                rows["structs"].append(f"{head} {{{'; '.join(fields)}}}")
            elif "(" in strip_noise(s):
                parts = [s]
                while decl_end(parts) is None and i + 1 < n:
                    i += 1
                    parts.append(lines[i].strip())
                decl = norm(decl_end(parts) or " ".join(parts))
                rows["structs"].append(f"{head} {decl[decl.index('('):].rstrip(';')}")
            elif open_i is not None:
                # `{` rides a later line (where-clause or a plain
                # newline before the body) — the members are the row,
                # not a `{head} ;` unit (F-CONF-1-11).
                fields, i = collect_fields(lines, open_i + 1)
                rows["structs"].append(f"{head} {{{'; '.join(fields)}}}")
            else:
                rows["structs"].append(f"{head} ;")
            i += 1
            continue
        m = ENUM_RE.match(s)
        if m:
            name, vis = m.group(2), m.group("vis")
            head = f"{qual}{name}{vis_sfx(vis)}{attr_sfx(attrs)}"
            attrs = []
            if "{" in strip_noise(s):
                variants, i = collect_variants(lines, i + 1)
                rows["enums"].append(f"{head} {{{'; '.join(variants)}}}")
            else:
                open_i = brace_line(lines, i)
                if open_i is not None:
                    variants, i = collect_variants(lines, open_i + 1)
                    rows["enums"].append(f"{head} {{{'; '.join(variants)}}}")
                else:
                    rows["enums"].append(f"{head} ;")
            i += 1
            continue
        m = TRAIT_RE.match(s)
        if m:
            rows["traits"].append(f"trait {qual}{m.group(2)}{vis_sfx(m.group('vis'))}{attr_sfx(attrs)}")
            attrs = []
            depth += bd(raw)
            i += 1
            continue
        m = CONST_RE.match(s)
        if m:
            vis, name, ty, expr = m.group("vis"), m.group(2), m.group(3), m.group(4)
            parts = [expr]
            while decl_end(parts) is None and i + 1 < n:
                i += 1
                parts.append(lines[i].strip())
            expr = decl_end(parts) or " ".join(parts)
            expr = re.sub(r"\s+", " ", strip_comment(expr.rstrip(";").rstrip()))
            rows["consts"].append(f"{qual}{name}: {norm(ty)} = {expr}{vis_sfx(vis)}")
            attrs = []
            i += 1
            continue
        m = STATIC_RE.match(s)
        if m:
            vis, name, ty, expr = m.group("vis"), m.group(2), m.group(3), m.group(4)
            parts = [expr]
            while decl_end(parts) is None and i + 1 < n:
                i += 1
                parts.append(lines[i].strip())
            expr = decl_end(parts) or " ".join(parts)
            expr = re.sub(r"\s+", " ", strip_comment(expr.rstrip(";").rstrip()))
            rows["statics"].append(f"{qual}{name}: {norm(ty)} = {expr}{vis_sfx(vis)}")
            attrs = []
            i += 1
            continue
        m = TYPEALIAS_RE.match(s)
        if m:
            vis, name = m.group("vis"), m.group(2)
            rhs = s[m.end() :]
            parts = [rhs]
            while decl_end(parts) is None and i + 1 < n:
                i += 1
                parts.append(lines[i].strip())
            rhs = norm((decl_end(parts) or " ".join(parts)).rstrip(";"))
            rows["types"].append(f"{qual}{name}{vis_sfx(vis)} = {rhs.lstrip('= ')}")
            attrs = []
            i += 1
            continue
        m = FN_RE.match(s)
        if m:
            vis, name = m.group("vis"), m.group(2)
            # signature = from the fn modifiers through `{`/`;` at depth 0
            sig_start = s.find("fn " + name)
            mods = s[len(re.match(r"pub(?:\([^)]*\))?\s*", s).group(0)) : sig_start]
            parts = [s[sig_start:]]
            sig, term = sig_end(parts)
            sig_lo = i
            while sig is None and i + 1 < n:
                i += 1
                parts.append(lines[i].strip())
                sig, term = sig_end(parts)
            sig = sig_norm(sig or " ".join(parts))
            rows["fns"].append(f"{qual}{sig_norm(mods + sig)}{vis_sfx(vis)}{attr_sfx(attrs)}")
            attrs = []
            # braces over the whole consumed signature span — a `{`
            # landing on a later signature line still opens the body
            # (F-EVID-REV-1-1: a stale first-line bd(raw) underflowed
            # depth and left every pub item below unenumerated).
            for k in range(sig_lo, i + 1):
                depth += bd(lines[k])
            i += 1
            continue
        # `pub` item of a kind we do not enumerate (pub use/mod/extern block)
        # is the named residual; attrs stay pending until the next item.
        depth += bd(raw)
        i += 1
    return rows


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
    start = next(
        i for i, ln in enumerate(lines) if "match syscall_num" in strip_comment(ln)
    )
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
    for name, cfg, rng in arms:
        # a-evid-corr/F-EVID-1-2: the arm body — comments stripped,
        # whitespace normalized — is sha256-pinned so a semantic edit inside
        # a served arm is drift, not an invisible internals change.
        if rng is not None:
            lo, hi = rng
            out.append(
                f"body {name}" + (f" cfg({norm(cfg)})" if cfg else "")
                + f" sha256:{body_sha256(body[lo:hi])}"
            )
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
    # a second `match syscall_num` site would shadow the pinned arm table —
    # its count is enumerated even though only the first site is parsed.
    # `//`-comment mentions do not count (F-EVID-REV-1-7).
    out.append(
        f"match-sites = {sum(1 for l in lines if 'match syscall_num' in strip_comment(l))}"
    )
    return out


def body_sha256(lines):
    """Normalized arm-body hash: `//` comments stripped, whitespace collapsed —
    semantic edits drift, comment-only edits are the named residual bound."""
    s = re.sub(r"\s+", " ", " ".join(strip_comment(l) for l in lines)).strip()
    return hashlib.sha256(s.encode()).hexdigest()[:16]


def doc_hash(lines):
    return hashlib.sha256(
        re.sub(r"\s+", " ", "\n".join(lines)).strip().encode()
    ).hexdigest()[:16]


EXTRACTED_DOC_SECTIONS = {"3", "4", "5", "7", "13"}


def doc_prose(sec_no, lines):
    """The non-data-row text of a row-extracted doc section — table header/
    separator rows and prose are prose; data rows are not."""
    want_digit = sec_no not in ("5", "7", "13")
    out = []
    for ln in lines:
        if not ln.lstrip().startswith("|"):
            out.append(ln)
            continue
        first = ln.strip().strip("|").split("|")[0].strip()
        if first.startswith("-") or first in ("#", "Record", "Wire", "Build profile"):
            out.append(ln)
            continue
        if want_digit and not first.isdigit():
            out.append(ln)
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


def gated_write(out, output, root):
    """a-conf-corr / F-CONF-1-1: writing the committed manifest is an
    explicit gated action, not something the check does silently. Every
    non-marker drift row vs the committed manifest must be NAMED by a
    new amendment marker (§13 row / decision file) — the scope rules in
    check_abi_scope.py are the oracle. Marker-only diffs (landed §13 or
    decision rows awaiting their bake) and identity are writable."""
    committed = Path(output)
    if not committed.is_file():
        print(f"refuse: no committed manifest at {output}", file=sys.stderr)
        return 1
    if committed.read_text(encoding="utf-8") == out:
        print(f"manifest already current at {output} — nothing to bake")
        return 0
    derived = tempfile.NamedTemporaryFile(
        "w", suffix=".manifest.txt", delete=False, encoding="utf-8", newline="\n"
    )
    try:
        derived.write(out)
        derived.close()
        rc = subprocess.run(
            [
                sys.executable,
                str(Path(__file__).with_name("check_abi_scope.py")),
                "--committed", str(committed),
                "--derived", derived.name,
                "--repo-root", str(root),
            ]
        ).returncode
        if rc != 0:
            print(
                "refuse: drift without a naming amendment marker — write the"
                " §13 row or decision file first, then re-run --amend",
                file=sys.stderr,
            )
            return 1
        committed.write_text(out, encoding="utf-8")
        print(f"baked {output}")
        return 0
    finally:
        Path(derived.name).unlink(missing_ok=True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo-root", default=str(REPO))
    ap.add_argument("-o", "--output", default="-")
    ap.add_argument(
        "--amend",
        action="store_true",
        help="gated write: refuse to write the output file when any "
        "non-marker drift vs the committed manifest is not named by a "
        "new amendment marker (F-CONF-1-1)",
    )
    a = ap.parse_args()
    root = Path(a.repo_root)

    texts = {}
    for rel in [SHARED_ABI, KERNEL_ABI, DISPATCH] + WIRE_SOURCES:
        texts[rel] = (root / rel).read_text(encoding="utf-8")
    doc = (root / FREEZE_DOC).read_text(encoding="utf-8")
    secs = doc_sections(doc)

    m = []
    m.append("# abi-freeze-1.0 manifest — derived, do not hand-edit")
    m.append(
        f"# sources: {SHARED_ABI} {KERNEL_ABI} {DISPATCH} "
        f"{' '.join(WIRE_SOURCES)} {FREEZE_DOC} {DECISIONS}/"
    )

    # Every watched source emits all six decl sections — a uniform section
    # set, so an added decl kind shows up as new rows, never a new shape.
    for rel in [SHARED_ABI, KERNEL_ABI, DISPATCH] + WIRE_SOURCES:
        items = collect_items(texts[rel])
        for kind in ("consts", "types", "structs", "enums", "fns", "statics", "traits"):
            m.append(f"\n[{kind} {rel}]")
            m += items[kind]
        if rel == DISPATCH:
            m.append("\n[dispatch kernel/src/syscall/mod.rs]")
            m += collect_dispatch(texts[rel])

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

    # Non-table prose in the extracted sections is content-hashed; so is
    # every other numbered section and the preamble — a prose-only edit to
    # the freeze doc is drift now (a-evid-corr/F-EVID-1-2).
    m.append(f"\n[doc-hashes {FREEZE_DOC}]")
    first = re.search(r"(?m)^## \d+\.", doc)
    pre = doc[: first.start()] if first else doc
    if pre.strip():
        m.append(f"§0 sha256:{doc_hash(pre.splitlines())}")
    for no in sorted(secs, key=int):
        if no in EXTRACTED_DOC_SECTIONS:
            m.append(f"§{no}-prose sha256:{doc_hash(doc_prose(no, secs[no]))}")
        else:
            m.append(f"§{no} sha256:{doc_hash(secs[no])}")

    m.append("\n[amendments docs/ring0/ABI-FREEZE-1.0.md §13]")
    for c in table_rows(secs["13"], first_cell_digit=False):
        m.append(" | ".join(c))

    # Decision markers are content-hashed — an edited or empty file is
    # observable drift, not just a new filename (F-EVID-1-1). Recursive:
    # a subdirectory file is hashed under its relative path — the flat
    # iterdir left the subtree invisible (F-EVID-REV-1-6).
    m.append("\n[decisions docs/ring0/decisions]")
    for p in sorted(p for p in (root / DECISIONS).rglob("*") if p.is_file()):
        h = hashlib.sha256(p.read_bytes()).hexdigest()[:16]
        m.append(f"{p.relative_to(root / DECISIONS)} sha256:{h}")

    out = "\n".join(m) + "\n"
    if a.amend:
        if a.output == "-":
            print("refuse: --amend needs -o/--output (the committed manifest path)",
                  file=sys.stderr)
            sys.exit(1)
        sys.exit(gated_write(out, a.output, root))
    if a.output == "-":
        # newline="" keeps the derived surface byte-identical to the LF
        # committed manifest on every platform (Windows text mode would
        # otherwise emit CRLF and every line would read as drift).
        sys.stdout.reconfigure(newline="")
        sys.stdout.write(out)
    else:
        with open(a.output, "w", encoding="utf-8", newline="") as fh:
            fh.write(out)


if __name__ == "__main__":
    main()
