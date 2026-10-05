# AUDIT_MERGE_37 -- first-parent merge-fidelity audit over `01f81be2d..9efdc3137`

Lane `audit/merge-37` (PR base `wave1/integration`) -- the
merge-fidelity audit of the integrator window since
audit-merge-36's own landing `db4f870c6`. Bound = `01f81be2d`
(the integrator bound-heal immediately after the
audit-merge-36 merge); audited tip `9efdc3137` (the rev-rlimit
F-1 stage_span heal). The three non-merge spine commits
`d6cb11ed9` (arm-row re-position + pm_delegation dedup),
`2a60af453` (defect_n_w25tm_rev2 re-anchor on the corr-fixed
literals), `9efdc3137` (limit 4046 -> 4047 + prov
re-derivation + stray tail drop) are verified
verbatim-minimal, documented inside the audit.

Window contents: nine first-parent commits, six merges --
`73c0c1c27` corr-w25-acct, `abdd9f93c` rev-w25-posix-timer,
`f5e418750` w25-memfd-seal, `09c0a491f` w25-rlimit-rusage,
`d6297e9ad` rev-w25-dns-resolve, `b0f332773`
corr-w25-posix-timer.

Verdict: **1c/0M/3m/2n** -- the committed per-merge report is
`docs/audits/AUDIT-MERGE-37.md` (census table, per-merge union
verification, findings, heals verified); this doc is the lane
summary.

## Result

- Six merges verified: every P2-changed file landed
  (adopt-P2 or true union, zero whole-file
  resolve-to-one-side drops); the loader.rs mega-line union
  complete at all three contested merges (P1's w25-acct
  entry preserved through the memfd merge; rlimit + corr
  entries + the integrator union tail appended in order);
  linux_leg.rs UNION-EXACT at both merges touching it.
- **c-AM37-1 (c, live)**: `b0f332773` committed a live diff3
  conflict block in .gitignore :1219-1242 -- the union
  content inside is complete (the four in-window lanes'
  negation pairs singleton), the markers live;
  `heal_c_am37_1` pins the healed state.
- **m-AM37-1 (m, live)**: `f5e418750` dropped two END-decl
  comment lines mid-sentence from the r_w25_memfd_seal
  block -- the m-AM36 class on a new site;
  `defect_m_am37_1` pins the healed text.
- **m-AM37-2 (m, live)**: `73c0c1c27` resolved the contested
  `| w25-acct |` row to P1's pre-F-3 variant -- the
  nonexistent `__acct_update_integrals` literal live at
  :1278 where corr carried `acct_update_integrals`; the rev
  pin `defect_n_w25ac_rev3` is the live red witness;
  `defect_m_am37_2` pins the healed row.
- **m-AM37-3 (m, live)**: `b0f332773` resolved the contested
  `| w25-posix-timer |` row to P1's pre-F-2 phrasing -- the
  wait-budget/masked-span/latest-delivery wording dropped
  for the superseded "85ms of expirations coalesce ... own
  syscall read" text at :1280; `defect_m_am37_3` pins the
  healed row.
- n-AM37-1: one separator blank union-dropped at
  `f5e418750`'s .gitignore junction. n-AM37-2: `9efdc3137`
  rewrote the memfd prov entry onto union-final figures
  (disclosed "union supersession re-derived"; the 116->117
  step is the rlimit fold's growth, not memfd's landing
  measure).
- The `09c0a491f` lib.rs splice defect (arm row misplaced
  into the claim_span doc comment + duplicated
  pm_delegation row) was healed in-window by `d6cb11ed9` and
  finished by `9efdc3137` (stray tail dropped) -- verified
  verbatim-minimal at tip.
- TRACK-U `| `-rows 888 -> 894 (+6 chronological END
  appends, zero dup labels); `pub mod` decls 1,106 -> 1,112;
  `fn defect_` sites 750 -> 759 (+9 rev pins).
- loader.rs `=> 5_260` arm == live 5,260 lines; stage_span
  `limit: 4047` singleton, band arithmetic 4047-3888 = 159,
  FEATURED union ELF re-measured on this tree (agent.ld:
  117+14+11 = 142 PT_LOAD, demand 159 -- matches the heal).
- linux_leg.rs FEATURED release build clean; all 118 w25
  census-arm sites emit-after-check (each `+= 1` inside its
  `contains("w25.. <stage>")` wire guard).
- audit-merge-36 residuals: defect_m_am36_1/2 green at tip
  (healed at the bound); TRACK-U census drift 884 -> 894 and
  defect census 741 -> 759 are the sanctioned post-window
  signatures (spine + rev landings); defect_n_w25ac_rev3 red
  witness live.

## Bookkeeping

- pin `kernel/tests/r01a-host/src/r_audit_merge37.rs`
  (+`pub mod r_audit_merge37;` at lib.rs END, sorted MODS
  insert between r_audit_merge36 and r_audit_pmint, sorted
  ROWS insert between `| audit-merge-36 |` and
  `| audit-mm-1 |`).
- TRACK-U `| audit-merge-37 |` END row.
- `.gitignore` +2 negations
  `!kernel/logs/audit-merge-37/**/*.{log,txt}`.
- Evidence `kernel/logs/audit-merge-37/`; sidecar
  `kernel/logs/solo-integration/audit-merge-37.cmd.txt`.
- Zero kernel/src/shared/libveridian/init/vmm_smoke/tools
  bytes -- audit doc + lane doc + census pins + evidence +
  bookkeeping admits only.

## Post-window note

PR-merge maintenance merge onto `ce49b875d` (seven first-parent
commits past the audited tip): union resolution on TRACK-U /
lib.rs / .gitignore. c-AM37-1 healed inside `744e8ff14`'s union
(heal pin now green); m-AM37-1/2/3 still live, expected-red.
`10ef2adec`'s dropped `| corr-w25-posix-timer |` row restored by
this lane's union (charged to the successor window). Census
re-aims: rows 900, decls 1,118, defect sites 779.
