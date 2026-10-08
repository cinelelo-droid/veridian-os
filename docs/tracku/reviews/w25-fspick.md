# REVIEW -- w25-fspick (rev-w25-fspick)

Object under review: merge `44a513b88` ("merge
feat/w25-fspick into wave1/integration"), parents
`71d7a79f4` (P1, integration tip post-w25-process-madvise)
+ `91aa2920b` (P2, lane tip), merge-base `0739b3ed7`. Lane
doc `docs/tracku/W25_FSPICK.md`; carrier
`kernel/logs/w25-fspick/carrier-release.host-smp1-m768.log`
+ `kernel/logs/solo-integration/w25-fspick.cmd.txt`.
Review branch `rev/w25-fspick` cut AT the merge; pins in
`kernel/tests/r01a-host/src/r_rev_w25_fspick.rs`; evidence
`kernel/logs/rev-w25-fspick/`; sidecar
`kernel/logs/solo-integration/rev-w25-fspick.cmd.txt`.

**VERDICT: REVISE -- 0C/0M/2m/0nn.** The wire is honest
end-to-end: all 34 `w25pi` marks singleton `ok=1` at their
recorded line numbers, the census machinery is exactly as
described, the strace ledger is door-for-door, the host
verdicts reproduce on this box under THIS review's own
code, pack determinism is byte-exact, firstness and the
wire-tag collision disclosure are real. Both findings are
doc-grade mislabels: (1) the grafted-ELF sha256 recorded
"on the merged tip" is the lane tip's build (the merged
tip builds a different sha -- the w25mv graft sits between
them); (2) the "-EBUSY while a pick fd is held" teardown
attribution is falsified on this host -- a held fspick
fscontext fd ALONE yields umount2 = 0; the pin is the
still-open O_PATH fds, which the persona's own comment
admits as "the second pin".

## Method (all hostile, nothing trusted)

- Merge identity re-derived: `git log -1 --format=%p` on
  `44a513b88` = `71d7a79f4 91aa2920b`; `git merge-base` =
  `0739b3ed7`. Merge-side file set
  (`71d7a79f4..44a513b88`) == lane window
  (`0739b3ed7..91aa2920b`), 21 files, name-for-name
  identical; per-file content identical except the shared
  bookkeeping surfaces (.gitignore, TRACK-U, loader.rs
  clause, lib.rs admits) and `vmm_smoke/src/linux_leg.rs`
  (the w25mv graft rides P1 only). Evidence:
  `scope-audit.txt`.
- Wire-tag collision claim VERIFIED independently:
  `w25fp` is committed twice at the merge base --
  `tools/linux-guest/src/w25-fifo-init.c` (x33) and
  `vmm_smoke/src/linux_leg.rs` (x214, incl. the
  fileio-persist `w25fp-mnt-rc=` hvc marks + its done
  ledger). `w25pi` has zero hits at base. The disclosure
  is real, and the carrier wire carries `w25pi`, never
  `w25fp`.
- Carrier re-counted from bytes: 116,595 lines /
  7,915,291 bytes / sha256
  `f4e9bec63ed0521b5c5bec3d1c6c656c4b2c81eb17287745ef6b9551a77b0c83`
  == cmd.txt record. 35 `w25pi` lines total: the 34 marks,
  each singleton `ok=1` at its own line number
  (`carrier-recount.txt`), then `w25pi done:` :116586
  strictly after `w25ft done:` :116585, then the w18
  summary, then teardown `[vmm_smoke] exiting; teardown
  via SYS_PROCESS_EXIT` :116595. Zero `w25pi fail`; zero
  `ok=0` on any `w25pi` line.
- Field decodes re-parsed verbatim from the log and
  reproduced against the persona source AND this review's
  own host probe (see below).
- Census ledger: `dry-run.strace` re-counted:
  `fspick(` x33, `fsconfig(` x18, `fsmount(` x1 = 52 doors
  == `pk=33 cf=18 fm=1` exactly; `mt=2` (the two tmpfs
  fixture mounts) and `um=3` (1 ebs + 2 um2) re-derived
  from the persona's own door sites in
  `tools/linux-guest/src/w25-fspick-init.c`.
- Machinery re-read line-by-line: fn-scoped
  `static W25PI_CTRS: [AtomicU16; 39]` (.bss) + packed
  `#[unsafe(link_section = ".data")] static
  W25PI_STAGES_B: [u8; 135]` (34 names, byte-measured 135)
  + ONE `w25pi_arm` prefix-scan (byte-split at
  linux_leg.rs :15475) bare-called at both uart sinks
  (:21976 `uart.line(n)`, :29383 `uart.line(uart.pending())`)
  + `w25qc_dec_field` ledger reuse for ` pk=/ cf=/ fm=/
  mt=/ um=` -> CTRS[34..38] + loop-driven `w25pi done:`
  print (:33727) strictly after w25ft's (:33681). The arm
  requires `w25pi <name>` + a trailing space -- `w25pi
  fail <s>` can never alias a stage (fail is not a blob
  name; `all` vs `all+` disambiguated by the trailing-space
  guard).
- Emit-after-check read line-by-line: `w25pi_head` buffers
  `w25pi <stage>`, `w25pi_kv` appends ` k=v` fields,
  `w25pi_tail` emits ` ok=<0|1>` + flushes EXACTLY once and
  parks via `w25pi fail <stage>` on !ok -- the wire can
  never double-flush or alias a stage name.
- Pack byte-determinism re-run on this box: two
  independent pack invocations emit cpio sha256
  `fa440aa4210d04ca38282bf3d730298fe9259c5720f0a2e0d1e19fda1a885a9b`
  both times.
- Host re-probe with THIS REVIEW'S OWN CODE (not the
  lane's): `kernel/logs/rev-w25-fspick/host-reprobe.c`
  (glibc `syscall()`, never the persona's nostdlib UART
  path) run under `sudo -n unshare --fork --pid
  --mount-proc` on this box's 6.8.0-1061-aws, ALL
  mount/umount legs inside sacrificial
  /tmp/rev-pi-probe{,2,3,4} scratch only. Transcript:
  `host-reprobe.log`.
- Union ELF re-derived THREE ways with the verbatim
  FEATURED RUSTFLAGS recipe on detached worktrees
  (isolated CARGO_TARGET_DIR each): merge-base
  `0739b3ed7`, lane tip `91aa2920b`, merged tip
  `44a513b88` (+ P1 `71d7a79f4` for provenance control).
  Evidence: `elf-remeasure.txt`.

## Re-derived TRUE (the lane's substantive claims all hold)

- Merge identity + parents + merge-side file set == lane
  window (above).
- All 34 sidecar needle offsets at their own line numbers:
  ini :33064 dir :34055 mnt :35449 pic :36331 rln :37367
  vrb :38975 nos :40187 ndv :41267 nxe :42346 ro :43646
  rwb :44924 sz8 :46158 flg :47326 clx :48626 nam :49507
  sbd :50433 rgf :51359 ddt :52240 lkf :53144 lkn :54070
  epf :55083 epg :55987 epn :56913 epc :57794 dfd :59248
  neo :60152 ntd :61078 nul :62022 rfs :63168 ebs :64094
  um2 :65350 cnt :66716 all :68874 all+ :71077 -- every
  mark a singleton, every `ok=1`.
- Every field decode byte-exact vs the wire AND
  reproduced on the host by this review's own probe:
  `rln rl=22 tag=1` (anon_inode:[fscontext], 22-byte
  readlink); `vrb cre=-16 bog=-22 c99=-95 fsm=-16 unc=0`
  (CMD_CREATE -EBUSY, bogus key -EINVAL, cmd 99
  -EOPNOTSUPP, fsmount -EBUSY, unstaged RECONFIGURE no-op
  0); `nos/ndv/nxe set=-22` (MNT-flag battery all -EINVAL
  at parse on tmpfs); `ro set=0 rfn=0 mro=1 wr=-30` /
  `rwb set=0 rfn=0 mrw=1 wr=1` (the rw<->ro round trip +
  -EROFS post-ro write); `sz8 set=0 rfn=0 blk=2048`
  (size=8m); `flg a=-22 b=-22 c=-22` (0x10/0x1000/~0 all
  -EINVAL before the walk); `clx clo=1` (FD_CLOEXEC arms);
  `nam fd=4` (NO_AUTOMOUNT mints); ROOT-only grammar
  `sbd rc=-22 rgf rc=-22` (subdir/regfile -EINVAL),
  `ddt fd=4` (sub/.. mints back at the root), `lkf rc=-2`
  (dangling-follow -ENOENT), `lkn rc=-22` (NOFOLLOW-link
  -EINVAL); empty-path quartet `epf ofd=4 fd=5` (O_PATH
  fd + "" + EMPTY_PATH mints), `epg rc=-2` (bare ""
  -ENOENT), `epn rc=-22` (O_PATH-on-subdir -EINVAL),
  `epc fd=6` (AT_FDCWD + "" + EMPTY_PATH mints the pinned
  "/" -- the persona chdirs into the mount first);
  `dfd a=9 b=10 c=-22 d=-20 e=-9 f=11` (dirfd rel mints,
  dirfd "." mints, dirfd+subdir -EINVAL, file-fd+rel
  -ENOTDIR, dead-fd+rel -EBADF, dead-fd+abs mints --
  dirfd ignored); `neo rc=-2 ntd rc=-20 nul rc=-14`
  (-ENOENT/-ENOTDIR/-EFAULT); `rfs pk=6 set=0 rfn=0`
  (rootfs rw reconfigure lands as pid-1); `ebs rc=-16`
  (see F-2); `um2 u1=0 u2=0 neg=-2 cl=0`; `cnt pk=33
  cf=18 fm=1 mt=2 um=3` == the strace door tally
  door-for-door.
- `w25pi done:` census strictly after `w25ft done:`;
  teardown via SYS_PROCESS_EXIT; `w25pi fail` never fired.
- Foreign stage censuses all read zero in this carrier
  (w25rs/w25cs/w25hs/w25f2/w25sb/w25ft done: lines all
  `=0`); the w18 door watcher caught nr=433 live
  (`w18 nr=433 seen=1 done=0 err=0`, `di=0xffffffffffffff9c`
  = AT_FDCWD entry frames).
- FEATURED convention honored: the loader clause sits in
  the recorded clause block; the armed literal stays
  integrator-frozen at 3840..4096.
- Novelty claim: FIRST nr-433 measured -- zero
  `fspick`/nr-433 rows in TRACK-U at the merge base and
  zero call sites in tools/linux-guest/src + vmm_smoke/src
  + kernel/tests/r01a-host/src at base.
- Post-heal provenance honest: the sidecar records the
  carrier ran on the rebased tip; the committed log's sha
  matches the cmd.txt record byte-exact.
- Zero production bytes: the window touches no
  kernel/src, shared/, pm/, crates/, or bootloader bytes;
  init/src/loader.rs delta is the clause-only comment;
  vmm_smoke delta is the linux_leg.rs graft; tools delta
  is persona + pack.

## Findings

### F-W25PI-REV-1 (m) -- grafted ELF sha recorded as "re-measured on the merged tip" reproduces only on the lane tip

The loader.rs clause and the sidecar FENCE section record
grafted sha256
`76401d0ab9eadaf20d37649086225a2ee74a3f84aa0343ea3da37696f0f66d12`
as "re-measured on the merged tip" (loader clause:
"this lane's census graft re-measured on the merged tip";
sidecar: "FEATURED union re-measure on the merged tip").

Re-derived: the sha is real, but it is the LANE TIP's
build. `91aa2920b` rebuilds to `76401d0a` byte-exact;
the merged tip `44a513b88` builds
`1b24dde5b3191d28623f429100083796e1406b52f26783e12d09ea20c66467db`
-- a different sha, because the merged tree carries the
w25mv graft (merged at P1 `71d7a79f4`) that the lane tip
does not. The lane doc itself (`W25_FSPICK.md`, FENCE
MEASURE) correctly says "on this lane's tip" -- the clause
and sidecar transposed it to "merged tip". The lane
branched before w25mv merged and was rebased onto
`0739b3ed7`, so its linux_leg.rs carries w25ft+w25pi but
not w25mv.

Nothing else is falsified: recorded BASELINE `b2c17f4f`
reproduces byte-exact at the merge base (identical to the
w25-faccessat2 grafted tree, exactly as elf-measure.txt
narrates); every tree holds 193 PT_LOAD (163+18+12) =
demand 212 inside the frozen 3840..4096 band (+44
headroom); the graft's own delta is DELTA-ZERO pages on
the lane tip AND on the merged tip (merged-vs-P1:
LOAD2 +24B, LOAD3 +216B, both in-page). Evidence:
`elf-remeasure.txt`.

**Heal:** record the true merged-tip sha `1b24dde5..` for
the grafted figure (or relabel `76401d0a` as the lane-tip
measure) in the loader clause + sidecar FENCE.

### F-W25PI-REV-2 (m) -- "-EBUSY while a pick fd is held" misattributes the pin; a held pick fd alone yields umount2 = 0 on this box

`host-probe.log` records "umount2(mnt, 0) with pick fd
held = -16 -EBUSY"; the doc and TRACK-U narrate the ebs
stage as "-EBUSY while a pick fd is held"; init.c :798
comments "a held pick fd pins the mount".

Independent reprobe on the same host kernel
(6.8.0-1061-aws), sacrificial scratch only: `fspick`
mints a valid fscontext fd on the scratch mount (verified
via /proc/self/fd -> anon_inode:[fscontext]); with ONLY
that fd held, `umount2(mnt,0)` returns 0 -- the mount
unmounts out from under the open fscontext. The -EBUSY
pin on this box comes from an open/O_PATH fd (or cwd)
inside the mount: O_RDONLY|O_DIRECTORY held -> -16,
O_PATH|O_DIRECTORY held -> -16, cwd inside -> -16, and a
pick fd that has already been driven through
fsconfig+RECONFIGURE still does not pin (-> 0).

The guest wire's `ebs rc=-16` is honest, but the pin was
the persona's still-open O_PATH fds `ofd` (on the mount
root) and `ofd2` (on the subdir) -- init.c :798-801
itself hedges "host-measured: same refusal with an
O_PATH fd held -- ofd stays open here as the second pin".
At ebs time the persona holds: w25pi_pfd (pick fd,
does not pin), ofd + ofd2 (O_PATH, DO pin). The "pick fd
held -> -EBUSY" framing overstates what the fscontext fd
does; the host-probe line cannot reproduce as written on
the kernel it claims to have measured it on. Evidence:
`host-reprobe.log` (rounds 3-4: pick-only = 0, O_PATH =
-16, post-reconfigure pick = 0).

**Heal:** narrate the pin correctly -- the teardown -EBUSY
rides held O_PATH/open dir fds (ofd/ofd2), while a held
pick fd alone yields umount2 = 0 on the host; fix the
host-probe.log line and the doc/TRACK-U phrasing.

## Residuals (verified, not defects)

- Ambient non-census nonzeros in the carrier, disclosed
  verbatim (none are w25pi's): `w25rtc io` register-trace
  x42 lines (:15873..), `w25xz` hush x3 (:30187/:31102/
  :31874), `w25mf done:` :116505 with u64::MAX "none"
  sentinels + `img=0 part=0 sbm=0 fsec=0`, `w18 done:
  samples=14 slots=1 ovf=0` :116587. All foreign stage
  censuses read all-zero.
- `w25pi dfd c=-22` is dirfd+subdir -EINVAL -- consistent
  with the ROOT-only grammar, not a bug.
- The `epc` leg's "pinned /" is the mount root reached via
  the persona's own chdir -- reprobed identically.

## Review lane bookkeeping

- Branch `rev/w25-fspick` off the merge `44a513b88`
  (detached cut).
- `kernel/tests/r01a-host/src/r_rev_w25_fspick.rs` +
  sorted MODS `"r_rev_w25_fspick"` + pair-adjacent ROWS
  `| w25-fspick-rev |` after `| w25-fspick |` + END decl.
- TRACK-U +1 END row `| w25-fspick-rev |`.
- `.gitignore` +2-class negations for this lane's evidence
  dir + the solo-integration sidecar.
- Evidence dir `kernel/logs/rev-w25-fspick/`:
  host-reprobe.c + host-reprobe.log + elf-remeasure.txt +
  carrier-recount.txt + strace-recount.txt +
  scope-audit.txt.
- Paired base-vs-head suite comm: base = detached
  worktree AT the merge tip `44a513b88`; head = this
  lane's tip. Expected-reds: the two `defect_*` pins +
  ambient head-only classes; diff classified in the
  sidecar.
- Gates: scoped pin suite, `bash
  tools/check-abi-freeze.sh`, rustfmt on this file,
  US-ASCII clean -- verbatim tails in the sidecar.

## Corrective addendum (corr-w25-fspick)

| id | status | closure |
| --- | --- | --- |
| F-W25PI-REV-1 | CLOSED | the loader.rs clause + impl sidecar FENCE now record BOTH grafted shas with their own trees -- lane tip `91aa2920b` builds `76401d0a..`, merged tip `44a513b88` builds `1b24dde5..` (re-verified byte-exact by rebuild under this lane: `kernel/logs/corr-w25-fspick/elf-reverify.txt`; the current tip `f934b5f80` drifts to `1db528ca..` via the w25mh graft, disclosed there too) |
| F-W25PI-REV-2 | CLOSED | `host-probe.log` + `W25_FSPICK.md` now attribute the `-EBUSY` teardown pin to the held `O_PATH`/open dir fds (`ofd`/`ofd2`), and record pick-fd-alone -> 0; this lane's own strace'd isolation probe (`kernel/logs/corr-w25-fspick/corr-probe.{c,log,strace}`) shows the pin follows the O_PATH fd, never the pick fd |

Defect pins: `defect_F_w25pi_rev1_elf_sha_provenance` +
`defect_F_w25pi_rev2_pickfd_pin_attribution` flip red ->
green on the merged tree (paired-suite comm in the corr
sidecar).
