# W25-MAP-SHADOW-STACK -- first map_shadow_stack(2) surface (nr 453)

Lane `feat/w25-map-shadow-stack` off `origin/wave1/integration`
tip `460aa7232` (the corr/w25-process-mrelease merge). The FIRST
dedicated map_shadow_stack(2) surface as the measured object in
the guest: x86_64 nr 453, added in kernel 6.6 for the x86 CET
user shadow stack.

Virginity: zero call-sites of `map_shadow_stack` /
`shadow_stack` / `SHSTK` / `WRSS` / `INCSSP` in
tools/linux-guest/src + vmm_smoke/src +
kernel/tests/r01a-host/src (the "453" hits in linux_leg.rs are
the w18 syscall-table admit bound `nr > 453`, not this door).
Guest bzImage (Alpine 6.6.14-0-virt) carries
`__x64_sys_map_shadow_stack` in kallsyms (decompressed
33,856,000 B vmlinux, gzip payload at offset 16057). KERNEL
CONFIG DELTA = NONE.

## Dispatch divergences (recorded verbatim)

1. The dispatch's claimed token magic -- "last 8 bytes =
   0x55000...001 magic at size-8" -- does NOT match host truth.
   The measured restore token is `(base + size) | 1` written at
   `base + size - 8`, where `size` is the RAW size argument
   (the create_rstor_token write; `token_offset` is the raw
   arg, so an 8-aligned non-page size like 4104 parks the
   token mid-map at base+4096, not at the page-aligned tail).
   The persona measures the real form.
2. The dispatch's mark prefix `w25ss` is TAKEN by the
   w25-sysvshm lane's live census (`w25ss`/`w25sc` marks and
   W25SS_* statics). The wire rides `w25hs` throughout:
   persona marks, census arms, done print, pin assertions.

## Host truth (6.8.0-1061-aws, user_shstk in cpuinfo)

Full log: `kernel/logs/w25-map-shadow-stack/host-probe.log`
(probes in /tmp/probebox_3908, strace verbatim there). Contract
against kernel 6.8 `mm/mmap.c` + `arch/x86/kernel/shstk.c`:

| door | verdict |
| --- | --- |
| flags & ~0x1 (0x2 / -1 / 0xff) | -EINVAL |
| flags=1 size=0..7 | -ENOSPC (set_tok && size<8 veto) |
| flags=0 size=0 | -EINVAL |
| size not 8-aligned (9, 4097) | -EINVAL |
| addr != 0 && addr < 4G | -ERANGE (MAP_ABOVE4G floor) |
| addr = 4G (page-aligned) | honored verbatim |
| addr unaligned | -EINVAL (before collision scan) |
| addr colliding an existing map | -EEXIST |
| size huge (1<<40) | -ENOMEM |
| flags=1 token | `(base+size)|1` at `base+size-8` |
| flags=0 | map succeeds, tail word zeroed, no token |
| plain store into the map | SIGSEGV |
| mprotect(PROT_WRITE) then store | rc=0, still SIGSEGV |
| fork child reads token | identical (shared anon map) |
| munmap | 0 |

`arch_prctl(ARCH_SHSTK_ENABLE=0x4001, 1)` answers -EINVAL on
this host (the door exists; enablement is not user-reachable).

## Persona /init (tools/linux-guest/src/w25-map-shadow-stack-init.c)

Single-process -nostdlib static /init plus forked children for
the store-fault legs (children never write COM1 -- wait4 exit
status carries the verdict). Lane-local door
`w25-map-shadow-stack-uart.h` over frozen `w25-proc-uart.h`;
pack `tools/linux-guest/pack-w25-map-shadow-stack-initramfs.sh`
standalone newc cpio mode 100755.

Stages (20 counted `w25hs <stage>` marks): `ini` identity ->
`dck` flags=1 size=4096 addr=0 door check, arms `w25hs_eno` on a
negative rc -> `flg` flags=0x2/-1/0xff refusal -> `sz0`
(size=0: -ENOSPC with token / -EINVAL without) -> `sz7`
(-ENOSPC) -> `na8` (4097 -> -EINVAL) -> `alm` (4104: mid-map
token at base+4096) -> `nt0` (flags=0, zero tail) -> `tok`
(dck token == (m+4096)|1) -> `hg1` (1<<40 -> -ENOMEM) ->
`ar4` (addr<4G -> -ERANGE) -> `ag4` (addr==4G honored) ->
`ahu` (unaligned -> -EINVAL) -> `cl4` (collision -> -EEXIST) ->
`wrf` (child store -> SIGSEGV) -> `mpw` (mprotect W rc=0,
child store still SIGSEGV) -> `unm` (munmap 0) -> `frk`
(child re-reads parent token) -> `cnt` ledger (ss/mp/mm/ch) ->
`all` presence aggregate. Under eno every nr-453 call answers
the same refusal and the map-dependent legs record `sk=eno`
honestly.

Emit discipline: every counted mark emits only after its own
rc check; `w25hs fail <s>` parks with `fail` between prefix
and stage; `w25xz` hush uncounted; single COM1 writer.

## Census graft (vmm_smoke/src/linux_leg.rs)

Compact form (the w25-mempolicy/restart-syscall convention):
`W25HS_CTRS: [AtomicU64; 24]` fn-scoped + `W25HS_STAGES_B:
[u8; 79]` by-value blob pinned to `.data` (NOT .rodata) +
`#[inline(never)] w25hs_arm` prefix-scan reusing the healed
`w25_scan_str` helper + `w25qc_dec_field` for the cnt ledger
(`ss=`/`mp=`/`mm=`/`ch=` tail fields) + `w25_echo_str` /
`w25_tail` done print strictly after `w25rs done:`.

## Evidence

- `kernel/logs/w25-map-shadow-stack/host-probe.log`
- `kernel/logs/w25-map-shadow-stack/dry-run.out` + `.strace`
  (host-side persona run under `sudo -n unshare -Urn
  --fork --pid --mount-proc`; emit via the documented dry
  patch dup2(1,300) + w25_write(300,s,n) -- COM1-raw/ioperm is
  -EPERM on host; disclosed in the sidecar)
- `kernel/logs/w25-map-shadow-stack/carrier-release.
  host-smp1-m768.log` (vmm_smoke KVM carrier, --cpu host
  --smp 1 --memory 768 --release, guest uname 6.6.14-0-virt)
- `kernel/logs/w25-map-shadow-stack/paired-suite-*.log` +
  comm files
- `kernel/logs/solo-integration/w25-map-shadow-stack.cmd.txt`
  (verbatim gate tails + carrier invocation + disclosures)

## Ledger vs strace

The `cnt` mark's ss=/mp=/mm=/ch= tallies equal the independent
`strace -f` door count door-for-door (map_shadow_stack x15,
mprotect x1, munmap x1, clone/fork children x3 on the live
wire) -- verbatim in the sidecar.

## Fence

FEATURED union re-measure on the merged tree (agent.ld-linked,
w22-virtio-console): recorded verbatim in host-probe.log's
fence ledger and grafted LAST chronologically on the
`limit: 4096` mega-line in init/src/loader.rs.
