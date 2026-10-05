# REVIEW: w25-rlimit-rusage (hostile independent review)

Lane `rev-w25-rlimit-rusage`, branched off
`origin/wave1/integration` at review-cut `d6297e9ad`
(the impl self-union `09c0a491f` -- parents `f5e418750`
integration / `94758becd` lane -- plus the integrator heal
`d6cb11ed9` that restored the spliced loader arm row, and
the earlier rev merge `d6297e9ad` of
`rev/w25-dns-resolve`).

Subject surfaces re-derived, never trusted:

- `tools/linux-guest/src/w25-rlimit-init.c` -- the
  fourteen-stage -nostdlib persona (611 lines).
- `tools/linux-guest/src/w25-rlimit-uart.h` -- the
  lane-local door (rlimit/rusage uapi layouts + `w25_sc6`
  six-arg door + syscall numbers).
- `tools/linux-guest/pack-w25-rlimit-initramfs.sh` -- the
  standalone newc cpio packer.
- `kernel/tests/r01a-host/src/r_w25_rlimit_rusage.rs` --
  the nine impl pins.
- `docs/tracku/W25_RLIMIT_RUSAGE.md`, the TRACK-U
  `| w25-rlimit-rusage |` row, and the census arms in
  `vmm_smoke/src/linux_leg.rs`.
- The carrier
  `kernel/logs/w25-rlimit-rusage/carrier-release.host-smp1-m768.log`
  (sha256
  `bebdad75c645da2dc8e6a9779545e6df3fa2c3871f19e8a85519df9db968f667`,
  104,225 lines, `iter1_terminal_marker=observed`,
  `marker_misses=0`, `exit_status=0`, zero `w25rl fail`
  marks, clean `[vmm_smoke] exiting; teardown via
  SYS_PROCESS_EXIT` tail).
- The `init/src/loader.rs:2804` stage_span mega-line and
  the `lib.rs` arm rows.

## Verdict: REVISE -- 1 critical / 0 major / 1 minor / 3 notes

The substantive claim is TRUE and pinned: real
`getrlimit`/`setrlimit`/`getrusage`/`wait4` enforcement
end-to-end from the guest -- the boot NOFILE pair
{1024,4096} read verbatim, the {8,8} tighten, the kernel's
own alloc_fd answering -EMFILE at exactly the sixth open
(opn=5 nth=6), the restore + fd release, a real 4 MiB RSS
press so ru_maxrss has a real peak (the disclosed
hiwater-only-on-new-faults kernel fact), a reaped child's
RUSAGE_CHILDREN fields, a CORE {0,0} write-then-read
round-trip, a dropped-privilege -EPERM, and a bad-resource
-EINVAL -- all over a -nostdlib static init riding the
frozen shared raw-syscall door plus a lane-local six-arg
`w25_sc6`. The census honestly recounts the emitted marks
and the carrier's negative space is clean.

One finding is critical but integrator-owned and healed at
merge per the lane ruling (the union stage_span band
under-provisions the shipped member by one slot -- the
F-W25FP-REV-1 class). One finding is a latent
emit-after-check violation in the persona (the spn counted
mark emits unconditionally with a literal `ok=1`). Three
are ledger/disclosure notes.

## Claim-by-claim re-derivation

### The mark chain is verbatim, ordered, and singleton

Every `w25rl <stage>` mark sits at its own carrier line,
in the claimed wire order, each emitted exactly once:

```
:32945  w25rl ini pid=1 ppid=0
:34223  w25rl grl rc=0 cur=1024 max=4096 ok=1
:35369  w25rl srl rc=0 cur=8 max=8 ok=1
:36558  w25rl emf rc=-24 opn=5 nth=6 ok=1
:37968  w25rl rst rc=0 cur=1024 max=4096 cls=5 ok=1
:44598  w25rl spn map=ok pg=1024 n=250000000 ok=1
:46449  w25rl rus rc=0 ut=25845006 st=9765861 mx=4096
        mn=1028 mj=0 ok=1
:49984  w25rl kid pid=374 ok=1
:51152  w25rl xit st=00000300 xst=3 ok=1
:52826  w25rl ruc rc=0 ut=9318360 st=0 mx=6148 mn=514
        mj=0 ok=1
:53972  w25rl cor rc=0 cur=0 max=0 ok=1
:55295  w25rl epm rc=-1 st=00000500 xst=5 ok=1
:56397  w25rl inv rc=-22 res=255 ok=1
:58754  w25rl all grl=1 srl=1 emf=1 rst=1 spn=1 rus=1
        kid=1 xit=1 ruc=1 cor=1 epm=1 inv=1 ok=1
:104217 w25rl done: ini=1 grl=1 srl=1 emf=1 rst=1 spn=1
        rus=1 kid=1 xit=1 ruc=1 cor=1 epm=1 inv=1 all=1
```

The three hush marks ride the uncounted `w25nz` prefix
(`printk-mute rc=1` :30310, `echo-off n/a` :31226 --
TCGETS failed on the console fallback, disclosed --
`mounts=0` :31997). The leg census prints exactly once at
teardown; zero `w25rl fail` marks; zero panic/Oops/BUG:/
vec=0xd.

### (a) The -EMFILE arithmetic is exact

srl pins RLIMIT_NOFILE {8,8}. init's own descriptors are
fds 0..2 (stdio/console); `hush()` opens two transients
(the printk-mute write and the ttyS0 TCGETS attempt) and
closes both -- verified in source, so the fd census at the
emf leg is exactly three held. The bound leaves five open
slots: the loop's opens land fds 3..7 (opn=5) and the
sixth call (nth=6) answers the kernel's alloc_fd refusal
-EMFILE (-24) verbatim -- `rc=-24 opn=5 nth=6` is the
re-derived truth, not a coincidence (the soft bound is the
fd ceiling and 3+5=8 hits it exactly).

### (b) The rusage fields are kernel-derived, not fabricated

`rusage_emit` prints the returned `w25_rusage` struct's own
fields verbatim (utime/stime composed to microseconds,
maxrss, minflt, majflt) and derives `ok` from
`rc==0 && (ut||st) && mx && mn`; a failed read rides
`w25rl fail <stage>`. The observed magnitudes track the
persona's own constants: rus `mx=4096`KB is exactly the
1024-page rss_press -- consistent with the disclosed
kernel behavior that ru_maxrss samples mm->hiwater_rss
only on NEW faults (the exec'd mappings alone answered
mx=0 on the first carrier pass, which the lane's honest
`fail rus` named); `mn=1028` = the 1024 press faults plus
~4. The child's ruc `mx=6148`KB matches ~4 MiB of
inherited COW pages plus its own 512-page press and stack;
`ut=9318360`us for a 150M-iteration spin vs the parent's
250M/25.8s is in proportion under TCG timing jitter.
`mj=0` on both: no major faults in a no-IO workload. No
field is a literal; all print whatever the kernel
returned.

### (c) RUSAGE_CHILDREN attributes the reaped child only

Source order proves it: the parent's `w25_wait4(c, &st,
0)` reap of usage_kid (the xit leg) precedes the
`w25_getrusage(W25_RUSAGE_CHILDREN)` read (the ruc leg),
which precedes the epm fork -- at the ruc read the only
reaped child is usage_kid, so the CHILDREN slot holds its
fields exactly. (The epm child's reap lands later and is
never attributed to ruc.)

### (d) -EPERM is the correct verdict for this raise

The epm child setuids to 65534 (CAP_SYS_RESOURCE dropped)
then issues setrlimit(RLIMIT_CORE, {1,1}) against the
inherited {0,0}. In kernel/sys.c do_prlimit the bound
order is `cur > max` -> -EINVAL first (not triggered:
1==1), then `new_max > old_max` requiring
CAP_SYS_RESOURCE -> -EPERM. The carrier's `rc=-1` is
-EPERM verbatim (EPERM=1), riding the pipe back (the
child's only channel post-setuid) and exiting 5 only on
an enforced refusal -- the parent's verdict gates on
`rc==8 && kid_rc<0 && exited && xst==5`. Not a clamp, not
-EINVAL: the observed value is the do_prlimit refusal
this kernel actually gives.

### (e) The cor {0,0} read-back is a real round-trip

setrlimit(RLIMIT_CORE, {0,0}) writes the slot; getrlimit
reads into a second, separate `w25_rlimit rl2` and the
mark gates on `rc==0 && rc2==0 && rl2.cur==0 &&
rl2.max==0` -- the asserted values came back from the
kernel, not from the request struct.

### (f) Emit-after-check audit: thirteen gated, one violation

Every counted mark except spn emits only inside its own
rc-gated success branch, each with a `w25rl fail <stage>`
sibling (grl/srl/emf/rst/rus/xit/ruc/cor/epm/inv) plus the
fork/pipe aborts (frk/fr2/pip) and park() on hard
failure. The `fail` token sits between the `w25rl` prefix
and the stage name, so a fail line can never satisfy the
census needles (`w25rl <stage> `) -- aliasing is
structurally impossible and the leg carries zero
fail-exclusion guards. The one violation is spn (F-2).

### (g) Unexercised surface -- named nowhere (F-4)

The proof covers getrlimit/setrlimit on RLIMIT_NOFILE at a
symmetric {8,8} bound (soft==hard cannot isolate the
soft-bound clause the claims name), getrusage on SELF and
CHILDREN, a CORE {0,0} round-trip, one priv-drop -EPERM,
one bad-resource -EINVAL. Unexercised and unenumerated:
prlimit64 (nr 302, the actual glibc door on modern
systems), RUSAGE_THREAD (-1) and RUSAGE_BOTH, the other
RLIMIT_* resources (STACK/AS/CPU/FSIZE/DATA/NPROC/
MSGQUEUE/NICE/RTPRIO/RTTIME/SIGPENDING/MEMLOCK/RSS), the
`cur > max is -EINVAL` bound-order clause the uart.h
"enforcement contract the persona rides" names (no leg
sends cur>max -- the doc claims the contract wholesale),
soft<hard asymmetry, RLIM_INFINITY, EMFILE inheritance
across fork, and wait4's own rusage out-param.

### (h) Both pin chains carry the rlimit entry; the union band is one slot short (F-1)

The healed lib.rs arm row (`"init/src/loader.rs" =>
5_260`) is complete and newest-first -- the rlimit prov
sits first, ahead of memfd-seal and dns-resolve. The
loader mega-line carries the `Re-aim (w25-rlimit-rusage,
FEATURED re-measure)` entry. But the numbers are the
LANE-tip measure recorded verbatim as union fact: this
review rebuilt the merged FEATURED union ELF
(`--features w22-virtio-console`, agent.ld-linked) and
re-measured by the kernel's own elf_load_pages
per-segment page-span: **117+14+11 = 142 PT_LOAD pages +
16 stack + DDENV = demand 159**, while the committed band
`base: 3888, limit: 4046` is 158 slots. The rlimit prov
entry claims "grew the union ELF's first PT_LOAD one page
(115 -> 116)" -- the identical delta the adjacent
w25-memfd-seal entry already recorded (the real rlimit
union delta is 116 -> 117) -- and "141 PT_LOAD pages
(116+14+11) = demand 158" with none of the "(lane measure
recorded verbatim ...; union supersession re-derived at
merge)" caveats sibling entries carry. Two later records
on the new tip repeat the same staged-measure class
against the same real demand 159: the corr-w25-posix-timer
entry ("140 PT_LOAD pages (115+14+11) = demand 157, band
3888..4045 HELD") and the integrator-union entry ("union
tip demand 158 (141 PT_LOAD) -> band 3888..4046 HELD").
The staging belt (`stage >= spec.stage_span.limit` at
loader.rs) refuses the 159th page -- as committed the
merge tip denies vmm_smoke staging. Integrator-owned;
healed at merge per the lane ruling (limit -> 4047 +
corrected prov + stray tail dropped, F-3 folded in).

### (i) The byte-identical pack claim reproduces

This review rebuilt the persona + initramfs on the merged
tree: init sha256
`31b8aa8352e40189d2f42fc0227c050e6ee58b5298308d28508ddc233cd58d3f`,
cpio sha256
`687df9cdf0d5b05b474de308514f978594dbcd58afa034007d21b991c84702e9`
-- both identical to the sidecar's recorded figures
(transcript in `kernel/logs/rev-w25-rlimit-rusage/
evidence-slices.log`).

### Merge scope, frozen door, and negative space

The lane side of `09c0a491f` carries zero
kernel/src/shared/libveridian bytes (the init/ touch is
the loader.rs stage_span surface only, as TRACK-U
claims). The frozen shared door `w25-proc-uart.h` tops at
`w25_sc5` and the lane commit never touched it; the
six-argument `w25_sc6` is lane-local in
`w25-rlimit-uart.h`. The impl pin file carries exactly
nine `#[test]`s (the TRACK-U row's "9 tests" is honest).
The carrier's negative space is clean: zero `w25rl fail`,
zero panic/Oops/BUG:/vec=0xd, singleton census, clean
SYS_PROCESS_EXIT tail.

## Findings

### F-W25RL-REV-1 (C, integrator-owned -- healed at merge)

The union stage_span band is under-provisioned for the
shipped member by one slot. The rlimit prov entry on the
loader mega-line records the lane-tip FEATURED measure
(141 PT_LOAD = 116+14+11, demand 158) verbatim as a union
"re-measured on this tree" fact; the real merged union
measures 142 PT_LOAD (117+14+11) = demand 159 against the
committed band's 158 slots -- the staging belt
(`stage >= spec.stage_span.limit`) denies the final
staged page, so the merge tip refuses vmm_smoke staging
for the shipped `--features w22-virtio-console` member.
The entry also claims the union's first LOAD grew "115 ->
116" -- the identical delta the adjacent w25-memfd-seal
entry already recorded (the real rlimit union delta is
116 -> 117) -- and carries no supersession caveat where
siblings carry "(lane measure recorded verbatim ...;
union supersession re-derived at merge)". Same class as
F-W25FP-REV-1 (critical there, under-provisioned by 4;
here by 1 -- the belt trips identically). Two later
staged-measure records on the new tip repeat the class:
corr-w25-posix-timer's own prov measured 140/157 on ITS
base and asserts "band 3888..4045 HELD", and the
integrator-union tail asserts "union tip demand 158 (141
PT_LOAD) -> band 3888..4046 HELD" -- neither holds
against the real union demand 159.
FIXED: `limit: 4047` (3888..4047 = 159 slots) plus the
rlimit prov rewritten to the real delta/demand, both
landed by the integrator heal on the merge tip.
Pin: `defect_C_w25rl_rev1_stage_span_band` -- asserts
`limit: 4047` and that the rlimit prov no longer records
demand 158 / delta "115 -> 116"; flips green with the
heal.

### F-W25RL-REV-2 (m) -- the spn counted mark violates emit-after-check

The spn stage emits its counted census mark
unconditionally: `w25rl spn map=<...> pg=<n> n=250000000
ok=1` prints `ok=1` as a format-string literal whatever
`rss_press` returned -- `map=` carries the verbatim rc
(`map=ok` only on success) but a failed mmap would still
emit a counted mark claiming `ok=1`. It is the only
counted stage with no `w25rl fail spn` path; the `all`
aggregate hardcodes ` spn=1` while every sibling field
derives from its `<stage>_ok`; and the `ok` AND-chain has
no spn term at all (no `spn_ok` variable exists). Latent
on the committed carrier -- the mmap succeeded and the
emitted mark was true -- but the lane doc and TRACK-U
row's emit-after-check contract ("every counted `w25rl
<stage>` mark emits ONLY after its own rc check") is
violated, and the spn census arm would count a fabricated
success.
FIXED: the counted mark gated on the mmap verdict with a
`w25rl fail spn` path, and the aggregate derives spn.
Pin: `defect_m_w25rl_rev2_spn_mark_unconditional`.

### F-W25RL-REV-3 (n, integrator-owned -- healed at merge)

The integrator heal `d6cb11ed9` restored the loader arm
row correctly (rlimit prov first, newest-first) but the
union splice's off-by-one residue survives: the
`init/src/pm_delegation.rs` arm row still carries a
duplicated `Re-aim (w25-rlimit-rusage): arm holds 5_260
...` prov tail -- a loader-arm provenance asserting a
recount the pm_delegation row never had.
FIXED: the foreign row carries no rlimit prov (dropped in
the same integrator heal).
Pin: `defect_n_w25rl_rev3_stray_prov_tail`.

### F-W25RL-REV-4 (n) -- the unexercised surface is named nowhere

See (g): prlimit64, RUSAGE_THREAD/RUSAGE_BOTH, the
remaining RLIMIT_* resources, the named-but-unexercised
`cur > max is -EINVAL` contract clause, soft<hard
asymmetry, RLIM_INFINITY, EMFILE across fork, wait4's
rusage out-param -- enumerated on no claims surface.
FIXED: the lane doc enumerates it verbatim.
Pin: `defect_n_w25rl_rev4_unexercised_surface`.

### F-W25RL-REV-5 (n) -- the sidecar's carrier line count is falsified by 2

The lane's own sidecar records `lines: 104,227` next to
the committed carrier's sha256, but the committed file is
104,225 lines (`wc -l`; the same record's own tail cites
`:104225 [vmm_smoke] exiting` as the final line). A
claims-surface miscount, same class as the dns rev's
TRACK-U pin-count nit.
FIXED: the sidecar records the true 104,225.
Pin: `defect_n_w25rl_rev5_sidecar_line_count`.

## Dispositions

F-1 and F-3 are integrator-owned record/bound heals on
the merge tip (the band re-aim `limit: 4046 -> 4047`, the
rlimit prov rewritten to the union's real 142/159, and the
stray prov tail dropped) -- both defect pins flip green
with the heal; no carrier re-run is required (the
committed carrier was produced at the lane tip where the
bound held, and every committed byte is honest). F-2 is a
persona fix (gate the spn counted mark on the mmap
verdict, add `w25rl fail spn`, derive `all`'s spn field) --
a corr-lane surface; the committed carrier stays honest
either way. F-4 is a doc enumeration paragraph; F-5 is a
one-token sidecar correction.

Re-derived independently in
`kernel/tests/r01a-host/src/r_rev_w25_rlimit_rusage.rs`:
fourteen green re-derivation pins + five `defect_*` pins
asserting the FIXED states (expected-red until the
heal/corr surfaces land). Evidence:
`kernel/logs/rev-w25-rlimit-rusage/`.

## Corrective addendum (corr-w25-rlimit-rusage)

Lane `corr-w25-rlimit-rusage`, branched off
`origin/wave1/integration` tip `10ef2adec` (the review's
own merge, carrying the integrator heal `9efdc3137`).
Closure:

| id | status | closure |
|---|---|---|
| F-W25RL-REV-1 | CLOSED | Integrator-owned, healed at `9efdc3137` before this lane's base: verified `limit: 4047` live on `init/src/loader.rs` and the rlimit prov entry recording the union's real 142 PT_LOAD (117+14+11) = demand 159 with the supersession caveat. Not touched. |
| F-W25RL-REV-2 | CLOSED | `tools/linux-guest/src/w25-rlimit-init.c`: the spn counted mark now emits only inside the mmap-verdict branch (`spn_ok = mb >= 0`) with the ok field derived, a `w25rl fail spn` path carrying the verbatim `map=` rc + `pg=` and parking on refusal, the `all` aggregate deriving `spn=` from `spn_ok`, and the `ok` AND-chain carrying the spn term. Happy-path wire bytes byte-identical (`w25rl spn map=ok pg=1024 n=250000000 ok=1` recomposes verbatim), so the committed carrier stays the runtime evidence. |
| F-W25RL-REV-3 | CLOSED | Integrator-owned, healed in the same `9efdc3137`: verified the `init/src/pm_delegation.rs` arm row carries no rlimit prov while the `init/src/loader.rs` row keeps its own. Not touched. |
| F-W25RL-REV-4 | CLOSED | `docs/tracku/W25_RLIMIT_RUSAGE.md` gains "Not exercised (the rlimit/rusage surface's negative space)" enumerating the unexercised surface verbatim: prlimit64 (nr 302), RUSAGE_THREAD/RUSAGE_BOTH, the other RLIMIT_* resources, the `cur > max is -EINVAL` bound-order clause, soft<hard asymmetry, RLIM_INFINITY, EMFILE across fork, and wait4's own rusage out-param. |
| F-W25RL-REV-5 | CLOSED | The lane sidecar `kernel/logs/solo-integration/w25-rlimit-rusage.cmd.txt` now records the carrier's true `lines: 104,225` (wc -l re-derived); the runner record `kernel/logs/w25-rlimit-rusage/carrier-release.host-smp1-m768.cmd.txt` -- the surface the defect pin anchors on -- carries the same true `lines: 104,225` appended verbatim. |

Defect pins:
`defect_C_w25rl_rev1_stage_span_band`,
`defect_m_w25rl_rev2_spn_mark_unconditional`,
`defect_n_w25rl_rev3_stray_prov_tail`,
`defect_n_w25rl_rev4_unexercised_surface`,
`defect_n_w25rl_rev5_sidecar_line_count` -- all five
assertions untouched; the three lane-side ones flip green
on their own re-derivations and the two integrator-owned
ones were already green at this lane's base.
