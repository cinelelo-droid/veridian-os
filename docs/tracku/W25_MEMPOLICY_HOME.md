# W25-MEMPOLICY-HOME -- first set_mempolicy_home_node(2)
# surface end-to-end in the guest: x86_64 nr 450 (landed
# 6.0) measured as the object for the first time -- every
# verdict host-probed on 6.8.0-1061-aws under `sudo -n
# unshare --fork --pid --mount-proc -Urn` BEFORE the guest
# run; the guest's committed Alpine 6.6.14-0-virt payload
# carries no CONFIG_NUMA (nr 450 is a WEAK -ENOSYS stub in
# kallsyms), so the whole family answers -38 and the wire is
# the first measured home-node refusal-taxonomy surface: 37
# marks, every door call counted in the cnt ledger
# (hn=32 mb=11 mm=10 gp=1 sp=2 matching the strace-verified
# host tallies).

This lane lands the first **set_mempolicy_home_node surface
as the measured object** in the guest: nr 450 was never
called anywhere in the corpus -- integrator grep-verified
zero hits for `set_mempolicy_home_node` across
tools/linux-guest/src, vmm_smoke/src, and
kernel/tests/r01a-host/src (the w25-mempolicy lane's policy
doors -- mbind/set_mempolicy/get_mempolicy nrs 237/238/239 --
ride as staging doors only; nr 450 re-points a bound or
preferred-many vma's home node and never touches the policy
mode itself).

The persona is the w25-family shape: one static `-nostdlib`
binary packed as a standalone initramfs (no busybox), the
whole-line COM1 emits built by the shared `w25-proc-uart.h`
helpers plus this lane's `w25-mempolicy-home-uart.h` door
header (the four syscall numbers; MPOL mode literals; the
get_mempolicy F_NODE|F_ADDR readback flags; MAX_NUMNODES
1024; the errno magnitudes ENOENT 2 / EINVAL 22 / ENOSYS 38 /
EOPNOTSUPP 95; the `w25hn_mbind`/`w25hn_set_mempolicy`/
`w25hn_get_mempolicy`/`w25hn_home_node` door wrappers over
w25_sc3/w25_sc4/w25_sc5/w25_sc6; the signed i64 printer).
The measured chain, in wire order:

- `ini` identity (pid=1, ppid=0);
- `gpd` -- the family detector: set_mempolicy_home_node over
  an arbitrary aligned address with len 0 (rc 0 live: the
  start/flags/node checks pass and end==start short-circuits
  BEFORE the vma walk; rc -38 arms `w25hn_eno`);
- `arm` -- mbind the 16KiB lane region MPOL_BIND{node0};
- `hn0`/`hnr` -- the nominal door (re-point the bound
  region's home node at 0) and its idempotent repeat;
- the flags battery: `fl1`/`fl2`/`flh` flags 1/2/0x80000000
  all -EINVAL (flags is a reserved word);
- the node battery: `nd1` node 1 (in-range but offline),
  `n99` node 99, `nmx` node MAX_NUMNODES(1024), `nbg` node
  0x100000 -- ALL -EINVAL (the !node_online leg maps EINVAL;
  ENODEV never appears on this kernel -- measured, contra
  the sketch's ENODEV guess);
- the len battery: `lz0` len 0 no-op, `lz1` len 1
  (PAGE_ALIGNs up and still lands), `lwf`/`lov` end-wrap
  lens -EINVAL (NOT -ENOMEM on 6.8);
- `ual` unaligned start -EINVAL;
- the ENOENT family (the probe's correction over the
  sketch's EFAULT guess): `unm` fully unmapped range,
  `nop` never-policy'd vma, `dfl` mbind'd back to
  MPOL_DEFAULT (the stored policy clears);
- the EOPNOTSUPP family: `loc` MPOL_LOCAL, `ilv`
  MPOL_INTERLEAVE{node0}, `prf` MPOL_PREFERRED{node0} --
  only BIND and PREFERRED_MANY steer;
- `pmy` MPOL_PREFERRED_MANY{node0} lands, `pmyr`
  get_mempolicy F_NODE|F_ADDR reads the home node back (0
  on the single node -- the only legal aim);
- the hole-skip geometry (the walk iterates only existing
  vmas): `hol` interior munmap hole between two bound vmas
  -> 0, `prt` bound vma + unmapped tail -> 0, `led` leading
  unmapped page -> 0;
- `mix` a BIND vma + LOCAL vma in one range -> -EOPNOTSUPP
  (the LOCAL leg trips the walk's break);
- `prc` process-scope BIND + a fresh default vma -> -ENOENT
  (the process policy never attaches to a vma) -- the
  ENOENT family's fourth verdict, seated here in true wire
  order strictly after `mix`;
- the stacked-refusal ordering marks `ord` (unaligned +
  flags + bad node), `ofl` (len 0 + flags), `ond` (len 0 +
  bad node), `onu` (bad node + unmapped) -- all -EINVAL;
- `nul` start 0 -> -ENOENT (NULL page unmapped);
- `cnt` ledger `hn=<nr450> mb=<mbind> mm=<mmap> gp=<get_>
  sp=<set_>` -> `all` presence-list aggregate.

Host-probe-first: every verdict above was measured on the
real host kernel BEFORE the guest run (kernel/logs/
w25-mempolicy-home/host-probe.log). The check order the
digest pins (6.8 mm/mempolicy.c): unaligned start ->
-EINVAL; flags != 0 -> -EINVAL; home_node >= MAX_NUMNODES
|| !node_online -> -EINVAL; len wraps or equals zero ->
-EINVAL / no-op 0; the vma walk iterates EXISTING vmas only
with err init -ENOENT (unmapped/no-policy -> -ENOENT,
non-{BIND,PREFERRED_MANY} -> -EOPNOTSUPP, gaps skipped).

The ENOSYS fork: `gpd` measures the family once; every
later stage's expectation reads `w25hn_xget(live)` =
`eno ? -38 : live`, so the wire is the honest measured
truth on either kernel. Staging doors run unconditionally;
their rcs ride the s= fields on the wire for audit.

Census graft (compact, radix-12 fence discipline):
fn-scoped `static W25HN_CTRS: [AtomicU8; 42]` (37 stage
slots + 5 ledger fields; biggest field hn=32 < 256) +
`W25HN_STAGES_B: [u8; 148]` packed stage-name blob under
`.data` + ONE `w25hn_arm` prefix-scan bare-called at both
uart sites after `w25pw_arm` + the generic
`w25qc_dec_field` ledger decode + a loop-driven
`w25hn done:` print strictly after `w25pw done:`.
FEATURED union ELF re-measure on this lane's healed tip
(the post-F-BOOT-1 580f72c15 union; verbatim RUSTFLAGS
recipe, readelf per-segment ceil page-span + 18 stack +
DDENV): BASELINE 193 PT_LOAD (163+18+12) sha256
1da3267b.. -> GRAFTED 194 PT_LOAD (164+18+12) sha256
1db528ca.. -- DELTA +1 page (LOAD1 chain push
0xa3000->0xa4000: the w25pw union's thinned tail slack
stops absorbing the arm fn + call sites + done print;
LOAD2 +32B rodata, LOAD3 +192B data/bss, both in-page);
demand 212 -> 213 inside the frozen 3840..4096 = 256-slot
band (+43 headroom); the armed `limit: 4096` literal is
untouched. The pre-heal measure taken when this lane sat
on the w25-faccessat2 union is superseded provenance only
-- recorded verbatim under "Prior measures (superseded on
rebase)" in kernel/logs/w25-mempolicy-home/elf-measure.txt,
never the landed tip's figure.

CARRIER GATE: LANDED post-heal. The pre-heal tip's
F-BOOT-1 panic denied the first attempt (recorded verbatim
in host-probe.log; no denial log committed). After
fix/w25-boot-deposit landed the relocatable deposit
@03fc8a1f0, the lane rebased onto 580f72c15 and the
carrier ran clean: kernel/logs/w25-mempolicy-home/
carrier-release.host-smp1-m768.log (116,924 lines, sha256
143d0a4e038ddcced4ae4aaa0e03404d468b5e66a64b088fb3a4542454bbc39d)
carries all 37 `w25hn` marks singleton ok=1, the cnt
ledger hn=32 mb=11 mm=10 gp=1 sp=2 == the dry-run strace
tally, `w25hn all` ok=1, and `w25hn done:` :116916
strictly after `w25pw done:` :116915; clean
SYS_PROCESS_EXIT teardown on Alpine 6.6.14-0-virt. The
family rides the !CONFIG_NUMA -ENOSYS stub (staging rc -38
printed in s= fields; the host-probe kernel-NUMA persona
remains the reference for 5.13+ semantics).
