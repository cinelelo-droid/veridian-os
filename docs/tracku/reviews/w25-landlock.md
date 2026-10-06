# rev-w25-landlock -- hostile review of the w25-landlock merge

TIMESTAMP: 2026-10-06 UTC (source + recorded-log re-derivation;
FEATURED ELF re-measures at lane tip and merge result; persona
rebuild byte-identical; Landlock refusal doors verified LIVE on
the host kernel)
RUNNER:    this review -- `git` + `readelf -lW` + `sha256sum` +
           `gcc` (persona rebuild) + a direct landlock_* syscall
           probe on the host + `cargo test --manifest-path
           kernel/tests/r01a-host/Cargo.toml --lib` +
           `bash tools/check-abi-freeze.sh`
BASE:      origin/wave1/integration @ 3c05ad877 (the merge under
           review; P1 b273afa0e = review/w25-clone3 union tip,
           P2 5afd3cd03 = landlock lane tip, merge-base
           db5a98f4e)
BRANCH:    review/w25-landlock
PR:        rev-w25-landlock (base wave1/integration)
VERDICT:   REVISE 0C / 0M / 1m / 2n

HOSTILE METHOD: every w25ll census mark re-derived against
`vmm_smoke/src/linux_leg.rs` (decls, both arm sites, census
print) and `tools/linux-guest/src/w25-landlock-init.c` emit
order; every number in the TRACK-U row + sidecar + doc + pin
assertions checked verbatim against
`kernel/logs/w25-landlock/carrier-release.host-smp1-m768.log`
(sha256 6344079c39af5f5d96f1930191727336389d9ef05f3043cdfb7b689b22ee70f8,
103,447 lines -- both match the ledger claims); the uapi
constants re-checked against x86_64 headers on this box
(asm-generic unistd.h + fcntl.h + landlock.h); the stage_span
honesty checked by rebuilding the FEATURED union ELF (agent.ld-
linked release `--features w22-virtio-console`) at BOTH the
lane tip and the merge result and re-doing the readelf
per-segment page-span arithmetic; the persona init rebuilt with
the pack script's verbatim gcc flags; and the Landlock syscall
semantics probed LIVE on the host kernel (same 6.8.0-1061-aws
class the carrier record names). No fresh carrier run was owed:
the lane's evidence claims are about the committed recorded log,
which is what was audited; runtime claims below are
REVIEW-BOUNDED to the recorded log except where a live host
probe is named.

REVIEW INVOCATION: per the dispatch -- census marks verbatim at
recorded offsets with fail-alias exclusion, ABI numbers from the
log not the doc, syscall nrs + flag constants vs x86_64 uapi,
the CONFIG proof, the disclosed run-1 defect + staged feeds +
early-wire classes, stage_span prov chain order + armed band +
re-measure, zero kernel/src/shared/libveridian bytes.

## VERIFIED (clean)

- Census machinery, `vmm_smoke/src/linux_leg.rs`: eleven
  `let mut w25ll_*` decls at :13232-13242 (after the w25pf
  block). THR-line arm at :17300-17331 and tail-flush mirror
  at :22499-22530 each carry all eleven needles with trailing
  space (`contains("w25ll <stage> ")`), one `+= 1` per counter
  per site, zero print-literal increments. The `w25ll fail
  <stage>` abort token can never alias: counted needles carry
  `w25ll <stage> ` while the fail form puts ` fail ` between
  prefix and stage tag. Census print `w25ll done: ini=` at
  :24631 strictly after `w25pf done:` at :24558.
- Census marks verbatim, carrier log: `ini pid=1 ppid=0`
  :46371 -> `cre fd=3 abi=9 ok=1` :47695 -> `rul rc=0 ok=1`
  :48855 -> `inv r1=-22 r2=-22 ok=1` :50276 -> `epm rc=-1
  xst=0 ok=1` :51657 -> `nnp rc=0 ok=1` :52818 -> `rst rc=0
  ok=1` :53979 -> `rin fd=4 rd=8 ok=1` :55281 -> `rou rc=-13
  ok=1` :56486 -> `all cre=1 rul=1 inv=1 epm=1 nnp=1 rst=1
  rin=1 rou=1 ok=1` :58904 -> census `w25ll done: ini=1
  cre=1 rul=1 inv=1 epm=1 nnp=1 rst=1 rin=1 rou=1 bnd=0
  all=1` :103440 (eleven fields, immediately after the
  all-zero `w25pf done:` :103439) -> teardown `exiting;
  teardown via SYS_PROCESS_EXIT` :103447. Every counted
  mark is a singleton (one occurrence of each `w25ll <stage>
  ` needle); zero `w25ll fail` lines; zero `w25ll bnd `
  lines; zero panic/BUG/Oops/unhandled/vec=0xd.
- ABI claims from the log, not the doc: abi=9 (:47695) is the
  kernel's own answer to create_ruleset(NULL,0,VERSION); the
  ruleset minted fd=3 with handled_access_fs=0xffff (the
  ABI4+ tier mask selected by `abi >= 4` in init.c:192);
  add_rule LANDLOCK_RULE_PATH_BENEATH rc=0 (:48855); both
  -EINVAL bounds verbatim (size-0 attr -22 AND rule type 99
  -22, :50276); the nnp gate rides the setuid(65534) child
  which reports -EPERM as one byte on a pipe (`epm rc=-1
  xst=0` :51657, never on COM1); prctl(PR_SET_NO_NEW_PRIVS)
  + restrict_self both rc=0 (:52818, :53979); rd=8 inside
  the /llprobe grant (:55281, matching the pack script's
  `b"llprobe\n"` payload); -EACCES on /dev/null outside the
  grant (:56486).
- Syscall nrs + flag constants vs x86_64 uapi:
  landlock_create_ruleset 444, landlock_add_rule 445,
  landlock_restrict_self 446 (asm-generic unistd.h);
  `W25_O_PATH 010000000` == 0x200000 == O_PATH -- the
  committed literal is the healed one; run-1's `0020000000`
  (__O_TMPFILE 0x400000) appears nowhere in the committed
  tree. PR_SET_NO_NEW_PRIVS 38, CREATE_RULESET_VERSION 1,
  RULE_PATH_BENEATH 1, errno literals EPERM 1 / EACCES 13 /
  EINVAL 22 / ENOSYS 38 / EOPNOTSUPP 95, tier masks
  0x1fff/0x3fff/0x7fff/0xffff, struct sizes (ruleset_attr 24B
  with size-8 ABI-1 head, path_beneath_attr 16B) -- all
  correct.
- LIVE host-kernel re-derivation (6.8.0-1061-aws, the same
  kernel class the carrier record names, uid 1000): abi
  probe answers 4 (this host is older than the guest's
  buildroot 7.1.13, which recorded 9); create_ruleset with
  a tier-masked attr mints fd=3; add_rule PATH_BENEATH
  rc=0; restrict_self without nnp answers -EPERM as an
  unprivileged caller AND inside a setuid(65534) child
  (the persona's epm semantics reproduced verbatim);
  prctl(NNP)+restrict_self rc=0; open inside the granted
  subtree mints a real fd while /dev/null outside it
  answers -13 EACCES -- the whole `rou` behavior. The two
  -EINVAL bounds reproduce: size-0 attr and rule type 99 on
  a valid ruleset each answer -EINVAL. The CAP_SYS_ADMIN
  bypass claim is kernel-documented (restrict_self skips
  the nnp requirement for CAP_SYS_ADMIN callers) -- the
  persona's setuid-first design is necessary and correct.
- CONFIG proof chain: `CONFIG_SECURITY_LANDLOCK=y` is
  appended verbatim to tools/linux-guest/linux.fragment
  (:111); the carrier kernel banners `Linux version 7.1.13
  (buildroot@buildroot)` buildroot-2026.08; and the abi=9
  probe is the behavioral proof -- a LANDLOCK-less kernel
  answers -ENOSYS at create_ruleset, so the recorded
  fd=3 + rul rc=0 + rst rc=0 + rou -EACCES chain cannot
  run on a kernel that lacks the LSM. The config claim is
  proven, not a fabricated mark.
- Evidence chain byte-identical: persona rebuilt with the
  pack script's verbatim gcc flags (-static -nostdlib
  -ffreestanding -fno-stack-protector -fno-pie -no-pie
  -Os) produces init = 10,648 bytes, sha256
  00d65124069baafcba26e65d43f7cd1e1cd5e8c5ad85156e6aa68a9b92cab8c7
  == the sidecar's recorded value.
- Foreign staged feeds + early-wire marks, verbatim:
  `w24 m fed gen=0 @exits=1` :9589 exactly once; zero
  `w25fp fed` (its script staged 220 bytes -- the
  `stq=220` field of the byte-identical zero-fielded
  `w25fp done:` census :103409 -- but never reached the
  fed latch this run); garbles `?veridian-ldd guest:e
  w25qcz prhintk-omute  rc=1w` :42952 and `ver1idian-ldd
  guest: w25qz echo-off rc=0` :44124 + `w25qz mounts=0`
  :45113 all on the UNCOUNTED hush prefixes; inert class
  verified -- the persona opens /dev/ttyS0 only for the
  ECHO-off ioctl (init.c:96-102) and never reads the
  console. No counted mark aliases a staged feed.
- The disclosed run-1 defect is honest history: the
  committed code carries the healed literals (O_PATH
  010000000, the full tier table), the committed log is
  the clean run-2, and the disclosure names the mechanism
  exactly (__O_TMPFILE decode -> -EINVAL + tier table one
  bit short).
- stage_span: the armed band is `limit: 4054` on the
  `base: 3888` spec. Re-derived at BOTH revisions:
  lane tip 5afd3cd03 rebuilds to sha256
  3443a7cadaf306b3e664d9f545697bf6a24419d4a608997c3cc7159ee2df522a
  byte-identically (the recorded lane-tip sha); merge
  result 3c05ad877 rebuilds to sha256 db991f8b7b2f08e3f0a3645e779
  abe31845e5d0a8a13ecd68f9f282049729eda measuring the same
  149 PT_LOAD pages (123+15+11) + 16 stack + DDENV =
  demand 166 -> band 3888..4054 inside fence headroom
  4054..4096. The clause's `122 -> 123` growth claim is
  honest on its own tree (lane-branch base db5a98f4e had
  no w25cl arms); the clone3 union landed between the
  branch point and the merge, and the union's net LOAD1
  still reads 123 -- the two lanes' +1 growths fit inside
  the same page on the merged tree.
- Zero kernel/src/shared/libveridian bytes authored by the
  impl lane: `git diff db5a98f4e 5afd3cd03` on the frozen
  scope is empty, and the lane's touched surface is exactly
  the recorded lane files (persona .c/.h/pack, leg census,
  loader limit line, pin, doc, sidecar, logs, TRACK-U,
  lib.rs, .gitignore, linux.fragment).
- Merge result adds nothing else touching the lane's
  surface: `git diff 5afd3cd03 3c05ad877` on linux_leg.rs
  is +148/-0 purely additive (the clone3 union machinery
  landed from P1) -- no w25ll arm disturbed.

## FINDINGS

### m-1 (integrator-owned union-loss): the landlock prov clause's `/* Re-aim (w25-` opener dropped at the merge -- init/src/loader.rs:2804

The lane tip 5afd3cd03 carries the complete clause:

> `/* Re-aim (w25-landlock, FEATURED re-measure): the
> eleven w25ll census arms + `w25ll done` print grew the
> union ELF's first PT_LOAD one page (122 -> 123) --
> ... demand 166, band 3888..4054 inside fence headroom
> 4054..4096; limit 4053 -> 4054; lane-tip agent.ld ELF
> sha256 3443a7ca... */`

The merge result 3c05ad877's resolve dropped the clause's
opener bytes: the limit comment's tail now reads

> `... convention correction) */ landlock, FEATURED
> re-measure): the eleven w25ll census arms + ...`

-- the `/* Re-aim (w25-` opener is gone, leaving a bare
`landlock, FEATURED re-measure):` fragment inside the
comment. Every substantive claim in the clause survives
re-derivation (see VERIFIED stage_span above), so this is
byte-loss, not fabrication -- the audit-merge-39 union-loss
comment-region class (integrator-owned). Its consequence is
live: the lane's own `stage_span_reaimed` pin asserts
`Re-aim (w25-landlock, FEATURED re-measure)` and reads RED
at the merged tip (run this review: 8 passed / 1 failed, the
failure text `loader prov chain missing the w25-landlock
clause`). Expected-red per convention, but the fixed state is
knowable: restore the `/* Re-aim (w25-` opener verbatim so
the clause reads as the lane committed it, sitting after the
`(integrator, w25-clone3 union)` clause's `*/`.
Pin: `defect_m_w25ll_rev1_prov_clause_opener_lost`.

### n-1 (tracker record): TRACK-U :1321 garble quote drops a space

The row quotes the :42952 garble as `` `prhintk-omute rc=1w` ``
(single space). The committed log carries `prhintk-omute
rc=1w` with TWO spaces (the byte-loss situs mid-word is part
of the record's evidentiary value). The lane sidecar quotes
the same mark correctly. Tracker-only slip on an UNCOUNTED
`w25qcz` prefix -- zero census impact. FIXED: the quote
carries both spaces verbatim.
Pin: `defect_n_w25ll_rev2_tracku_garble_quote_spacing`.

### n-2 (lane doc wording): `w25fp fed` named among this run's marks -- W25_LANDLOCK.md:122

The doc's foreign-feed sentence reads "the union leg paces
earlier generations' door-script bytes (`w24 m fed`,
`w25fp fed`) onto COM1 RX during the run". The committed log
carries `w24 m fed` exactly once (:9589) and zero `w25fp
fed` -- the w25fp script's bytes were staged (its zero-fielded
census reads `stq=220` :103409) but the fed latch never
fired this run. The sidecar and TRACK-U row record the same
class correctly (`w24 m fed` verbatim + the zero-fielded
censuses). A reader grepping the record for the named mark
finds nothing. FIXED: the doc names only `w24 m fed` as
this run's fed mark, or discloses the w25fp latch stayed
unfired with its staged-byte count.
Pin: `defect_n_w25ll_rev3_doc_feed_latch_unfired`.

## EXPECTED-RED (disclosed, not findings)

`r_w25_landlock::tests::stage_span_reaimed` is red at the
merged tip -- `loader prov chain missing the w25-landlock
clause` -- the direct consequence of m-1's byte-loss (the
pinned clause-opener substring is gone). It heals with the
m-1 fix.

Gates this review ran at the merged tip: `cargo test --lib
r_w25_landlock` 8 passed / 1 failed (the expected-red above);
this lane's own pins `r_rev_w25_landlock` -- the 12 green
re-derivation pins pass and the three defect_* pins stay
expected-red; `bash tools/check-abi-freeze.sh` PASS.
Paired base-vs-head `--lib` run (base `/tmp/w25ll-base`
detached at `3c05ad877`, head this branch): base 10983
passed / 812 failed / 19 ignored; head 10995 passed / 815
failed / 19 ignored; sorted FAILED-name `comm` diff =
head-only exactly the three `defect_*` pins below, base-only
empty (verbatim lists in
`kernel/logs/rev-w25-landlock/`).

One cross-file edit beyond this lane's own surfaces:
`r_audit_merge39::defect_states_verbatim` is a live
whole-tree `fn defect_` census frozen at its tip's 810 + 10
own sites -- this lane's +3 defect sites would newly-redden
it, so the pin is re-anchored `+ POST_WINDOW_DEFECT_SITES
(3)` (the file's own sanctioned `cf3122a21` pattern, same
form fb7086b80 used on its census rows; the audited 810
record untouched). Every older audit's identical pin
already sits ambient-red; this keeps the freshest green.

PAIRED ATTRIBUTION: the lane's own evidence -- census
machinery, persona emit-order + nnp-gate design, all ten
marks + census line, ledger row, sidecar, uapi constants,
CONFIG proof chain, stage_span measure -- is internally
consistent and survives every re-derivation this review ran
(including byte-identical init + lane-tip ELF rebuilds and a
live host-kernel Landlock probe). The only m-class defect
sits in the integrator's merge resolve (comment-region
byte-loss), not in lane-authored bytes; the two nits are
one tracker quote slip and one doc wording slip.

RESIDUALS: none owed by the lane beyond the nits. For the
integrator / corr lane that picks this up: m-1's fix is the
12-byte opener `/* Re-aim (w25-` restored verbatim at the
tail of `init/src/loader.rs:2804`'s comment chain (after the
clone3 integrator clause's `*/`); that single heal also turns
the lane's `stage_span_reaimed` pin green again. nn-1 fixes
the TRACK-U quote; nn-2 fixes the doc sentence. This review's
lane-tip + merge-result ELF shas (3443a7ca.. / db991f8b..)
are the record the prov chain already names.

## Corrective addendum (corr-w25-landlock)

Corrective lane `corr/w25-landlock` closing the three
findings. F-W25LL-REV-1 was integrator-owned and is
verified healed at the merge result this lane branched
from (wave1/integration `d17523acd`); the two record
findings are fixed on this lane's surfaces. Zero edits to
the findings above.

| id | status | closure |
| --- | --- | --- |
| F-W25LL-REV-1 (m-1) | CLOSED | Verified healed at tip, not edited: `init/src/loader.rs:2804` carries the prov clause verbatim again -- `/* Re-aim (w25-landlock, FEATURED re-measure): the eleven w25ll census arms ...` sits after the `(integrator, w25-clone3 union)` clause's `*/`, and `r_w25_landlock::stage_span_reaimed`'s pinned substring stands. The heal landed integrator-side before this lane branched. |
| F-W25LL-REV-2 (n-1) | CLOSED | The `| w25-landlock |` TRACK-U row's backtick quote of the :42952 garble now carries the carrier's verbatim two spaces -- `?veridian-ldd guest:e w25qcz prhintk-omute  rc=1w` byte-exact, matching the sidecar's existing correct quote. |
| F-W25LL-REV-3 (n-2) | CLOSED | `docs/tracku/W25_LANDLOCK.md` no longer names `w25fp fed` among this run's paced marks: the feed sentence records `w24 m fed gen=0 @exits=1` (:9589) as the run's fed mark and discloses the w25fp latch staged-but-unfired (`stq=220` in the zero-fielded `w25fp done:` census :103409, no `w25fp fed` mark in the log). |

Defect pins: `defect_m_w25ll_rev1_prov_clause_opener_lost`
(already green at the merge result -- the integrator heal
pre-dates this lane) and `defect_n_w25ll_rev2_tracku_garble_quote_spacing`
+ `defect_n_w25ll_rev3_doc_feed_latch_unfired` (flipped green
by this lane's fixes) in the frozen
`kernel/tests/r01a-host/src/r_rev_w25_landlock.rs`. The
corr module `kernel/tests/r01a-host/src/r_corr_w25_landlock.rs`
re-derives all three healed states host-side.
