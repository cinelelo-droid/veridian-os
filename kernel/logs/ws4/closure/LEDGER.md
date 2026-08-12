# Follow-up Ledger — Phase 1 closure (Directive G)

Disposition of every follow-up item raised by the reviewer and the architect
across the closure bundle. Each row carries: origin, item, disposition
(CLOSED / RISK_ACCEPTED), owner, blocking (all NO), and expiry/review trigger.
All rows are **non-blocking** for Phase 1 closure; blocking is recorded as NO
for every entry.

## Rows

| ID | Origin | Item | Disposition | Owner | Blocking | Risk statement / evidence pointer | Expiry / review trigger |
|----|--------|------|-------------|-------|----------|-----------------------------------|--------------------------|
| FU-1 | REVIEW-I3B.md §6.1 | "GATE C" citations in `step13-boot-matrix.md`/`FINAL_AUDIT.txt` refer to a gate absent from any authoritative document | **CLOSED** (errata) | architect | NO | Sealed files stay immutable; the errata is recorded here: smp=1 BspOnly is an **implementer-declared classification** whose true basis is the legacy compatibility gate at `selected_count()==1`, not a documented "GATE C". Evidence: `boot-matrix.md` (smp1 BspOnly 3/3) + `REVIEW-I3B.md`. | None (documented) |
| FU-2 | REVIEW-I3B.md §6.2 | smp=1 final-mask question for the formal close-out matrix | **CLOSED** | architect | NO | WS4 matrix realized exactly the expected `APs=0, final mask=0x1`: smp1 3/3, marker `[R02BI3B] … mask=0x1 zero AP targets`, `compatibility=BspOnly`. Evidence: `boot-matrix.md`; `validate_phase1.*` CHECK-3b. | None (realized) |
| FU-3 | REVIEW-I3B.md §6.3 | R2 marker grammar vs handoff exact-marker block (D1) | **CLOSED** | architect | NO | Whole-token markers in `boot-matrix.md` and the validators match the handoff exact-marker block verbatim (`[R02BI3AR2] final online mask mask=0x3 expected_aps=1`, `Online commit completed`, `AP deadline honored`). Evidence: `validate_phase1.*` CHECK-3c/3d; `boot-matrix.md` verbatim quotes. | None (verified) |
| FU-4 | REVIEW-I3B.md §6.4 | Canonical Cargo.lock raw-SHA-1 vs git-blob explanation (D3) | **CLOSED** | architect | NO | Explanation preserved at `REVIEW-I3B.md` §7 (root + archived): the first value is the raw file SHA-1, the second is the git blob object ID; they differ by git's `blob <size>\0` prefix and are both canonical in their own domains. | None (archived) |
| FU-5 | REVIEW-I3B.md §6.5 | Scenario-1/2/5 threaded races (D4) if host concurrency evidence reopens | **RISK_ACCEPTED** | architect | NO | The close-out matrix did not reopen host concurrency evidence. Risk statement: the races are only observable under host-threaded (host-cooperative) model tests; the kernel boot/admission path is single-threaded at freeze, so they do not affect boot-time behavior. | Any concurrency rework of the R2 admission path; Phase 2 |
| P1-DEADLINE-RACE | PLAN.md R1/WS5 | Deadline-boundary race observed on the pre-R2 **legacy** profile (WS2 failed 4/5, 5/5 at 250 ms) | **RISK_ACCEPTED** (NON_BLOCKING) | architect | NO | **(a) Risk statement:** the race is a timing-boundary exposure of the *legacy* admission path and was **never reproduced on the modern `r02b-i3ar2-linearizable` profile** — WS4 is 23/23 clean including the `AP deadline honored` anchors that the validators assert. **(b) Legacy deprecation note:** R2 `ApBootstrapControlR2` + the I.3B freeze replace the legacy admission path; the legacy profile is retained for diagnostics only and is not the closure evidence path. **(c) Blocking:** NO. | WS5 fix cycle (`ws5-p1-deadline-race`) or Phase 2 |
| PROC-VIOL-1 | Directive C (architect override) | "Phase 4 implementation work existed uncommitted on MAIN before Phase 1 closure." | **RISK_ACCEPTED** (mandatory, NON_BLOCKING) | architect | NO | Risk statement: unreviewed Phase 4 in-flight work risked loss and broke MAIN gate hygiene before closure. Mitigation: the 22-file set was preserved via a SHA-256 manifest and frozen on `frozen/phase4-inflight` (exactly one WIP commit, message byte-exact, `freeze-verify.out`); MAIN porcelain 0 with HEAD unchanged. | Phase 4 authorization (no further `frozen/phase4-inflight` commits until then; no merge without architect approval) |

## Backing evidence

- `boot-matrix.md` — 23-run matrix, marker quotes, idemprofile conclusion.
- `validate-sh.out` / `validate-ps1.out` — CHECK-3b/3c/3d, byte-identical.
- `freeze-verify.out` — MAIN porcelain 0, HEAD unchanged, manifest 22/22.
- `REVIEW-I3B.md` §6 (items 1–5) and §7 (Cargo.lock explanation).
- `PLAN.md` R1/WS5 (P1-DEADLINE-RACE origin).

All 7 rows are **non-blocking** for Phase 1 closure.