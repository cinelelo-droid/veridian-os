# AUDIT_MERGE_36 -- first-parent merge-fidelity audit over `4fc4e7a4d..7e11d7914`

Lane `audit/merge-36` (PR base `wave1/integration`) -- the
merge-fidelity audit of the integrator window since
audit-merge-35's own landing `a35fee92f`. Bound = `4fc4e7a4d`
(the corr-w25-sysv-msq landing immediately before the adoption
spine); audited tip `7e11d7914`. The two non-merge spine
commits `3d4e39b96` + `1c9a77694` (corr-w25-syslog-kmsg's own
lane commits, adopted onto the spine by `f7ce4b05a`'s P1 edge)
are documented + censused, not re-audited; the w25-ptrace impl
landing `dba411232` sits off the first-parent spine and
arrived through `f7ce4b05a`'s P2 edge.

Window contents: seven first-parent commits, five merges --
`f7ce4b05a` corr-w25-syslog-kmsg union-resolve folding the
w25-ptrace landing side (42 files) in via P2; `efafa8513`
rev-w25-ptrace hostile review landing (REVISE 0c/0M/1m/5n);
`a35fee92f` audit-merge-35 landing carrying the in-merge
m-AM35-1 heal (the integrator deleted the stale
`| w25-sysv-msq |` dup variant); `2b1b0155b` w25-acct;
`7e11d7914` corr-w25-ptrace -- the corrective leg that touched
a foreign lane's files: the w25-pthread persona's
`w25pt init`/`w25pt all` banner emits renamed onto the
uncounted `w25pz` prefix, re-aimed cites across 3 pin
files/docs/sidecars/TRACK-U rows, and the foreign carrier
re-emitted on the merged tip.

Verdict: **0c/0M/2m/3n** -- every contested junction file a
true multiset union, zero file drops, zero unsanctioned
resolve-to-one-side, zero committed conflict markers at tip;
the committed per-merge report is
`docs/audits/AUDIT-MERGE-36.md` (census table, contested-file
verification, findings); this doc is the lane summary.

## Result

- Five merges verified: `f7ce4b05a` reversed-orientation
  union-resolve (3 contested files EXACT unions; the
  contested loader-arm mega-line resolved to P2's strict
  superset) plus four integration unions covering
  .gitignore/TRACK-U/lib.rs -- union-exact except the two
  enumerated comment-line drops (m-AM36-1, m-AM36-2) and the
  six separator blanks (n-AM36-1).
- TRACK-U `| `-rows 879 -> 884 (+w25-ptrace impl, +corr-syslog,
  +rev-ptrace, +AM35, +w25-acct, +corr-ptrace rows; -1 stale
  msq dup healed); `pub mod` decls 1,096 -> 1,102 (+6); every
  lane exactly one END row + one decl + sorted MODS insert;
  ROWS sorted except corr-w25-ptrace's disclosed pair-adjacent
  admit (n-AM36-3).
- stage_span chain chronological, live `limit: 4044`
  singleton, `demand 156` x2 (w25-ptrace 139 PT_LOAD
  114+14+11 entry + w25-acct 114th-page HELD entry;
  corr-w25-ptrace byte-identical ELF sha256 `776698eb` owed
  none); lib.rs arm `=> 5_260` == live 5,260.
- Defect-pin classes verified: `defect_m_am35_1` green
  post-heal (singleton row naming :43187); the six
  rev-w25-ptrace defect pins assert fixed states all present
  (w25pz rename, :43184 disclosed, `sig == W25_SIGSTOP`,
  `W25_LUP_ITERS` coupling, sidecar real PT_LOAD figures,
  doc's named ops surface); `defect_m_w25pt_rev3` honestly
  residual-red on the re-emitted carrier's `tid=375` wire vs
  its frozen `tid=376` re-anchor (disclosed by the corr lane
  itself).
- The m-AM35-1 in-merge heal verified: `a35fee92f` deleted
  exactly the stale `| w25-sysv-msq |` variant (echo-off
  :44359 first-hush claim), survivor names printk-mute
  :43187.
- The cross-lane w25pz rename verified complete: `w25pt
  init `/`w25pt all ` needles match ONLY the ptrace persona;
  re-emitted carrier 111,388 lines sha256 `9b776d52` cited
  on every pinned surface; old sha only in
  superseded-history cites.
- Paired suite (bound detached vs committed tip): tails +
  sorted comm in the sidecar; own expected-reds are the two
  defect pins authored below.

## Findings

- **m-AM36-1 (m, integrator-owned, live):** `efafa8513`'s
  lib.rs union dropped the r_rev_w25_ptrace END block's
  `// this lane's END decl */` closer -- the
  `/* Re-aim (rev-w25-ptrace):` opener dangles above the decl
  at :23750-51 (m-AM28-1 class).
  `defect_m_am36_1` pins the healed state (expected-red).
- **m-AM36-2 (m, integrator-owned, live):** `a35fee92f`
  dropped `// Decl at END -- every prior END-reaching reader
  carries the` from the r_corr_w25_syslog_kmsg END block;
  `2b1b0155b` propagated it (acct carried the line intact,
  junction resolved to the truncated P1 text) -- absent at
  tip :23731. `defect_m_am36_2` pins the healed state
  (expected-red).
- **n-AM36-1 (integrator-owned):** six separator-blank union
  losses (efafa8513 lib.rs -1 + .gitignore -1; a35fee92f
  .gitignore -1; 2b1b0155b lib.rs -2 + .gitignore -1).
- **n-AM36-2:** loader-arm mega-line resolved to strict
  supersets at both contested sites (zero entry loss);
  w25-acct/audit-merge-35/corr-w25-ptrace appended no arm
  recount entries (convention variance; arm value live).
- **n-AM36-3 (lane-owned, corr-w25-ptrace):** ROWS admit
  pair-adjacent after `| w25-ptrace-rev |`, disclosed
  (n-AM35-3 recurrence).

Waived inherited: `defect_m_am35_1` healed green;
`defect_m_w25pt_rev3` discharged re-anchor (lane-disclosed);
n-AM35-1 corr MODS inversion persists; pre-window TRACK-U dup
labels + `| w25-signalfd |` ROWS dup; the discharged
re-anchor cohort.

## Own admits

Pin `kernel/tests/r01a-host/src/r_audit_merge36.rs` (12
tests; `defect_m_am36_1`/`defect_m_am36_2` expected-red, all
others green); `pub mod r_audit_merge36;` at lib.rs END +
sorted MODS insert + sorted ROWS insert; TRACK-U +1 END row
`| audit-merge-36 |`; sidecar
`kernel/logs/solo-integration/audit-merge-36.cmd.txt`;
evidence `kernel/logs/audit-merge-36/` (suite logs + sorted
FAILED lists + verification transcripts) with `.gitignore`
+2 negations. Zero production bytes authored -- delta is the
pin, the two docs, the ledger row, three lib.rs admit
lines, two .gitignore negations, and the logs.

## Gates (verbatim)

```
cd /tmp && RUST_MIN_STACK=16777216 \
  R01A_HOST_REPO_ROOT=<wt> \
  cargo test --manifest-path \
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib
```
paired base-vs-HEAD (tails + comm in the sidecar);
`bash tools/check-abi-freeze.sh`; `cargo fmt --check` on own
file; US-ASCII on every authored file.
