#!/usr/bin/env python3
# check_abi_scope.py — a-evid-corr/F-EVID-1-1: marker↔drift scope check.
#
# check-abi-freeze.sh's gate was presence-only: any new §13 record row or
# new docs/ring0/decisions/ file legitimized ALL drift in the same commit
# (proven: `D3_OP_HELLO 0x30→0x31` + an empty fabricated marker → PASS).
# This module replaces that verdict: every drifted manifest row must be
# NAMED by a new marker — a §13 row's "Surface touched" cell or a new
# decision file's "Surface touched" / "Referenced rows" section.
#
# Fail-closed:
#   * committed marker removed (§13 row deleted / decision file deleted
#     or renamed — a content rewrite is a hash drift, see below)   -> FAIL
#   * drift present and no new marker at all                       -> FAIL
#   * drift present but no single marker names its section's file/§-ref
#     AND the row's key                                          -> FAIL
#   * a decision file's CONTENT changed (same name, new sha256) —
#     that is drift in [decisions], covered like any other row:
#     a marker must name the file
#   * identical manifests / drift fully named                      -> PASS
#
# Usage: check_abi_scope.py --committed M --derived D --repo-root ROOT
# Exit 0 = covered, 1 = violation. Standalone for adversarial proofs.
import argparse
import re
import sys
from pathlib import Path

DOC = "docs/ring0/ABI-FREEZE-1.0.md"
DECISIONS_DIR = "docs/ring0/decisions"
MARKER_KINDS = ("amendments", "decisions")
SYS_TOK_RE = re.compile(r"SYS_[A-Z0-9_]+")
IDENT_RE = re.compile(r"([A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)?)")
ROW_HDR_RE = re.compile(r"^(?:row|reserved)\s+(\S+)\s*=")
DOC_HASH_RE = re.compile(r"^§(\d+)(-prose)?\s+sha256:")
# Derived counters that cannot drift without an arm row drifting beside
# them — they need no naming of their own.
EXEMPT_PREFIXES = ("arms =", "members =")


def parse_manifest(path):
    """{section-inner -> [rows]}; inner = e.g. `consts shared/src/x.rs`."""
    secs = {}
    cur = None
    for ln in Path(path).read_text(encoding="utf-8").splitlines():
        if ln.startswith("[") and ln.endswith("]"):
            cur = ln.strip()[1:-1]
            secs.setdefault(cur, [])
        elif cur is not None and ln.strip():
            secs[cur].append(ln.strip())
    return secs


def kind_of(header):
    return header.split(" ", 1)[0]


def ref_of(header):
    return header.split(" ", 1)[1] if " " in header else ""


def where_alts(ref):
    """Alternatives a marker may name to locate the drifted section —
    returned as GROUPS: every group must hit the marker corpus (any
    alternative inside a group satisfies that group). A §-carrying doc
    ref binds to its real §N alone — no generic doc-name alternative
    (F-EVID-REV-1-2: a bookkeeping `abi-freeze` substring must not
    locate §3's rows)."""
    if ref.startswith(DOC):
        m = re.search(r"§(\d+)", ref)
        if m:
            return [[f"§{m.group(1)}", f"§ {m.group(1)}", f"section {m.group(1)}"]]
        return [["ABI-FREEZE-1.0.md", "abi-freeze", "freeze doc"]]
    if ref.startswith(DECISIONS_DIR):
        return [[DECISIONS_DIR, "decisions/"]]
    if ref.endswith(".rs"):
        base = ref.rsplit("/", 1)[-1]
        out = [ref, base, base.removesuffix(".rs")]
        if base == "mod.rs":
            out += ["syscall/mod.rs", "dispatch"]
        return [out]
    return [[ref]]


def what_keys(kind, ref, row):
    """Alternatives a marker may name for the drifted row's identity.
    None = self-keyed on where (the exempt derived counters)."""
    if row.startswith(EXEMPT_PREFIXES):
        return None
    if kind == "decisions":
        name = row.split(" ", 1)[0]
        return [name, name.removesuffix(".md")]
    if ref.startswith(DOC):
        m = DOC_HASH_RE.match(row)
        if m:
            # the §N IS the row's key — it is never in `where` on the
            # [doc-hashes] section, so a doc-hash drift is covered only
            # by a marker naming its section (F-EVID-REV-1-2).
            n = m.group(1)
            return [f"§{n}", f"§ {n}", f"section {n}"]
        m = ROW_HDR_RE.match(row)
        cell = m.group(1) if m else (row.split("|")[0].strip() if "|" in row else row)
        return [t for t in re.findall(r"[A-Za-z_][A-Za-z0-9_]*|\d+", cell)]
    if row.startswith("match-sites"):
        return ["match", "dispatch"]
    if row.startswith(("arm ", "body ", "stub ", "tail ", "cfg-block ")):
        toks = SYS_TOK_RE.findall(row)
        if toks:
            return toks
        # an arm whose pattern carries no SYS_ token (literal numbers,
        # const-gated names) still keys on its pattern text — otherwise
        # the row wedges uncoverable, fail-closed the wrong way
        # (F-EVID-REV-1-5).
        name = (
            row.split(" ", 1)[1]
            .split(" cfg(", 1)[0]
            .split(" sha256:", 1)[0]
            .split(" -> ", 1)[0]
        )
        return re.findall(r"[A-Za-z_][A-Za-z0-9_]*|\d+", name) or [name]
    if row.startswith(("reserved-typed-return", "unknown-return")):
        return SYS_TOK_RE.findall(row) or [row.rsplit(" ", 1)[-1]]
    m = IDENT_RE.match(row)
    if not m:
        return [row[:32]]
    ident = m.group(1)
    return ident.split("::") if "::" in ident else [ident]


def key_hit(key, corpus):
    """Word-boundary hit for identifier/number keys (D3_OP_HELLO does not
    ride on D3_OP_HELLO_EXTENDED; `74` does not ride on `740`; `§8` /
    `section 8` do not ride on `§80` / `section 80`); substring for
    keys carrying punctuation (filenames, ranges)."""
    if re.fullmatch(r"[A-Za-z0-9_§]+", key) or re.fullmatch(
        r"(?:§|section) \d+", key
    ):
        return re.search(
            r"(?<![A-Za-z0-9_])" + re.escape(key) + r"(?![A-Za-z0-9_])", corpus
        ) is not None
    return key.lower() in corpus.lower()


def marker_surface_decision(path):
    """The new decision file's referenced-rows section: a `## Surface
    touched` / `## Referenced rows` (or bold-form) heading's body up to
    the next heading. Empty when absent — an empty or section-less
    marker names nothing."""
    try:
        text = Path(path).read_text(encoding="utf-8", errors="replace")
    except OSError:
        return ""
    m = re.search(
        r"(?im)^(?:#{1,6}\s+|\*\*)[^\n]*?(surface[^\n]*touched|referenced[^\n]*rows|rows[^\n]*referenced|touched[^\n]*surface)[^\n]*$",
        text,
    )
    if not m:
        return ""
    rest = text[m.end() :]
    end = re.search(r"(?m)^#{1,6}\s", rest)
    return rest[: end.start()] if end else rest


def marker_surface_amendment(row):
    """A §13 record row's 'Surface touched' cell — the manifest row is the
    row's cells joined ` | `; column index 2 is the named surface. A row
    with <3 cells is malformed: it names NOTHING — no silent widening
    to the whole row as corpus (F-EVID-REV-1-2, fail closed)."""
    cells = row.split(" | ")
    return cells[2] if len(cells) >= 3 else ""


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--committed", required=True)
    ap.add_argument("--derived", required=True)
    ap.add_argument("--repo-root", required=True)
    a = ap.parse_args()
    committed = parse_manifest(a.committed)
    derived = parse_manifest(a.derived)
    root = Path(a.repo_root)

    headers = set(committed) | set(derived)
    new_markers = []   # (label, corpus text)
    lost_markers = []  # row text
    drift = []         # (header, direction, row)
    for h in sorted(headers):
        c = committed.get(h, [])
        d = derived.get(h, [])
        kind, ref = kind_of(h), ref_of(h)
        if kind == "decisions":
            c_files = {r.split(" ", 1)[0]: r for r in c}
            d_files = {r.split(" ", 1)[0]: r for r in d}
            for name in sorted(set(c_files) - set(d_files)):
                lost_markers.append(c_files[name])
            for name in sorted(set(d_files) - set(c_files)):
                new_markers.append(
                    (f"decision {name}", marker_surface_decision(root / DECISIONS_DIR / name))
                )
            for name in sorted(set(c_files) & set(d_files)):
                if c_files[name] != d_files[name]:
                    drift.append((h, "changed", d_files[name]))
            continue
        added = [r for r in d if r not in c]
        removed = [r for r in c if r not in d]
        if kind == "amendments":
            for r in removed:
                lost_markers.append(r)
            for r in added:
                new_markers.append((f"§13 row `{r.split(' | ', 1)[0]}`", marker_surface_amendment(r)))
            continue
        for r in removed:
            drift.append((h, "removed", r))
        for r in added:
            drift.append((h, "added", r))

    if lost_markers:
        print("FAIL: committed amendment/decision record was removed or rewritten:")
        for r in lost_markers[:20]:
            print(f"  lost marker: {r}")
        return 1

    if not drift:
        print(f"PASS: no surface drift ({len(new_markers)} new marker(s) recorded)")
        return 0

    if not new_markers:
        print("FAIL: frozen surface drifted with NO amendment marker")
        print("  An ABI amendment is required (ABI-FREEZE-1.0.md §8): add a row to the")
        print("  §13 amendment record or a file under docs/ring0/decisions/ naming the")
        print("  touched rows.")
        return 1

    uncovered = []
    for h, direction, row in drift:
        ref = ref_of(h)
        where = where_alts(ref)
        if kind_of(h) == "decisions":
            where = [[DECISIONS_DIR, "decisions/", row.split(" ", 1)[0]]]
        what = what_keys(kind_of(h), ref, row)
        covered = False
        for _label, corpus in new_markers:
            t = corpus.lower()
            if not all(any(w.lower() in t for w in group) for group in where):
                continue
            if what is None or any(key_hit(k, corpus) for k in what):
                covered = True
                break
        if not covered:
            uncovered.append((h, direction, row))

    if uncovered:
        print("FAIL: drifted rows are not named by any new amendment marker")
        print("  (F-EVID-1-1: a marker must name the file/§ AND the row):")
        for h, direction, row in uncovered[:40]:
            print(f"  uncovered {direction} [{h}]: {row[:110]}")
        if len(uncovered) > 40:
            print(f"  ... and {len(uncovered) - 40} more")
        return 1

    print(
        f"PASS (amendment-backed drift): {len(drift)} drifted row(s) covered "
        f"by {len(new_markers)} new marker(s)"
    )
    print("Amendment path honored — regenerate the committed manifest:")
    print("  python3 tools/freeze_manifest.py -o conformance/abi-freeze-1.0.manifest.txt")
    return 0


if __name__ == "__main__":
    sys.exit(main())
