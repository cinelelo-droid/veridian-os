# W25-MEMPOLICY -- first NUMA memory-policy surface
# end-to-end in the guest: mbind(2) nr 237, set_mempolicy(2)
# nr 238, get_mempolicy(2) nr 239 measured as the object for
# the first time -- every verdict host-probed on
# 6.8.0-1061-aws under `sudo -n unshare -Urn` BEFORE the
# guest run; the guest's committed Alpine
# 6.6.14-0-virt payload carries no CONFIG_NUMA, so the
# whole family answers the -ENOSYS
# refusal and the wire is the first measured mempolicy
# refusal-taxonomy surface: 43 stages, every rc=-38, the
# forked child's inheritance probe the same, and the 22/23/
# 15/1 call ledger matching the strace-verified host counts
# door-for-door.

This lane lands the first **NUMA memory-policy surface as
the measured object** in the guest: mbind (syscall nr 237),
set_mempolicy (nr 238), and get_mempolicy (nr 239) were
never called anywhere in the corpus -- grep-verified zero
hits for `mempolicy`/`mbind`/`MPOL_` across
tools/linux-guest/src, vmm_smoke/src, and
kernel/tests/r01a-host/src. The mincore/madvise/mremap
lanes measure disjoint surfaces: none of them touch the
policy layer these three doors implement.

The persona is the w25-family shape: one static `-nostdlib`
binary packed as a standalone initramfs (no busybox), the
whole-line COM1 emits built by the shared `w25-proc-uart.h`
helpers plus this lane's `w25-mempolicy-uart.h` door header
(the three sysc numbers; the mode literals MPOL_DEFAULT 0 /
MPOL_PREFERRED 1 / MPOL_BIND 2 / MPOL_INTERLEAVE 3 /
MPOL_LOCAL 4 / MPOL_PREFERRED_MANY 5; the get-mode flags
MPOL_F_NODE 1 / MPOL_F_ADDR 2 / MPOL_F_MEMS_ALLOWED 4; the
process-scope mode flags MPOL_F_NUMA_BALANCING 1<<13 /
MPOL_F_RELATIVE_NODES 1<<14 / MPOL_F_STATIC_NODES 1<<15;
the mbind flags MPOL_MF_STRICT 1 / MPOL_MF_MOVE 2 /
MPOL_MF_MOVE_ALL 4; the errno magnitudes EPERM 1 /
ENOMEM 12 / EFAULT 14 / EINVAL 22 / ENOSYS 38; the
`w25mp_mbind`/`w25mp_set_mempolicy`/`w25mp_get_mempolicy`
door wrappers over w25_sc3/w25_sc5/w25_sc6; the signed i64
printer). The measured chain, in wire order:

- `ini` identity (pid=1, ppid=0);
- the get_mempolicy readout family: `gpd`
  get_mempolicy(NULL,mask,128,0,MPOL_F_MEMS_ALLOWED) --
  the DETECTOR that arms `w25mp_eno` every later verdict
  forks on; `gdf` default readout (pol + mask); `gdn`
  F_NODE without F_ADDR (-EINVAL edge); `gpa` F_ADDR over
  the mapped lane buffer; `gpn` F_NODE|F_ADDR node id;
  `gpu` F_ADDR over unmapped space (-EFAULT); `eai` the
  F_ADDR|F_MEMS_ALLOWED invalid-combo edge; `gpx`
  over-bound maxnode (1<<40, -EINVAL); `gpe` a faulting
  nodemask pointer (-EFAULT); `gnz` MEMS_ALLOWED at
  maxnode=1 -- the zero-bit window (mask canary
  survives);
- the set_mempolicy family: `smp` MPOL_DEFAULT reset,
  `sml` MPOL_LOCAL (pol 4 read-back), `smb` MPOL_BIND over
  a {node0} mask (pol 2 + mask read-back), `spi`
  MPOL_PREFERRED{node0} (pol 1 read-back), `sil`
  MPOL_INTERLEAVE{node0} (pol 3 read-back), `sbl` BIND
  over a NULL mask (the empty-mask refusal), `sdm`
  DEFAULT with a set mask bit, `lcm` LOCAL with a set
  mask bit, `ile` INTERLEAVE over the empty mask window;
- the refusal taxonomy: `smn` mode=5 MPOL_PREFERRED_MANY
  (the probe's live read-back -- legal since 5.15), `emn`
  mode=6 (>= MPOL_MAX), `ems` mode|STATIC_NODES live flag,
  `emh` mode|bit16 reserved-mode flag, `ebm` mask{node1}
  beyond node_states[N_MEMORY], `emx` oversized maxnode,
  `emz` BIND{node0} at maxnode=1 -- the zero-bit window
  refuses -EINVAL, `efu` EFAULT mask pointer;
- the mbind family over an mmap'd lane range: `mbd`
  MPOL_BIND+read-back, `mbp` MPOL_PREFERRED+read-back,
  `mbl` MPOL_LOCAL+read-back, `mb0` MPOL_DEFAULT clears
  the vma policy, `mny` MPOL_PREFERRED_MANY{node0}
  (pol 5 read-back), `ml0` len-0 no-op, `eba` unaligned
  addr, `mbs` MF_STRICT over an unmapped range (-EFAULT),
  `mem` mode 6 (>= MPOL_MAX), `mfl` kernel-internal flag
  bit 8 (1<<8), `mmv` MF_MOVE|MF_STRICT over the lane's
  own pages, `mef` nodemask-pointer fault (-EFAULT);
- `inh` fork inheritance: the child reads back the
  process-scope and VMA-scope policy bindings and reports
  both verdicts over a pipe (cp=/cv= fields, ch=1);
- `cnt` the per-door call ledger (mp/sp/mb/ch) and `all`
  the aggregate presence-list.

Every counted `w25mp <stage>` mark emits only after its
own rc check (rc carried verbatim, `ok=` flags the
verdict); aborts `w25mp fail <stage>` keep `fail` between
prefix and stage so it can never alias a stage name;
`w25xz` hush preamble lines are uncounted; single COM1
writer (the child writes two longs to a pipe + exit).

## The verdict fork

The host probe on the real 6.8.0-1061-aws kernel measured
the live family for every door before the guest ran
(kernel/logs/w25-mempolicy/host-probe.log): MEMS_ALLOWED
answers the full-node mask, the read-backs return
pol/mode fields, the refusal edges land EINVAL/EFAULT/
EPERM as recorded, and two probe-forced corrections over
the sketch -- mode 5 (MPOL_PREFERRED_MANY) is LEGAL since
5.15 (the draft `emn` boundary moved from >=5 to >=6),
and mode bit 15 is MPOL_F_STATIC_NODES (a live flag, not
reserved) so the bad-flag edge moved to bit 16.

The guest carries none of it: the committed Alpine
6.6.14-0-virt payload is built without CONFIG_NUMA -- the
get_mempolicy gate sits at the nr boundary
(kallsyms-verified) and EVERY door answers -ENOSYS. The persona forks on `gpd`'s
verdict: `w25mp_eno` arms on rc=-38 and every later stage
branches `w25mp_xget(live)` so the same binary measures
either family honestly. The carrier wire records the
guest's answer: all 43 stages rc=-38 ok=1, `inh` child
cp=-38 cv=-38 ch=1, `cnt` mp=22 sp=23 mb=15 ch=1 --
the syscall-family refusal surface measured exactly as
the probe predicted.

## The census machinery (compact form)

The leg-side census is the compact variant this lane
needed under the radix-12 fence: a packed stage-name blob
(`W25MP_STAGES`, 43 three-char names in wire order) + one
`static W25MP_CTRS: [AtomicU64; 47]` fn-scope counter
array (the corr-w25-bpf convention -- never `let mut`
locals on the pop_avail faulting chain) + a shared
prefix-scan arm in BOTH the THR-line site and the
tail-flush mirror (`line.find("w25mp ")` then
`rest.starts_with(name) && next == ' '`) + the generic
`w25qc_dec_field` reused for the cnt ledger's four fields
(mp/sp/mb/ch -> counters 43..46) + a loop-driven
`w25mp done` print emitting the same ` name=count` field
shape every prior lane's print produced, strictly after
w25qc's `bref=` tail. The uncounted/alias discipline is
preserved by construction: `w25mp fail <s>` carries
`fail ` between the prefix and the stage name so no stage
arm can match it; `w25xz` lines carry no `w25mp ` prefix.

Why compact: the armed tail band is 3888..4096 -- exactly
the radix-12 store fence, zero headroom after the
integrator's 18-stack/4096-limit re-aim (the ambient
F-W25MP-1 overshoot, recorded in host-probe.log). A
per-stage literal-arm census costs ~3 PT_LOAD pages
(measured: 191 pages, demand 210 -- fence breach); the
blob+array form measures 188 PT_LOAD pages, demand 207 --
delta -1 vs the baseline's 189/208 -- so the band HELD
fence-exact. The loader.rs mega-line graft records the
measure verbatim.

## Evidence

- `kernel/logs/w25-mempolicy/host-probe.log` -- the
  pre-run verdict record on 6.8.0-1061-aws (every door,
  both corrections, the EPERM cap-gate on MF_MOVE_ALL,
  and the F-W25MP-1 fence bisect).
- `kernel/logs/w25-mempolicy/dry-run.out` +
  `dry-run.strace` -- the host-side persona dry run
  exercising the live family end to end (43/43 ok=1)
  under `sudo -n unshare -Urn`, strace-verified ledger
  mp=22 sp=23 mb=15 ch=1.
- `kernel/logs/w25-mempolicy/carrier-release.host-smp1-m768.log`
  -- the guest wire: 43 marks (`w25mp ini` :32941 through
  `w25mp all` :79911), census echo `w25mp done:` :125406
  strictly after `w25qc done:` :125405, teardown
  :125414; 125,414 lines, sha256
  `961a1e753e99089a2396d8b25e67dddef725b7a3306730fa908c00eb6e414028`;
  the `.cmd.txt` records iter1_terminal_marker=observed,
  marker_misses=0, exit_status=0 (timeout 900s -- the
  post-halt carrier program is ~9 min wall clock; a 300s
  timeout kills it mid-phase, observed).
- Host pins `kernel/tests/r01a-host/src/r_w25_mempolicy.rs`
  -- machinery (blob + array + shared arm x2 + generic
  dec_field + done-print order), persona wiring (nrs +
  43 stages + ENOSYS fork + emit discipline + ledger +
  pack), probe verdicts, carrier mark/census recount,
  stage_span held-band proof, bookkeeping, US-ASCII.
- Sidecar `kernel/logs/solo-integration/w25-mempolicy.cmd.txt`
  -- verbatim gate tails.
- TRACK-U-NATIVE-USERLAND.md END row `| w25-mempolicy |`.

Scope: persona + uart header + pack script + leg census
arms + loader clause + pins + lib.rs x4 + gitignore +
doc + sidecar + evidence. ZERO kernel/src/shared/
libveridian/pm committed bytes; the only init/src byte
line touched is the loader.rs stage_span mega-line graft.
