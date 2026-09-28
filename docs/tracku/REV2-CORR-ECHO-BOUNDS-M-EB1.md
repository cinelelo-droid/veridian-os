# REV2-CORR-ECHO-BOUNDS-M-EB1

**Exact base:** `corr/echo-bounds-m-eb1` at `15e756ecc054e59f674e7810d09c558573515033` (PR #11, stacked on `rev/echo-bounds`; merge-base `a95e4554`). Comparison: diff `a95e4554..15e756ec`, one commit. Isolated review on `rev2/corr-echo-bounds-m-eb1`; production and the subject's defect pins untouched — the only source-level writes are this lane's pin file, the lib.rs/ledger admissions, the END row, and the mechanical `rows, 439 -> 440` re-aim cells that the END row forces (including the subject pin's own census cell — bookkeeping only, no defect logic changed).

**VERDICT: REVISE — 0c/0M/1m/1n.** The corrective genuinely closes the three pinned repros — the canonical glued-ACK-then-bare-refusal smuggle and the stale refusal both fail, fixtures are 7/7, the committed serial re-verifies byte-exact at offset 33116. But the m-EB1-1 fix treats the belated prompt as the end of the command's output region, and the belated prompt marks only its FIRST output line. The child-free probe `over_ack < next_prompt` still lets a clip+spawn through on the two orderings the new fixtures never exercise, and the per-leg pid freshness binds stay adjacent-only.

## Reproduced defects

1. **m-REV2-EB1-1 (m, expected-red): the envp-over child-free probe bounds by the belated prompt, not by the command's output region.** `tools/verify-echo-readback.py:184-188` scans `(?:veridian> )?spawned echo pid=[0-9]+ state=live` from `over_cmd + 1` and flags a smuggle only when the first hit lands strictly before `next_prompt` — the first `veridian> .*` line after the command echo. On a double-injected leg the belated prompt glues onto the command's FIRST output line; every later output line of that command is bare until the next injected echo (`veridian> for v in ... unset ...`). Two orderings escape:

   - **Glued refusal, then bare child.** `run echo` / `veridian> run: envp exceeds the contract bounds (8 entries, 32 bytes each)` / `spawned echo pid=16 state=live` / `wait pid=16 exited code=30` / `veridian> for ... unset ...` — the wire-consistent shape: the prompt glued onto the refusal (first output), and the smuggled child's ACK lands after it. `over_ack` (the pid=16 line) is `> next_prompt` (the glued refusal), so the probe never fires, and the refusal itself passes the new window check because it IS the glued line. `verify(..., "envp-over")` → `True` ("envp overflow refused pre-door") AND `verify(..., "envp-recover")` → `True` — the runner's staged gate is as blind as the final verdict.
   - **Bare refusal, then glued ACK.** `run echo` / `run: envp exceeds ...` / `veridian> spawned echo pid=16 state=live` — the prompt-bearing line IS the smuggled ACK, so `over_ack == next_prompt` and the `<` bound is false again; the bare refusal lands inside the window. Passes both stages.

   The fix closed exactly the ordering the fixture added (glued ACK leading, bare refusal after) — and only through the n-EB1-2 window check (`over_refuse > next_prompt`), not through the child-free probe, which never fires on that shape either. A leg that claims "child-free refusal" must reject any spawned ACK inside the command's output region, i.e. bound the scan by the next injected echo (`rec_for`, known verbatim), not by `next_prompt`. Pins: `defect_rev2_eb1_over_post_prompt_child_escape` (both orderings asserted at both stages). The fixture suite still lacks mutations for either ordering — a regression here passes fixtures and pins alike.

2. **n-REV2-EB1-2 (n, expected-red): pid-freshness binds are adjacent-only.** Every leg compares its spawned pid against the immediately preceding leg's pid (`first != second`, `third != second`, …, `seventh != sixth`). A recovery ACK replaying an EARLIER leg's pid — e.g. `veridian> spawned echo pid=9 state=live` / `wait pid=9 exited code=1` where pid=9 was the args-leg child — satisfies `verify(..., "envp-recover")` in full on the subject head. The leg's claim is a fresh pid; a non-adjacent splice is the same staleness class the adjacent checks exist to catch. Pin: `defect_rev2_eb1_nonadjacent_pid_replay`. Fix: compare each leg's pid against all previously bound pids.

## Claim re-derivation (mechanism)

- **m-EB1-1 closure** — partial: the pattern is glue-tolerant now (`(?:veridian> )?spawned echo pid=[0-9]+ state=live` present at :184), but the probe bound is wrong, so the smuggle class survives — m-REV2-EB1-1.
- **n-EB1-2 closure** — HELD: `next_prompt` is computed from `over_cmd + 1` (:179) and `over_refuse > next_prompt` rejects a post-window stale refusal, matching the argv-bound sibling's `av_refuse >= next_prompt`. The stale-refuse fixture fails as claimed.
- **n-EB1-3 closure** — HELD: `echo-bounds.cmd.txt` GATES line now records the verbatim tail `6843 passed; 0 failed; 19 ignored; exit 0`.
- **Fixtures** — HELD: `tools/test-verify-echo-readback.py` 7/7 PASS on the subject head; the two new mutations reproduce as expected-red shapes.
- **Committed serial** — HELD: `verify-echo-readback.py kernel/logs/solo-integration/echo-bounds.serial.log --from-offset 33116` → `PASS: argv bound refused; missing-arg pid=14 code=32; envp overflow refused; recovery pid=15 code=1`; sha256 `e868f74d2177893b2ebcf92dc54aee59759a920437d968b99802599852d53c8c`, 34050 bytes — verbatim vs the recorded claim.
- **Runner staging** — HELD: `tools/check-boot-smoke.sh` advances `echo_stage` cumulatively through export→…→envp-over (double-injected `for`/`run echo` pair) →envp-recover (`unset`/`run echo` pair); the staged `envp-over` call is as escape-prone as the default stage under m-REV2-EB1-1.
- **Bookkeeping** — HELD on the subject head: census 439 live, MODS/ROWS sorted admissions, END-reaching pin hatched, ledger END row present.
- **Boundary** — HELD: the corrective diff touches only tools/tests/docs/logs/ledger — zero production bytes.
- **Host suite at base** — HELD: `6850 passed; 0 failed; 19 ignored` reproduced live on `15e756ec` (neutral cwd, `RUST_MIN_STACK=16777216`, `R01A_HOST_REPO_ROOT`).

## Evidence and limits

- All repros are host-side `verify()` calls over synthetic wires — no QEMU re-run (verifier-surface review; the wire itself is unchanged from the committed serial evidence, same disposition as the subject lane).
- The escape wires keep every other leg verbatim: ordering, pids, waits, and the glued/unset legs all intact — only the envp-over window carries the smuggled child, isolating the probe bound as the hole.
- `TREE: dirty` caveat on sibling sidecars applies identically here; no new guest boot was run.

## Compatibility and gates

This review adds three pins (two expected-red defect repros, one evidence/bookkeeping), the END ledger row, the sidecar, and this report; re-aims every live `rows, 439` cell to 440 (17 cells across 16 pin files — the census move is forced by the END row; the subject pin's own cell is re-aimed mechanically with its defect logic untouched). Host suite tail and per-gate verbatim in `kernel/logs/solo-integration/rev2-corr-echo-bounds-m-eb1.cmd.txt`. Expected-red means the two defect pins fail by design on the subject head; everything else is green.
