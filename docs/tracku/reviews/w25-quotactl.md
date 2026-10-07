# rev-w25-quotactl -- hostile independent review of the w25-quotactl merge

Reviewed object: merge `01e6f1de1` (parents `60b12e8fb`
integration tip / `ca7be4cb9` lane tip "w25-quotactl: x1") --
i.e. `wave1/integration` tip `01e6f1de1`. Lane merge-base
`918a20999` == the recorded branch point. Lane doc
`docs/tracku/W25_QUOTACTL.md`; lane sidecar
`kernel/logs/solo-integration/w25-quotactl.cmd.txt`.
Evidence under `kernel/logs/rev-w25-quotactl/` (elf-remeasure.txt,
source-audit.log, kernel-semantics.txt, evidence-slices.log).

## VERDICT: REVISE -- 1 critical / 1 major / 0 minor / 1 nit

Every load-bearing claim in the lane doc, TRACK-U row, and
sidecar was re-derived from primary sources on this box: the
committed carrier log re-hashed and re-parsed field-by-field,
the pack script re-run byte-identical, the persona rebuild
byte-identical, the FEATURED union ELF rebuilt from source
three ways (lane tip / merge P1 / merged tip), the persona
call-ledger recomputed from increment sites, the wire structs
diffed against installed uapi headers, the permission model
re-proved against upstream `fs/quota/quota.c`, and the merge
tree scanned for conflict residue. Wire-level guest evidence
held everywhere it was measured; three findings follow.

- **F-W25QC-REV-1 (critical)**: the armed `stage_span` limit
  `4094` is under-provisioned on the merged tip. Re-measured
  union demand is 209 (188 PT_LOAD = 160+17+11, +20 stack,
  +1 DDENV) vs the armed 206 -- and 209 also exceeds the
  208-slot ceiling the `INIT_ROOT_SLOTS = 4096` fence allows
  above base 3888, so NO arming of the 20-page stack inside
  the current base/fence is legal. The lane-frame measure
  (185/202/206) is honest on the lane tip (sha byte-exact);
  the merge grafted it verbatim onto a superset tip.
- **F-W25QC-REV-2 (major)**: `struct w25qc_nextdqblk` is not
  the uapi `struct if_nextdqblk` shape: the kernel writes
  `dqb_id` at offset 68; the persona reads it at offset 72 --
  four bytes of pre-zeroed slack. The `gnx` stage's printed
  `id=0` and its `ndq.dqb_id == 0` verdict can never observe
  the kernel's returned id: the field check is vacuous.
- **F-W25QC-REV-3 (nit)**: the six sibling re-aims correctly
  re-targeted the provision literals to 20 pages, but stale
  "16-page" prose/panic/needle residue survives in three
  files (five sites).

## What the lane is

The FIRST dedicated quotactl(2)/quotactl_fd(2) surface as the
measured object in the guest (x86_64 nrs 179/443): a
`-nostdlib` static init persona over the shared w25 COM1 door
packs a byte-exact vfsv1 aquota.user/aquota.group pair onto a
packed ext2 `disk.img`, mounts `/dev/vda1` `usrquota`, and
walks the door taxonomy (bare-file refusals, disabled-sb
-ESRCH trio, Q_QUOTAON -> live getfmt/getquota/setquota/
getnextquota/getinfo/setinfo/sync, the off->on cycle, the
XQM floor, the fd door, a drop-privilege child, MNT_DETACH).
vmm_smoke's linux_leg carries 48 census counters + 44
unguarded arms x2 feed sites + the needle/find/dec_field
helpers, printing `w25qc done:` strictly after `w25rq done:`.
The lane also carries the ambient CARRIER-STACK FIX
(domain_stack_pages 16 -> 20) plus six sibling pin re-aims.

## Falsification ledger

| Claim | Re-derivation | Result |
|---|---|---|
| Merge identity | `git log -1 --format=%P 01e6f1de1` | parents 60b12e8fb/ca7be4cb9 verbatim |
| 26-file merge window, zero kernel/src/shared/libveridian/pm bytes | `git diff --name-only 60b12e8fb..01e6f1de1` | 26 files; linux_leg.rs +525/-15 in 8 needle-matched hunks; zero fmt churn; zero production bytes |
| FIRST quotactl e2e | corpus grep `quotactl`, `nr=179` | only uClibc `CC .../quotactl.os` build lines in old logs; nothing else |
| Carrier log identity | sha256sum + wc -l + cmd.txt | `b16076c2..` 152,715 lines; exit_status=0; marker_misses=0; terminal_marker=observed |
| 44 marks, wire order, rcs | line-indexed re-parse of the log | all 44 at :48172..:108158, each `ok=1`, zero wire-truncated marks |
| Census done line | :152705 vs :152704 | `w25qc done` strictly after `w25rq done`; all=1 qc=35 fdq=4 ch=1 img=1 gen=0 bsk=172 bref=0 |
| Ledger qc=35/fdq=4/ch=1 | increment-site recount in init.c | 35 n_qc++ sites + 4 fd doors + 1 forked child (4 uncounted calls) |
| nr table + structs | uapi headers on this box | nrs correct; dqblk/dqinfo byte-exact; **nextdqblk WRONG (F-2)** |
| Pack determinism | pack script rerun | init ELF `34ee59e1..` + cpio `62310d2a..` byte-exact |
| FEATURED union ELF | verbatim RUSTFLAGS rebuild x3 | lane tip `5cc3b6f5..`/185 honest; P1 `9d9fa470..`/186 byte-exact vs rev-w25-aio; merged tip `7ffe6379..`/**188 -- record falsified (F-1)** |
| Armed limit 4094 | `stage_demand_fits` = base+demand<=limit | 3888+209=4097 > 4094 => spawn denied; 209 > 208 window max => no legal 20-page arming (F-1) |
| CARRIER-STACK FIX | fault arithmetic vs DOMAIN_STACK_TOP 0x7fffffff0000 | cr2 depth 0x10010 = 65,552 B = 16 bytes into page 17 -- honest; six re-aims all provision literals; stale prose left (F-3) |
| Livelock defenses | init.c structural read | clean-window sync doors, dirty ops after chd, MNT_DETACH, usrquota-only mount -- all present |
| W25_LN_MAX=240 truncation | size arithmetic | ~200B presence list < 240 < ~290B old k=v form -- verified |
| chd permission model | upstream check_quotactl_permission | own-id allowance + read-cmd freedom: guest 0/-EPERM/-EPERM/0 is upstream-correct; host probe's own=-1(1) EPERM is a host-side anomaly (probe binary uncommitted -- recorded as residual, not charged) |
| chd ledger in log | :93052 | `own=0 oth=-1 set=-1 fmt=0` == 0/-EPERM/-EPERM/0 |
| Conflict-marker audit | `^(<<<<<<<|=======$|>>>>>>>|\|\|\|\|\|\|\|)` on merge's 26 files | zero residue |
| Paired-suite arithmetic | committed failed-*.txt + comm files | 930/1019/91/2 reconcile exactly |

## Findings

### F-W25QC-REV-1 (critical): armed `stage_span` 3888..4094 under-provisions the merged-tip union demand -- spawn refuses and no legal 20-page arming exists

The merge grafted the lane clause's `limit: 4094` verbatim
with its recorded measure "185 PT_LOAD pages ... demand 206".
On this tree the clause is true; on the merged tip it is not.

Three-way FEATURED rebuild (verbatim recipe, isolated target
dirs -- full record in elf-remeasure.txt):

| tree | sha256 | PT_LOAD pages | demand @20 stack |
|---|---|---|---|
| lane tip ca7be4cb9 | `5cc3b6f5..` (== recorded) | 185 (157+17+11) | 206 |
| merge P1 60b12e8fb | `9d9fa470..` (== rev-w25-aio's record) | 186 (158+17+11) | 203 @16 |
| merged tip 01e6f1de1 | `7ffe6379..` | **188 (160+17+11)** | **209** |

The nine merges in 918a20999..60b12e8fb (feat/w25-aio +
review/w25-bpf + rev/w25-aio et al.) grew the union's first
LOAD three pages past the lane's branch point; the w25qc
graft's own +2 stack on top -> 160. The union demand at the
merged tip is 209, but the armed band holds 206.

`init/src/loader.rs:4073-4096` (preflight):
`stage_demand = elf_pages + domain_stack_pages(spec) + 1` =
188 + 20 + 1 = 209; `stage_demand_fits` =
`base + demand <= limit`: 3888 + 209 = 4097 > 4094 =>
`[loader] staging demand 209 exceeds declared span
3888..4094; denied` -- the vmm_smoke domain refuses to spawn
on every carrier run of the merged tip. Worse: the
`INIT_ROOT_SLOTS = 4096` fence caps the band at 3888..4096 =
208 slots < 209, so no `limit:` literal arms the 20-page
provision at this base. Healing paths (integrator-owned; rev
lanes author zero loader bytes): re-base to <= 3887
(3887+209 = 4096), drop the arm to <= 19 pages (exact edge),
or shrink the union >= 1 page. Same class as F-W25FA-REV-1,
strictly worse: the demand overflows the fence itself, not
just the armed band.

Expected-red pin `defect_F_w25qc_rev1_stage_span_demand`
asserts the FIXED state: base + (188 + stack + 1) <= limit
AND limit <= 4096, parsed live from loader.rs.

### F-W25QC-REV-2 (major): `w25qc_nextdqblk` layout falsified -- the gnx `id=` evidence is a never-written slack word

uapi `struct if_nextdqblk` (`<linux/quota.h>:123-134`) =
8 x u64 + `dqb_valid` @64 + `dqb_id` @68 = 72 bytes; the
kernel's copy_to_user writes all 72 including the real id.

Persona (`w25-quotactl-uart.h:145-148`, under the comment
"uapi/linux/quota.h wire structs -- field-exact"):
`struct w25qc_nextdqblk { struct w25qc_dqblk b; unsigned int
dqb_id; }` -- `w25qc_dqblk` is 8-aligned and sizes to 72, so
the persona's `dqb_id` sits at offset 72, four bytes past the
72-byte kernel write. `init.c:984-995` pre-zeroes `ndq`, then
`v_gnx = (r == 0 && ndq.dqb_id == 0)` and the mark's `id=`
print both read slack bytes the kernel never touched: the
field check is vacuous -- it prints 0 and passes regardless
of the id the kernel actually enumerated. The rc=0 (the door
dispatch) is real; the `id=0` evidence is falsified. The
fixed shape flattens the fields (dqb_id at offset 68, struct
72 bytes) matching uapi.

Expected-red pins `defect_F_w25qc_rev2_*` assert the FIXED
state: the header carries a flat `dqb_valid`/`dqb_id` layout
(no nested `w25qc_dqblk b` wrapper) so the id lands at
offset 68.

### F-W25QC-REV-3 (nit): stale "16-page" prose survived the six sibling re-aims

All six re-aimed assert literals are correct (provision
literals only, each tagged `Re-aim (w25-quotactl)`), but:

- `r_corr_w22_blk_persist.rs:213` doc still names the
  "`DOMAIN_STACK_BUDGET: u64 = 16 * 4096` literal";
- `r_corr_w22_blk_persist.rs:223` panic message still reads
  "leg lost the 16-page budget" while asserting `20 * 4096`;
- `r_audit_merge24.rs:51` header prose "16-page re-aim)";
- `r_audit_merge24.rs:553` pin doc "authored DOMAIN_STACK_BUDGET
  16-page provision";
- `r_rev_w19_rng_bind.rs:559` `doc.contains("16-page")`
  needles the pre-fix provision inside an OR-chain.

Expected-red pin `defect_F_w25qc_rev3_stale_16page_prose`
asserts the FIXED state: no stale "16-page"/"16 * 4096"
provision-prose survives in those files (the needle site may
stay only inside a re-aim-attributed history clause).

## Paired-suite comm

Not re-run for this review (host gates below are the dispatch
contract); the lane's committed artifacts reconcile exactly:
failed-base.txt 930 / failed-head.txt 1019 /
headonly-comm.txt 91 / healed-comm.txt 2 -- 11900 - 91 + 2 +
10 = 11821 head pass; 930 - 2 + 91 = 1019 head reds. The
review's own defect_* pins are expected-red by design.

## Non-defects examined (no finding)

- **Committed `bzImage` sha divergence** (`255b9bcf..` vs the
  sidecar's `c5f2a36c..`): different artifacts -- the carrier
  consumes the buildroot `target/linux-guest/bzImage` (guest
  uname "Linux version 7.1.13 (buildroot@buildroot)" at
  :14148), not the committed payload. Not a falsification.
- **`~17 pages over the 16-page band` phrasing**: the fault
  depth from stack top is 65,552B = 16 bytes into page 17 of
  the 16-page band (the chain needed a 17th page).
  Page-granularity demand -- honest arithmetic.
- **nr=443 absent from the w18 census**: w18 is a live-frame
  sampler (9 samples / 2 slots), not a call counter; -ENOSYS
  entry stamps are excluded by design. The fd door's real
  rcs (0/0/-9/-38) prove nr-443 dispatch.
- **Host own-id -EPERM anomaly**: the guest's own-id 0 is the
  upstream-correct verdict; the host-side EPERM is recorded
  by the lane as a divergence. The host probe binary is not
  committed, so the anomaly cannot be fully re-derived --
  residual note, not a charge.
- **`bzImage` payload + `CONFIG_QUOTA` visibility**: the
  config claim rests on the buildroot .config (uncommitted),
  but the guest demonstrably armed quotas (qon rc=0) -- the
  evidence is functional.
- **w18 nr=179 seen=2 vs qc=35**: sampler, not a counter --
  consistent.

## Files

- `docs/tracku/reviews/w25-quotactl.md` -- this doc.
- `kernel/tests/r01a-host/src/r_rev_w25_quotactl.rs` -- green
  re-derivation pins + 3 expected-red `defect_*` pins.
- `kernel/logs/rev-w25-quotactl/` -- elf-remeasure.txt,
  source-audit.log, kernel-semantics.txt, evidence-slices.log.
- `kernel/logs/solo-integration/rev-w25-quotactl.cmd.txt` --
  sidecar.
- TRACK-U `| w25-quotactl-rev |` END row; lib.rs x3 admits;
  `.gitignore` negations for the evidence tree.

## Corrective addendum (corr-w25-quotactl)

Lane `corr-w25-quotactl` (branch `corr/w25-quotactl`
off `origin/wave1/integration` tip `a742a967d`, the tip
carrying this review's merge `64ffe46f6` + the
integrator heal `b42d9948b` + successor re-aims)
closed all three findings. Zero edits to the
`defect_*` assertions in
`kernel/tests/r01a-host/src/r_rev_w25_quotactl.rs`
and zero edits to this doc's findings (this section is
append-only).

| id | status | closure |
|----|--------|---------|
| F-W25QC-REV-1 (critical) | CLOSED | integrator-healed at this review's merge + successor re-aims: `domain_stack_pages("vmm_smoke.elf")` arms 18 pages and `stage_span limit:` is armed 4096, so the live demand 207 (188 PT_LOAD + 18 stack + 1 DDENV) fits 3888..4096 inside the INIT_ROOT_SLOTS fence -- the defect pin's own arithmetic parses green on the committed loader.rs; the corr lane authors zero loader bytes and verifies the healed state at tip |
| F-W25QC-REV-2 (major) | CLOSED | `tools/linux-guest/src/w25-quotactl-uart.h`'s `w25qc_nextdqblk` is now the flat uapi `if_nextdqblk` shape (8 x `unsigned long long` + `unsigned int dqb_valid;` + `unsigned int dqb_id;` = 72 bytes) so `dqb_id` sits at offset 68 inside the kernel's 72-byte write -- the gnx `id=`/`v_gnx` verdict now observes the kernel's returned id instead of pre-zeroed slack; layout re-derived against installed uapi `<linux/quota.h>` (member run + a gcc offsetof probe: 72/64/68 parity) |
| F-W25QC-REV-3 (nit) | CLOSED | integrator-healed: the ext-cfgspace fence re-aim removed both flagged strings from `r_corr_w22_blk_persist.rs` (the `16 * 4096` doc literal and the "leg lost the 16-page budget" panic); verified absent at tip, the re-aim provenance survives |

Defect pins: `defect_F_w25qc_rev1_stage_span_demand`,
`defect_F_w25qc_rev2_nextdqblk_layout`,
`defect_F_w25qc_rev3_stale_16page_prose` -- all three
assert the FIXED states and hold on this lane's head
(F-1/F-3 green at both ends of the paired suite via
the integrator heal; F-2 flipped by this lane's
sanctioned uart.h flatten). Corr pin
`kernel/tests/r01a-host/src/r_corr_w25_quotactl.rs`;
corr doc `docs/tracku/CORR_W25_QUOTACTL.md`; sidecar
`kernel/logs/solo-integration/corr-w25-quotactl.cmd.txt`;
paired suite evidence `kernel/logs/corr-w25-quotactl/`.
