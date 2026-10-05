# AUDIT-MERGE-37 -- integrator-quality audit of `01f81be2d..9efdc3137`

**Lane:** `audit/merge-37` | **Window:** `01f81be2d..9efdc3137`
on `wave1/integration` (the window since audit-merge-36's own
landing `db4f870c6`; bound = `01f81be2d`, the integrator
bound-heal immediately after the audit-merge-36 merge; the
three non-merge spine commits `d6cb11ed9` / `2a60af453` /
`9efdc3137` are integrator heal commits verified
verbatim-minimal below, not re-audited as merges) |
**Verdict: 1c/0M/3m/2n**

## Method

Every merge commit in the window was independently verified as
a union resolution: for each merge `M` with parents `(P1, P2)`
and merge-base `B`, every file changed by either side against
`B` was classified by blob hash (adopt-P1 / adopt-P2 /
reverted-to-base / true 3-way), and every file P2 changed was
checked for whole-file resolve-to-P1 loss (zero -- each landed
via adopt-P2 or verified union). True 3-way files were
re-derived as multiset unions of the two sides' line deltas
over the base (`Counter(B) - dels(P1) - dels(P2) + adds(P1) +
adds(P2)` vs `Counter(result)`); because the multiset is blind
to dropped copies of an already-present line, every positional
deletion on the contested junction files (.gitignore/TRACK-U/
lib.rs/loader.rs/linux_leg.rs) was additionally line-level
verified against the merged block it came from. Each non-clean
site was verified as a sanctioned resolution (lane-authored
junction re-aims, the integrator's own prov-chain appends, the
mega-line composite superset resolutions) or a finding below.
TRACK-U `| `-row census + END-order walk + dup-label check,
`pub mod` decl census + dup-decl check, MODS/ROWS admit
positions, `.gitignore` negation singletons, live-literal
probes (`limit:`, `demand`, the `=>` loader arm, band
arithmetic), the stage_span provenance-chain append order, the
census-arm emit-after-check scan (all `w25*_<stage> += 1`
sites inside their `contains(...)` wire guards), the FEATURED
union ELF re-measure (agent.ld-linked: 117 + 14 + 11 = 142
PT_LOAD, demand 159), and `fn defect_` text-site censuses were
re-counted live at the tip. Expected-red enumeration uses the
sorted FAILED-name diff between paired base (`01f81be2d`,
detached worktree) and head (this lane's committed tip)
host-suite runs -- never totals.

## Merge census

Nine first-parent commits in the window: six merges plus the
three integrator heals `d6cb11ed9` / `2a60af453` / `9efdc3137`
(verified verbatim-minimal below).

| merge | subject | parents / class | resolution |
|-------|---------|-----------------|------------|
| `73c0c1c27` | Merge remote-tracking branch 'origin/corr/w25-acct' into wave1/integration | integration union (B `123dc87c0`; P1 `01f81be2d`, P2 `eb32c9465`) | union-EXACT on .gitignore/lib.rs; TRACK-U `| w25-acct |` row resolved to P1's pre-F-3 variant -- the corr lane's kallsyms correction dropped, `__acct_update_integrals` live where P2's row read `acct_update_integrals` -- **m-AM37-2** |
| `abdd9f93c` | Merge remote-tracking branch 'origin/rev/w25-posix-timer' into wave1/integration | integration union (B `c48301e43`; P1 `73c0c1c27`, P2 `37b9e49e1`) | union-EXACT on .gitignore/TRACK-U/lib.rs; zero losses |
| `f5e418750` | Merge remote-tracking branch 'origin/feat/w25-memfd-seal' into wave1/integration | integration union (B `123dc87c0`; P1 `abdd9f93c`, P2 `ca32911c3`) | loader.rs mega-line union-complete (P1's `w25-acct` prov entry kept + P2's memfd entry appended; `limit: 4046`); lib.rs dropped two END-decl comment lines mid-sentence from the r_w25_memfd_seal block -- **m-AM37-1**; .gitignore dropped the separator blank before the memfd block -- n-AM37-1 |
| `09c0a491f` | Merge remote-tracking branch 'origin/feat/w25-rlimit-rusage' into wave1/integration | integration union (B `01f81be2d`; P1 `f5e418750`, P2 `94758becd`) | loader mega-line union-complete (rlimit entry appended); linux_leg.rs UNION-EXACT; lib.rs union mis-spliced the `"init/src/loader.rs" => 5_260` arm row into the claim_span doc comment at :73 and duplicated the pm_delegation row (survivor carrying a stray rlimit prov tail) -- **healed `d6cb11ed9` + `9efdc3137`** (verified below) |
| `d6297e9ad` | Merge remote-tracking branch 'origin/rev/w25-dns-resolve' into wave1/integration | integration union (B `abdd9f93c`; P1 `d6cb11ed9`, P2 `3bfc53e12`) | union-EXACT on .gitignore/TRACK-U/lib.rs; zero losses |
| `b0f332773` | Merge remote-tracking branch 'origin/corr/w25-posix-timer' into wave1/integration | integration union (B `abdd9f93c`; P1 `d6297e9ad`, P2 `b0c3f2223`) | lib.rs/linux_leg.rs UNION-EXACT; .gitignore committed a live diff3 conflict block :1219-1242 (union content inside complete: all four lanes' negation pairs singleton) -- **c-AM37-1**; TRACK-U `| w25-posix-timer |` row resolved to P1's pre-F-2 phrasing -- **m-AM37-3**; loader mega-line union-complete (corr entry + `Re-aim (integrator union)` tail appended) |

## Findings

### c-AM37-1 (c, live, integrator-owned) -- committed diff3 conflict block in .gitignore

`b0f332773` committed a live diff3 conflict block at
.gitignore :1219-1242: `<<<<<<< HEAD` (:1219) frames the
HEAD-side union (w25-memfd-seal, w25-rlimit-rusage,
rev-w25-dns-resolve negation pairs at :1220-1233), `|||||||
abdd9f93c` (:1234), `=======` (:1235), the P2-side
corr-w25-posix-timer negation pair (:1236-1241), `>>>>>>>
origin/corr/w25-posix-timer` (:1242). Same class as c-AM17-1 /
c-AM18-1 (committed marker framing over a complete union --
all four lanes' negation lines are present exactly once
inside the block, so the heal is marker-strip only plus the
missing separator blank from n-AM37-1's junction).
`heal_c_am37_1_gitignore_markers` pins the healed state;
EXPECTED-RED at tip.

### m-AM37-1 (m, live, integrator-owned) -- r_w25_memfd_seal END-decl comment lines union-dropped

`f5e418750`'s lib.rs union dropped two comment lines
mid-sentence from the r_w25_memfd_seal END-decl block: P2's
`// lane proved real filesystem paths (ext2 mount, fileio` +
`// persist, mmap faults); the anonymous-file door` (:23914-15
in the lane's file) are absent from the merge, so at tip the
block reads "// file-sealing end-to-end in the guest. Every
prior file\n// (memfd_create nr 319 + F_ADD_SEALS/F_GET_SEALS
fcntl on a real shmem inode) was never exercised" (:23992-94)
-- the m-AM36 END-decl comment-loss class on a new site, the
sentence's "Every prior file" now run straight into the
parenthetical it used to introduce.
`defect_m_am37_1_memfd_end_decl_lines_dropped` pins the healed
text; EXPECTED-RED at tip.

### m-AM37-2 (m, live, integrator-owned) -- `| w25-acct |` TRACK-U row resolved to P1's pre-F-3 variant

The corr-w25-acct lane's F-3 fix corrected the row's kallsyms
cite (the doubled-underscore `__acct_update_integrals` never
exists -- the symbol is inlined inside acct_collect; the real
kallsyms entry is `acct_update_integrals`, already cited on
the lane doc and the corr sidecar's re-derived list).
`73c0c1c27` resolved the contested row to P1's stale variant:
the tip row :1278 still claims `__acct_update_integrals`
present. Live witness: the review pin
`defect_n_w25ac_rev3_kallsyms_symbol_name` asserts the row
does NOT carry that literal -- red at tip (verified executed:
`0 passed; 1 failed` on the lane build).
`defect_m_am37_2_acct_row_resolved_to_prefix` pins the healed
row; EXPECTED-RED at tip.

### m-AM37-3 (m, live, integrator-owned) -- `| w25-posix-timer |` TRACK-U row resolved to P1's pre-F-2 phrasing

The corr-w25-posix-timer lane's F-2 fix reworded the row's
overrun window: P2's row reads "an ~85ms wait budget of masked
expirations coalescing onto the one pending standard-signal
instance (the real masked span is flush-dominated: ~3,640
guest-ms on the raced clock, 364 x 10ms) ... and
timer_getoverrun's live latest-delivery overrun read agrees".
`b0f332773` resolved the contested row to P1's superseded
phrasing ("~85ms of expirations coalesce ... the real masked
span" clause gone, "...`own syscall` read agrees" kept) --
live at :1280. The sanctioned `2a60af453` re-anchor of
`defect_n_w25tm_rev2` deliberately does not needle the TRACK-U
surface (its surfaces are init.c / sidecar / lane doc), so the
row loss is witnessed only here.
`defect_m_am37_3_posix_timer_row_resolved_to_prefix` pins the
healed row; EXPECTED-RED at tip.

### n-AM37-1 -- separator-blank union loss (1)

`f5e418750`'s .gitignore junction dropped the one blank
separator between the rev-w25-posix-timer negation block and
the memfd block P2 authored (the lane's own file carries the
blank; the merge result runs the memfd comment flush after
`!kernel/logs/rev-w25-posix-timer/**/*.txt`). Cosmetic;
n-AM36-1 separator-blank class recurring.

### n-AM37-2 -- `9efdc3137` prov-entry re-derivation over-reach (disclosed)

The F-1 heal rewrote BOTH the memfd and rlimit prov entries on
the loader.rs mega-line onto the union-final figures ("116 ->
117", "142 PT_LOAD pages (117+14+11) = demand 159", band
3888..4047) with the disclosure "(union supersession
re-derived at merge; rev-w25-rlimit-rusage F-1 falsified the
lane-tip 141/158 measure recorded verbatim)". For the rlimit
entry the rewrite is the finding's own fix -- but the memfd
entry previously recorded its landing-true union measure
("115 -> 116", demand 158 at `f5e418750`, when the union's
first PT_LOAD was genuinely 116). The union's 116->117 step
belongs to the rlimit fold, not to memfd's lane; the
historical record under memfd's name now reads the
union-final figures while every older entry keeps its
landing-time measure (e.g. dns-resolve's demand 155 /
138+14+11). Disclosed in-place and arithmetically consistent
with the armed limit -- provenance misattribution, not a
silent falsification.

## The in-window heals (verified verbatim-minimal)

- `d6cb11ed9` (restore arm row + drop dup pm_delegation):
  two-line change, exactly the `09c0a491f` mis-splice undone --
  the arm row removed from inside the claim_span doc comment
  and restored verbatim at its table position (now :13740,
  carrying both the memfd and rlimit prov tails), and the
  duplicated pm_delegation row reduced to one. The survivor it
  kept was the tail-carrying variant; the residual stray
  rlimit tail on that row is what `9efdc3137` later removed.
  Verified: at tip the arm row is a real table line before the
  claim_span row and pm_delegation is singleton + tail-free.
- `2a60af453` (re-anchor defect_n_w25tm_rev2): one file
  (r_rev_w25_posix_timer.rs, +9/-5), the sanctioned
  re-anchor class -- the pin's buggy-literal sites re-aimed
  onto the corr lane's fixed literals on init.c / sidecar /
  lane doc ("an ~85ms wait budget" / "85ms masked window's
  wait budget" / "95ms wait budget of live deliveries"); the
  TRACK-U surface deliberately untouched (m-AM37-3 owns it).
  Green at tip.
- `9efdc3137` (rev-rlimit F-1 heal): two files --
  loader.rs mega-line `limit: 4046 -> 4047` + both lane prov
  entries re-derived to 142/159 + the
  `Re-aim (integrator, rev-w25-rlimit F-1)` tail appended;
  lib.rs drops the stray rlimit tail from the pm_delegation
  row. Verbatim-minimal for the finding. The armed band
  re-verified live: the agent.ld-linked FEATURED union ELF
  on this tree reads PT_LOAD 117+14+11 = 142 pages -> demand
  159 == `limit: 4047 - base: 3888`, inside fence headroom
  4047..4096.

## Waived / inherited classes

- `defect_m_am36_1_rev_ptrace_end_decl_closer_dropped` +
  `defect_m_am36_2_corr_syslog_kmsg_decl_at_end_line_dropped`
  -- both healed at the bound (integrator heal `01f81be2d`),
  verified green at tip via a live test run.
- `defect_n_w25ac_rev3_kallsyms_symbol_name` -- red at tip
  (verified executed), the live witness of m-AM37-2's
  resolve-to-P1; recorded, not chased -- the row heal is
  integrator-owned.
- `defect_n_w25tm_rev2_*` -- re-anchored green at tip on the
  corr-fixed literals (`2a60af453`, sanctioned re-anchor).
- `defect_m_w25pt_rev3_det_quote_wrong_tid` -- honestly
  residual-red supersession (carrier re-emit `tid=375` vs
  frozen `tid=376`), unchanged from AM36's window.
- n-AM35-1 corr MODS inversion (`r_corr_w25_sysv_sem` before
  `r_corr_w25_sysv_msq`) persists unchanged; the ROWS
  pair-adjacent admits for corr lanes continue
  (n-AM35-3/n-AM36-3 convention: `| corr-w25-acct |` after
  `| w25-acct-rev |`, `| corr-w25-posix-timer |` after
  `| w25-posix-timer-rev |`).
- TRACK-U row-census drift against AM36's pinned 884 is the
  sanctioned post-window signature: bound 01f81be2d already
  reads 888 (+4: the spine lanes' own rows), tip 894.
- Defect-state census recount at the audited tip: 759
  `fn defect_` text sites (AM36's audited 741 + 9 post-window
  spine additions + 9 in-window rev pins: dns-resolve x3,
  posix-timer x6).
- Pre-window TRACK-U dup labels, the `| w25-signalfd |` ROWS
  dup, and rev-lane pair-adjacent placement -- all present at
  bound, unchanged.

## Censuses at tip (verified live)

- TRACK-U `| `-rows: 888 at bound -> 894 at audited tip
  (walk: 889 after `73c0c1c27` [+corr-w25-acct], 890 after
  `abdd9f93c` [+w25-posix-timer-rev], 891 after `f5e418750`
  [+w25-memfd-seal], 892 after `09c0a491f` [+w25-rlimit-rusage],
  893 after `d6297e9ad` [+w25-dns-resolve-rev], 894 after
  `b0f332773` [+corr-w25-posix-timer]; zero dup labels, newest
  appended at END); +1 this lane's END row = 895 on this
  branch.
- `pub mod` decls: 1,106 at bound -> 1,112 at audited tip
  (+6 window lanes); +1 own decl = 1,113 on this branch; zero
  duplicate decl lines; every window lane's decl at END in
  landing order.
- `fn defect_` text sites: 750 at bound -> 759 at audited tip
  (+9 in-window rev pins); own-file sites added on this
  branch -- see the pin's census for the branch total.
- Junction files at tip: TRACK-U / lib.rs / loader.rs /
  linux_leg.rs marker-free; .gitignore carries exactly the
  pinned c-AM37-1 block (:1219-1242) and nothing else.
- stage_span chain: `limit: 4047` singleton, `base: 3888,`
  singleton, 4047 - 3888 == 159 == armed demand; `demand 159`
  x3 on the mega-line (memfd + rlimit re-derived entries +
  the integrator F-1 tail); prov order chronological
  ptrace -> acct -> posix-timer -> dns union -> memfd ->
  rlimit -> corr-posix-timer -> integrator union ->
  integrator F-1.
- loader.rs: 5,260 lines == the `=> 5_260` arm literal;
  the arm row at its table position and the pm_delegation
  row singleton + tail-free (the d6cb11ed9/9efdc3137 heals
  verified above).
- linux_leg.rs: UNION-EXACT at `09c0a491f` + `b0f332773`;
  FEATURED release build clean; 118 w25 census-arm sites all
  inside their wire `contains` guards (emit-after-check);
  the w25tm memory-snapshot doc corrections present; no
  dedup-folded closers (the file compiles the union ELF).
- ELF re-measure (this tree, agent.ld-linked FEATURED
  `cargo build -p vmm_smoke --target x86_64-unknown-none
  --release --features w22-virtio-console`): LOAD segments
  0x75000 -> 117 + 0xddf8 -> 14 + 0xa970 -> 11 = 142 PT_LOAD
  pages -> demand 159 == the healed band arithmetic.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` paired
  base-vs-head (base `01f81be2d` detached worktree); sorted
  FAILED-list comm diff: head-only 29 (own-file
  expected-red x4 + c-AM37-1 marker-sweep attributions x3 +
  m-AM37-2/m-AM37-3 named attributions x2 + the sanctioned
  2a60af453 re-anchor x1 + F-1-heal stage_span literal
  drift x6 + the head-relative scope-record class x10 +
  the in-window rev lane's own expected-red x3), base-only
  8 (the seven rev-w25-acct defect pins healed in-window by
  the corr landing + one structural two-dot range read).
  Verbatim tails + per-name classification on the sidecar.
- `cargo build -p vmm_smoke --target x86_64-unknown-none
  --release --features w22-virtio-console` (agent.ld
  RUSTFLAGS) -- the FEATURED union ELF measured above.
- `bash tools/check-abi-freeze.sh`; `rustfmt --edition 2021`
  on the pin file; US-ASCII sweep on every authored file.

## Post-window note (PR-merge maintenance merge onto `ce49b875d`)

The audited tip moved while this PR was open: `wave1/integration`
advanced seven first-parent commits (five lane landings `744e8ff14`
rev-w25-memfd-seal, `44471e336` corr-w25-dns-resolve, `10ef2adec`
rev-w25-rlimit-rusage, `c4b9f3ede` corr-w25-memfd-seal, `ce49b875d`
corr-w25-rlimit-rusage, plus lane/heal commits incl. `9d0fa17f2`
restoring `| w25-rlimit-rusage-rev |`). This lane merged
`origin/wave1/integration` at `ce49b875d` with a union resolution;
the verdict above stands as audited at `9efdc3137`. Post-merge
state of this window's findings:

- **c-AM37-1 HEALED post-window** -- `744e8ff14`'s union resolution
  stripped the .gitignore marker block, all four window-lane
  negation pairs retained singleton, zero markers at the merged
  tip. `heal_c_am37_1` now binds the healed form: GREEN.
- **m-AM37-1 / m-AM37-2 / m-AM37-3 still live** at the merged tip
  (the two memfd END-decl comment lines still absent; the acct row
  still carries `__acct_update_integrals`; the posix-timer row
  still carries the pre-F-2 phrasing). The three `defect_m_am37_*`
  pins stay expected-red on the integrator/corr heal path.
- **New post-window integrator defect surfaced** (the successor
  audit's window, not charged here): `10ef2adec` dropped
  `| corr-w25-posix-timer |` from the ledger. This lane's union
  restored it; the drop remains charged to `10ef2adec`.
- **Census re-aims on the merged tip**: TRACK-U rows 895 -> 900
  (+5 post-window lanes +1 restored row +1 own), `pub mod` decls
  1,113 -> 1,118, `fn defect_` text sites 770 -> 779 (post-window
  rev pins +10). Loader literals unchanged: 5,260 lines, arm
  `=> 5_260`, `limit: 4047` singleton, `demand 159` x3, 118
  census-arm sites all still emit-after-check.
- **Post-merge gates**: own-module 13 passed / 3 failed (the
  three live `defect_m_am37_*` pins; `heal_c_am37_1` green);
  paired head suite re-run on the merged tree 10,736p/799f,
  comm head-only 29 / base-only 10, every name classified on
  the sidecar's POST-MERGE GATES block.
