# rev-w25-pidfd -- hostile review of the w25-pidfd merge

TIMESTAMP: 2026-10-05 UTC (source + recorded-log re-derivation;
FEATURED ELF re-measures at three tips)
RUNNER:    this review -- `git` + `readelf -lW` + `sha256sum` +
           `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml
           --lib r_w25_pidfd` + `bash tools/check-abi-freeze.sh`
BASE:      origin/wave1/integration @ b8d9b4c17 (heal tip; merge
           e641cfbad P1=5c23fcc24 timerfd spine, P2=dbd4f83a9 pidfd lane
           tip, merge-base 8cf83e4c1)
BRANCH:    review/w25-pidfd
PR:        rev-w25-pidfd (base wave1/integration)
VERDICT:   REVISE 0C / 1M / 0m / 2n

HOSTILE METHOD: every w25pf census mark re-derived against
`vmm_smoke/src/linux_leg.rs` (decls, both arm sites, census print) and
`tools/linux-guest/src/w25-pidfd-init.c` emit order; every number in the
TRACK-U row + sidecar + pin assertions checked verbatim against
`kernel/logs/w25-pidfd/carrier-release.host-smp1-m768.log` (sha256
e7eb8db2931c058833b74e5b34396c5182582111afbcf1263eb94d7d2410052c, 112,039
lines -- both match the ledger claims); stage_span honesty checked by
rebuilding the FEATURED union ELF (the recorded invocation:
agent.ld-linked release `--features w22-virtio-console`) at three
revisions and re-doing the readelf per-segment page-span arithmetic.
/dev/kvm IS present on this box, but the lane's evidence claims are
about the committed recorded log, which is what was audited; no fresh
carrier run was owed or taken -- runtime claims below are
REVIEW-BOUNDED to the recorded log.

REVIEW INVOCATION: per the dispatch -- census marks emit-after-check,
ledger/tracking numbers verbatim, syscall nrs (pidfd_open=434,
pidfd_send_signal=424, pidfd_getfd=438 on x86_64), adversarial classes
(fabrication / dropped union arms / stolen attribution /
claim-vs-code / unsatisfiable pins / stage_span honesty of the
4052->4059 heal).

## VERIFIED (clean)

- Census machinery, `vmm_smoke/src/linux_leg.rs`: sixteen
  `let mut w25pf_*` decls at 13178-13193 (after w25sy_yld 13124,
  w25ch 13125-13133, w25fn 13139-13151, w25tf 13159-13167). THR-line
  arm at 17150-17196 and tail-flush mirror at 22268-22314 each carry
  all sixteen needles with trailing space (`"w25pf ini "` through
  `"w25pf all "`); every counter increments only inside
  `uart.line(..).contains("w25pf <stage> ")` -- two `+= 1` sites per
  counter, zero print-literal increments. Census print at
  24339-24370 emits `print_u64(<counter>)` for all 16 fields,
  strictly after `w25sd done:` 24206, `w25ch done:` 24256,
  `w25fn done:` 24281, `w25tf done:` 24314. The `w25pf fail <stage>`
  abort token can never alias: needles are `w25pf <stage> ` while
  fail marks are `w25pf fail <stage>` -- the literal ` fail ` sits
  between prefix and stage name.
- Emit-after-check, `tools/linux-guest/src/w25-pidfd-init.c`: every
  `ok_*` is computed from recorded syscall rcs BEFORE the mark's
  `w25_ln_flush` (spot-verified per stage); `all` aggregates the
  accumulated ok_* fields; children never emit (single-writer wire);
  `bound_and_park` prints the honest `w25pf bnd rc=<neg>` on
  -ENOSYS/-EPERM and stayed 0 on the run; `tr<200` bounded poll
  matches the claimed 200x10ms; `_start` is `__attribute__((naked))`
  with `andq $-16, %%rsp` parity fix.
- Guest log: all fifteen stage marks + the `w25pf done:` census line
  verified verbatim at the claimed line numbers (:46596, :47839,
  :49141, :50442, :51581, :53024, :54803, :56036, :57338, :58499,
  :60224, :61429, :62643, :64153, :67418, census :112032, teardown
  :112039). 16 census fields = fifteen stage counts of 1 + bnd 0 --
  matches `census_honest`. Foreign staged feeds verified verbatim:
  `w24 m fed gen=0 @exits=1` :9509, `w25fp fed gen=0 @exits=18163`
  :107410, `w25fp done: stq=250` :112005, `w25fm done: stq=34`
  :112006. Zero `kernel panic`/`Oops`/`vec=0xd`; the three `BUG`
  substring hits are `[TIMER DEBUG]` noise at :208/:210/:212,
  as disclosed. `w25qz printk-mute` genuinely absent (lost-mark
  disclosure accurate); `w25qz mounts=0` :45338 intact.
- Syscall numbers, `tools/linux-guest/src/w25-pidfd-uart.h`:
  W25_SYS_poll=7, pidfd_send_signal=424, pidfd_open=434, POLLIN=0x0001,
  SIGKILL=9, ESRCH=3, EBADF=9, ENOSYS=38, EPERM=1 -- all correct vs
  x86_64 uapi. pidfd_getfd=438 is never claimed or used (canary
  intact).
- Union purity (dropped-arms class): `git diff 5c23fcc24..e641cfbad`
  on linux_leg.rs = 173 adds / 0 dels; vs dbd4f83a9 = 324 adds / 0
  dels; TRACK-U +1 row; lib.rs/.gitignore zero deletions -- pure
  chronological append. All four census arms w25ch -> w25fn -> w25tf
  -> w25pf present and syntactically intact in BOTH the THR-scan
  block (17047/17074/17115/17150) and the tail-flush mirror
  (22167/22194/22236/22268); the w25fn arm-closing `}`s the prior
  union dropped are restored (disclosed in the timerfd clause).
- Lane's OWN stage_span clause reproduces exactly: FEATURED ELF at
  pidfd lane tip dbd4f83a9 sha256
  77f5a8158e62c99f1425c49e27df1a2f2ddb25b3cbc14a2b980a1d1e38641feb,
  segments 121+15+11 = 147 PT_LOAD -> demand 164 -> limit 4052,
  matching the lane clause verbatim ("grew the first LOAD one page
  120 -> 121").
- Measurement convention validated byte-exact: FEATURED ELF rebuilt
  at timerfd tip 5c23fcc24 yields sha256
  79673515dc3741e5668431e5b79b103f21ba911f6e0993e2c8d33271f02f62fe --
  identical to the sha the timerfd clause recorded. The review's
  arithmetic is the lanes' arithmetic.
- Bookkeeping: sorted MODS admit `r_w25_pidfd` at 12431 (between
  `r_w25_mount_fs` and `r_w25_posix_mq`); sorted ROWS admit
  `| w25-pidfd |` at 13447 (between `| w25-mount-fs-rev |` and
  `| w25-posix-mq |`); END decl `pub mod r_w25_pidfd;` at 24851 after
  `pub mod r_w25_timerfd;` 24807 with the lane comment block intact.
  `.gitignore` carries `!kernel/logs/w25-pidfd/**/*.log` +
  `!kernel/logs/w25-pidfd/**/*.txt`. Lane doc
  `docs/tracku/W25_PIDFD.md` (138 lines), sidecar
  `kernel/logs/solo-integration/w25-pidfd.cmd.txt`, gate logs
  `kernel/logs/w25-pidfd/gate/{base,head}.failed.txt` all present.
- Paired-diff record: `comm -13` on the committed gate lists = 36
  newly-red names matching the sidecar's enumeration verbatim
  (33 committed-delta scope pins + 3 superseded stage_span pins);
  `comm -23` = 0 healed; `r_w25_pidfd` absent from both lists
  (all own pins green at lane tip).
- No stolen attribution: lane clause attributed to the lane, the
  union re-measure explicitly to the integrator, the w25fn closer
  repair disclosed as resolve-side.
- No unsatisfiable-by-construction pins: all 9 tests were green at
  lane tip; the single red at heal tip is the frozen-literal
  supersession class (see EXPECTED-RED).
- `bash tools/check-abi-freeze.sh` at heal tip: PASS (frozen surface
  identical; drift rows covered by recorded markers).

## FINDINGS

### M-1 (integrator-owned): heal's union stage_span re-measure is falsified -- init/src/loader.rs:2804

The heal commit b8d9b4c17's clause claims a real re-measure:

> "the timerfd + pidfd census arms + done prints TOGETHER grow the
> union ELF seven further pages; FEATURED union ELF re-measured on
> this merged tip (agent.ld-linked, readelf per-segment page-span):
> 154 PT_LOAD pages (122+21+11) + 16 stack + DDENV = demand 171,
> band 3888..4059 inside fence headroom 4059..4096"

Re-measured on the committed merged tip (the heal only touched
loader.rs, so the union ELF at e641cfbad and b8d9b4c17 is identical
tree-wise): FEATURED release ELF sha256
d11fec225f5496b80a872e32e73b7f8a65d2b73ea6631361eddaa07e39030c4e,
`readelf -lW` segments:

- LOAD1 vaddr 0x400000 memsz 0x7a000  -> 122 pages
- LOAD2 vaddr 0x47a000 memsz 0xe4e0   ->  15 pages (end 0x4884e0)
- LOAD3 vaddr 0x489000 memsz 0xa9c8   ->  11 pages

= 148 PT_LOAD -> demand 165 -> required limit 4053.

The clause's LOAD2 span (21) is fabricated -- the real span is 15
(LOAD2 grew 0xe310 -> 0xe4e0 = +464 bytes across the union, nowhere
near a page boundary); the "+7 further pages" claim vs either lane
tip is really +1 page (LOAD1 121 -> 122). Demand 171 and the
"re-measured" provenance are mismeasured -- exactly the bump-vs-
remeasure class step 4(f) calls out.

Direction is SAFE, which is why this is M not C: `stage_demand_fits`
is `base + demand <= limit` (init/src/loader/claim_span.rs:186), so
3888+165 = 4053 <= 4059 -- the armed band still covers the true
demand with 6 slots of phantom headroom; no staging denial occurs
(the belt at loader.rs:4260/4315 unreachable-past-limit stays
correct). The defect is a load-bearing provenance claim that does
not survive re-derivation, recorded verbatim as a re-measure in the
chain future lanes audit against. Fix: correct the clause to the
true measure (148 PT_LOAD 122+15+11, demand 165) and re-aim the
limit to 4053 (or keep 4059 only with an explicit disclosed margin).

### nn-1 (tracker record): `ver1idian` mark line miscount -- TRACK-U-NATIVE-USERLAND.md:1315

The row records the `ver1idian` byte-mangle at `:44346`; the mark is
actually at `:44349` in the committed log. The sidecar
(`kernel/logs/solo-integration/w25-pidfd.cmd.txt`) records :44349
correctly -- tracker-only miscount on an UNCOUNTED `w25qz` prefix;
zero census impact.

### nn-2 (integrator-owned): loader arm 5_260 provenance chain skips the wave -- kernel/tests/r01a-host/src/lib.rs:13792

The arm cell reads 5_260 and the live recount confirms it (5260
lines at heal tip; the heal was +0 lines), so the number is honest.
But neither the w25-timerfd lane, the w25-pidfd lane, nor the
e641cfbad union heal appended an arm-side `Re-aim (...)` clause --
the chain's last clause is `Re-aim (w25-fanotify)`. Sibling unions
record a holds clause even at +0 lines (w25-fanotify's own, union
w25-fcntl-lock, union w25-inotify). Provenance-chain gap only.

## EXPECTED-RED (disclosed, not findings)

`r_w25_pidfd::tests::stage_span_reaimed` is red at the heal tip:
`loader limit 4052 missing (the armed band moved)` -- the pin asserts
the lane-tip literal `limit: 4052`, superseded by the heal's `4059`.
Frozen-literal supersession class, integrator-owned per convention.
Note the interaction with M-1: the superseding clause is itself
falsified, so re-aiming the pin literal to 4059 would pin a number
backed by a wrong measure -- the pin should be re-aimed together with
the M-1 clause correction, to whatever the corrected limit is.

Gates this review ran at heal tip: `cargo test --lib r_w25_pidfd`
8 passed / 1 failed (the expected-red above); `bash
tools/check-abi-freeze.sh` PASS.

PAIRED ATTRIBUTION: the pidfd lane's own evidence -- census
machinery, persona emit-order, marks, ledger row, sidecar, pin mod,
lane clause 147/164/4052 -- is internally consistent and survives
every re-derivation this review ran; the only M-class defect sits in
the integrator's heal clause, not in lane-authored bytes.

RESIDUALS: none owed by the lane. For the integrator: M-1 clause
correction (and the pin re-aim it gates); nn-1 tracker line fix;
nn-2 arm clause optional. For the corr lane that picks this up: the
truth is demand 165 / required limit 4053 against the armed 4059.

## Corrective addendum (corr-w25-pidfd)

Corrective lane `corr/w25-pidfd` closing all three
findings, branched off `origin/wave1/integration` tip
`a4483279b`. M-1 is a provenance-surface defect on the
committed union clause; nn-1/nn-2 were healed
integrator-side ahead of this lane (`51524dbfd` +
`8a1268a14`) and are pinned here in their healed state;
the disclosed re-aim rides with M-1 as the review's
EXPECTED-RED note prescribed. Zero edits to the findings
above.

| id | status | closure |
| --- | --- | --- |
| M-1 | CLOSED | The falsified union re-measure clause is healed by a `SUPERSEDED (corr-w25-pidfd heal, F-W25PF-REV-1)` append inside the same `init/src/loader.rs` clause mega-line -- the recorded "154 PT_LOAD pages (122+21+11) + 16 stack + DDENV = demand 171" stays verbatim (the frozen `r_audit_merge39::stage_span_chain_verified` pin requires it in the `[union_heal..fm1)` span) and the appended clause records the true measure: LOAD2's 21-page figure read the vaddr-to-end span rather than the recorded ceil(filesz/4096) convention's 15, the "+7 pages" union growth is really +1 (LOAD1 121 -> 122), FEATURED union ELF sha256 `d11fec225f5496b80a872e32e73b7f8a65d2b73ea6631361eddaa07e39030c4e` = 148 PT_LOAD pages (122+15+11) + 16 stack + DDENV = demand 165, required limit 4053 -- the armed era band 3888..4059 carried +6 phantom headroom, direction SAFE (4053 <= 4059, no denial class). |
| nn-1 | CLOSED | TRACK-U `| w25-pidfd |` carries the true `:44349` (integrator heal `51524dbfd` landed ahead of this lane); re-derived against the committed carrier wire (line 44349 holds `ver1idian`) and the impl sidecar. `| w25-signalfd |` keeps its own `:44346` -- the m-AM39-2 wrong-row class is not re-introduced. |
| nn-2 | CLOSED | The lib.rs loader-arm chain carries `Re-aim (w25-pidfd union): arm cell holds 5_260 at +0 loader lines (union heal added no lines; live recount confirms)` on every `5_402` cell, seated after the integrator `Re-aim (integrator, union heals w25-timerfd + w25-pidfd + rev-w25-pidfd F-nn-2)` clause. |

Re-aim disclosure: `r_w25_pidfd::tests::stage_span_reaimed`'s
needle was superseded twice over (4052 -> 4059 era heal ->
4096 at the radix-12 repartition `b1b2f4102`, band
3840..4096); re-anchored to `limit: 4096` with a heal
comment noting the doc-pinned 154/171 measure is F-1
corrected to 148/165. The corr module
`kernel/tests/r01a-host/src/r_corr_w25_pidfd.rs` re-derives
the healed states host-side; evidence under
`kernel/logs/corr-w25-pidfd/`.
