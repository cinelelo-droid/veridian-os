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
# with no amendment lands identical too. This mode replays EVERY
# manifest-touching transition since the last verified-green point —
# not just the tip one: a depth-1 replay is laundered by a two-commit
# sequence (ungated drift+regen at C1, then any marker-only bake at C2
# exits green with the unamended drift baked — conf-corr-rev-1 /
# R-CONFC-1, live-proven). Each commit's own transition (parent
# manifest -> that commit's manifest) is evaluated through the scope
# rules with corpora resolved at that commit (`git show`), so the
# violating commit FAILs wherever it sits in the range.
#
# The walk bound (the verified-green point) is, in order:
#   * --replay-since REF / $ABI_FREEZE_REPLAY_BASE — merge-base with
#     HEAD (CI: the PR base tip or the push's `before` SHA — commits
#     at-or-below it were gated when they landed);
#   * the newest manifest-touching commit already contained in a
#     trusted ref — tier 1 is the fetched integration tips this
#     checkout actually tracks (the current branch's upstream,
#     origin/HEAD's target, origin/main|master); tier 2 is the
#     push-trigger glob set (origin/hoplite/*, origin/p40/*) — only
#     consulted when tier 1 yields no candidate at all. Containment
#     alone is NOT proof a commit was gated (conf-r1-rev-1 /
#     R-CONFR1-1, live-proven: a locally forged
#     refs/remotes/origin/hoplite/* ref at the drift commit collapsed
#     the bound and laundered it): every candidate must prove its own
#     commit^->commit transition clean before it may bound the walk,
#     else the next-older candidate is tried;
#   * nothing trusted -> the walk runs to the manifest baseline-add
#     commit (green by construction). A shallow clone that truncates
#     the chain mid-range FAILs — provenance is never silently
#     skipped over an unverified gap (R-CONFC-7).
#
# Usage: check_abi_scope.py --committed M --derived D --repo-root ROOT
#        check_abi_scope.py --committed M --derived D --repo-root ROOT --replay-last-regen
# Exit 0 = covered, 1 = violation. Standalone for adversarial proofs.
import argparse
import os
import re
import subprocess
import sys
from pathlib import Path

# conf-r2-rev-1 / n-CONFR2-2: never honor object-replacement refs in any
# git read below — a masked or grafted commit misattributes which
# transition carries the drift. check-abi-freeze.sh exports this too;
# the setdefault covers direct invocation.
os.environ.setdefault("GIT_NO_REPLACE_OBJECTS", "1")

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
# R-CONFC-6: marker citations are cross-validated — a marker that cites
# nonexistent evidence is invalid cover. Citation shapes: `*.md` files
# (path-qualified resolves repo-relative; a bare name resolves under
# docs/ring0/decisions/, docs/ring0/, or the repo root), bare `ADR-<n>`
# refs (must match a real `ADR-<n>-*.md` decision row), and `| label |`
# lane-row cites (must name a §13 row's leading label token).
# conf-r2-rev-1 / n-CONFR2-2: case-shifted `adr-<n>` cites and label
# cites delimited by fullwidth `｜` or escaped `\|` pipes demote just
# like the canonical shapes — a ghost cite must not dodge validation
# by changing costume.
CITE_MD_RE = re.compile(r"(?<![A-Za-z0-9_/.-])([A-Za-z0-9_][A-Za-z0-9_./-]*\.md)\b")
CITE_ADR_RE = re.compile(r"\bADR-(\d+)\b", re.IGNORECASE)
CITE_ROW_RE = re.compile(
    r"(?:[|｜]|\\\|)\s*([a-z0-9][a-z0-9-]*[a-z0-9])\s*(?:[|｜]|\\\|)"
)
# Push-trigger ref globs (the abi-freeze.yml set) — tier-2 bound
# sources only (R-CONFR1-1): a pushed side branch may carry green
# state, but containment in one never proved the state was gated.
TRUSTED_REF_GLOBS = (
    "refs/remotes/origin/main",
    "refs/remotes/origin/master",
    "refs/remotes/origin/hoplite/*",
    "refs/remotes/origin/p40/*",
)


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
    `section 8` do not ride on `§80` / `section 80`). Punctuation-
    carrying keys (filenames, ADR stems, ranges) get the same boundary
    anchoring with `.`/`-` counted as name chars — `ADR-0003` does not
    ride `ADR-00030`, `xADR-0003`, or `ADR-0003-old.md`, but still tails
    a path (`…/ADR-0003.md`) and brackets (`(ADR-0003)`) — a filename
    key never matches inside a longer filename (R-CONFC-3).
    conf-r2-corr / R-CONFR1-3: the path is case-insensitive again (the
    pre-boundary substring was) and a `.`/`-` blocks the match only
    when it leads another name char — `per ADR-0003.` (sentence-final
    period) and `per adr-0003` (lower cite) hit, `ADR-0003-old` and
    `x.md.bak`-style dotted tails stay blocked."""
    if re.fullmatch(r"[A-Za-z0-9_§]+", key) or re.fullmatch(
        r"(?:§|section) \d+", key
    ):
        return re.search(
            r"(?<![A-Za-z0-9_])" + re.escape(key) + r"(?![A-Za-z0-9_])", corpus
        ) is not None
    return (
        re.search(
            r"(?<![A-Za-z0-9_.-])"
            + re.escape(key)
            + r"(?![A-Za-z0-9_]|\.[A-Za-z0-9_.-]|-[A-Za-z0-9_.-])",
            corpus,
            re.IGNORECASE,
        )
        is not None
    )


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


def row_cells(row):
    """A §13 record row's cells — split on ` | ` but never inside a
    backtick span: a cited `| label |` or any literal pipe is corpus
    text, not a column break (conf-r2-corr / R-CONFR1-2 — a naive
    `split(" | ")` truncated the surface cell at the first backticked
    citation, so cites after the break escaped bad_citations)."""
    cells, buf, intick, i = [], [], False, 0
    while i < len(row):
        c = row[i]
        if c == "`":
            intick = not intick
        elif not intick and row.startswith(" | ", i):
            cells.append("".join(buf))
            buf = []
            i += 3
            continue
        buf.append(c)
        i += 1
    cells.append("".join(buf))
    return cells


def marker_surface_amendment(row):
    """A §13 record row's 'Surface touched' cell — the manifest row is the
    row's cells joined ` | `; column index 2 is the named surface. A row
    with <3 cells is malformed: it names NOTHING — no silent widening
    to the whole row as corpus (F-EVID-REV-1-2, fail closed). The cell
    is length-capped like the decision corpus (R-CONFC-6)."""
    cells = row_cells(row)
    return cells[2][:CORPUS_CAP] if len(cells) >= 3 else ""


def bad_citations(corpus, file_exists, decision_names, amend_labels):
    """Citations a marker corpus makes that do not resolve — ghost
    evidence is invalid cover (R-CONFC-6: "naming not truth").

    * `X.md` path-qualified  -> the repo-relative file must exist;
      bare `X.md`             -> decisions/, docs/ring0/, or repo root;
    * bare `ADR-<n>`          -> a `ADR-<n>-*.md` decision row exists;
    * `| label |`             -> a §13 row's leading label token. Only
      dashed-lowercase lane-label shapes are validated — capitalized
      table prose (`| Item |`, `| --- |`) is not a row citation.
    """
    bad = []
    for tok in CITE_MD_RE.findall(corpus):
        rels = (
            [tok]
            if "/" in tok
            else [tok, f"{DECISIONS_DIR}/{tok}", f"docs/ring0/{tok}"]
        )
        if not any(file_exists(r) for r in rels):
            bad.append(tok)
    for num in CITE_ADR_RE.findall(corpus):
        stem = f"ADR-{num}"
        names = decision_names()
        if not any(
            n == f"{stem}.md" or n.startswith(f"{stem}-") or n == stem
            for n in names
        ):
            bad.append(stem)
    for label in CITE_ROW_RE.findall(corpus):
        if label not in amend_labels:
            bad.append(f"| {label} |")
    return bad


def evaluate(
    committed,
    derived,
    decision_corpus,
    label="",
    file_exists=None,
    decision_names=None,
    decision_text=None,
):
    """The scope verdict on a committed->derived manifest transition.
    `decision_corpus(name)` resolves a new decision file's marker text,
    `decision_text(name)` the file's whole text (the citation corpus —
    R-CONFR1-2: cites anywhere in a marker must resolve, not just in
    the coverage-scoped surface section), `file_exists(rel)` answers
    repo-relative existence, and `decision_names()` lists the
    decision-file names — all filesystem in live mode, `git show`/
    `git ls-tree` at the replayed commit in --replay-last-regen mode.
    Returns 0 covered / 1 violation.

    R-CONFC-5: positional drift counts — the shared rows' ORDER is part
    of the surface, so a pure reorder (identical row set) is drift that
    must be named like any other."""
    headers = set(committed) | set(derived)
    new_markers = []   # (label, corpus text)
    lost_markers = []  # row text
    drift = []         # (header, direction, row)
    # The §13 label universe for citation checks — the leading token of
    # every amendment row's first cell, both sides of the transition.
    amend_labels = set()
    for h in headers:
        if kind_of(h) != "amendments":
            continue
        for r in committed.get(h, []) + derived.get(h, []):
            amend_labels.add(row_cells(r)[0].split(" ", 1)[0])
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
                    (
                        f"decision {name}",
                        decision_corpus(name),
                        (decision_text or decision_corpus)(name),
                    )
                )
            for name in sorted(set(c_files) & set(d_files)):
                if c_files[name] != d_files[name]:
                    drift.append((h, "changed", d_files[name]))
            continue
        added = [r for r in d if r not in c]
        removed = [r for r in c if r not in d]
        # A reorder leaves the added/removed sets empty while the
        # surface changed — diff the shared rows' relative order
        # (R-CONFC-5).
        common_c = [r for r in c if r in d]
        common_d = [r for r in d if r in c]
        if kind == "amendments":
            for r in removed:
                lost_markers.append(r)
            for r in added:
                new_markers.append(
                    (
                        f"§13 row `{row_cells(r)[0]}`",
                        marker_surface_amendment(r),
                        r,
                    )
                )
        else:
            for r in removed:
                drift.append((h, "removed", r))
            for r in added:
                drift.append((h, "added", r))
        if common_c != common_d:
            for pos, (x, y) in enumerate(zip(common_c, common_d)):
                if x != y:
                    drift.append((h, "reordered", y))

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

    # R-CONFC-6: a marker whose citations do not resolve is not valid
    # cover — "naming is not truth". Only markers added by THIS
    # transition are checked; a cited file may legitimately land in the
    # same commit. ABI-FREEZE-1.0.md itself is always resolvable: it is
    # the gate's own document, never ghost evidence.
    if file_exists is not None and decision_names is not None:

        def _exists(rel):
            if rel in ("ABI-FREEZE-1.0.md", DOC):
                return True
            return file_exists(rel)

        valid = []
        bad_reports = []
        for mlabel, corpus, cite_corpus in new_markers:
            # R-CONFR1-2: citations are validated on EVERY citation-
            # bearing cell — the whole §13 row / the whole decision
            # file — not just the coverage corpus (the surface cell).
            bad = bad_citations(cite_corpus, _exists, decision_names, amend_labels)
            if bad:
                bad_reports.append((mlabel, bad))
            else:
                valid.append((mlabel, corpus, cite_corpus))
        if bad_reports:
            print(f"FAIL{label}: amendment marker(s) cite evidence that does not resolve:")
            for mlabel, toks in bad_reports:
                print(f"  {mlabel}: {', '.join(sorted(set(toks)))}")
            new_markers = valid

    uncovered = []
    for h, direction, row in drift:
        ref = ref_of(h)
        where = where_alts(ref)
        # F-CONF-1-5: a decision-file row locates on the directory alone
        # — the filename is the `what` key and must not serve both.
        what, census = what_keys(kind_of(h), ref, row)
        covered = False
        for _label, corpus, _cite in new_markers:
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


def _git_lines(root, args):
    p = subprocess.run(
        ["git", "-C", str(root)] + args,
        capture_output=True,
        text=True,
    )
    return p.stdout.split() if p.returncode == 0 else []


def _merge_base(root, ref):
    p = subprocess.run(
        ["git", "-C", str(root), "merge-base", "HEAD", ref],
        capture_output=True,
        text=True,
    )
    mb = p.stdout.strip()
    return mb if p.returncode == 0 and mb else None


def _eval_transition(root, commit, label, names_cache):
    """One commit's manifest transition (commit^ -> commit) through the
    scope rules, corpora resolved at that commit. Returns 0 clean /
    1 violation / 2 unprovable (absent parent — shallow truncation)."""
    tag = commit[:12]
    parent = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "-q", "--verify", f"{commit}^"],
        capture_output=True,
        text=True,
    )
    if parent.returncode != 0 or not parent.stdout.strip():
        print(
            f"FAIL{label or f' (regen provenance @ {tag})'}:"
            " parent commit absent —"
        )
        print("  shallow history cannot prove regen provenance; fetch with")
        print("  full history (actions/checkout fetch-depth: 0).")
        return 2
    prev_text = git_show(root, f"{commit}^:{MANIFEST_REL}")
    cur_text = git_show(root, f"{commit}:{MANIFEST_REL}")
    cur_secs = {} if cur_text is None else parse_manifest_text(cur_text)
    if prev_text is None:
        # the manifest was ADDED by this commit — the baseline bake is
        # the only manifest transition that needs no marker.
        print(
            f"  provenance @ {tag}: manifest baseline add — green by"
            " construction"
        )
        return 0
    prev_secs = parse_manifest_text(prev_text)

    def corpus_at_commit(name, _c=commit):
        text = git_show(root, f"{_c}:{DECISIONS_DIR}/{name}")
        return marker_surface_decision_text(text) if text is not None else ""

    def text_at_commit(name, _c=commit):
        return git_show(root, f"{_c}:{DECISIONS_DIR}/{name}") or ""

    def exists_at_commit(rel, _c=commit):
        return (
            subprocess.run(
                ["git", "-C", str(root), "cat-file", "-e", f"{_c}:{rel}"],
                capture_output=True,
            ).returncode
            == 0
        )

    def names_at_commit(_c=commit):
        if _c not in names_cache:
            names_cache[_c] = [
                p[len(DECISIONS_DIR) + 1 :]
                for p in _git_lines(
                    root, ["ls-tree", "-r", "--name-only", _c, "--", DECISIONS_DIR]
                )
                if p.startswith(DECISIONS_DIR + "/")
            ]
        return names_cache[_c]

    return evaluate(
        prev_secs,
        cur_secs,
        corpus_at_commit,
        label=label or f" (regen provenance @ {tag})",
        file_exists=exists_at_commit,
        decision_names=names_at_commit,
        decision_text=text_at_commit,
    )


def _trusted_bound(root, names_cache):
    """The newest manifest-touching commit on HEAD that is PROVEN gated
    — contained in a trusted ref AND whose own commit^->commit
    transition evaluates clean (R-CONFR1-1: containment alone asserted
    'gated at landing' with nothing verifying it — a locally forged
    refs/remotes/origin/hoplite/* ref at the drift commit collapsed
    the bound and laundered it). Tier 1, consulted first — the fetched
    integration tips this checkout actually tracks (HEAD's upstream,
    origin/HEAD's target, origin/main|master): a bound drawn from
    them anchors the integration line, not any pushed-or-forged side
    ref. Tier 2 — the push-trigger globs — only once tier 1 yields
    nothing. A dirty/unprovable candidate is rejected and the
    next-older tried, so the walk lands below it and re-reports the
    violation rather than skipping it."""
    touchers = _git_lines(
        root, ["log", "--format=%H", "HEAD", "--", MANIFEST_REL]
    )
    if not touchers:
        return None
    def _tip_integrated(r):
        """A remote-tracking ref certifies provenance only for lines it
        already integrated INTO this checkout — its tip must be an
        ancestor of HEAD (R-CONFR1-1: an unmerged pushed-but-failed
        branch, or a forged ref whose tip is not in HEAD's own
        ancestry, cannot mint a bound)."""
        tip = subprocess.run(
            ["git", "-C", str(root), "rev-parse", "--verify", "-q", r],
            capture_output=True,
            text=True,
        ).stdout.strip()
        return bool(tip) and (
            subprocess.run(
                ["git", "-C", str(root), "merge-base", "--is-ancestor", tip, "HEAD"],
                capture_output=True,
            ).returncode
            == 0
        )

    tier1 = []

    def _add(r):
        if r and r not in tier1 and _tip_integrated(r):
            tier1.append(r)

    u = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "--symbolic-full-name", "@{upstream}"],
        capture_output=True,
        text=True,
    )
    if u.returncode == 0:
        _add(u.stdout.strip())
    h = subprocess.run(
        ["git", "-C", str(root), "symbolic-ref", "-q", "refs/remotes/origin/HEAD"],
        capture_output=True,
        text=True,
    )
    if h.returncode == 0:
        _add(h.stdout.strip())
    for r in ("refs/remotes/origin/main", "refs/remotes/origin/master"):
        _add(r)
    tier2 = [
        r
        for pat in TRUSTED_REF_GLOBS
        for r in _git_lines(root, ["for-each-ref", "--format=%(refname)", pat])
        if r not in tier1 and _tip_integrated(r)
    ]

    def _tip(r):
        return subprocess.run(
            ["git", "-C", str(root), "rev-parse", "--verify", "-q", r],
            capture_output=True,
            text=True,
        ).stdout.strip()

    def contained(c, refs):
        # strictly below the ref tip: a ref certifies the states it
        # integrated, but a candidate AT the tip itself is the state this
        # run is checking — the tip's own leg belongs to the walk, not
        # the bound (a forged ref pointed AT a clean-covered bake atop
        # unamended drift otherwise mints it as the bound).
        for r in refs:
            tip = _tip(r)
            if tip and c != tip and (
                subprocess.run(
                    ["git", "-C", str(root), "merge-base", "--is-ancestor", c, r],
                    capture_output=True,
                ).returncode
                == 0
            ):
                return True
        return False

    for tier in (tier1, tier2):
        if not tier:
            continue
        for c in touchers:  # git log is newest-first
            if not contained(c, tier):
                continue
            rc = _eval_transition(
                root, c, f" (bound proof @ {c[:12]})", names_cache
            )
            if rc == 0:
                return c
            print(
                f"  bound candidate {c[:12]} rejected — its own"
                " transition is not proven clean"
            )
    return None


def replay_last_regen(root, replay_since=None):
    """F-CONF-1-1 + R-CONFC-1: identical committed/derived manifests
    cannot attest their own provenance, and replaying only the LAST
    manifest-touching commit launders unamended drift behind a
    marker-only bake commit. Replay EVERY manifest-touching transition
    in (bound, HEAD] — each commit's parent manifest -> its own — with
    corpora resolved at that commit; the violating commit fails
    wherever it sits.

    `bound` (the verified-green point): --replay-since /
    $ABI_FREEZE_REPLAY_BASE merge-base with HEAD, else the newest
    manifest-toucher already contained in a CI-gated integration ref,
    else the baseline add — never a silent pass over an unverified gap:
    a commit whose parent is absent (shallow clone) FAILs."""
    bound = None
    names_cache = {}
    since = replay_since or os.environ.get("ABI_FREEZE_REPLAY_BASE") or None
    if since:
        bound = _merge_base(root, since)
        if bound is None:
            print(f"FAIL: replay base '{since}' has no merge-base with HEAD —")
            print("  cannot bound the provenance walk")
            return 1
        bound_desc = f"{since} merge-base {bound[:12]}"
    if bound is None:
        bound = _trusted_bound(root, names_cache)
        bound_desc = f"latest gated manifest commit {bound[:12]}" if bound else "manifest baseline"
    rng = f"{bound}..HEAD" if bound else "HEAD"
    commits = _git_lines(
        root, ["log", "--format=%H", "--reverse", rng, "--", MANIFEST_REL]
    )
    if not commits:
        print(
            f"PASS: no manifest-touching commits since {bound_desc} —"
            " provenance walk empty"
        )
        return 0
    print(
        f"provenance walk: {len(commits)} manifest-touching commit(s) "
        f"since {bound_desc}"
    )
    fails = 0
    for commit in commits:
        rc = _eval_transition(root, commit, "", names_cache)
        if rc:
            fails += 1
    if fails:
        print(
            f"FAIL: {fails} of {len(commits)} manifest-touching commit(s) "
            "carry uncovered drift"
        )
        return 1
    print(
        f"PASS: all {len(commits)} manifest-touching transition(s) since "
        f"{bound_desc} are amendment-covered"
    )
    return 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--committed", required=True)
    ap.add_argument("--derived", required=True)
    ap.add_argument("--repo-root", required=True)
    ap.add_argument(
        "--replay-last-regen",
        action="store_true",
        help="replay EVERY manifest-touching transition since the last "
        "verified-green point (identical-manifest provenance check)",
    )
    ap.add_argument(
        "--replay-since",
        metavar="REF",
        default=None,
        help="bound the provenance walk at merge-base(HEAD, REF) "
        "($ABI_FREEZE_REPLAY_BASE equivalent — CI: PR base tip or the "
        "push's `before` SHA)",
    )
    a = ap.parse_args()
    committed = parse_manifest(a.committed)
    root = Path(a.repo_root)

    if a.replay_last_regen:
        rc = replay_last_regen(root, a.replay_since)
        if rc == 0:
            print("PASS: frozen surface identical to committed manifest "
                  "(regen provenance verified)")
        return rc

    def _live_exists(rel):
        return (root / rel).is_file()

    def _live_names():
        d = root / DECISIONS_DIR
        return (
            [str(p.relative_to(d)) for p in d.rglob("*") if p.is_file()]
            if d.is_dir()
            else []
        )

    derived = parse_manifest(a.derived)
    rc = evaluate(
        committed,
        derived,
        lambda name: marker_surface_decision(root / DECISIONS_DIR / name),
        file_exists=_live_exists,
        decision_names=_live_names,
        decision_text=lambda name: (
            (root / DECISIONS_DIR / name).read_text(encoding="utf-8")
            if (root / DECISIONS_DIR / name).is_file()
            else ""
        ),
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
