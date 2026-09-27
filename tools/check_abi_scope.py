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
# a-conf-corr / F-CONF-1-3..6 hardening:
#   * where-needles are boundary-aware: a bare filename or §N requires a
#     non-path boundary, so `mod.rs` never rides `mm/mod.rs` and `§3`
#     never rides `§30`; the `mod.rs` where-alts no longer emit the bare
#     substrings `mod`/`dispatch` (substring collision, proven bypass:
#     SYS_DEVICE_RESERVED_72 arm drift covered by an unrelated
#     "dispatch"/"mod" mention).
#   * arm-family rows (arm/body/stub/tail/cfg-block) whose keys are SYS_*
#     member tokens run a PER-MEMBER census: every member token must be
#     named — the existential `any()` let one named token cover
#     membership drift of the whole arm. Shorthand `SYS_X_72/78/79` in
#     marker prose expands to the full member tokens.
#   * decision-file `where` is the decisions/ directory itself — the old
#     group included the row's own filename, which is already the `what`
#     key, so a filename mention satisfied both predicates.
#   * a decision marker's corpus ends at the next heading (ATX or a
#     bold-pseudo-heading line) and is length-capped — it no longer runs
#     to EOF.
#
# --replay-last-regen (a-conf-corr / F-CONF-1-1): identical committed and
# derived manifests do not self-attest legitimacy — a drift+regen commit
# with no amendment lands identical too. This mode replays the last
# manifest-touching commit's transition (parent manifest -> that
# commit's manifest) through the scope rules with corpora resolved at
# that commit (`git show`), so a bypass commit FAILs where it landed.
#
# Usage: check_abi_scope.py --committed M --derived D --repo-root ROOT
#        check_abi_scope.py --committed M --derived D --repo-root ROOT --replay-last-regen
# Exit 0 = covered, 1 = violation. Standalone for adversarial proofs.
import argparse
import re
import subprocess
import sys
from pathlib import Path

DOC = "docs/ring0/ABI-FREEZE-1.0.md"
DECISIONS_DIR = "docs/ring0/decisions"
MANIFEST_REL = "conformance/abi-freeze-1.0.manifest.txt"
MARKER_KINDS = ("amendments", "decisions")
SYS_TOK_RE = re.compile(r"SYS_[A-Z0-9_]+")
IDENT_RE = re.compile(r"([A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)?)")
ROW_HDR_RE = re.compile(r"^(?:row|reserved)\s+(\S+)\s*=")
DOC_HASH_RE = re.compile(r"^§(\d+)(-prose)?\s+sha256:")
# Derived counters that cannot drift without an arm row drifting beside
# them — they need no naming of their own.
EXEMPT_PREFIXES = ("arms =", "members =")
# §13/decision prose convention: `SYS_DEVICE_RESERVED_72/78/79` names the
# three member tokens. Expanding the shorthand into the corpus keeps the
# per-member census honest without forcing markers to spell each token.
SHORTHAND_RE = re.compile(r"\b(SYS_[A-Z0-9_]*?)(\d+)((?:/\d+)+)")
# A decision marker's body section is bounded: it ends at the next
# heading (ATX `## …` or a bold-only `**Title**` pseudo-heading line)
# and is length-capped — it never runs to EOF (F-CONF-1-6).
CORPUS_CAP = 4096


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


def parse_manifest_text(text):
    secs = {}
    cur = None
    for ln in text.splitlines():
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
    locate §3's rows). For .rs refs the alternatives are the full path,
    its last two segments, and the anchored filename — never bare
    stems like `mod`/`dispatch` that substring-collide into unrelated
    text (F-CONF-1-3)."""
    if ref.startswith(DOC):
        m = re.search(r"§(\d+)", ref)
        if m:
            return [[f"§{m.group(1)}", f"§ {m.group(1)}", f"section {m.group(1)}"]]
        return [["ABI-FREEZE-1.0.md", "abi-freeze", "freeze doc"]]
    if ref.startswith(DECISIONS_DIR):
        return [[DECISIONS_DIR, "decisions/"]]
    if ref.endswith(".rs"):
        base = ref.rsplit("/", 1)[-1]
        out = [ref]
        parts = ref.rsplit("/", 2)
        if len(parts) >= 2:
            out.append("/".join(parts[-2:]))
        out.append(base)
        if base != "mod.rs":
            out.append(base.removesuffix(".rs"))
        return [out]
    return [[ref]]


def what_keys(kind, ref, row):
    """(keys, census) — keys a marker may name for the drifted row's
    identity; census=True requires EVERY key named (an arm row's SYS_*
    member tokens — membership drift is not covered by naming one
    member, F-CONF-1-4). keys=None = self-keyed on where (the exempt
    derived counters)."""
    if row.startswith(EXEMPT_PREFIXES):
        return None, False
    if kind == "decisions":
        name = row.split(" ", 1)[0]
        return [name, name.removesuffix(".md")], False
    if ref.startswith(DOC):
        m = DOC_HASH_RE.match(row)
        if m:
            # the §N IS the row's key — it is never in `where` on the
            # [doc-hashes] section, so a doc-hash drift is covered only
            # by a marker naming its section (F-EVID-REV-1-2).
            n = m.group(1)
            return [f"§{n}", f"§ {n}", f"section {n}"], False
        m = ROW_HDR_RE.match(row)
        cell = m.group(1) if m else (row.split("|")[0].strip() if "|" in row else row)
        return [t for t in re.findall(r"[A-Za-z_][A-Za-z0-9_]*|\d+", cell)], False
    if row.startswith("match-sites"):
        return ["match", "dispatch"], False
    if row.startswith(("arm ", "body ", "stub ", "tail ", "cfg-block ")):
        toks = SYS_TOK_RE.findall(row)
        if toks:
            # per-member census: every SYS_* member token must be named
            # — membership drift of an arm row rides existential-any
            # otherwise (proven: SYS_DEVICE_RESERVED_72 named alone
            # covered a whole arm's membership drift).
            return toks, len(toks) > 1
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
        return re.findall(r"[A-Za-z_][A-Za-z0-9_]*|\d+", name) or [name], False
    if row.startswith(("reserved-typed-return", "unknown-return")):
        return SYS_TOK_RE.findall(row) or [row.rsplit(" ", 1)[-1]], False
    # a-conf-corr/F-CONF-1-4: `fn`/`trait` rows start with the keyword —
    # the row's key is the NAME after it (and any `Type::` qualifier),
    # not `fn`/`trait` themselves.
    m = re.match(r"^(?:[A-Za-z_][A-Za-z0-9_]*::)*fn\s+([A-Za-z_][A-Za-z0-9_]*)", row)
    if m:
        return [m.group(1)], False
    m = re.match(r"^trait\s+([A-Za-z_][A-Za-z0-9_:]*)", row)
    if m:
        return m.group(1).split("::"), False
    m = IDENT_RE.match(row)
    if not m:
        return [row[:32]], False
    ident = m.group(1)
    return (ident.split("::") if "::" in ident else [ident]), False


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


def where_hit(alt, corpus):
    """Boundary-aware where-needle hit (F-CONF-1-3): a path-fragment
    alternative may tail a longer path (`kernel/src/syscall/mod.rs`
    satisfies `syscall/mod.rs`) but never a longer name; a bare
    filename/§N alternative requires a non-path boundary on the left
    (`mod.rs` does not ride `mm/mod.rs`, `§3` does not ride `§30`)."""
    if "/" in alt:
        pat = r"(?<![A-Za-z0-9_])" + re.escape(alt) + r"(?![A-Za-z0-9_])"
    else:
        pat = r"(?<![A-Za-z0-9_/.])" + re.escape(alt) + r"(?![A-Za-z0-9_])"
    return re.search(pat, corpus, re.IGNORECASE) is not None


def expand_shorthand(corpus):
    """Append the expanded member tokens of `SYS_<stem>_<n>/<n>/…`
    shorthand so the per-member census finds each member (the marker
    convention writes `SYS_DEVICE_RESERVED_72/78/79` for three rows)."""
    def ex(m):
        stem, first, rest = m.group(1), m.group(2), m.group(3)
        return " ".join(stem + n for n in [first] + rest.strip("/").split("/"))

    return corpus + " " + SHORTHAND_RE.sub(ex, corpus)


def marker_surface_decision_text(text):
    """The new decision file's referenced-rows section: a `## Surface
    touched` / `## Referenced rows` (or bold-form) heading's body up to
    the next heading — ATX or a bold-only pseudo-heading line — and
    length-capped (F-CONF-1-6: no unbounded EOF extension)."""
    m = re.search(
        r"(?im)^(?:#{1,6}\s+|\*\*)[^\n]*?(surface[^\n]*touched|referenced[^\n]*rows|rows[^\n]*referenced|touched[^\n]*surface)[^\n]*$",
        text,
    )
    if not m:
        return ""
    rest = text[m.end() :]
    end = re.search(r"(?m)^(?:#{1,6}\s|\*\*[^\n]*\*\*\s*$)", rest)
    corpus = rest[: end.start()] if end else rest
    return corpus[:CORPUS_CAP]


def marker_surface_decision(path):
    try:
        text = Path(path).read_text(encoding="utf-8", errors="replace")
    except OSError:
        return ""
    return marker_surface_decision_text(text)


def marker_surface_amendment(row):
    """A §13 record row's 'Surface touched' cell — the manifest row is the
    row's cells joined ` | `; column index 2 is the named surface. A row
    with <3 cells is malformed: it names NOTHING — no silent widening
    to the whole row as corpus (F-EVID-REV-1-2, fail closed)."""
    cells = row.split(" | ")
    return cells[2] if len(cells) >= 3 else ""


def evaluate(committed, derived, decision_corpus, label=""):
    """The scope verdict on a committed->derived manifest transition.
    `decision_corpus(name)` resolves a new decision file's marker text
    (filesystem in live mode, `git show` at the replayed commit in
    --replay-last-regen mode). Returns 0 covered / 1 violation."""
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
                new_markers.append((f"decision {name}", decision_corpus(name)))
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
        print(f"FAIL{label}: committed amendment/decision record was removed or rewritten:")
        for r in lost_markers[:20]:
            print(f"  lost marker: {r}")
        return 1

    if not drift:
        print(f"PASS{label}: no surface drift ({len(new_markers)} new marker(s) recorded)")
        return 0

    if not new_markers:
        print(f"FAIL{label}: frozen surface drifted with NO amendment marker")
        print("  An ABI amendment is required (ABI-FREEZE-1.0.md §8): add a row to the")
        print("  §13 amendment record or a file under docs/ring0/decisions/ naming the")
        print("  touched rows.")
        return 1

    uncovered = []
    for h, direction, row in drift:
        ref = ref_of(h)
        where = where_alts(ref)
        # F-CONF-1-5: a decision-file row locates on the directory alone
        # — the filename is the `what` key and must not serve both.
        what, census = what_keys(kind_of(h), ref, row)
        covered = False
        for _label, corpus in new_markers:
            if not all(any(where_hit(w, corpus) for w in group) for group in where):
                continue
            corpus = expand_shorthand(corpus)
            if what is None:
                covered = True
                break
            if census:
                if all(key_hit(k, corpus) for k in what):
                    covered = True
                    break
            elif any(key_hit(k, corpus) for k in what):
                covered = True
                break
        if not covered:
            uncovered.append((h, direction, row))

    if uncovered:
        print(f"FAIL{label}: drifted rows are not named by any new amendment marker")
        print("  (a marker must name the file/§ AND the row — every SYS_*")
        print("  member token of an arm row, not just one):")
        for h, direction, row in uncovered[:40]:
            print(f"  uncovered {direction} [{h}]: {row[:110]}")
        if len(uncovered) > 40:
            print(f"  ... and {len(uncovered) - 40} more")
        return 1

    print(
        f"PASS{label} (amendment-backed drift): {len(drift)} drifted row(s) covered "
        f"by {len(new_markers)} new marker(s)"
    )
    return 0


def git_show(root, spec):
    p = subprocess.run(
        ["git", "-C", str(root), "show", spec],
        capture_output=True,
        text=True,
    )
    return p.stdout if p.returncode == 0 else None


def replay_last_regen(root, committed_secs):
    """F-CONF-1-1: identical committed/derived manifests cannot attest
    their own provenance — a drift+regen commit with zero amendment
    lands identical. Replay the last manifest-touching commit's
    transition through the scope rules with decision corpora resolved at
    that commit."""
    log = subprocess.run(
        ["git", "-C", str(root), "log", "-n1", "--format=%H", "--", MANIFEST_REL],
        capture_output=True,
        text=True,
    )
    commit = log.stdout.strip()
    if log.returncode != 0 or not commit:
        print("FAIL: the committed manifest has no git history — cannot")
        print("  prove regen provenance")
        return 1
    parent = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "-q", "--verify", f"{commit}^"],
        capture_output=True,
        text=True,
    )
    if parent.returncode != 0 or not parent.stdout.strip():
        print(f"FAIL: manifest-touching commit {commit[:12]} has no parent in this")
        print("  clone — shallow history cannot prove regen provenance; fetch")
        print("  with full history (actions/checkout fetch-depth: 0).")
        return 1
    prev_text = git_show(root, f"{commit}^:{MANIFEST_REL}")
    if prev_text is None:
        # the manifest was ADDED by this commit — the baseline bake is
        # the only manifest transition that needs no marker.
        print(
            f"PASS: manifest baseline commit {commit[:12]} created the manifest — "
            "no prior surface to cover"
        )
        return 0
    prev_secs = parse_manifest_text(prev_text)

    def corpus_at_commit(name):
        text = git_show(root, f"{commit}:{DECISIONS_DIR}/{name}")
        return marker_surface_decision_text(text) if text is not None else ""

    return evaluate(
        prev_secs,
        committed_secs,
        corpus_at_commit,
        label=f" (regen provenance @ {commit[:12]})",
    )


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--committed", required=True)
    ap.add_argument("--derived", required=True)
    ap.add_argument("--repo-root", required=True)
    ap.add_argument(
        "--replay-last-regen",
        action="store_true",
        help="replay the last manifest-touching commit's transition "
        "through the scope rules (identical-manifest provenance check)",
    )
    a = ap.parse_args()
    committed = parse_manifest(a.committed)
    root = Path(a.repo_root)

    if a.replay_last_regen:
        rc = replay_last_regen(root, committed)
        if rc == 0:
            print("PASS: frozen surface identical to committed manifest "
                  "(regen provenance verified)")
        return rc

    derived = parse_manifest(a.derived)
    rc = evaluate(
        committed,
        derived,
        lambda name: marker_surface_decision(root / DECISIONS_DIR / name),
    )
    if rc == 0:
        # covered drift or marker-only diff — the committed manifest is
        # stale either way (F-CONF-1-2): the bake is part of the
        # amendment commit, the gate refuses the unbaked state.
        print("Amendment path honored — bake the manifest through the gated regen:")
        print("  python3 tools/freeze_manifest.py --amend "
              "-o conformance/abi-freeze-1.0.manifest.txt")
    return rc


if __name__ == "__main__":
    sys.exit(main())
