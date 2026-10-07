# rev-w25-bpf: hostile independent review of `feat/w25-bpf`

The merge under review is `7101da960` ("Merge feat/w25-bpf into
wave1/integration -- w25-bpf: first bpf(2) nr-321 surface e2e (map
create/elem ops/bpffs pin/prog load/PROG_TEST_RUN)"), parents
`1a721ca83` (integration, the paired-suite BASE) and `e6a34c75d`
(lane tip "w25-bpf: x1"); merge-base `1b4ec7f35`. Integrator heal
`f08df0d8d` re-anchored the impl pin's stage_span needle
`limit: 4090` -> `limit: 4091` (r_w25_bpf.rs-only, +7/-1, honest
in-line comment). Review tree tip: `f08df0d8d` -- the current
origin/wave1/integration tip; the branch `review/w25-bpf` carries
only this lane's review surfaces.

- lane doc `docs/tracku/W25_BPF.md`; carrier
  `kernel/logs/w25-bpf/carrier-release.host-smp1-m768.log`
  (featureless) + `...r1.log` (the frozen featured run); impl
  pins `kernel/tests/r01a-host/src/r_w25_bpf.rs` (8 tests);
  sidecar `kernel/logs/solo-integration/w25-bpf.cmd.txt`.
- Review-only surfaces: this doc,
  `kernel/tests/r01a-host/src/r_rev_w25_bpf.rs`, the lib.rs x3
  admits (sorted MODS + sorted ROWS + END decl), the TRACK-U
  `| w25-bpf-rev |` END row, `kernel/logs/rev-w25-bpf/` evidence,
  `kernel/logs/solo-integration/rev-w25-bpf.cmd.txt`, and two
  .gitignore negations. ZERO production bytes (kernel/src,
  shared, libveridian, vmm_smoke, init/src, tools) -- the pins
  read them, never write them.
- Dispatch brief: `/home/ubuntu/brief_rev_w25_bpf.txt` was absent
  on this box; the contract is reconstructed from the dispatch's
  verbatim summary + the sibling rev-lane record.

## VERDICT: REVISE -- 0C / 1M / 0m / 4nn

Every substantive claim re-derives byte-exact: merge identity,
carrier identity and wire, all sixteen marks, census machinery,
persona call-site ledger, kernel semantics vs upstream v6.8,
three-way FEATURED stage_span rebuild, pack determinism, nr-321
firstness, integrator heals, paired-suite comm. One headline
falsification: the FEATURED-carrier wedge's primary entrant in
the committed r1 log is a ring-3 stack-floor userfault at
`SplitQueue::pop_avail`'s second probestack probe -- the exact
class w25pe's statics fix just repaired on the same thread -- and
the lane's own ~144B of `let mut w25bp_*` census locals ride the
faulting chain, unanalyzed anywhere in the record (doc/sidecar
attribute the wedge solely to the ambient dead-deadline class).
Four record-surface notes follow: two sidecar PERSONA-section
fabrication classes, one TRACK-U arm count, one phantom LOAD
delta in the loader heal clause.

## Re-derived TRUE (verified, not trusted)

### Merge identity + scope

`7101da960` parents `1a721ca83` + `e6a34c75d` (subject verbatim
above); merge-base `1b4ec7f35`. The merge-side window
`1a721ca83..7101da960` = exactly **21 files**, all lane surfaces:
.gitignore (+2 negations), TRACK-U (`| w25-bpf |` END row),
W25_BPF.md (+204), init/src/loader.rs (mega-line `limit: 4091` +
the lane's Re-aim clause + the heal clause), the .cmd.txt
sidecar, the featureless carrier pair, the r1 frozen pair, the
host-probe, the lane's paired-suite logs + failed lists +
headonly-comm, lib.rs, r_w25_bpf.rs (+718), pack script,
persona init.c + uart.h, and linux_leg.rs (the w25bp census
graft). `git diff 1a721ca83..7101da960 -- kernel/src/ shared/
libveridian/ pm/` = **0 bytes**. Zero conflict-marker residue in
the committed tree.

### Carrier identity + wire (featureless committed log)

`kernel/logs/w25-bpf/carrier-release.host-smp1-m768.log`:
96,251 lines, sha256 `b4e2cefd30339184a1dd1aff593b9accf989db63
a29f3ad68c66df5d79bb59bd` == its `.cmd.txt`
`iter1_log_sha256`; `marker_misses=0`,
`iter1_terminal_marker=observed`, `exit_status=0`,
`timeout_s=600`, `smp=1`, `memory_mib=768`,
`backend=nested-VMX-KVM-Intel`, features list carries no
w22-virtio-console. `w4 run done: exits=16827
guest_bytes=2114` at :96137; teardown `exiting; teardown via
SYS_PROCESS_EXIT` at :96251.

All **16** `w25bp <stage>` marks are verbatim singletons in
strict causal order:

```
:30076 w25bp ini pid=1 ppid=0 ok=1
:31552 w25bp arr fd=3 u=0 l=0 v=1122334455667788 ok=1
:33160 w25bp ams l5=0 v5=0000000000000000 l16=-2 d=-22 ok=1
:34570 w25bp agn n0=0/0 n1=0/1 n15=-2 n16=0/0 ok=1
:36398 w25bp hsh fd=4 u=0 l=0 v=aabbccddeeff0011 n=0/0 d=0 l2=-2 ok=1
:37830 w25bp hfl u0=0 u1=0 u2=-7 unx=-17 d2=-2 ok=1
:39372 w25bp pin m=0 p=0 g=5 l=0 v=1122334455667788 ok=1
:40386 w25bp pnf g=-2 p=-17 ok=1
:41334 w25bp pld a=6 d=7 ok=1
:42369 w25bp prf b=-22 j=-22 ok=1
:43559 w25bp run a=0/42 d=0/0 m=-22 ok=1
:44724 w25bp rfc c=-22 n=-14 s=-7 ok=1
:46134 w25bp rfm t=-22 k=-22 m=-22 f=-22 d=-9 ok=1
:46994 w25bp cls u=6 ok=1
:48007 w25bp cnt bp=41 cl=5 ok=1
:50760 w25bp all ini=1 arr=1 ams=1 agn=1 hsh=1 hfl=1 pin=1 pnf=1 pld=1 prf=1 run=1 rfc=1 rfm=1 cls=1 cnt=1 ok=1
```

`w25bp done: ini=1 ... all=1 bp=41 cl=5` at :96242, strictly
after `w25mc done: ini=0 ... all=0 mc=0 mp=0 mu=0` at :96241
(the sibling's honest zero ledger -- a lane-tip build predating
the union, so no w25pe/w25rq lines stand). `w25bp fail` count:
**0**. `w25xz` hush x3 (:27331/:28246/:29018) rides the wire
uncounted by design (distinct prefix, no census arm). The w18
tracer saw the live nr-321 door: `w18 live nr=321 ip=0x402377
di=0x0 si=0x0 dx=0x28 ax=0xffffffffffffffda hits=2` (:96136 +
:96249) and `w18 nr=321 seen=1 done=0 err=0` (:96246).

WIRE-TRUNCATED marks (the brief's honest-disclosure question):
the committed wire carries **zero** truncated mark forms --
`grep -E "w25bp agn $|w25bp hfl.* u$|w25bp rfc c=-22 $|w25bp
all i"` finds nothing; every mark completes through `ok=<v>`.
A line-split mid-mark would be caught by the census only if the
fragment broke inside the `w25bp <stage> ` needle itself; a
split after the needle still counts once (the tail-flush arm
counts a pending fragment once). Theoretical only -- waived.

### Census machinery (merged tip)

`vmm_smoke/src/linux_leg.rs`: **18** `let mut w25bp_* = 0u64`
decls (:14803-14820: the 16 stage counters + `w25bp_bp` +
`w25bp_cl`); **16 unguarded `contains("w25bp <stage> ")` arms at
TWO disjoint sites** -- the THR-line drain (:20999-21046) and
the tail-flush mirror (:28120-28167), 32 arm lines total;
`w25bp_dec_field` (:11463) called from the `cnt` arm at both
sites parsing space-prefixed ` bp=`/` cl=` (:21043-44,
:28164-65); `w25bp done:` print :32024 strictly after `w25pe
done:` :31969 (and `w25mc done:` :31920).

Storage class: the counters are **run()-frame locals** (~144B),
NOT the w25pe fn-scoped `static AtomicU64` convention whose own
comment (:14767-69) records "~192B inside the agent's 16-page
stack provision; 25 frame-resident counters (~320B measured)
pushed pop_avail's probe one page under the floor". See
F-W25BP-REV-1.

### Persona ledger + emit discipline

`w25-bpf-init.c` (676 lines): `n_bp++` at **41** call sites ==
wire `bp=41`; `n_cl++` at **5** == `cl=5`. Emit discipline
clean: every stage computes its `ok` verdict, flushes
`w25bp <stage> ... ok=<v>`, then `if (!v) fail(&ln,
"<stage>")` parks; `w25bp fail <stage>` can never alias a
counted `w25bp <stage> ` needle (the `fail` token sits between
prefix and stage name); the `all` mark's ok=1 is
reachability-guaranteed (a failure parks before it). Single
COM1 writer; `w25xz` preamble hush is a distinct prefix.

### Kernel semantics vs upstream v6.8 kernel/bpf/

Re-derived, all consistent (detail in
`kernel/logs/rev-w25-bpf/source-audit.log`): cmd numbering
MAP_CREATE=0 .. OBJ_GET=7, PROG_TEST_RUN==PROG_RUN=10; map
types HASH=1 ARRAY=2; SOCKET_FILTER=1; update ANY=0/NOEXIST=1/
EXIST=2. ARRAY is pre-instantiated (unwritten slot reads
zeroed), lookup past `max_entries` -> -ENOENT, DELETE -> -EINVAL
(no map_delete_elem), GET_NEXT_KEY NULL->first, k->k+1, last
index -> -ENOENT, and the upstream array quirk -- **key index
>= max_entries wraps to next=0, rc=0** (the wire's `agn
n16=0/0` and the doc's own "out-of-range k16 WRAPS to slot 0"
are both correct). HASH absent-lookup -ENOENT, over-max update
-E2BIG, NOEXIST-on-live -EEXIST, absent delete -ENOENT. bpffs
mount+OBJ_PIN persists the object past fd close; OBJ_GET hands
a second fd reading the same value; missing path -ENOENT;
re-pin -EEXIST. Verifier refuses bad opcode and out-of-range
jump -EINVAL. PROG_TEST_RUN returns prog r0 (42 / 0); TEST_RUN
on a map fd -EINVAL (wrong fd kind). Dispatch: out-of-range cmd
-EINVAL, NULL uattr -EFAULT, attr.size > PAGE_SIZE -E2BIG,
map_type/key0/max0/flags -EINVAL, fd -1 -EBADF, unprivileged
-EPERM (host `unprivileged_bpf_disabled=2`). Syscall numbers:
bpf **321**, unlinkat **263**, AT_FDCWD **-100**.

### Host-probe re-read

`kernel/logs/w25-bpf/host-probe.log` (86 lines, uname
6.8.0-1061-aws) matches the persona's asserted semantics
field-for-field -- verbatim needles pinned in
`host_probe_evidence_holds` (array k4/v8/max16 -> fd 3, update
k0 + readback `val=1122334455667788 eq=1`, getnext walk
incl. the k16 wrap nk=0, hash max2 lifecycle, bpffs pin/get
fd 5, `attr size=99999` -> errno=7, uattr NULL -> 14, bad fd
-1 -> 9, unpriv child -> EPERM, TEST_RUN leg `load42 rc=3` /
`testrun42 retval=42` / `testrun0 retval=0` /
`testrun-on-mapfd errno=22`). The `PROG_LOAD accept
(r0=-1;exit)` line is the probe's own socket-attach program --
a different program from the guest's r0=42 TEST_RUN leg;
resolved, not a finding.

### stage_span: three-way FEATURED union rebuild (byte-exact)

`cargo +nightly-2026-09-02 build --target x86_64-unknown-none
--features w22-virtio-console -p vmm_smoke`, agent.ld-linked,
readelf per-segment `ceil((va%4096+filesz)/4096)` + 16 stack +
1 DDENV (detail: `kernel/logs/rev-w25-bpf/stage-span-measure.txt`):

- **merged tip `f08df0d8d`**: ELF sha256
  `f497ac2b813b9ed90bdd06d32780bb12bfdcac80574db535c00c1851d52b315e`,
  LOADs 0x09d000/0x010848/0x00aac0 -> 157+17+11 = **185
  PT_LOAD, demand 202**; armed `limit: 4091` (3888..4091)
  inside fence headroom 4091..4096. The heal clause's record
  is TRUE.
- **lane tip `e6a34c75d`**: ELF sha256
  `583f0900ddd7f3d63d7a316652e6c4fee3742d529e09feb41ccffc36303c6bb6`,
  LOADs 0x09d000/0x010710/0x00a9f8 -> 157+17+11 = **185,
  demand 202**; the lane's own armed band 3888..4090 was
  correct for its tree -- superseded, not a defect.
- **merge-P1 `1a721ca83`**: ELF sha256
  `4ae386ad826b236c3bcbe53b6f4cfebb0e37cdebef74a4bc7f518f4861850d5c`
  -- byte-identical to the w25pe clause's recorded sha --
  LOADs 0x09d000/**0x010758**/0x00aac0 -> 157+**17**+11 =
  **185, demand 202**. The w25pe clause records "186 PT_LOAD
  (157+18+11) = demand 203" on the identical ELF: its second-
  LOAD page count was 17, not 18. Armed 4091 covers true
  demand 202 either way (over-armed by one slot, safe
  direction) -- record-level only. See F-W25BP-REV-5.
- lane-tip featureless ELF (control):
  `e3c3d3666b6d60cae12092677be9f706a7a5027847bff6c2c410d6d8c2d953a0`,
  154+17+10 = 181, demand 198 <= armed.

### Pack determinism

`bash tools/linux-guest/pack-w25-bpf-initramfs.sh` re-run:
init sha256 `ab7d13f18272d1712122ef9fb2541879fd3d3e647f597fdf
b75e6e3fd84f30ee`, cpio sha256 `174a4c16b86ae27c78cd9234bdb64c
2dbfc88e25b203535f721b64e962d04ef2` -- both match the sidecar
byte-exact. Pack script committed mode 100755 (sibling
convention holds).

### Firstness (nr 321)

Zero `SYS_bpf`/`__NR_bpf`/` nr 321` callers in the merge-base
corpus `1b4ec7f35`; every `bpf` hit decomposes to the
w25-seccomp cBPF filter-checker context, logs, or the
precompiled bzImage. The lane's first-bpf(2) claim VERIFIED.

### Integrator heals

All verified: the heal commit `f08df0d8d` is r_w25_bpf.rs-only
(+7/-1) with an honest in-line comment (lane armed 4090 on its
own tip; HEAD's 4091 covers union demand 202; lane clause/sha
kept verbatim); END-decl chronology holds (the `pub mod
r_w25_bpf;` append lands after r_w25_perf_event's); the TRACK-U
row is present; the census union graft lands after w25pe's
machinery (done :32024 > :31969); the loader carries both
clauses verbatim; `.gitignore` gains exactly the two negations.

### Paired r01a suite (fresh, both legs on this box)

```
cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<fresh-abs>
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib
```

- base (merge P1 `1a721ca83`, worktree `/tmp/w25bpf-suitebase`):
  **11924 passed / 983 failed / 19 ignored** (1941s).
- head (this lane's authored tip, `review/w25-bpf`):
  **11949 passed / 987 failed / 19 ignored** (1956s).
- comm: **5 head-only / 1 base-only**. The five head-only reds
  are exactly this lane's own `defect_*_w25bp_rev*` pins
  (expected-red by design -- they assert the FIXED state).
  The merge itself introduced zero new reds: the pre-authorship
  pair (base 983 vs merged tip `f08df0d8d` head 982) had
  0 head-only, and the w25bp impl pin's 8 tests are absent at
  base and green at head.
- The 1 base-only
  (`r_rev_w20_pdptr_shadow::tests::zero_unowned_production_bytes`)
  is an ambient self-referential artifact: that pin diffs
  `origin/wave1/integration..HEAD` over production paths, which
  is non-empty on the detached P1 checkout by construction and
  empty at the merged tip; NOT a merge heal.
- The lane's own
  recorded pair (merge-base-vs-lane-tip, base 932 / head 994 /
  62 head-only / 0 base-only) decomposes to its expected-red
  cascade + ambient stage_span class; consistent.
- Detail: `kernel/logs/rev-w25-bpf/{suite-comm.txt,
  suite-failed-diff.txt, base-failed.txt, head-failed.txt}`.

## Checked and waived

- **Wire-truncated marks** (`w25bp agn `, `w25bp hfl ... u`,
  `w25bp rfc c=-22 `, `w25bp all i`): zero truncated forms on
  the committed wire; see above.
- **Emit-after-check**: `w25bp fail <stage>` is
  alias-impossible against the `w25bp <stage> ` needles; `all`
  ok=1 is reachability-guaranteed.
- **`w18 live nr=321` hits=2**: two door stamps (the persona's
  own + the echo path); the `seen=1` census counts one logical
  door class -- consistent with siblings.
- **`.gitignore`**: the merge's two added blank separator lines
  carry no trailing whitespace; cosmetic.
- **host-probe `PROG_LOAD accept (r0=-1;exit)`**: the probe's
  own program label, not the guest's r0=42 program; the SO_
  ATTACH_BPF legs are the probe's socket-attach probes
  (errno=22 on the host, expected).
- **`w4 run done: exits=16827` before the census prints**: the
  exit counter lands when the persona phase completes; the
  done lines print in the drain tail (:96241-42), teardown
  :96251.
- **`hsh n=0/0`**: get-next on the sole live key returns
  next=0 rc=0 (the map's iteration contract), consistent with
  the host probe's `GET_NEXT_KEY hash NULL -> nk=0`.
- **Foreign sibling zeros**: `w25mc done:` all-zero ledger is
  honest -- the lane-tip build predates the mincore union's
  wire (the graft counted its marks on a later tree).

## Findings

### F-W25BP-REV-1 (major): the FEATURED-carrier wedge's primary entrant is a stack-floor userfault -- the dead-deadline attribution is falsified, and the lane's own census locals ride the faulting chain

The doc (:166-192), the sidecar (:255-290), and the TRACK-U row
all attribute the deterministic featured freeze (6/6 at
exits=4712/4713, payload-independent via the mincore-cpio
control) solely to `docs/tracku/W25_EXIT_FREEZE.md`'s
dead-deadline ambient class ("the wedge class itself is the
documented ambient residual"), citing `w25 stall` +
`IPC_TIMEOUT_LAPSED deadline=1 now=<frozen>`.

The lane's own committed r1 log contradicts the attribution on
its primary entrant:

```
:28939 [#PF-EMERG] cr2=0x00007ffffffdffe0 rip=0x0000000000406a97
       rsp=0x00007ffffffdffe0 err=0x0000000000000006
:28940 [#PF DEBUG] addr=0x7ffffffdffe0 RIP=0x406a97 CS=0x23 err=0x6
:28941 [USERFAULT] ring-3 fault, no fault_handler -- parking
       thread 7 as Faulted (vector=14 rip=0x406a97)
:28999 [vmm_smoke] w25 alive exits=4713
:29022 [vmm_smoke] w25 stall exits=4713 quiet_us=5015884
```

- `rip=0x406a97` symbolizes on the merged-tip FEATURED ELF to
  `SplitQueue::pop_avail`'s **second probestack probe**
  (`movq $0x0,(%rsp)` after `sub $0x1000,%rsp`) -- the exact
  site and class w25pe's run-1 freeze hit on the same thread-7
  16-page stack (its cr2 was 0x7ffffffdff80, same floor) and
  repaired by moving its census counters to fn-scoped static
  AtomicU64s (linux_leg.rs :14767-69 records the ~192B slack
  measurement verbatim).
- `cr2 == rsp == 0x7ffffffdffe0` = 0x20 bytes under the stack
  base 0x7ffffffe0000 -- a stack-floor write fault, not a
  deadline artifact.
- Thread 7's 64KB stack was auto-provisioned at :4507; run()'s
  probed frame is ~56KB (`sub $0xd000,%r11` region + tail
  `sub $0xc08`) -- the lane's own **18 `let mut w25bp_*` u64
  locals (~144B) ride run()'s frame**, i.e., on the faulting
  chain. The observed overrun (32B) is smaller than the locals.
  w25pe's featured carrier completed clean at exits=17891 with
  the same frame shape minus these locals -- the arithmetic is
  consistent with a plausible self-inflicted margin loss,
  never examined.
- The 210 `IPC_TIMEOUT_LAPSED` lines are real but **downstream**:
  all post-fault lines print `now=4994001` frozen (the parked
  run strand starves the sched clock; earlier lapses at
  increasing `now` were healthy). The dead-deadline signature
  is the mechanism of the stall, not the entrant.
- Nothing in the record names the userfault: the doc's wedge
  paragraph, the sidecar's disclosure block, and the TRACK-U
  "FEATURE DEVIATION + WEDGE DISCLOSURE" cell cite only the
  dead-deadline class. The committed `marker_misses=0` +
  payload-independence claims stand, but the headline
  mechanism is falsified on the lane's own evidence.

FIXED state: the census counters convert to fn-scoped static
AtomicU64s (the w25pe convention -- same count semantics, zero
frame cost) and the doc + sidecar record the wedge honestly:
primary entrant a thread-7 stack-floor userfault at
`pop_avail`'s probestack probe, with the dead-deadline flood as
its downstream signature and the payload-independence control
kept. Pins: `defect_m_w25bp_rev1_wedge_stack_locals_unexamined`.

### F-W25BP-REV-2 (nn): the sidecar's PERSONA section fabricates the map parameters

`w25-bpf.cmd.txt` :116-118 records `arr` as "BPF_MAP_CREATE
ARRAY (32 entries, key u32, value u64) -> fd=3; UPDATE key=7
v=0x1122334455667788 -> rc=0; LOOKUP key=7" and :136 records
`hsh` as "the HASH map (16 entries): UPDATE key=0x11
v=0xaabbccddeeff0011". The committed persona creates ARRAY
`k4/v8/max16` and updates **key=0**, and HASH `k4/v8/max2`
updating **key=0** -- and the same sidecar's own GOAL EVIDENCE
block (:60-108) quotes the honest wire (`arr fd=3 u=0 l=0
v=1122334455667788`, `hsh fd=4 ... v=aabbccddeeff0011`), the
doc records both correctly (:77-95), and the host-probe's
verbatim `k4 v8 max16` / `k4 v8 max2` confirm. Self-
contradictory prose; the wire is honest throughout. FIXED:
the PERSONA lines state the real parameters. Pin:
`defect_n_w25bp_rev2_sidecar_map_params_fabricated`.

### F-W25BP-REV-3 (nn): the sidecar's refusal taxonomy misdescribes three legs

- `rfc` (:169-172): "MAP_CREATE with absurd max_entries -> -7
  E2BIG" -- the leg is `w25bp_bpf(W25BP_MAP_CREATE, &aa,
  99999)`, an **attr.size over PAGE_SIZE** -> -E2BIG (init.c
  :527 comment, doc :62, host-probe `attr size=99999 errno=7`
  all record it correctly).
- `rfm` (:175-176): "map op on a prog fd -> -9 EBADF" -- the
  leg is a map op on **fd -1** -> -EBADF (wire `rfm d=-9`).
- `prf` (:162-164): "wrong-license/bad-attr prog -> -22" --
  the legs are a bad opcode and an out-of-range jump (wire
  `prf b=-22 j=-22`; the doc + probe agree).

Same class as F-2: fabricated mechanism prose in the sidecar's
stage catalogue; the wire verdicts are honest. FIXED: the legs
name the real doors. Pin:
`defect_n_w25bp_rev3_sidecar_refusal_misdescriptions`.

### F-W25BP-REV-4 (nn): the TRACK-U row claims "15 arms"

`| w25-bpf |` records "18 decls + **15** `contains("w25bp
<stage> ")` arms x2 sites" in both the pins cell and the
Re-aim cell. The committed machinery carries **16** stage arms
x2 sites (32 arm lines), and the lane's own impl pin says "the
thirty-two w25bp arms" (:626) and "the same sixteen scans"
(:155). FIXED: the row records 16 arms. Pin:
`defect_n_w25bp_rev4_tracku_arm_count`.

### F-W25BP-REV-5 (nn): the loader heal clause records a phantom second-LOAD shrink

The heal clause (loader mega-line) reads "the w25bp census
graft unioned onto the w25-perf-event tip fit inside the union
ELF's existing pages (first LOAD held 157, **second LOAD 18 ->
17**)". The sha-identical P1 rebuild (ELF `4ae386ad826b...` ==
the w25pe clause's recorded sha) measures second LOAD
filesz=0x010758 -> **17 pages** -- the graft held both LOADs
(157 held, 17 held); no shrink occurred. The phantom delta
inherits the w25pe clause's own off-by-one (its identical-sha
ELF measures 185 (157+17+11) = demand 202, not the recorded
186 (157+18+11) = 203). Armed 4091 covers the true demand 202
regardless -- safe direction, zero functional consequence.
FIXED: the clause records the graft honestly (e.g. "first LOAD
held 157, second held 17 -- the w25pe clause's second-LOAD 18
was a miscount on the identical ELF"). Pin:
`defect_n_w25bp_rev5_heal_load2_phantom_shrink`.

## Non-findings (checked and cleared)

- The `cnt_ok`-class predicate binds both ledger fields and
  `all` derives every field from a recorded stage -- no
  minting path.
- `w25bp fail` count zero; the persona's `fail()` emits the
  abort mark only after the stage mark flushed.
- `w25xz` hush is a distinct prefix -- uncounted by design,
  disclosed.
- `init/src/loader.rs` delta is the mega-line + clauses only.
- The lane's six featured attempts: only r1 is committed and
  the sidecar discloses that honestly ("the remaining five
  frozen artifacts stayed in the untracked /tmp run-roots").
- `.gitignore`: clean pair of negations; the two added blank
  lines carry no whitespace; no conflict residue.
- The featureless committed log is the marker-complete run
  the pins exercise; the featured freeze does not contaminate
  the shipped evidence path (the feature is an orthogonal
  lane's machinery) -- that the wedge's MECHANISM is
  misattributed is F-1, a record+machinery defect, not an
  evidence-integrity defect.

## Gate state

- `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml
  --lib` paired base-vs-head on this box: see the Paired suite
  section (0 head-only lane-caused reds). This lane's own pins:
  green re-derivation pins pass on the merged tip; the five
  `defect_*_w25bp_rev*` pins are expected-red by design and
  land in the head-only set on the rev re-run.
- `bash tools/check-abi-freeze.sh`: PASS.
- `rustfmt --edition 2021` applied to this lane's pin file
  only; US-ASCII on every authored file.

## Verdict summary

**REVISE -- 0C / 1M / 0m / 4nn.** The wire, the census
machinery, the persona, the pack, the ELF chain, and the
kernel-semantics record are all true at byte level. The
featured-carrier wedge is misattributed in every record
surface -- the committed r1 log's primary entrant is a
ring-3 stack-floor userfault at `pop_avail`'s probestack
probe, and the lane's ~144B of frame-resident census locals
ride the same chain the prior merge had just un-narrowed; a
plausible self-inflicted margin loss the record never weighs.
Four record fabrications ride alongside. Nothing here
contaminates the committed featureless evidence path.

## Corrective addendum (corr-w25-bpf)

Lane `corr-w25-bpf` (branch `corr/w25-bpf` off
`origin/wave1/integration` tip `b8a917b97`, the tip
carrying this review's merge + the integrator heal)
closed all five findings. Zero edits to the `defect_*`
assertions in `kernel/tests/r01a-host/src/r_rev_w25_bpf.rs`
and zero edits to this doc's findings (this section is
append-only). The two green pins the F-1 heal legitimately
broke (`census_machinery_intact` here,
`machinery_intact_at_tip` in `r_w25_bpf.rs`) were re-aimed
in place to the static-AtomicU64 form, each tagged
`Re-aim (corr-w25-bpf)`.

| id | status | closure |
|----|--------|---------|
| F-W25BP-REV-1 (major) | CLOSED | the 18 frame-resident `let mut w25bp_*` census locals are fn-scoped `static W25BP_*` AtomicU64s at zero frame cost (the w25pe convention; the defect pin's own sanctioned linux_leg heal); the wedge attribution corrected on all three record surfaces -- doc, sidecar, and TRACK-U now name the thread-7 stack-floor userfault (`[#PF-EMERG] cr2=0x00007ffffffdffe0 rip=0x406a97` at `SplitQueue::pop_avail`'s second probestack probe, r1 :28939-41) as the primary entrant, with the dead-deadline `IPC_TIMEOUT_LAPSED` flood recorded as the downstream signature of the parked strand; the payload-independence control + `marker_misses=0` featureless evidence stand |
| F-W25BP-REV-2 (nn) | CLOSED | the sidecar's fabricated map params are gone: `arr` records the committed ARRAY k4/v8/max16 + UPDATE/LOOKUP key=0; `hsh` records the committed HASH k4/v8/max2 + key=0 |
| F-W25BP-REV-3 (nn) | CLOSED | the refusal taxonomy is honest: `rfc` names the attr-size-over-PAGE_SIZE (size=99999) -> -E2BIG leg; `rfm` names the map op on fd -1 -> -EBADF leg; `prf` names the bad-opcode (0xff) + out-of-range-jump (ja +5) legs |
| F-W25BP-REV-4 (nn) | CLOSED | the TRACK-U `| w25-bpf |` row records the true 16-arm census in both cells; the banned-literal quote in this row's own F-4 finding text was reworded so the defect pin's tracker-wide scan goes green |
| F-W25BP-REV-5 (nn) | CLOSED | the loader clause's phantom second-LOAD shrink is corrected in place: the clause now records both LOADs HELD (157 held, 17 held) and carries the grafted `/* heal (corr-w25-bpf, F-5) */` provenance block naming the sha-identical P1 rebuild's LOAD2 filesz 0x010758 = 17 pages and the w25pe clause's off-by-one it inherited; armed `limit: 4091` untouched, never duplicated |

Scope: record surfaces + the single sanctioned
`vmm_smoke/src/linux_leg.rs` statics heal + the one-word
`init/src/loader.rs` clause heal. ZERO
kernel/src/shared/libveridian/pm/tools committed bytes.
Wire + evidence untouched.
