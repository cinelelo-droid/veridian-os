# Governance — how a finding becomes a fix

This document describes the defect pipeline as it actually runs on the
`hoplite/parion-*` integration branch today: a solo-author project whose
work lands through Devin lanes. It is descriptive, not aspirational —
there is no committee, no CODEOWNERS file, no triage rota. The
discipline is the pipeline itself: every change arrives as a lane with
an evidence record, and every finding is tracked from report to fix to
re-review.

Related reading: [../CONTRIBUTING.md](../CONTRIBUTING.md) (the honesty
doctrine + lane mechanics), [audits/README.md](audits/README.md) (the
reports this pipeline has produced so far), [SECURITY.md](SECURITY.md)
(how to report a vulnerability), and
[ring0/ABI-FREEZE-1.0.md](ring0/ABI-FREEZE-1.0.md) (the amendment gate
some findings ride instead of a fix).

## The pipeline: audit → corrective → review

A finding moves through three lane kinds, in order:

```text
audit ──files finding──▶ corrective ──discharges id──▶ review ──verdict──▶ (loop)
```

### 1. Audit lane — reports, never fixes

Branches `audit/<surface>-N` (e.g. `audit/cap-1`, `audit/llm-1`). An
audit lane is **read-only** on the audited surface: its only edits are
the report (`docs/audits/AUDIT-REPORT-*.md`), the lane's own
defect-evidence pins (`kernel/tests/r01a-host/src/r_*_audit*.rs`), a
ledger row, and the sidecar. Every finding carries a file:line anchor,
a reproduction shape, and a severity on the C/M/m/n alphabet (critical
/ major / minor / nit). The verdict is `findings-filed` or `clean`,
never prose — and CONFORMANT is never claimed without evidence.

### 2. Corrective lane — fixes what a report filed

Branches `corr/<x>` / `<x>-corr` (e.g. `corr/cap-1`, `i2-corr`). A
corrective lane owns **dispositions** for the filed ids: each F-/M-/m-/
n- id is resolved, ruled (an honest bound or an amendment-class
deferral — see below), or demoted to a note — never silently dropped.
The fix itself lands on the corrective branch; the architect merges it
(see the merge convention below). Corrective lanes are the only lane
kind that edits source in response to a filed finding.

### 3. Review lane — re-verifies, never fixes

Branches `review/<x>` / `<x>-rev-N` (e.g. `i-rev-3`, `review/i3`). An
internal adversarial/fidelity review of *merged* work — a corrective, a
feature lane, a whole track — filing
`docs/audits/REVIEW-INTERNAL-*.md` with the same findings table shape
(id · class · file:line · reproduction · corrective scope) and a
verdict (`SOUND`, `REVISE`, `HOLD`). A review lane reports findings and
names their corrective owner; it never carries the fix. New findings
get new ids, and the loop repeats.

Internal review also fires without a preceding external audit — review
lanes audit merged work directly (the `REVIEW-INTERNAL-I*` series).
Either way the invariant is the same: **no lane both files and fixes
the same finding.**

## The defect-evidence pin lifecycle

Audit and review lanes land host pins that *assert the defect*: a pin
says "the buggy shape is present" (a missing gate, an unchecked door),
so the finding is machine-checkable and cannot silently drift while it
stands unfixed.

When the corrective lands, those assertions would start failing — so
the same convention re-aims them: a `fix: re-anchor defect-evidence
pins post-<lane>` commit flips each pin to assert the *post-fix* shape
(e.g. `r_cap_audit1` re-aimed post-`a-cap-corr`: "lost the owner check
— F-CAP-1-1 regression"). The pin is never deleted and never weakened —
it becomes the standing regression watch for the fix itself. The
successor-row convention is identical for ledgers and re-anchored
carries: re-aimed to the new end state, never loosened.

## The merge convention

Lanes push branches; the architect merges them into the integration
branch. There are no pull requests on the trunk path. The merge commit
names what it discharges — `merge corr/cap-1: … (F-CAP-1-1)`,
`merge audit/llm-1: … (F-LLM-1-1/2)` — so `git log --oneline` reads as
the pipeline's docket: audit merge → corrective merge → pin re-aim
commits → review merge. Small mechanical follow-ups (pin re-aims,
ledger fixes) may land directly on the integration branch as `fix:`
commits.

## The amendment gate — where some findings can't land

Some findings are **amendment-class**: they touch the frozen ABI
(`shared/` wires, the 74-row `conformance/abi-freeze-1.0.manifest.txt`
surface) or a §5 refused row of
[ring0/R0_14_BOUNDARY_1.0.md](ring0/R0_14_BOUNDARY_1.0.md). These are
not defects a corrective lane can simply fix — they ride the §8
amendment gate of [ring0/ABI-FREEZE-1.0.md](ring0/ABI-FREEZE-1.0.md):

- additive-only until ABI 2.0; an unused or replaced row is deprecated,
  never silently recycled;
- every post-freeze change carries an `ARCH-DECISION`-style record
  under `docs/ring0/decisions/` (the A-NN-N series) or a §13 amendment
  record row;
- `tools/check-abi-freeze.sh` (re-run in CI by
  `.github/workflows/abi-freeze.yml`) rejects manifest drift without
  one.

Audits file these as markers, not as defects with a corrective owner
(e.g. F-CAP-1-11, m-38-2 — both recorded amendment-class and routed to
the §8 gate rather than to a corrective lane).

## What a good contribution looks like

For an outside contributor the rule is the one the lanes follow:
**report the finding; don't fix your own finding.**

- Found a defect? File it with a reproducer — the `finding` issue form
  for audit-shape defects, `bug_report` for a documented-path failure.
  Give the surface, the anchor (file:line, or a verbatim command +
  log), the reproduction, and the impact. Severity is assigned on
  review, not self-graded.
- Have a fix? Say so in the report — a patch lands as the *corrective*
  for a filed finding and names the finding id it discharges. An
  unsolicited fix with no filed finding skips the pipeline and will be
  asked for its reproducer first.
- Touching the frozen ABI or a §5 refused row? That is an amendment,
  not a bug report or a drive-by patch — propose it through the §8
  gate (the `improvement` form's directions checklist routes this).
- Evidence is a log or a pin, never prose
  ([../CONTRIBUTING.md](../CONTRIBUTING.md)): a report that names a
  runner command and pastes the log tail beats one that describes them.

## What this document does not claim

There is no governance body, no SLA, and no review quorum — the
architect is the merge authority and the pipeline's arbiter, and the
lanes are Devin sessions. The severity alphabet, the lane kinds, the
pin lifecycle, and the gates above are the whole process: they exist so
a finding's path from report to fix is legible in the tree, not to
simulate a larger org than the one that is running.
