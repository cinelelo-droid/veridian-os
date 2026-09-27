# REVIEW-CONF-R1 — adversarial review of the conf-r1-corr corrective

Date: 2026-09-27. Lane `conf-r1-rev-1` on branch `rev/conf-r1` off
`hoplite/parion-f1e092d0` tip `6388010f` (the corrective under review:
`corr/conf-r1` = `0edc4fb7` "conf-r1-corr: ×7", merged `62faad8e`).
Review lane — findings filed, no code fixed (pin file + this report +
ledger row + sidecar only; zero kernel/src bytes moved). Method mirrors
the prior lanes': every attack ran live in a scratch `git worktree`
(`/tmp/confr1-a`, plus `/tmp/confr1-nogit`), never asserted from
reading the diff.

Under review: the conf-r1-corr claim list — 7/7 findings of
`docs/reviews/REVIEW-CONF-CORR.md` (conf-corr-rev-1, verdict REVISE
0c/1M/3m/3n) closed on the ABI-freeze conformance/proof machinery:
`tools/check-abi-freeze.sh`, `tools/check_abi_scope.py` (the
`replay_last_regen` range walk, order-sensitive `evaluate()`,
punctuation-key `key_hit`, `CORPUS_CAP` + `bad_citations`),
`tools/freeze_manifest.py`, `.github/workflows/abi-freeze.yml`
(`ABI_FREEZE_REPLAY_BASE`), the 5-file `assert_chain` port, the
14-runner domain-less-emit `badwin` poison, and the re-aimed host
pins.

Verdict: **REVISE** — `0c/0M/2m/2n` (0 critical / 0 major / 2 minor /
2 notes). The closures verify where exercised: the C1+C2 launder the
original review built is dead (the range walk replays C1's leg and
fails it inside C2's evaluation — live rc=1), stale/pre-planted
markers cannot cross-cover a later drift, pure reorders are drift,
honest amendments still land green end-to-end, and no-git/shallow/
new-branch cases all fail closed. The two minors are residual edges
of the new machinery itself: the trusted-ref bound can be pointed at
an ungated commit (forgeable locally, and poisoned for free by every
push that creates a `hoplite/*` branch), and citation validation only
ever sees a §13 row's surface cell — fabricated authority in any
later cell passes end-to-end.

| id | class | evidence | summary — reach / fix direction |
|----|-------|----------|---------------------------------|
| R-CONFR1-1 | **minor** | `tools/check_abi_scope.py:536-556` (`_trusted_bound` = newest manifest-toucher `--is-ancestor` of any `TRUSTED_REF_GLOBS` ref); live proof `/tmp/confr1-a`: C1 unamended `SYS_ERR_IPC_CANCELLED` drift+regen committed, `git update-ref refs/remotes/origin/hoplite/evil <C1>` → gate prints `provenance walk: 1 manifest-touching commit(s) since latest gated manifest commit c649ce4d` → `PASS` rc=0 — C1's uncovered leg walked **zero** times | **The trusted bound trusts "contained ⇒ was gated", which is forgeable and routinely false.** Any local `update-ref` into `origin/{hoplite,p40}/*` collapses the walk to `(forged, HEAD]` — the drift commit becomes the bound itself and is never evaluated. The non-forged path is worse: `abi-freeze.yml` sets `ABI_FREEZE_REPLAY_BASE=$before`, and a push that *creates* a `hoplite/*`/`p40/*` branch has `before=0000…` → `_merge_base` fails → the push gate FAILs closed (verified `NEWBRANCH_RC=1`) — yet the ref lands on the remote anyway. So a branch carrying unamended drift, red-gated on its own push, still mints a "trusted" bound in every clone; every local/standalone run on descendants silently skips the gap. Reach is bounded to non-CI invocation: on `pull_request`/push-to-tracked-branch the env var wins and the merge-base path is honest — the integration branch stays protected. | Bound only to refs whose gate status is established (`origin/main|master` branch protection), or require the bound commit's own `commit^→commit` transition to evaluate clean before accepting it, or have the workflow push a green-ref marker (e.g. `refs/heads` verified via `gh` status check API) instead of trusting branch-name globs. |
| R-CONFR1-2 | **minor** | `tools/check_abi_scope.py:317-321` (`marker_surface_amendment` returns `cells[2][:CORPUS_CAP]` only); live proof `/tmp/confr1-a`: real `SYS_ERR_IPC_CANCELLED u64::MAX-19→-91` wire drift + §13 row `ghost-disp` naming the drift in the surface cell but citing `ADR-9999` + `ghost-file.md` + `| ghost-lane-x |` in the **disposition** cell → `--amend` baked, gate `PASS (amendment-backed drift): 4 drifted row(s) covered` rc=0 | **R-CONFC-6 is closed only for the "Surface touched" cell — citations anywhere else in the marker row are never validated.** `bad_citations` runs on `cells[2]` alone, so fabricated `ADR-<n>`/`*.md`/`| label |` evidence in the disposition (or any cells[3+]) column lands in the permanent amendment record unchecked — the naming contract holds (cells[2] must still name the drift) but "citations are cross-validated" is true of exactly one column. Same truncation enabler: an internal ` | ` inside the surface cell (e.g. a backticked `| label |` citation) splits the cell early — cites after it vanish from the checked corpus (observed: only `ADR-9999` reported, the `| ghost-lane-x |` and `ghost-file.md` citations inside the same cell after the pipe-break were never scanned). Companion soft edge: a marker whose citations ARE caught is demoted silently — the `FAIL: … cite evidence that does not resolve` print does not exit nonzero when other markers cover the drift; the fabricated citation still merges, only its cover is void. | Validate citations over the full marker row (join all cells, or at minimum cells[2:] — the surface cell must also keep its leading role for coverage), and split cells on the doc's real column count rather than ` | ` so backticked pipe citations cannot truncate the corpus. |
| R-CONFR1-3 | note | live probes vs `check_abi_scope.py:236-259` | **`key_hit`'s punctuation path dropped two honest citation forms.** vs the pre-corrective `key.lower() in corpus.lower()`: (a) case-insensitivity is gone — `per adr-0003` no longer hits `ADR-0003` (the word-key path was always case-sensitive; the punctuation path regressed); (b) `.`/`-` in the boundary class block a **sentence-final** hit — `per ADR-0003.`, `per A-M38-2.`, `…abi-freeze-1.0.manifest.txt.` all miss, so an honest marker ending a sentence on a filename/ADR key fails coverage. Both directions fail closed (the gate refuses, never passes) — friction for honest amenders, not a hole. Same file, pre-existing (not corrective-introduced): `where_hit`'s `/`-blocked left class means a marker naming only `docs/ring0/ABI-FREEZE-1.0.md` fails to locate the doc — the bare `ABI-FREEZE-1.0.md` form is required. | Restore `re.IGNORECASE` on the punctuation-key branch for parity with the old substring; consider `[.]`-as-sentence-final handling (e.g. allow `.` at end-of-text/whitespace boundary on the right when the key itself ends alnum) — or document the strict forms markers must use. |
| R-CONFR1-4 | note | `kernel/tests/r01a-host/src/r_conf_corr.rs:379` (`if src.contains("for failpat in") && !src.contains("fp_hit")`); `tools/run-u17-tcg.sh:896,931,997-1007` | **The fp_hit consumption claim keeps one unpinned hole.** `run-u17-tcg.sh` is the fleet's only `fp_hit`-style runner — it counts hits then gates `overall_status=1` at :997-1007 (honest today), but the R-CONFC-4 fix's per-file conditional still skips it (`!src.contains("fp_hit")`), so nothing pins that the count is consumed — a future refactor can drop `:997` and the r_conf_corr fleet pin stays green. The corrective's own claim ("bind `overall_status=1` consumption wherever a failpat loop exists") reaches 13 of 14 failure-pattern shapes. | Extend the fleet pin with an `fp_hit` branch: assert `fp_hit=$((fp_hit + 1))` inside the loop AND `fp_hit` gating `overall_status=1`/`overall_status` afterward — equal-or-stronger, same convention. |

## Axis dispositions

**Axis 1 — R-CONFC-1 range walk: VERIFIED, residual at the bound.**
Live in `/tmp/confr1-a` (branch `probe/conf-r1-a`): the review's own
launder sequence — C1 = `SYS_ERR_IPC_CANCELLED u64::MAX-19→-90` in
`shared/src/syscall_abi.rs` + `kernel/src/syscall/abi.rs` + ungated
`freeze_manifest.py -o` regen; C2 = junk §13 row `housekeeping-note`
+ `--amend` bake — now ends `FAIL: 1 of 2 manifest-touching
commit(s) carry uncovered drift` with `FAIL (regen provenance @
c649ce4d…)` naming C1's leg, `C2_GATE_RC=1`. The bound chain is
merge-base→trusted-ref→baseline with no silent pass. The residual is
the trusted-ref premise itself (R-CONFR1-1): in CI the env var always
bounds the walk (PR `base.sha` / push `before`), so the hole lives
only in standalone/local runs — but those are the script's documented
mode, and every new-branch push seeds a bad ref for free.

**Axis 2 — stale marker / marker lifecycle: VERIFIED.** A marker
planted in its own commit (S1 `preplanted-probe`, no drift) passes
its leg, then the NEXT commit's drift+regen fails `FAIL … NO
amendment marker` (`STALE_RC=1`) — coverage is per-transition,
`new_markers` is `added`-only, so stale and pre-planted markers are
dead paper. Marker removal/rewrite is `lost_markers` → immediate
FAIL. A marker naming only part of the drift fails the census.
Honest amendment (drift + naming row + `--amend` in ONE commit)
lands `PASS (amendment-backed drift): 4 drifted row(s) covered`
end-to-end (`HONEST_RC=0`) — no honest-flow regression observed
through the gate.

**Axis 3 — R-CONFC-3/5/6 key & corpus mechanics: PARTIAL.**
Boundary anchoring verified: `ADR-00030`/`xADR-0003`/`ADR-0003-foo.md`
path-tail all correctly miss `ADR-0003`; `my_syscall_abi.rs` misses
`syscall_abi.rs`; `§3` misses `§30`; `(ADR-0003)` and
`docs/…/ADR-0003-foo.md` hit where they should. `evaluate()`'s
`common_c != common_d` leg surfaces `reordered` rows — a live
`SYS_TCB_CREATE`/`SYS_TCB_DELETE` swap fails `REORDER_RC=1` with
zero add/remove rows, and the row is coverable by normal naming.
`bad_citations` catches all three ghost shapes when they appear in
cells[2] (verified by direct call: `['ghost-file.md','ADR-9999',
'| ghost-lane-x |']`). The residuals are R-CONFR1-2 (only cells[2]
is ever scanned) and R-CONFR1-3 (case/sentence-final regressions).

**Axis 4 — R-CONFC-2/4 fleet + pins: VERIFIED with one pin hole.**
`assert_chain` exists in exactly the five patched files; each body
carries `_empty_marker_list` + `'$1>p{print $1;exit}'` post-prev
binding, callers consume via `|| failures=$((failures+1))`, and a
missing marker sets `ok=0` without corrupting `pos` — the chain
cannot skip. The residual `head -n 1` uses elsewhere (g4/g5/g7)
are panic-vs-marker position probes on per-iteration logs, not the
chain family — correctly out of the sweep. DOMAIN_EMIT_RUNNERS (14)
match the RLENGTH-window census exactly; `run-g11-tcg.sh`'s RLENGTH
use is match-extraction (`substr($0,RSTART,RLENGTH)`), not an emit
window — correctly out of the sweep. The one hole is R-CONFR1-4:
`fp_hit` remains a pin exemption.

**Axis 5 — R-CONFC-7 fail-closed edges: VERIFIED.** `/tmp/confr1-nogit`
(full tree copy, `.git` absent): `FAIL: no git history — regen
provenance cannot be skipped`, `NOGIT_RC=1` — the PASS-shaped skip
is gone. New-branch push emulation
(`ABI_FREEZE_REPLAY_BASE=0000…`): `FAIL: replay base … has no
merge-base`, `NEWBRANCH_RC=1` — fails closed, and this very failure
is what seeds the R-CONFR1-1 poison refs. Shallow-history parents
absent → FAIL by construction (code-verified).

**Axis 6 — successor_admits / pin-farm mechanics: VERIFIED.** MODS is
exact-match post-`pub mod ` strip + `;` cut; ROWS is `starts_with`
prefix on `| label |` needles — the trailing ` |` in each needle
blocks `| conf-r1-rev-1-x |`-style tail rides, and no empty needle
exists to admit everything. `own_mod_last`/`ledger_row_at_end`
pins admit successors through the union, so this lane's END
placements land without weakening any prior assert.

## Live attack log (scratch `/tmp/confr1-a`, HEAD-probe branch)

| attack | result |
|--------|--------|
| C1 drift+ungated regen | FAIL at own leg (`c649ce4d`) |
| C1+C2 marker-only bake (the R-CONFC-1 launder) | FAIL — `1 of 2 … uncovered drift`, `C2_GATE_RC=1` |
| forged `origin/hoplite/evil` → C1 | **PASS — bound collapse (R-CONFR1-1)** |
| honest drift+marker+`--amend` one commit | PASS `4 drifted row(s) covered`, `HONEST_RC=0` |
| ghost cites in surface cell (cells[2]) | FAIL — `ADR-9999` reported, amend refused |
| ghost cites in disposition cell (cells[3]) | **PASS — never validated (R-CONFR1-2)**, `GHOST_DISP_RC=0` |
| internal ` \| ` inside surface cell | truncates checked corpus at the break |
| pre-planted marker, drift next commit | FAIL `STALE_RC=1` — per-transition coverage only |
| pure reorder `SYS_TCB_CREATE`/`SYS_TCB_DELETE` | FAIL `REORDER_RC=1` — `reordered` rows surfaced |
| `ABI_FREEZE_REPLAY_BASE=0000…` (new-branch push) | FAIL `NEWBRANCH_RC=1` — closed, and seeds R-CONFR1-1 |
| tree without `.git` | FAIL `NOGIT_RC=1` — skip note removed |
| `key_hit` probes | `ADR-0003.`/`adr-0003`/`A-M38-2.` miss (R-CONFR1-3); `ADR-00030`/`xADR-0003`/`my_syscall_abi.rs` correctly miss; `(ADR-0003)`/path tails hit |
