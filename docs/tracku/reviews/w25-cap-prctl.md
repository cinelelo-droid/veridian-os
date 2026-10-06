# REVIEW -- w25-cap-prctl (rev-w25-cap-prctl)

Hostile independent review of the merged `feat/w25-cap-prctl` lane:
merge `498856080` ("Merge remote-tracking branch
'origin/feat/w25-cap-prctl' into wave1/integration"), parents
`880db3f871` (the integration side: the post-mount-api integrator
heal -- also the lane's recorded post-fusion suite base) and
`ebcc4722a` (the post-fusion lane tip; lane branched off
`d588a472d`, ran its carrier on the pre-fuse tip `56f4879d4`, and
fused at `ebcc4722a` onto `289eb8c21`). Reviewed tree:
`review/w25-cap-prctl` cut at `25a45ab45` -- the wave1/integration
tip (the corr-w25-process-vm merge). Every claim below was
re-derived from committed bytes and the carrier log -- none of the
lane's recorded numbers were trusted.

**VERDICT: REVISE -- 0C/0M/0m/4nn.**

## Re-derived TRUE (the lane's substantive claims all hold)

- **Carrier identity + clean run.** `kernel/logs/w25-cap-prctl/
  carrier-release.host-smp1-m768.log` is 95,148 lines, sha256
  `0f0bcf7374032a571edbb536ae4912faf96fb23f2cfb9ba7e3bde81aeca3db1f`
  (byte-identical to `.cmd.txt` `iter1_log_sha256`), tail :95148 =
  `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT`,
  `iter1_terminal_marker=observed`, `marker_misses=0`,
  `exit_status=0`, `smp=1`/`memory_mib=768`, mode
  `linux-guest-carrier`, the verbatim qemu command line (`-accel
  kvm -cpu host -m 768M -smp 1`). Zero real panic/Oops/`BUG:`/
  `vec=0xd` lines (the three `BUG` substring hits are `[TIMER
  DEBUG]` at :207/:209/:211).
- **All fourteen census marks byte-exact at their own line
  numbers, in wire order, singleton.** `w25cp ini pid=1 ppid=0
  ok=1` :33063 -> `get rc=0 e=ffffffff p=ffffffff e2=000001ff
  p2=000001ff chw=1 ok=1` :35089 -> `set src=0 vrc=0 eq=1 ok=1`
  :36235 -> `inv rc=-22 vr=20080522 ok=1` :37425 -> `esr
  pid=4194305 rc=-3 ok=1` :38593 -> `snm rc=0 ok=1` :39475 -> `gnm
  rc=0 eq=1 txt=w25cpname ok=1` :40774 -> `brd cap=22 rc=1 ok=1`
  :41810 -> `bin cap=64 rc=-22 ok=1` :42890 -> `dmp src=0 v=0
  ok=1` :43882 -> `bad op=00007777 rc=-22 ok=1` :45072 -> `cls
  src=0 v=1 ok=1` :46063 -> `cnt cg=4 cs=1 pc=9 ok=1` :47165 ->
  `all ini=1 ... cnt=1 ok=1` :49654 -> census
  `w25cp done: ini=1 ... bnd=0 ... cg=4 cs=1 pc=9` :95140 ->
  teardown :95148. Every `w25cp <stage>` needle is a singleton;
  there is no fail-mark class (every mark emits after its own rc
  check inside the persona).
- **Field-exact decodes.** ini: pid 1 parentless. get:
  capget(VERSION_3, pid 1) returns the live masks -- low32
  all-ones + high32 `0x1ff` = bits 0..40 all set (CAP_CHOWN bit 0
  through CAP_CHECKPOINT_RESTORE bit 40), `chw=1`. set: the capset
  round-trip re-reads byte-exact (`eq=1`). inv: the bogus-version
  capget earns -EINVAL and the kernel still writes
  `_LINUX_CAPABILITY_VERSION_3` = `0x20080522` back into
  `hdr.version` on the way out (`vr=20080522` verbatim). esr:
  capget on dead pid 4194305 -> -ESRCH. snm/gnm: PR_SET_NAME
  installs `w25cpname`, PR_GET_NAME reads it back byte-identical
  over the 10-byte compare incl NUL (`eq=1 txt=w25cpname`). brd:
  PR_CAPBSET_READ CAP_SYS_BOOT=22 -> rc=1 (in the bounding set);
  bin: cap 64 > CAP_LAST(40) -> -EINVAL. dmp/cls: dumpable
  PR_SET_DUMPABLE 0 -> GET 0, restored to 1 -> GET 1. bad:
  prctl op `0x7777` -> -EINVAL. cnt: the persona's own call
  ledger -- 4 capget doors (get, set-verify, inv, esr), 1 capset,
  9 prctl doors (snm/gnm/brd/bin/dmp-set/dmp-get/bad/cls-set/
  cls-get).
- **Census machinery.** `vmm_smoke/src/linux_leg.rs`: eighteen
  counter decls (:13534-13548 the 15 stage+bnd counters,
  :13552-13554 the cg/cs/pc ledger counters); fifteen unguarded
  `contains("w25cp <stage> ")` arm needles at EACH of the two
  drain sites -- the THR-line drain (:18030-18077) and the
  tail-flush mirror (:23622-23670), 30 arms total;
  `w25cp_dec_field` (:11058) is fed by the `w25cp cnt ` mark at
  both sites (cg/cs/pc); the `[vmm_smoke] w25cp done:` print
  (:26094-26130) sits after `w25ma done:` (:26044) in source
  order -- the chronological lane order; the print's field order
  ini..bad,bnd,cls,cnt,all,cg,cs,pc is the census line's own
  order.
- **uapi constants correct.** `w25-cap-prctl-uart.h`: capget nr
  125, capset nr 126, prctl nr 157, `_LINUX_CAPABILITY_VERSION_3`
  `0x20080522`, CAP_CHOWN 0, CAP_SYS_BOOT 22, CAP_LAST 40,
  PR_GET_DUMPABLE 3, PR_SET_DUMPABLE 4, PR_SET_NAME 15,
  PR_GET_NAME 16, PR_CAPBSET_READ 23, EPERM 1, ESRCH 3, EINVAL 22,
  ENOSYS 38 -- all match x86_64 uapi. The shared
  `w25-proc-uart.h` door (pause 34 / getpid 39 / getppid 110 /
  ioperm 173 / exit_group 231) and its `com1_raw` emit path
  (ioperm claim 0x3f8 + THR-empty poll + outb) are reused
  unchanged.
- **Persona + pack honest.** `w25-cap-prctl-init.c` (517 lines):
  every counted mark emits after its stage's own rc check
  carrying the rc verbatim; `w25cp_refused` (-ENOSYS/-EPERM) ->
  `bound_and_park`; `_start` naked asm entry; gnm compares the
  full 10 bytes incl the NUL; cls restores dumpable to 1. Call
  counts match the wire ledger: 4 `w25cp_capget(&hdr, ` call
  sites, 1 `w25cp_capset(&hdr, `, 9 `w25cp_prctl(`. The persona
  rebuilds byte-exact this review: init ELF 10,880 bytes sha256
  `bedcc9f372567408c3f2f02d6cc3040ef71d7cb6a2538aebe9ea7975aba8669b`,
  initramfs.cpio 11,776 bytes sha256
  `80b716476a6df408d29054dbd140ef3943544ddc59749c59713f8286f718b47d`
  (gcc warnings only from the shared header). The host strace of
  the persona's own `unshare -pfm --mount-proc` run reproduces
  the sidecar's claimed syscall sequence verbatim (capget V3 pid1
  rc=0 -> capset rc=0 -> verify capget rc=0 -> bogus version
  -EINVAL -> dead pid -ESRCH -> SET_NAME/GET_NAME rc=0 ->
  CAPBSET_READ CAP_SYS_BOOT rc=1 -> cap 64 -EINVAL ->
  SET_DUMPABLE 0/GET 0 -> op 0x7777 -EINVAL -> SET 1/GET 1).
- **Merge scope = the declared 17 files**, zero
  kernel/src/shared/libveridian/pm bytes: `.gitignore`,
  TRACK-U, the lane doc, `init/src/loader.rs`, the sidecar, the
  carrier + 3 suite evidence files under
  `kernel/logs/w25-cap-prctl/`, `kernel/tests/r01a-host/src/
  lib.rs` + `r_w25_cap_prctl.rs`, pack + init.c + uart.h under
  `tools/linux-guest/`, `vmm_smoke/src/linux_leg.rs`.
- **stage_span prov chain byte-exact at both tips.** Armed
  `limit: 4062` at `init/src/loader.rs:2804` with the fused-union
  clause: 157 PT_LOAD pages (131+15+11) + 16 stack + DDENV =
  demand 174, band 3888..4062, ELF sha256
  `c00eb3c7d7c04c6033e20e608b22dba6d630ffda20f0fc5ba916ef64f5afbd0b`
  -- REBUILT THIS REVIEW byte-exact from the merged tip
  (`agent.ld` RUSTFLAGS + `--features w22-virtio-console`, filesz
  0x83000/0xece0/0xa9c8 = 131/15/11 pages). The superseded
  lane-tip measure is recorded verbatim in the same clause:
  156 PT_LOAD (130+15+11) = demand 173 -> `limit: 4061`, ELF
  sha256 `6a87e0310ae564266615effc8c5bcc4392ae26c67cd4728358519d7627107f29`
  -- ALSO rebuilt byte-exact this review at the pre-fuse lane tip
  `56f4879d4` (filesz 0x82000/0xebd0/0xa9c8 = 130/15/11). The
  armed literal at the lane's own branch base `d588a472d` was
  `limit: 4060`.
- **Early-wire hush + foreign feeds disclosed honestly.**
  `w25nz printk-mute rc=1` :30318, `w25nz echo-off n/a` :31234,
  `w25nz mounts=4` :32005 -- all before ini, none counted. The
  inert foreign staged feed `w24 hvc0in staged n=34` sits at
  :4481. Every sibling `done:` census line on the carrier prints
  honest all-zeros at :95118..:95139 (`w25kc done: ini=0` :95139,
  `w25pv done: ini=0` :95138, `w25nl done: ini=0` :95137, ...).
- **Novelty verified with one overclaim (F-3).** Zero capget /
  capset / PR_CAPBSET / PR_*DUMPABLE doors on the parent tree;
  zero `w25cp ` census marks before this lane. The `prctl`
  syscall itself was previously used by w25-acct
  (PR_SET_NAME -- kernel-verified `comm=w25ackid`), w25-landlock
  and w25-seccomp (PR_SET_NO_NEW_PRIVS), and w25-pthread
  (arch_prctl nr 158 -- a different nr); PR_GET_NAME was the
  genuinely novel door.
- **Paired-diff head-only class = the lane's own kind.** The
  committed `kernel/logs/w25-cap-prctl/comm-head-only.txt` (43
  names) is all successor-scope guards + the superseded
  stage_span pins (the class a lane trips by adding its census
  arms); `comm-healed.txt` empty. My own paired diff at this
  review's tip is recorded in `kernel/logs/rev-w25-cap-prctl/`.

## FINDINGS

### F-W25CAP-REV-1 (nn): "the sixteen w25cp census arms" miscount,
recorded on three surfaces

The lane doc (:93-94), the loader's armed-literal clause
(`init/src/loader.rs:2804`, "the sixteen w25cp census arms + the
cg/cs/pc ledger parses + `w25cp done` print"), and the impl pin's
own doc comment (`r_w25_cap_prctl.rs:92` "the sixteen per-stage
marker scans", repeated at :593) all claim SIXTEEN census arms.
The committed machinery arms FIFTEEN mark scans per site: the 14
stage marks (ini..all) plus the `bnd` refusal-door counter --
`grep -c 'contains("w25cp '` reports 30 arms across the two drain
sites (15 x 2), the eighteen counter decls are 15 stage+bnd +
cg/cs/pc, and the pin's own machinery comment at :138 says "the
same fifteen scans". The doc's own census bullet at :62-66 says
"all fourteen stage marks plus the refusal-door counter"
correctly; the "sixteen" was copy-pasted from the w25-mount-api
clause where sixteen was true.

FIXED state: all three surfaces record fifteen (or drop the
count); the impl pin's own comment stops contradicting itself.
Pin: `defect_n_w25cap_rev1_census_arm_count` -- expected-red until
corr (it currently asserts the buggy shape is gone and re-anchors
the real 15x2 arm count so it cannot go green by drift).

### F-W25CAP-REV-2 (nn): the sidecar `get` bullet glosses the
masks as "a full bounding set"

`kernel/logs/solo-integration/w25-cap-prctl.cmd.txt:57-58`: the
`get` bullet records the capget masks `e=ffffffff p=ffffffff
e2=000001ff p2=000001ff` and glosses them "-- a full bounding set
on the payload kernel's init, all 41 caps". The bounding set
(`cap_bset`) is a separate kernel object the `brd` stage reads
via `PR_CAPBSET_READ` (rc=1 for CAP_SYS_BOOT, -EINVAL for cap
64); the capget datap pairs are the effective and permitted
masks. Same gloss class charged on rev-w25-keyctl (`clk=`).

FIXED state: the `get` bullet names the real effective/permitted
masks and stops calling them the bounding set (the `brd` bullet's
"the bounding-set read records 0 or 1" is already correct).
Pin: `defect_n_w25cap_rev2_sidecar_bset_gloss`.

### F-W25CAP-REV-3 (nn): the comm-door novelty claim overreaches --
w25-acct exercised PR_SET_NAME first

The lane doc (:9-13) claims "no capget/capset/prctl mark existed
anywhere in the tree: the capability mask read, the capset
round-trip, the bounding-set read, the comm name doors, and the
dumpable mutation were all unexercised until this persona", and
the impl pin's doc comment claims "the per-task prctl doors were
unexercised". Overbroad: `tools/linux-guest/src/w25-acct-init.c`
already ran `w25_prctl(W25_PR_SET_NAME, "w25ackid")` (:171) and
the kernel's own acct_v3 record verified `comm=w25ackid ok=1` --
a kernel-verified exercise of the comm-SET door. Only the
PR_GET_NAME read-back door was genuinely novel (and
PR_SET_NO_NEW_PRIVS was likewise already exercised by
w25-landlock + w25-seccomp). The mark-prefix novelty ("no
capget/capset/prctl mark existed") stays true -- the defect is
the door-level overclaim.

FIXED state: the doc (and the pin's doc comment) scope the
novelty to the read-back door or name w25-acct's prior
PR_SET_NAME exercise. Pin:
`defect_n_w25cap_rev3_comm_door_novelty`.

### F-W25CAP-REV-4 (nn): committed diff3 conflict markers in
`.gitignore` at the reviewed tip

The reviewed tip's `.gitignore` carries an unresolved
diff3-style merge-conflict block committed verbatim:
`<<<<<<< HEAD` :1540, `||||||| 289eb8c21` :1552, `=======` :1553,
`>>>>>>> tmp-pr537` :1560 -- wrapped around this lane's own
negation block and the corr-w25-process-vm block. The markers
entered with the corr-w25-process-vm union merge `25a45ab45`
(itself the integration tip this review cuts from): `498856080`'s
own .gitignore tail is clean (verified via `git show
498856080:.gitignore`). Merge-authored -- not the reviewed lane's
bytes -- and functionally inert (git parses the marker lines as
ignore patterns that match nothing), but committed garbage on
the lane-adjacent bookkeeping surface. Same committed-drift class
the sibling reviews charge to the landing merge's own record.

FIXED state: zero conflict-marker lines in `.gitignore`.
Pin: `defect_n_w25cap_rev4_gitignore_markers`.

## Checked-and-waived

- The lane sidecar's SECOND PASS records "base 853 failed / head
  896 failed" while the committed sorted lists carry 840/883
  names -- the recorded numbers are the cargo `test result:`
  failed counts; the sorted-unique name extraction drops the
  residual non-name lines. My own paired run at this review's tip
  reproduces the same extraction gap (`base-failed.txt` /
  `head-failed.txt` line counts vs the suite logs' reported
  failed counts -- verbatim tails in the rev sidecar). Honest
  artifact, disclosed.
- The `w25cp` string previously appears in the base tree only as
  rev-w25-chroot-pivot's `defect_*_w25cp_revN_*` pin names (a
  different surface -- census needles and pin names do not
  collide); this review's own defect pins use the `w25cap` tag to
  keep the pin-name namespace disjoint.
- `<<<<<<<`/`=======`/`>>>>>>>` lines in `.gitignore` are parsed
  by git as inert ignore patterns; the defect is record-surface
  only (F-4).

## Verdict

**REVISE -- 0C/0M/0m/4nn.** Zero evidence defects: every counted
mark, every field decode, the census machinery, the persona
bytes, the merge scope, both stage_span ELF rebuilds, and the
ledger literals all re-derive byte-exact. Four record-surface
falsities pinned expected-red for the corrective lane.

## Own-lane record

- pins: `kernel/tests/r01a-host/src/r_rev_w25_cap_prctl.rs` --
  10 green re-derivation tests + 4 `defect_*` tests asserting
  FIXED states (expected-red until corr) + 3 own-record tests =
  17 tests; lib.rs x3 (sorted MODS insert after
  `r_rev_w25_blk_write_path`, pair-adjacent ROWS insert
  `| w25-cap-prctl-rev |` after `| w25-cap-prctl |`, END decl
  `pub mod r_rev_w25_cap_prctl;` appended with the hatch comment).
- TRACK-U +1 END row `| w25-cap-prctl-rev |`.
- `.gitignore` +2 `!kernel/logs/rev-w25-cap-prctl/**/*.{log,txt}`.
- sidecar `kernel/logs/solo-integration/rev-w25-cap-prctl.cmd.txt`
  with gate tails; evidence under `kernel/logs/rev-w25-cap-prctl/`
  (needle slices, source audit, paired suite comm + failed
  lists).
- gates: paired base-vs-head `--lib` suites (base = detached
  `25a45ab45` worktree, head = this review tip), abi-freeze,
  rustfmt on the authored pin file only, US-ASCII on all authored
  files.
- ZERO kernel/src/shared/libveridian/vmm_smoke/init/tools bytes
  authored; ZERO impl-pin/doc edits.

## Corrective addendum (corr-w25-cap-prctl)

Corrective lane `corr/w25-cap-prctl` closing the three open
findings, branched off `origin/wave1/integration` tip
`6e4860ef8` (this review's own merge plus the integrator
heal that already carried the F-4 fix). All three record
falsities are fixed verbatim on their surfaces; every
committed wire byte and the runtime evidence stand. Zero
edits to the findings above.

| id | status | closure |
| --- | --- | --- |
| F-W25CAP-REV-1 (nn) | CLOSED | All three surfaces now record fifteen: the lane doc's stage_span sentence (`W25_CAP_PRCTL.md`), the loader's armed cap-prctl clause (`init/src/loader.rs` -- the `w25cp` arm count inside the union re-aim comment, zero other bytes), and the impl pin's own doc comments (`r_w25_cap_prctl.rs` machinery + stage_span notes) -- the machinery arms FIFTEEN scans per site (the fourteen stage marks + the `bnd` refusal-door counter; the pin's own :138 comment always said "the same fifteen scans"). |
| F-W25CAP-REV-2 (nn) | CLOSED | The sidecar's `get` bullet (`kernel/logs/solo-integration/w25-cap-prctl.cmd.txt`) now names the real masks -- "the live effective+permitted mask pair on the payload kernel's init, all 41 caps" -- and drops the "full bounding set" gloss; the bounding set (`cap_bset`) stays where it belongs, read via `PR_CAPBSET_READ` at the `brd` stage. |
| F-W25CAP-REV-3 (nn) | CLOSED | The lane doc and the impl pin's doc comment now scope the novelty to the read-back door and name the prior exercise: w25-acct's kid already ran `PR_SET_NAME "w25ackid"` (kernel-verified in its acct_v3 record) and w25-landlock + w25-seccomp ran `PR_SET_NO_NEW_PRIVS`, so only the `PR_GET_NAME` read-back was the novel per-task door. |

Defect pins: `defect_n_w25cap_rev1_census_arm_count`,
`defect_n_w25cap_rev2_sidecar_bset_gloss`,
`defect_n_w25cap_rev3_comm_door_novelty` (all flipped
green by this lane's fixes) in the frozen
`kernel/tests/r01a-host/src/r_rev_w25_cap_prctl.rs`.
`defect_n_w25cap_rev4_gitignore_markers`
(F-W25CAP-REV-4) was already GREEN at this lane's base
-- the integrator heal dropped the committed diff3
markers in the merge union, no corr touch owed. The corr module
`kernel/tests/r01a-host/src/r_corr_w25_cap_prctl.rs`
re-derives the healed states host-side.
