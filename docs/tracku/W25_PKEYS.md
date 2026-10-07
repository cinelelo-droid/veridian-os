# W25-PKEYS -- first memory-protection-keys surface
# end-to-end in the guest: pkey_mprotect(2) nr 329,
# pkey_alloc(2) nr 330, pkey_free(2) nr 331 measured as
# the object for the first time -- every live verdict
# host-probed on 6.8.0-1061-aws under `sudo -n unshare
# --fork --pid --mount-proc -Urn` BEFORE the guest run;
# the guest's Alpine 6.6.14-0-virt bzImage carries no
# CONFIG_X86_INTEL_MEMORY_PROTECTION_KEYS, so all three
# slots sit at sys_ni_syscall and the wire is the first
# measured pkey refusal-taxonomy surface: 33 stages,
# every rc=-38, the forked child's inheritance probe the
# same, and the 29/7/15/1 call ledger exactly as derived.

This lane lands the first **memory-protection-keys
surface as the measured object** in the guest:
pkey_mprotect (syscall nr 329), pkey_alloc (nr 330),
and pkey_free (nr 331) were never called anywhere in
the corpus -- grep-verified zero hits for
`pkey_alloc`/`pkey_mprotect`/`pkey_free`/`MPK`/`PKU`
across tools/linux-guest/src, vmm_smoke/src, and
kernel/tests/r01a-host/src. The mprotect/madvise/
mremap lanes measure disjoint surfaces: none of them
touch the per-mm protection-key layer these three
doors implement.

The persona is the w25-family shape: one static
`-nostdlib` binary packed as a standalone initramfs
(no busybox), the whole-line COM1 emits built by the
shared `w25-proc-uart.h` helpers via the `w25-pt-uart.h`
mid-layer plus this lane's `w25-pkeys-uart.h` door
header (the three sysc numbers 329/330/331; the
rights literals PKEY_DISABLE_ACCESS 0x1 /
PKEY_DISABLE_WRITE 0x2 / PKEY_ACCESS_MASK 0x3; the
grows literals PROT_GROWSDOWN 0x01000000 /
PROT_GROWSUP 0x02000000; the errno magnitudes
ENOMEM 12 / EINVAL 22 / ENOSPC 28 / ENOSYS 38; the
`w25pk_pkey_mprotect`/`w25pk_pkey_alloc`/
`w25pk_pkey_free` door wrappers over
w25_sc4/w25_sc2/w25_sc1; the signed i64 printer).
The measured chain, in wire order:

- `ini` identity (pid=1, ppid=0);
- `gpd` pkey_alloc(0,0) -- the DETECTOR that arms
  `w25pk_fam` (1 live / 2 ein / 3 eno) every later
  verdict forks on;
- the alloc refusal family: `afl` bad flag bit,
  `aiv` bad init-val (outside the ACCESS mask),
  `alm` the limited-access-bits polarity, `afx` the
  all-ones flags (-1) refusal, `aw1`/`aw2`/`aw3` the
  DISABLE_ACCESS/DISABLE_WRITE/both round-trips,
  `axh` the 17-deep exhaustion frontier (16 pkeys
  minus the reserved key0: the 17th always fails),
  `af1` the alloc(0,0)+free round-trip;
- the pkey_mprotect family: `mpn` pkey -1 (the
  ordinary mprotect path -- real flip), `mp0` the
  implicit-alloc readout (mprotect against a pkey
  value the kernel may auto-assign, ordering-
  dependent -- the probe's live verdict), `mpa` the
  real-key alloc+mprotect round-trip, `mpu` the
  unaligned-start edge (buf+123), `mpz` len 0,
  `mpg` GROWSDOWN|GROWSUP both set (precedence: the
  grows check beats the pkey gate), `mpb` reserved
  pkey bits (the pkey gate beats the no-vma
  -ENOMEM), `mpv` the pkey -1 passthrough
  (unmapped -> -ENOMEM, the -1 slot inherits legacy
  mprotect semantics), `mpo`/`mpw`/`mpi` the
  wrap-at--1 / wrap-at-key7 / pkey-16 edges, `mpq`
  pkey -2, `mpr` the real protections flip
  (grows-free, aligned, mapped -- the -ENOSYS/
  on-PKRU wire);
- the free taxonomy: `fr0` frees the RESERVED
  default key0 (probed: legal on live -- returns 0),
  `frd` alloc-after-free (live kd >= 0 -- the freed
  slot is recyclable, probe-forced correction over
  the kd >= 1 sketch), `f16` out-of-range pkey,
  `f9n` negative pkey, `fun` never-allocated pkey,
  `mpf` mprotect against a freed pkey;
- `inh` fork inheritance: the child frees the armed
  key and allocs one of its own, reporting both
  verdicts over a pipe (c1=/c2= fields, ch=1; on ein
  the map is NOT inherited -- arch_dup_pkeys
  early-returns without OSPKE, so the child's own
  first valid alloc is -EINVAL);
- `cnt` the per-door call ledger (al/fr/mp/ch) and
  `all` the aggregate presence-list.

Every counted `w25pk <stage>` mark emits only after
its own rc check (rc carried verbatim, `ok=` flags
the verdict); aborts `w25pk fail <stage>` keep
`fail` between prefix and stage so it can never
alias a stage name; `w25xz` hush preamble lines are
uncounted; single COM1 writer (the child writes two
longs to a pipe + exit).

## The three-family verdict fork

The host probe on the real 6.8.0-1061-aws kernel
measured the live family for every door before the
guest ran (kernel/logs/w25-pkeys/host-probe.log):
pkey_alloc returns real indices 1..15 then -ENOSPC
at the 17-deep boundary; pkey_free(0) legally frees
the RESERVED default key0 (probe-forced correction:
`frd`'s live expectation is kd >= 0, since the freed
slot is recyclable); `mp0`'s implicit-alloc verdict
is ordering-dependent across that free.

The middle family is the ein derivation kept in the
persona header: a pkeys-configured kernel running
under the VMM's flat CPUID (OSPKE/PKU unadvertised)
answers pkey_alloc with the map-bit0 burn -- the
first call gets -EINVAL, every later call -ENOSPC,
and the frees -EINVAL (the ein family the `gpd`
detector also covers).

The guest carries none of it: the Alpine
6.6.14-0-virt bzImage is built without
CONFIG_X86_INTEL_MEMORY_PROTECTION_KEYS (no
ikconfig, no config strings in the binary), so all
three slots sit at `sys_ni_syscall` and EVERY door
answers -ENOSYS. The persona forks on `gpd`'s
verdict: `w25pk_fam` arms to 3 on rc=-38 and every
later stage branches `w25pk_want(live, ein)` --
which returns -ENOSYS for fam 3 -- so the same
binary measures whichever family the guest kernel
answers, honestly. The carrier wire records the
guest's answer: all 33 stages rc=-38 ok=1, `inh`
child c1=-38 c2=-38 ch=1, `cnt` al=29 fr=7 mp=15
ch=1 -- the counters prove exactly which stages
still reach each door before the fork short-
circuits (29 allocs, 7 frees, 15 mprotects).

## The census machinery (compact form)

The leg-side census is the compact variant this lane
needed under the radix-12 fence: a packed stage-name
blob (`W25PK_STAGES`, 33 three-char names in wire
order) + one `static W25PK_CTRS: [AtomicU64; 37]`
fn-scope counter array (the corr-w25-bpf convention
-- never `let mut` locals on the pop_avail faulting
chain) + a shared prefix-scan arm in BOTH the
THR-line site and the tail-flush mirror
(`line.find("w25pk ")` then `rest.starts_with(name)
&& next == ' '`) + the generic `w25qc_dec_field`
reused for the cnt ledger's four fields
(al/fr/mp/ch -> counters 33..36) + a loop-driven
`w25pk done` print emitting the same ` name=count`
field shape every prior lane's print produced,
strictly after w25mp's census tail. The
uncounted/alias discipline is preserved by
construction: `w25pk fail <s>` carries `fail `
between the prefix and the stage name so no stage
arm can match it; `w25xz` lines carry no `w25pk `
prefix.

Why compact: the armed tail band is 3888..4096 --
exactly the radix-12 store fence (the span itself
is integrator-frozen; corr-w25-pkeys heals the
demand side only). A per-stage literal-arm
census costs ~3 PT_LOAD pages; the blob+array form
measured 188 PT_LOAD pages on the lane tip but the
union graft grew the merged-tip ELF to 190 PT_LOAD
(161+17+12), demand 209 -- one page over the armed
band (F-W25PK-REV-1). The corrective leg re-aimed
the GpaMap committed-GPA census table in
linux_leg.rs 256->240 recs (the carrier's own
`w4 gmem recs=133 dropped=0` line measures 133 live
records; the dropped-overflow accounting is kept),
shrinking merged LOAD3 0xb128 -> 0xaf28, so the
healed tree re-measures 189 PT_LOAD (161+17+11),
demand 208 -- one slot of headroom inside the
fence. The loader.rs mega-line clause records the
merged-tip truth (sha256 adca03b4..) and the healed
measure (sha256 7bc1571e..) verbatim.

## Evidence

- `kernel/logs/w25-pkeys/host-probe.log` -- the
  pre-run verdict record on 6.8.0-1061-aws (every
  door, both probe-forced corrections, and the
  guest-kernel eno derivation).
- `kernel/logs/w25-pkeys/dry-run.out` +
  `dry-run.strace` -- the host-side persona dry run
  exercising the live family end to end (33/33
  ok=1) under `sudo -n unshare --fork --pid
  --mount-proc -Urn`, strace-verified 74 pkey
  syscalls (30 alloc + 29 free + 15 mprotect +
  the inh child's two raw door calls at init.c
  :708-709, which bypass the w25pk_* tallies),
  ledger
  al=29 fr=28 mp=15 ch=1.
- `kernel/logs/w25-pkeys/carrier-release.host-smp1-m768.log`
  -- the guest wire: all 33 marks rc=-38 ok=1,
  census echo `w25pk done:` strictly after
  `w25mp done:`; 112,540 lines; the `.cmd.txt`
  records terminal_marker=observed, marker_misses=0,
  exit_status=0 (timeout 600s).
- Host pins `kernel/tests/r01a-host/src/r_w25_pkeys.rs`
  -- machinery (blob + array + shared arm x2 +
  generic dec_field + done-print order), persona
  wiring (nrs + 33 stages + 3-family fork + emit
  discipline + ledger + pack), probe verdicts,
  carrier mark/census recount, stage_span held-band
  proof, bookkeeping, US-ASCII.
- Sidecar `kernel/logs/solo-integration/w25-pkeys.cmd.txt`
  -- verbatim gate tails.
- TRACK-U-NATIVE-USERLAND.md END row `| w25-pkeys |`.

Scope: persona + uart header + pack script + leg
census arms + loader clause + pins + lib.rs x4 +
gitignore + doc + sidecar + evidence. ZERO
kernel/src/shared/libveridian/pm committed bytes;
the only init/src byte line touched is the
loader.rs stage_span mega-line graft.
