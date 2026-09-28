# REV2-CORR-ECHO-ENVP-ARGC0-NITS

**Target:** corrective lane `corr/echo-envp-argc0-nits` (PR #14), head
`e0ff3b946d4b34f20ed125502919ed10b6d8da…`, stacked on
`rev/echo-envp-argc0` (head `0fb84004`). The lane closes the five
n-findings of the rev/echo-envp-argc0 review (SOUND — 0c/0M/0m/5n)
and adds a load-bearing `bare-flood` verifier stage + runner leg
(9-mark export flood over the RUNV budget, then `run --bare echo`
must spawn and exit code=9); `--stage` default moved `bare0` →
`bare-flood`. Isolated review lane `rev2/corr-echo-envp-argc0-nits`;
production, tooling and the subject's pins are substantively
untouched — this review adds pins, doc, ledger row and sidecar, plus
the census re-aim markers the ledger convention requires.

**VERDICT: REVISE — 0c/0M/3m/1n.** All five nit fixes land as claimed
and the committed serial evidence is genuine, but the new `bare-flood`
stage — the load-bearing addition that carries the gate's default —
admits three distinct classes of wire it exists to exclude (verified
by probe on the committed verifier), and the lane's own doc/census
bookkeeping still describes the pre-flood state.

## Re-derived claims (all verified at mechanism level)

1. **n-EAA-1 — CLOSED.** `docs/tracku/ECHO-ENVP-ARGC0.md` now reads
   `msg words 1..5`; the old `1..4` string is gone.
2. **n-EAA-2 — CLOSED.** `shell/src/main.rs` wraps the whole envp
   staging block — `envbuf`/`envlens` fill, the `envp` table build and
   the `env_clipped` budget refusal — in `if !bare`; the bare arm calls
   `spawn_run(ep, name)` and ships no envp. Borrow ordering is correct
   (`envp` borrows `envbuf`; both declared before the guard).
3. **n-EAA-3 — CLOSED on legs 2..5, INCOMPLETE on the lane's own new
   leg** (see m-RCEN-1). `seen` grows for `first`..`fourth` and every
   leg probes `in seen`; the pairwise→setwise upgrade is real.
4. **n-EAA-4 — CLOSED.** The 44 census re-aim comments now carry
   per-cell wording (`+18 shell run --bare arm` on SHELL cells,
   `+32 echo --envp/argc0 arms` on echo cells, `+33 spawn_run binding`
   on libveridian, `+1 ledger/row` on row-count cells) — spot-checked.
5. **n-EAA-5 — CLOSED.** PR #3's body now attributes wrong-envp
   delivery to the positive leg.
6. **Committed serial — VERIFIED.** `corr-echo-envp-argc0-nits.serial.log`
   re-verifies byte-for-byte at `TCG_INJECTION_OFFSET_RAW: 33511`,
   sha256 `da8510f8f9dc70024017cb594717b9a6658e10f5ef0d7c17e59aba03362a96e2`
   matching the sidecar; raw CRLF capture, single `[uart] claimed`.
   The real wire tail shows the flood `for` echo, the bare `run --bare
   echo` echo (prompt glued onto the previous line, per the runner's
   own NOTE), `veridian> spawned echo pid=14 state=live` (prompt glued
   onto the ACK — the case the verifier handles) and `wait pid=14
   exited code=9`.
7. **Runner leg — VERIFIED.** `check-boot-smoke.sh` injects the
   `for v in 1 2 3 4 5 6 7 8; do export EN_V$v=x; done` flood then
   `run --bare echo` after the `--stage bare0` gate passes; the final
   chain-end verify runs with no `--stage` (new default `bare-flood`).
   Legacy serial re-verifications in pins are all scoped
   (`--stage bare` / `--stage bare0`) — the hunt item is clean.
8. **Fixtures — PARTIAL.** `test_bare_flood_leg_is_load_bearing` runs
   8 mutants (flood refusal, absent echoes, pid reuse, code swaps).
   Coverage gap: every pid-reuse mutant also flips the `wait` line, so
   the m-RCEN-1 hole (ACK/wait consistent, only `seen` incomplete) is
   invisible to the suite; no mutant covers an ACK borrowed from
   beyond the prompt (m-RCEN-2) or a refused flood (m-RCEN-3).
9. **Bookkeeping — VERIFIED.** TRACK-U row at END (rows 437→438),
   MODS/ROWS sorted inserts, END decl, SHELL 17_236 / echo 149 /
   libveridian 1_732 / disjunct 18 all re-derived and accurate.

## Findings

- **m-RCEN-1 (m, pinned):** `tools/verify-echo-readback.py` — `seen`
  is never extended with the bare0 leg's pid (`seen.add(fifth_pid)`
  absent; the set holds `first`..`fourth` only). The flood leg's
  `if sixth_pid in seen:` therefore cannot see the *adjacent* leg's
  pid — the likeliest recycle — and a flood child reusing the bare0
  pid verifies: probed, `verify()` returns
  `PASS ... bare-RUN pid=12 code=9; flooded-bare pid=12 code=9` on a
  wire reusing `pid=12` with a consistent `wait pid=12 exited code=9`.
  The n-EAA-3 claim ("a pid recycled from ANY earlier leg fails") is
  false for the leg the lane itself added, and the fixture's
  pid=13→12 mutant only fails through the wait binding, masking the
  hole. Defect pin `defect_m_rcen_1_flood_leg_reuses_bare0_pid` —
  expected-red.
- **m-RCEN-2 (m, pinned):** the flood spawn ACK is located by
  `next_line(.., flood2_cmd + 1)` with **no upper bound** — every
  other leg bounds `ack < next_prompt` (the next `veridian> ` after
  the command echo). A flooded `run --bare echo` that echoes and
  returns to prompt producing *nothing* passes when a later
  `run --bare echo` supplies the `spawned`/`wait` pair: the stage
  claims the later run's ACK as the flooded run's evidence. Probed:
  `verify()` returns PASS on a wire with a bare prompt where the
  flooded run's ACK should be, followed by a second run's
  spawn/wait. The code comment reasons about the prompt gluing *onto*
  the ACK line but never bounds where the ACK may be found. Defect
  pin `defect_m_rcen_2_flood_ack_unbounded` — expected-red.
- **m-RCEN-3 (m, pinned):** the flood premise is never wire-attested.
  Lines between the `for` echo and the `run --bare echo` echo are
  skipped silently — `export:`/`usage:`/`run:` refusal output from a
  refused flood passes unnoticed (the *export* leg scans its own
  window for `export:`/`usage: export` refusals; the flood leg has no
  equivalent). Probed: a wire whose every `export EN_V$v=x` was
  refused (`export: variable table full (16 vars)` ×2) still verifies
  `flooded-bare pid=13 code=9` — the stage passes on a table that was
  never flooded, so "9 exported marks > RUNV budget" is pinned nowhere
  on the wire. The stage's whole purpose is binding the flood to the
  bare spawn; a flood that never happened is exactly the evidence gap
  the stage exists to exclude. Defect pin
  `defect_m_rcen_3_flood_premise_unattested` — expected-red.
- **n-RCEN-4 (n, pinned):** documentation + census bookkeeping drift.
  `ECHO-ENVP-ARGC0.md` still claims the staged chain "extends from 3
  to 6 legs" (now 7), the leg table lacks the bare-flood row, PID
  distinctness is still described as "distinct from the previous leg's
  PID" (the pairwise wording the setwise fix was meant to retire —
  and which, per m-RCEN-1, the flood leg doesn't even satisfy), the
  `--stage` default is still documented as `bare0`, and the census is
  still `(rows 436, SHELL 17_230)`. In the pin layer,
  `fn disjunct_census_is_17` (r_succ_table_corr.rs), the doc "Only the
  17 sanctioned END-successor disjuncts remain" (r_audit_merge2.rs)
  and ~10 `assert!(... "disjunct census drifted from 17")` messages
  all anchor the pre-18 census — the values were re-aimed, the prose
  wasn't. Defect pin `defect_n_rcen_4_doc_and_census_drift` —
  expected-red.

## Honest scope limits

- All three m- findings are false-accepts in *new* verifier logic —
  holes in evidence binding, not kernel/ABI defects. The committed
  serial is a genuine clean capture; the kernel-side behavior (bare
  spawn under a flooded table) is correct and wire-attested on the
  real log. The findings are about what the *verifier* would accept.
- The pid-reuse holes are additionally masked by the monotone
  `next_pid` allocator (same reachability caveat as n-EAA-3); they are
  graded m- because the stage's contract claims setwise distinctness
  explicitly, not because a live recycle is expected.
- No QEMU TCG run in this review — the subject's committed serial is
  re-verified offline; the live gate belongs to the lane's session.
  GitHub Actions remain billing-dead; local gates are the evidence.

## Gates

Verbatim tails in sidecar
`kernel/logs/solo-integration/rev2-corr-echo-envp-argc0-nits.cmd.txt`:
host suite at this lane's head (expected-red: the four `defect_*`
pins fail while the findings are unfixed — all other pins green),
Python fixtures 7/7, committed-serial + legacy-serial re-verifies.
