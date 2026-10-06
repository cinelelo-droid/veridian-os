# REVIEW w25-itimer (hostile review lane)

Scope: the merged `w25-itimer` chain (userland lane 47 -- the
first `setitimer(2)`/`getitimer(2)` e2e leg: ITIMER_REAL
one-shot + SIGALRM delivery, masked-expiry coalescing
(SIG_BLOCK window holds zero hits, SIG_UNBLOCK lands the
single coalesced pending instance), live periodic deliveries
with CLOCK_MONOTONIC stamps, disarm freeze, `old_value`
readback, ITIMER_VIRTUAL SIGVTALRM + ITIMER_PROF SIGPROF
deliveries, and three `-EINVAL` refusal doors; census `w25it`,
per-door `st`/`gt`/`dl` ledgers). Merge point: `3979ed0d1` on
`wave1/integration`; review tree: `3979ed0d1` itself (the tip
at review time IS the reviewed merge). Review-only: no
`vmm_smoke`, `kernel/src`, `init/src`, `tools`, or impl-pin
edits were made by this lane.

VERDICT: **REVISE -- 0C/0M/1m/5nn**

Zero critical, zero major: every load-bearing claim re-derived
byte-exact -- all twenty-six `w25it` stage marks verbatim at
their own line numbers in wire order, the masked-coalescing
proof is real (h0=h1=0 through the block, delta 1 on unblock),
every si_signo/si_code decode matches x86_64 uapi and the
box's real headers (and the SI_KERNEL-not-SI_TIMER mechanism
is host-strace-verified), all three `-EINVAL` doors verbatim,
the census machinery counts each stage once at both scan
sites, the persona and the FEATURED union ELF both rebuild
byte-identical to the recorded shas, and the merge scope is
exactly the declared 22 files with zero
kernel/src/shared/libveridian/pm bytes. One minor (the
sidecar's pre-fuse second-pass record claims zero own-module
reds while its own committed comm file carries five) and five
nits -- all committed-record falsities, no mechanism or
evidence byte damaged.

## Verified (re-derived, not trusted)

1. **Carrier identity.** `kernel/logs/w25-itimer/carrier-
   release.host-smp1-m768.log`: 108,923 lines, sha256
   `7566262c2b70aa310885295081e93ae253e3f145bb2ba2cec7b024ab25603ac7`
   == its `.cmd.txt` `iter1_log_sha256`; teardown :108923
   `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT`;
   `iter1_terminal_marker=observed`, `marker_misses=0`,
   `exit_status=0`, `mode=linux-guest-carrier`, QEMU
   `-accel kvm -cpu host -m 768M -smp 1 -serial stdio`.
   Zero `w25it fail` lines; zero panic/Oops/BUG: lines (the
   three `BUG` substring hits are `[TIMER DEBUG]` boot ticks).
2. **All twenty-six stage marks, byte-exact at their own line
   numbers, in wire order**: :33059 ini -> :33941 ins ->
   :34822 inv -> :35704 inp -> :36784 arm -> :37885 gta ->
   :39716 dlv -> :40685 gtz -> :41567 blk -> :42647 rm2 ->
   :43803 mwt -> :45169 unb -> :46612 rep -> :47494 dsr ->
   :48563 fro -> :49709 old -> :50766 vt -> :52286 vdv ->
   :53256 vgz -> :54336 prf -> :55856 pdv -> :56782 ebv ->
   :57707 egl -> :58633 etv -> :59801 cnt -> :63721 all ->
   :108915 `w25it done:` census -> :108923 teardown. Every
   mark is a singleton; the three `w25nz` hush marks (:30314
   printk-mute rc=1, :31230 echo-off n/a, :32001 mounts=4)
   are uncounted by construction (no census arm matches the
   prefix).
3. **Field-exact decodes** vs the persona's own emit sites and
   x86_64 uapi: ini pid=1 ppid=0; arm rc=0 us=50000 (50ms
   one-shot); gta v=49 iv=0 (the kernel's own ~49ms residual
   readback); dlv sig=14 sno=14 code=128 pid=0 hit=1 --
   SIGALRM 14, si_signo 14, si_code SI_KERNEL 128, si_pid 0
   for a privileged kernel send; gtz v=0 (spent one-shot);
   blk rc=0 (SIG_BLOCK {ALRM}); rm2 rc=0 us=10000 (the
   10ms/10ms periodic re-arm -- it_interval AND it_value both
   10000); mwt w=106 h0=0 h1=0 (w is elapsed guest-ms of the
   100ms wait; the hit slot held ZERO across the whole masked
   window); unb rc=0 hit=1 sig=14 code=128 (the coalesced
   pending instance delivered on the unblock's return path --
   h0=0 -> h1=1, the many-to-one collapse verbatim); rep
   n=128 a=64636 b=68747 mono=1 (route-2 cumulative hits,
   t0/tn millisecond stamps ascending); dsr rc=0; fro n=256
   fz=1 (hit count frozen across the drain window after
   disarm); old rc=0 oms=39 iv=0 (the prior arm's ~39ms
   residue in old_value); vt rc=0 us=40000; vdv sig=26 sno=26
   code=128 hit=1 sp=0 (SIGVTALRM 26, SI_KERNEL, spin-chunk
   counter verbatim 0 -- disclosed, not bounded); vgz v=0;
   prf rc=0 us=40000; pdv sig=27 sno=27 code=128 hit=1 sp=0
   (SIGPROF 27); ebv/egl/etv rc=-22 x3 (-EINVAL verbatim on
   which=3 setitimer, which=3 getitimer, and the tv_usec=-1
   malformed door); cnt st=10 gt=4 dl=259; all all-ones; the
   `w25it done:` census mirrors every counter + st=10 gt=4
   dl=259.
4. **The masked-coalescing proof is real.** SIG_BLOCK {ALRM}
   at :41567; the periodic re-arm :42647; the masked window
   :43803 reads h0=0 h1=0 (zero deliveries while the signal
   sat pending ~106 guest-ms across ~10 expirations);
   SIG_UNBLOCK :45169 lands exactly hit=1 -- the coalesced
   single delivery, not a burst; live periodics then continue
   (rep n=128 cumulative). The same shape reproduces on the
   host kernel's own strace (`host-strace-repro.log`: SIG_BLOCK
   at :509, the 10ms/10ms periodic arm :512, zero `---
   SIGALRM ---` deliveries across the masked window, SIG_UNBLOCK
   :697, then deliveries resume).
5. **The uapi decode table is byte-exact** vs
   `/usr/include/x86_64-linux-gnu/asm/unistd_64.h` +
   `asm-generic/siginfo.h` + `linux/time.h`: getitimer 36,
   setitimer 38, clock_gettime 228, rt_sigaction 13,
   rt_sigprocmask 14, rt_sigreturn 15; ITIMER_REAL 0 /
   ITIMER_VIRTUAL 1 / ITIMER_PROF 2; SIGALRM 14 / SIGVTALRM 26
   / SIGPROF 27; SI_KERNEL 0x80 = 128; EINVAL 22. The
   SI_KERNEL-vs-SI_TIMER mechanism claim (itimers carry
   SI_KERNEL, POSIX timer_create carries SI_TIMER) is
   host-verified: strace shows si_code=SI_KERNEL on all 13
   itimer deliveries and SI_TIMER only at :1784 on the
   timer_create signal.
6. **Census machinery**: 29 `let mut w25it_*` counter decls
   (:13676..:13707); 52 unguarded `contains("w25it <stage> ")`
   arms -- the 26 stage needles at BOTH the completed-line scan
   (~:18381..:18459) and the pending tail-flush mirror
   (~:24213..:24291); `fn w25it_dec_field` :11078 fed by
   `uart.line(n)` and `uart.line(uart.pending())` on the cnt
   mark at both sites; the `w25it done: ini=` print :26876
   sits after `w25uf done:` in source order.
7. **Emit-after-check, line by line**: every stage computes its
   `ok`/`rc` verdict from the syscall result BEFORE the mark
   flushes and `fail()` parks on `!ok` (the mark never emits
   on a failed check); the signal handler is memory-only
   (latches `w25it_f_*` fact cells + `w25it_hit[route]` counts;
   the stage code reads the slots after the wait and prints
   the mark itself -- no COM1 write inside a handler). The
   `w25it fail <stage>` abort class lands no census arm by
   construction.
8. **The `old` leg mechanics**: oar arms 40ms, ost re-arms 80ms
   with old_value -- the 40ms arm is REPLACED in-slot (the
   strace shows `setitimer(ITIMER_REAL, 80ms, old=39980)` at
   :1084) so no extra route-2 deliveries accrue; ods disarms;
   `oms=39` = the prior arm's residue verbatim. dl=259
   decomposes honestly: hits[1]=1 (dlv one-shot) + hits[2]=256
   (route-2: coalesced unblock + live periodics) + hits[3]=1
   (vdv) + hits[4]=1 (pdv) + hits[5]=0 (old-leg sink, replaced
   before firing) = 259.
9. **Persona rebuild byte-exact this review**:
   `tools/linux-guest/pack-w25-itimer-initramfs.sh` (index mode
   100755, replayable by path) -> init ELF 16,232B sha256
   `73186cb0be09ec10d143a4d299b46255b9ae4a5ae3d45c790a5cfa3be95c0b25`,
   initramfs.cpio (newc, 17,408B) sha256
   `8fe0301e0436406dc053a9ea485384a7d86db059a65d5ad253fee1f00811a967`
   -- both reproduce the sidecar's recorded values bit-for-bit;
   cpio listing dev/proc/init/dev+console/null/ttyS0/TRAILER.
   gcc `-Wall -Wextra` on the authored files is clean (the
   `w25_read defined but not used` note is the shared
   w25-proc-uart.h:145 upstream helper, disclosed).
10. **Merge scope** = the declared 22 files: `.gitignore`,
    TRACK-U, `W25_ITIMER.md`, `init/src/loader.rs` (armed cell
    + clause), the `kernel/logs/w25-itimer/*` lane logs +
    sidecar + suite-failed diffs, `lib.rs` x3 admits,
    `r_w25_itimer.rs`, `vmm_smoke/src/linux_leg.rs` (census
    arms + helper + print), `tools/linux-guest/` persona +
    pack. Zero kernel/src/shared/libveridian/pm bytes
    (name-only diff verified).
11. **Novelty**: `git grep -l 'w25it \|setitimer\|getitimer\|
    ITIMER_' 8233b8031 -- vmm_smoke/ init/ kernel/src/ tools/`
    returns empty -- first itimer machinery in the tree.
12. **stage_span armed cell + re-measure**: `init/src/loader.rs`
    `base: 3888, limit: 4066` armed at the merged tip; this
    review's FEATURED union ELF rebuild (agent.ld link,
    `--features w22-virtio-console`, the runner's own
    RUSTFLAGS) gives PT_LOAD ceil spans 0x86000=134 +
    0xf078=16 + 0xa9c8=11 = **161 pages = demand 178**,
    sha256 `176742b73f319b750ca264e3023e91802b895e029759229c59ae0945eb4093aa`
    -- byte-exact against the clause's record; band
    3888..4066 covers demand 178 inside fence headroom
    4066..4096. The MEASURE is true (F-4 is provenance only).
13. **Sidecar BASE claim**: carrier ran 08:32:57-08:39:07 UTC;
    the integration tip at that window was `62ef731dd`
    (merged 08:09:25; next merge `af692a823` landed 08:48:35)
    -- "merge tip at carrier time" verified.
14. **Paired suite files**: `comm-prefuse-head-only.txt` 39 /
    `comm-prefuse-healed.txt` 0 / `comm-postfuse-head-only.txt`
    47 / `comm-postfuse-healed.txt` 0; sorted-lists arithmetic
    consistent (908-869=39, 906-859=47). The +1 line-count
    drift between the `test result:` tail counts (868/907/
    858/905) and the extracted lists (869/908/859/906) is a
    uniform extraction artifact, identical on all four.
15. **TRACK-U row + .gitignore + lib.rs admits** all present
    and honest-shaped (`| w25-itimer |` :1376; negation pair
    `!kernel/logs/w25-itimer/**/*.{log,txt}`; sorted MODS +
    pair-adjacent ROWS + END decl).

## Findings

### F-W25IT-REV-1 (minor): the pre-fuse SECOND PASS record claims zero own-module reds while its committed comm file carries five

`kernel/logs/solo-integration/w25-itimer.cmd.txt` :277-280
records the pre-fuse paired suite: "the comm -3 names 39
head-only lines, **all in the sanctioned classes**; zero
healed; **zero own-module failures** (all eight r_w25_itimer
tests green on head at the lane tip)" -- and the classification
bullet beneath counts "39 x foreign successor-scope /
records-domain guards".

The lane's own committed `kernel/logs/w25-itimer/
comm-prefuse-head-only.txt` carries FIVE
`r_w25_itimer::tests::*` lines (:33-37):
`carrier_log_itimer_proof`, `docs_hold_mechanism`,
`lane_bookkeeping`, `sidecar_holds_invocation`,
`stage_span_reaimed`. 39 = 34 foreign + 5 own-module, not "39 x
foreign". The same file's post-fuse section (:336-348) then
discloses "4 x OWN-MODULE REDS CAUGHT AND FIXED BY THIS RUN" --
so the "zero own-module failures" claim contradicts both the
committed evidence AND the sidecar's own later disclosure.
The reds were sanctioned mid-flight states (pin literals fixed
before merge); the falsity is the claim that the pre-fuse diff
carried none.

FIXED state: the pre-fuse classification records the five
own-module lines in its own bullet (as the post-fuse section
does), or the claim is scoped to the post-fix re-run. Pin:
`defect_m_w25it_rev1_prefuse_zero_own_module`.

### F-W25IT-REV-2 (nn): the sidecar's cnt-ledger gloss fabricates the door maps

`w25-itimer.cmd.txt` :121-128 reads `cnt st=10 gt=4 dl=259`
with fabricated enumerations:

- **st**: "(ins/inv/inp zero-touches + arm + rm2 + rep + dsr +
  old + vt + prf = the door count verbatim)". The persona's own
  `n_st++` sites count `setitimer` calls: arm :396, rm2 :515,
  dsr :601, the old trio oar/ost/ods :642/:646/:650, vt :677,
  prf :733, ebv :772, etv :794 = 10. ins/inv/inp are
  `rt_sigaction` installs (not setitimer doors), `rep` is a
  passive wait (no syscall at all), `old` counts once for three
  calls, and the real ebv/etv doors are omitted.
- **gt**: "(gta, gtz, fro's last, vgz)". `fro` is a drain wait
  on the hit counter -- it issues no getitimer; the true list
  is gta :402, gtz :475, vgz :711, egl :781. egl is omitted.
- **dl**: "(the periodic arm at 1ms interval over the ~253ms
  wait window plus the six one-shot deliveries)". The periodic
  interval is 10ms (rm2's own `us=10000`), the one-shot
  deliveries are THREE (dlv/vdv/pdv), and the true composition
  is 1+256+1+1+0 -- fabricated arithmetic on all three counts.

The lane doc's own enumeration (:80-82: "arm, rm2, dsr, the old
leg's arm+set+disarm trio, vt, prf, ebv, etv" / "gta, gtz, vgz,
egl") is correct -- the falsity is confined to the sidecar.

FIXED state: the sidecar records the true door lists (st: arm,
rm2, dsr, oar, ost, ods, vt, prf, ebv, etv; gt: gta, gtz, vgz,
egl) and an honest dl composition (1+256+1+1+0) or drops the
parentheticals. Pin: `defect_n_w25it_rev2_cnt_door_maps`.

### F-W25IT-REV-3 (nn): the read-out misreads wire fields -- "polls" where the field is ms, an arm spec where the field is a count, "nanosecond" stamps that are ms

`w25-itimer.cmd.txt` GOAL EVIDENCE read-out:

- :87-90 "mwt -- the masked wait: **w=106 polls of
  clock_gettime** CLOCK_MONOTONIC past **the 10ms horizon**" --
  `w=` is the elapsed guest-monotonic MILLISECONDS of the
  100ms wait window (`v_ms = (mono_ns - w0)/1e6` after
  `w25_wait_ms(100)`); the poll count is unprinted
  (`w25it_polls` counted but never emitted), and "the 10ms
  horizon" confuses the periodic interval with the 100ms
  target. TRACK-U repeats the same misread ("a 106-poll
  window").
- :95-97 "rep -- the periodic arm: **it 128x1000us repeating**"
  -- `n=` prints the cumulative route-2 hit count
  (`w25it_hit[2]` = 128 at read time), not an arm spec; the
  arm spec is rm2's own `us=10000`.
- :96-97 "a=64636 b=68747 mono=1 (b>a, **real nanosecond
  deltas**)" -- `a`/`b` print `w25it_t0/1e6`, `w25it_tn/1e6`:
  millisecond stamps, not nanoseconds.
- :99-100 "fro -- the frozen disarm readback **n=256 polls**" --
  `n=` is the frozen hit count at drain time, not a poll
  count.

Every wire field is honest; the prose read-out mislabels them.

FIXED state: w= elapsed guest-ms of the 100ms masked window;
n= cumulative/frozen route-2 hit count; a/b = CLOCK_MONOTONIC
ms stamps. Pin: `defect_n_w25it_rev3_field_misreads`.

### F-W25IT-REV-4 (nn): the stage_span clause records a transition the merge never made (stale lane-frame provenance in the merged ledger)

`init/src/loader.rs` tail clause: "grew the union ELF **three
pages (first LOAD 132 -> 134, second 15 -> 16)** ... **limit
4063 -> 4066**".

Re-derived at the merge: parent `8233b8031` arms `limit: 4064`
(the F-W25UF-REV-1 heal's 4063 -> 4064 transition already
landed via `af692a823`) and its FEATURED union ELF is sha256
`57ea3bd01396864b4c8680cf82172d72f049d1d041da046d25d428268b2da56c`
= 159 PT_LOAD pages (133+15+11) = demand 176 -- both rebuilt
byte-exact by this review (`stage-span-measure.txt`). The true
transition at the merge is armed **4064 -> 4066** and union
growth **+2 pages** (133 -> 134 on LOAD0, 15 -> 16 on LOAD1;
demand 176 -> 178). The clause's "132 -> 134" / "4063 -> 4066"
anchor to the pre-heal uf state (158 pages on the xattr-era tip
`62ef731dd`, armed 4063) -- true in the lane's own frame, false
in the merged ledger where the grafted heal clause immediately
precedes it and contradicts it ("4063 -> 4064" then "4063 ->
4066"). Same committed-provenance-falsity class as
F-W25UF-REV-1's "limit 4062 -> 4063" limb and F-W25XA-REV-2 --
mechanism sound (the armed 4066 covers the verified 178
byte-exact), ledger falsity only.

FIXED state: the clause records `limit 4064 -> 4066` and "+2
pages (first LOAD 133 -> 134, second 15 -> 16; demand 176 ->
178)" -- the healed baseline -- or explicitly labels the lane
frame. Pin: `defect_n_w25it_rev4_stage_span_provenance`.

### F-W25IT-REV-5 (nn): "the sibling lanes' censuses print all-zero on this run" -- falsified by w25rtc and w25mf

`w25-itimer.cmd.txt` :222-226: "the sibling lanes' censuses
print all-zero on this run (the `[vmm_smoke] w25** done:`
lines zeroed; e.g. `w25cp done: ini=0 ...`, `w25xa done:
ini=0 ...`)". The committed carrier carries nonzero sibling
censuses: `w25rtc done:` :108868 (idx=32 drd=30 dwr=2 uip=6
bcd=19 sts=5 -- the rtc leg's ambient probe counters) and
`w25mf done:` :108872 (seventeen `18446744073709551615` =
u64::MAX never-ran sentinels + marks=0). 60 `w25* done:` lines
total; all-zero lines number 57, exceptions are w25rtc, w25mf,
and this lane's own w25it. Same over-general claim class as
F-W25XA-REV-4.

FIXED state: the claim scopes to the per-stage persona censuses
or names the exceptions. Pin: `defect_n_w25it_rev5_zeroed_census`.

### F-W25IT-REV-6 (nn): "SI_TIMER 0x7ffffffe" -- the literal is -2 = 0xFFFFFFFE

`w25-itimer.cmd.txt` :78-80 glosses the dlv decode: "si_code 128
(SI_KERNEL -- the verbatim kernel itimer-delivery code, not
SI_TIMER **0x7ffffffe**...)". x86_64 uapi `asm-generic/siginfo.h`
declares `SI_TIMER -2`; as a 32-bit si_code that is
0xFFFFFFFE -- the sign bit is part of the kernel/user
discrimination (`si_code >= 0x80` kernel side), so 0x7ffffffe
is not just a typo but the wrong side of the sign boundary.
The mechanism claim itself is verified true (host strace:
SI_KERNEL on all itimer deliveries, SI_TIMER on the
timer_create signal at :1784) -- the hex literal is wrong.

FIXED state: `SI_TIMER -2 (0xFFFFFFFE)`. Pin:
`defect_n_w25it_rev6_si_timer_literal`.

## Non-findings (checked and cleared)

- `unb hit=1` prints the absolute hit count, which equals the
  delta only because h0==0 -- honest: the doc's "the sampled
  hit delta is exactly 1" is correct given the window read.
- `rep n=128` prints the cumulative route-2 count while ok_rep
  gates `w25it_hit[2] >= h0 + 2` -- wire-honest; the gate is a
  real ">=2 further hits" check (mislabeled only in the prose,
  which is F-3).
- `vdv`/`pdv` sp=0: the persona's own spin-chunk counter read
  zero this run -- disclosed verbatim in the sidecar, not
  bounded by the mark. The delivery itself is the proof.
- `w25nz` marks (printk-mute/echo-off/mounts) ride outside the
  census by prefix -- three landed intact, zero counted.
- The suite `+1` extraction drift (tails say 868/907/858/905,
  lists carry 869/908/859/906) is uniform on all four files --
  an extraction artifact, not a count falsity; the comm
  arithmetic is consistent.
- `host-strace-repro.log` runs the persona ELF itself under
  `unshare -pfm --mount-proc` (pid 8072 = /tmp/w25it/init) --
  the masked re-arm `it_interval=10000` IS the persona's rm2
  periodic (not a divergence); the sequence is the exact
  syscall chain.
- Merge `.gitignore` tail clean; the w25-itimer negation pair
  lands last after the w25-xattr pair, no conflict markers.
- impl pin literals honest: pins assert `limit: 4066`,
  `161 PT_LOAD pages (134+16+11) = demand 178`, si_code=128
  decodes -- all verified true; the falsified "4063 -> 4066"
  provenance is NOT pinned (F-4 does not leak into the gate).
- TRACK-U row is correct on `which=3` + `tv_usec=-1` (the
  sidecar's "which=9"/"NULL value door" are F-2's fabrications,
  not shared).

## Gate state

- `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml
  --lib` paired base-vs-head: base (detached `8233b8031`)
  11259 passed / 916 failed; head (this review's committed
  tip) 11327 passed / 877 failed. Head-only reds = this
  review's six defect_* pins + the comm-bootstrapped suite
  pin + 7 foreign committed-delta trips (the itimer clause +
  armed `limit: 4066` displaced pinned stage_span/loader-
  clause literals in the xattr/uf family); base-only reds =
  53 ambient committed-delta heals (the corrupt U-ledger row
  `||||||| 601faa43e` at base's TRACK-U :1375 tripped the
  ledger_row_at_end/sidecar family, gone at head). Zero
  `r_w25_itimer::tests::*` reds; zero impl-module reds; every
  green re-derivation pin passes. See
  `kernel/logs/rev-w25-itimer/{base,head}-failed.txt` +
  `suite-comm.txt`.
- `bash tools/check-abi-freeze.sh`: PASS.
- FEATURED union ELF re-measure both tips + persona rebuild:
  `kernel/logs/rev-w25-itimer/{stage-span-measure.txt,
  pack-rerun.txt}` -- byte-exact shas.
- US-ASCII: all authored files scan zero non-ASCII bytes.

Expected-red pins this lane adds: `defect_m_w25it_rev1_
prefuse_zero_own_module`, `defect_n_w25it_rev2_cnt_door_maps`,
`defect_n_w25it_rev3_field_misreads`, `defect_n_w25it_rev4_
stage_span_provenance`, `defect_n_w25it_rev5_zeroed_census`,
`defect_n_w25it_rev6_si_timer_literal` -- all asserting the
FIXED states above, red until the corrective lane lands them.
