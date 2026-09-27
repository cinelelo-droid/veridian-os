# REVIEW-CONF-CORR — adversarial review of the a-conf-corr corrective

Date: 2026-09-27. Lane `conf-corr-rev-1` on branch `rev/conf-corr`
off `hoplite/parion-f1e092d0`
tip `516ccf44` (the corrective merge itself: `corr/conformance-1` =
`c09a3912` "a-conf-corr: ×11"). Review lane — findings filed, no
code fixed (pin file + this report + ledger row + sidecar only; zero
kernel/src bytes moved). Method mirrors the audit's: every attack ran
live in scratch `git worktree`s (`/tmp/confrev*`), never asserted
from reading the diff.

Under review: the a-conf-corr corrective's claim list
(`docs/corr/A-CONF-1-CORRECTIVE.md`) — 11/11 findings closed on the
proof machinery itself: `tools/check-abi-freeze.sh` (identical leg →
regen-provenance replay), `tools/check_abi_scope.py`
(`--replay-last-regen`, boundary-aware `where_hit`, per-member
census, bounded decision corpus), `tools/freeze_manifest.py`
(gated `--amend` + deriver gaps), `successor_admits` ROWS pruning +
8 own-row sites, 74 `tools/run-*.sh` (failpat → `overall_status`,
`xn` fail-closed, domain-anchored TOOL_SPLICED close, chain
post-prev binding + empty guard), `conformance/assist/src/cases.rs`
attestation boundary, `abi-freeze.yml` fetch-depth.

Audit under closure: `docs/audit-conformance-1.md` (1c/3M/3m/4n).

Verdict: **REVISE** — `0c/1M/3m/3n` (0 critical / 1 major / 3 minor /
3 notes). The fixes that landed verify where exercised — the
provenance leg genuinely fails a landed drift+regen+zero-amendment
AT its own commit, the boundary/census/dir/cap fixes all hold under
live probes, and `--amend` correctly refuses unnamed drift. The major
is a depth bound on the new machinery itself: `--replay-last-regen`
evaluates only the LAST manifest-touching commit, so a two-commit
sequence (drift+regen, then any marker-only bake) exits green with
the unamended drift baked into the committed baseline.

| id | class | evidence | summary — reach / fix direction |
|----|-------|----------|---------------------------------|
| R-CONFC-1 | **major** | `tools/check_abi_scope.py:379-425` (`git log -n1 --format=%H -- MANIFEST_REL`); live proof in `/tmp/confrev`: C1 `SYS_ERR_IPC_CANCELLED u64::MAX - 19 → - 90` + `freeze_manifest.py -o` regen, zero amendment → `FAIL (regen provenance @ f4828fb4333b)` rc=1; C2 junk §13 row `housekeeping-note` + `freeze_manifest.py --amend` bake → `PASS (regen provenance @ 1bc8b14b0925): no surface drift (1 new marker(s))` rc=0 | **The provenance replay is one commit deep — a drift+regen commit is laundered by any later marker-only manifest touch.** `replay_last_regen` finds the last commit touching the manifest and evaluates `commit^ → commit`. At C2 that transition is marker-only (the drift was normalized into the baseline by C1's ungated `-o`), so zero drift is replayed and the junk marker needs to name nothing. CI evaluates a PR at HEAD — a `[drift+regen, marker-bake]` pair lands green; the C1 violation never surfaces. The launder does not even require intent: any subsequent amendment commit for unrelated work permanently normalizes a prior unamended landing. Bounds verified: single-commit drift+regen+junk-marker still FAILs (`uncovered removed/added` — the marker must name the drift when they share a transition), and `--amend` refuses a gate-visible uncovered diff. The escape exists because C1's committed manifest is never re-examined. | Replay every manifest-touching transition in the evaluated range — `git log --format=%H --reverse <merge-base or last-green>..HEAD -- MANIFEST_REL`, `evaluate()` each `commit^ → commit`; or bound `--replay-last-regen` to `git merge-base` in CI so a PR is replayed from its base, not its tip. A flag on the pushed range is enough — the gate already runs on `pull_request`. |
| R-CONFC-2 | **minor** | `tools/run-r29-4-tcg.sh:298-317`, `run-r30-1-tcg.sh:313-321`, `run-r30-2-tcg.sh:326-334`, `run-r30-6-tcg.sh:347-355`, `run-r36-1-tcg.sh:343-351` — all absent from `git diff --name-only 8574f48d^..516ccf44` | **A fifth chain-scan family, `assert_chain`, escaped the "fleet-wide" F-8/F-9 sweep.** These five TCG runners keep `grep -boF "$marker" … | head -n 1` (first-occurrence binding — a stale earlier emission satisfies the chain) AND `ok=1` with `for marker in "$@"` (an empty chain prints `[OK] chain complete (0 markers in order)` — the exact vacuous attestation F-9 named). Same hazard class, different function name: the sweep covered `scan_chain`/`scan_nth_chain`/`check_chain`/inline loops only. The r_conf_corr fleet pin misses them too — its per-file checks are conditioned on `for failpat in` / `prev_line=0`, neither of which appears in the assert_chain family. Chains are non-empty today, so the hazard is structural — same severity basis as the original note, but the corrective's fleet-wide claim is what makes it a m: the claim and its pin both over-reach. | Port `assert_chain` to the `prev_line`/post-prev-occurrence + `_empty_marker_list` shape, and extend the fleet pin to condition on `assert_chain`/`head -n` binding (or assert the family is gone). |
| R-CONFC-3 | **minor** | `tools/check_abi_scope.py:149-151,202-213` | **`key_hit` punctuation fallback is an unanchored substring — a stem-prefix collision across decision files covers the wrong file.** Decision keys are `[name, name.removesuffix(".md")]`; `ADR-0003` contains `-`, so it takes `key.lower() in corpus.lower()` — a marker whose corpus cites `ADR-00030` (or `ADR-0003-old.md`, `xADR-0003`) covers drift on `ADR-0003.md`. Same for every hyphenated/dotted key (ranges, filenames): boundary protection only exists for `[A-Za-z0-9_§]+` keys. Narrow but real — the corpus need not exist as a file, just name a superstring of the stem. | For punctuation-carrying keys use a boundary regex that allows non-word neighbours (`(?<![A-Za-z0-9_.-])`/`(?![A-Za-z0-9_.-])`) rather than raw substring — a filename key should still tail a path but never a longer filename. |
| R-CONFC-4 | **minor** | `kernel/tests/r01a-host/src/r_conf_corr.rs:241-246, 192-208, 353-361`; manifest :1423 | **Pin honesty — three needles bind weaker than they attest.** (a) `f2_manifest_freshness` asserts `manifest.contains("u4")`/`contains("a-wave4-corr")`/`contains("a-conf-corr")` — but the a-conf-corr §13 row's own text (`:1423`) contains the substrings "u4" and "a-wave4-corr", so all three assertions pass even if the `u4` and `a-wave4-corr` rows were dropped; presence ≠ bake. (b) `f1` asserts `"--replay-last-regen"` on the whole file — presence-level, positional-insensitive: moving the call out of the `cmp -s` branch into dead code keeps the pin green (the literal also rides the header comment). The drift-leg `!contains("exit 0")` slice does bind the real exit ordering — that part is honest. (c) `f8_f9`'s per-file loop asserts the `a-conf-corr/F-CONF-1-8` marker comment landed, not `overall_status=1` consumption — a runner can drop the gating line and keep the comment; and files using `fp_hit` get zero consumption check at all. | Bind the substring pins to row shape (`contains("u4 | ")`/`startswith`-style row anchors or the section's row census); slice the provenance pin to the `cmp -s` branch text; per-file assert `overall_status=1` wherever a failpat loop exists, not just the marker comment. |
| R-CONFC-5 | note | live proof `/tmp/confrev3`: swapped `SYS_CNODE_COPY`/`SYS_FRAME_MAP` arm blocks in `kernel/src/syscall/mod.rs` + regen + commit → `PASS (regen provenance): no surface drift (0 new marker(s))` | **`evaluate()` is order-blind.** `added`/`removed` are membership tests (`r not in c`) — section order is discarded. A dispatch-arm reorder lands identical sets → invisible. Inert on today's surface (arms key disjoint `SYS_*` constants; Rust first-match can't alias them), but the freeze cannot see positional semantics (implicit-discriminant enums, wildcard-adjacent arms, ordered match-site lists) if one ever joins the watched surface. | Record section row order as an order-aware digest per section (e.g. a per-section sha256 over the ordered row list) so reorder is drift, or document the set-semantics bound explicitly. |
| R-CONFC-6 | note | `tools/check_abi_scope.py:263-265,287-305`; live proof `/tmp/confrev`: §13 row naming nonexistent `ADR-9999`/ghost rows covered real drift | **Marker citations are never cross-validated — "naming not truth".** `marker_surface_amendment` takes `cells[2]` verbatim as the corpus; nothing checks that cited rows/decisions exist, nor that the marker's OWN §13 row is well-formed beyond `len(cells) >= 3`. Also asymmetric: the decision-file corpus is heading-bounded + `CORPUS_CAP=4096`, but a §13 surface cell is uncapped — a giant cell can name everything (or nothing) without bound. The audit bounded this class already; it becomes load-bearing in combination with R-CONFC-1 (the launder's marker needs to name nothing). | Optional hardening: cap cells[2] at CORPUS_CAP for symmetry; validate cited `| label |`/`*.md` tokens resolve to real rows/files. |
| R-CONFC-7 | note | `tools/check-abi-freeze.sh:55-66`; `tools/run-g27-tcg.sh:1054,1064` | **Two residual fail-soft edges.** (a) `git` absent → `rev-parse` fails → the else prints `note: no git history — regen provenance check skipped` + `PASS` and exits 0 — fail-open on missing git while shallow history FAILs. CI is safe (`fetch-depth: 0`), but a tarball/vendored extract silently skips provenance — a real divergence between shipped-source and git-checkout evaluation. (b) `xn`'s close is `index($0, dom " TOOL_SPLICED")` — when the emit line carries no `^[A-Z]+]` prefix `dom=""` and the close degrades to any-domain ` TOOL_SPLICED`, truncating the window early: an `xn` absence check can then pass on a truncated window. All 360 fleet `xc`/`xn` calls bind `nth=1` — the `seen>=nth` math is exact, no off-by-one. | (a) is defensible (honest print) — a `--strict` env/flag could make no-git FAIL; (b) treat a domain-less emit line as FAIL rather than open an unanchored window. |

## Axis dispositions

**Axis 1 — F-CONF-1-1 provenance leg: PARTIAL.** The mechanism works
at the tip: a landed drift+regen+zero-amendment commit FAILs at its
own SHA (`f4828fb4…` rc=1, proven live), worktrees resolve correctly
(`.git`-file indirection handled — attack (d) verified), and temporal
decoupling works legitimately — drift committed without regen then
regen in a later commit with a naming marker covers as designed
(attack (b) benign). But R-CONFC-1 caps it at depth-1: the gate sees
only the last manifest-toucher. Attack (a) lands differently than
expected — a phantom-citation marker covers drift in its own
transition only if it names the where/what keys; cross-commit it
names nothing and still passes because nothing needs naming. Attack
(c): a drift in a file outside manifest extraction is outside the
freeze's contract by design (the watch-set is enumerated), not a new
hole.

**Axis 2 — F-2 stale manifest + `--amend`: VERIFIED.** A manifest one
amendment stale FAILs rc=1 (`marker rows landed without a bake`);
`--amend` refuses when the scope check names uncovered drift rc=1;
marker-only and identity diffs are writable by design (the R-CONFC-1
enabler); `freeze_manifest.py` is the only manifest writer in-tree
(the plain `-o` path is ungated by architecture — the gate is the
enforcement point).

**Axis 3 — F-3/4 boundary + census: VERIFIED.** Live probes: bare
`mod`/`dispatch` alts gone (substring case fails); `XSYS_SEND`,
`SYS_SENDBACK`, cross-path `mm/mod.rs` all fail correctly; `/`
-carrying alts tail longer paths only at segment boundary; census
requires BOTH old+new member sets in ONE marker — union across
markers fails closed; `SYS_X_72/78/79` shorthand expands to members
and nonexistent members fail to match. Residual: bare `mod.rs`
basename remains a sanctioned where-alt (`base != "mod.rs"` only
drops the stem) — `mod.rs` still matches by full-basename hit, a
known ambiguity by design.

**Axis 4 — F-5/6/7: VERIFIED.** Decision `where` binds to
`decisions/` alone (a `.rs` drift cannot ride a decisions-corpus);
the cap is heading-bounded + 4096 and both escape directions
fail-closed (a >4096 marker just fails to cover). The 15 pruned ROWS
labels are doc-table shapes (`| Item |`, `| Step |`, `| --- |`…) —
no legitimate lane row matched them (146 `| ---` separator hits are
table structure, not lane rows). All 8 own-row sites now field-check
unconditionally (`.find(|l| l.starts_with("| <lane> |"))` separate
from last-row admit). Host suite confirms zero pin regressions.

**Axis 5 — F-8/9 TCG fleet: PARTIAL.** Canonical g27 mechanics
verified: failpat hits consume `overall_status=1` (:1220) — gated,
not advisory; fatal-family patterns (`*FAIL*|*PANIC*|*panic*|*unhandled*|*MISMATCH*`)
never suppressed by a trailing `leg …: PASS`; evidence-family
suppression is the designed whitelisting; `xn` fail-closed math is
exact (`END {exit !(seen>=nth && !found)}`; all 360 call sites are
nth=1). Two residuals: R-CONFC-2's untouched assert_chain family,
and R-CONFC-7(b)'s domain-less emit truncation.

**Axis 6 — pin honesty: PARTIAL.** Gate-source needles bind real
logic where sliced (`drift_leg` no-`exit 0` inside the `cmp -s`
branch region; `fetch-depth: 0` on the CI checkout); fleet needles
cover the canonical file. R-CONFC-4 files the three places the pins
attest more than they bind. `zero_kernel_src_edits` is vacuous by
transitivity (the pin cannot observe git) — recorded, not a finding.

**Axis 7 — process: VERIFIED.** `freeze_manifest.py` is the only
manifest writer; `--amend` is the only gated path; the test suite
`tools/test-check-abi-scope.sh` + `tools/test-freeze-manifest.sh`
exercise the machinery on fixtures. No ungated regen path beyond the
intended plain `-o` derivation (caught by the gate, modulo R-CONFC-1).

## Live attack log (scratch worktrees, `rev-probe-*`)

```
confrev  C1: SYS_ERR_IPC_CANCELLED -19→-90 + `freeze_manifest.py -o` + commit
         gate @C1: FAIL (regen provenance @ f4828fb4333b) rc=1   ← fix works at tip
confrev  C2: junk §13 row `housekeeping-note` + `freeze_manifest.py --amend` + commit
         --amend allows the marker-only diff (by design)
         gate @C2: PASS (regen provenance @ 1bc8b14b0925): no surface drift (1 new marker(s)) rc=0
         → R-CONFC-1: C1's unamended drift is baked at a green gate — depth-1 launder
confrev2 drift-only commit then later regen+amend commit — legitimate coverage, benign
confrev3 SYS_CNODE_COPY/SYS_FRAME_MAP arm-block swap + regen + commit
         gate: PASS … (0 new marker(s)) → order-blind evaluate — R-CONFC-5
confrev4 stale manifest → FAIL rc=1; --amend with unnamed drift → REFUSE rc=1 — F-2 sound
confrev5 drift+regen+junk-marker in ONE commit → FAIL "not named by any new marker" rc=1
         → bounds the hole: laundering requires ≥2 commits
```
