# REVIEW: w25-sysv-msq (hostile independent review)

Lane reviewed: `feat/w25-sysv-msq`, merged onto
`wave1/integration` at merge `e2a359498` (parents
`5ec3f3167` main-side / `4e5ef6f64` lane-side). This review
lane cut from `origin/wave1/integration` tip `728154184`
-- the audit-merge-34 merge, the live head a PR merges
into today -- so every anchor below is verified against
the post-merge tree, including the integrator heal
`01789650c` ("union stage_span 4043 ... live-literal pin
re-aim + am32 needle heal") that sits between the impl
merge and this cut.

Carrier:
`kernel/logs/w25-sysv-msq/carrier-release.host-smp1-m768.log`
(sha256
`c0543c63d4fc20aed145af196dbf4d3e0bb6fbd32d3f8d383c952d147e83659c`,
122,735 lines -- recomputed on this tree, byte-identical
to the sidecar's recorded claim), invocation
`kernel/logs/solo-integration/w25-sysv-msq.cmd.txt`.

Method: every claim re-derived from the committed carrier
bytes and the merged source, never from the lane's own
report or pins. Each of the twenty-three `w25sm`/`w25sn`
wire marks was re-extracted at its own line number and
traced to its emitter literal in the committed
`w25-sysvmsq-init.c`. The persona's syscall numbers
(msgget/msgsnd/msgrcv/msgctl = 68/69/70/71) and every IPC
constant were re-checked against the x86_64 uapi table;
the `w25_msqid_ds` mirror was re-derived field-by-field
against the real 120-byte `msqid64_ds` layout rather than
trusted. The emit-then-check ordering of every counted
stage was read line by line, not inferred from the census
arms. The twenty-three census counters were audited at
both uart scan sites. The go/ack serialization and the
`/proc/<pid>/syscall` blocked-wait proof were re-proven at
code level AND against the wire order. The gcc gate claim
was re-run as a real `-Os -Wall -Wextra` compile (exactly
two -Wunused-function warnings). The merge window
`e2a359498^1..e2a359498` was enumerated file-by-file for
production bytes (thirteen files, zero outside the
declared surfaces), and the post-merge integrator heal's
diff across all twenty-six re-aimed sibling pin files was
read line by line (one real re-committed defect found --
F-2). The FEATURED union ELF was rebuilt with the release
rustflags and its PT_LOAD page-spans re-measured (138 =
113+14+11, demand 155). The carrier was negative-scanned
for fail marks, vec=0xd/0xe records, and panic/oops/BUG
substrings.

## Verdict: REVISE -- 0 critical / 0 major / 1 minor / 1 notes

The substantive claim is TRUE and pinned: the first SysV
message-queue IPC end-to-end ran inside the real
buildroot guest -- `msgget(IPC_PRIVATE, IPC_CREAT|0600)`
minting id=0, three `msgsnd`s (mtypes 1/2/3), a
`msgrcv(msgtyp=2)` returning the type-2 message though 1
and 3 sit queued -- per-type selection, not
head-of-queue -- `msgctl(IPC_STAT)` decoding a real
120-byte `msqid_ds` (`qn=2 cb=22 lsp=1 qb=16384 ct=1`),
a 64B type-4 payload answering -E2BIG under `msgsz=32`
(still queued) and consumed as `rc=32 mt=4` under
`MSG_NOERROR`, `msgrcv(msgtyp=9|IPC_NOWAIT)` answering
-ENOMSG on {1,3}, then two forked children serialized
over one go/ack pipe pair: child A arming into
`msgrcv(msgtyp=7)`, the parent proving the block by
polling `/proc/<pid>/syscall` to nr=70 (a queue has no
GETZCNT analog) before `msgsnd(mtype=7)` wakes it
(`rcv rc=11 mt=7`), `snw`/`rm2` emitting post-ack,
wait4 reaping xst=9/xst=8, `msg_lrpid=46` + stamped
`msg_rtime` on IPC_STAT, and `IPC_RMID` tearing out the
blocked child with verbatim -EIDRM (`drm rc=-43`) plus
post-removal -EINVAL on both IPC_STAT and msgsnd
(`rmv st=-22 sn=-22`). The census machinery honestly
recounts all twenty-three raw marks at both uart scan
sites; the emit-after-check contract holds on every
counted stage. Neither finding touches the evidence's
truth: one is a disclosure/ordering defect on the
uncounted hush marks, the other is integrator-owned
heal damage on a sibling pin (already red at this tip).

## Claim-by-claim re-derivation

### Claim 1: the wire marks are verbatim and emitter-consistent

All twenty-three marks re-extracted at their own line
numbers and confirmed verbatim against the emitter
literals in `w25-sysvmsq-init.c`:

```
:46628 w25sm init pid=1 ppid=0
:47647 w25sm get id=0
:49090 w25sm snd r0=0 r1=0 r2=0 ok=1
:50414 w25sm typ rc=10 mt=2 ok=1
:52475 w25sm stt rc=0 qn=2 cb=22 lsp=1 qb=16384 ct=1 ok=1
:53658 w25sm e2b rc=-7 ok=1
:54982 w25sm noe rc=32 mt=4 ok=1
:56218 w25sm nwt rc=-42 ok=1
:57566 w25sm frk rc=46 child=46
:58565 w25sn arm rc=1
:59790 w25sm syc nr=70 ok=1
:61114 w25sn rcv rc=11 mt=7 ok=1
:62275 w25sm snw rc=0 ok=1
:63816 w25sm rp rc=46 st=00000900 xst=9
:65422 w25sm lsp rc=0 lr=46 rt=1 qn=2 ok=1
:66768 w25sm fr2 rc=47 child=47
:67797 w25sn brm rc=1
:68991 w25sm sc2 nr=70 ok=1
:70055 w25sn drm rc=-43
:71215 w25sm rm2 rc=0 ok=1
:72777 w25sm rp2 rc=47 st=00000800 xst=8
:74199 w25sm rmv st=-22 sn=-22 ok=1
:78124 w25sm all get=1 ... rmv=1 ok=1
:122728 [vmm_smoke] w25sm done: ini=1 get=1 ... drm=1
        (23 fields, all 1)
:122735 [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
```

Wire order strictly ascending =
init<get<snd<typ<stt<e2b<noe<nwt<frk<arm<syc<rcv<snw<rp
<lsp<fr2<brm<sc2<drm<rm2<rp2<rmv<all<census -- the
claimed causal chain. Every counted stage needle occurs
exactly once in the carrier. SOUND.

### Claim 2: the msq chain is a real syscall path, not stubs

The committed persona is a `-nostdlib` static `/init`
over raw syscalls (`w25_sc2`/`w25_sc3`/`w25_sc4`/`w25_sc5`
wrappers): syscall numbers re-checked against the x86_64
table (msgget=68, msgsnd=69, msgrcv=70, msgctl=71 --
correct); IPC constants re-checked (IPC_CREAT=01000,
IPC_EXCL=02000, IPC_NOWAIT=04000, MSG_NOERROR=010000,
MSG_EXCEPT=020000, IPC_RMID=0, IPC_SET=1, IPC_STAT=2 --
correct); errno literals re-checked (E2BIG=7, EAGAIN=11,
EINVAL=22, ENOSYS=38, ENOMSG=42, EIDRM=43 -- correct).
`w25_msqid_ds` is the real 120-byte `msqid64_ds` mirror
(perm@0..47, stime@48, rtime@56, ctime@64, cbytes@72,
qnum@80, qbytes@88, lspid@96, lrpid@100, unused@104/@112)
-- and the `stt` decode is internally consistent: after
`typ` consumed the type-2 message the queue holds {1,3},
qnum=2, cbytes=22 (10+12), lspid=1 (init pid sent), and
`lsp`'s lrpid=46 is the woken child's own pid with
rtime stamped. The queue got `CONFIG_SYSVIPC=y` for free
from the x86_64 defconfig (it is not in the fragment)
and the wire itself proves it -- `get id=0`, not -ENOSYS
(the sidecar's honest bound was not taken). SOUND.

### Claim 3: the emit-after-check contract and fail-mark
### non-aliasing are real

Every counted stage's mark emits only inside its
`if (x_ok)` block -- the F-W25SE-REV-2 class is NOT
repeated (get emits inside `if (get_ok)` at :331-332,
snd inside `if (snd_ok)` :348-349, and so on through
typ/stt/e2b/noe/nwt/syc/snw/lsp/sc2/rm2/rmv; `frk`/`fr2`
emit after fork success, `rp`/`rp2` inside nested wait4
checks, `rcv` inside `rc==11 && mtype==7`, `drm` inside
`rc==-W25_EIDRM`). Every fail literal rides
`w25sm fail <stage>`/`w25sn fail <stage>` -- the `fail`
token sits between prefix and stage name, so a counted
`w25sm <stage>` needle cannot alias a fail line. The
claimed corollary holds: ZERO `<stage> fail` exclusion
guards exist in the leg for this lane and none are
needed by construction. SOUND.

### Claim 4: the blocked-wait proof and go/ack serialization

A queue has no GETZCNT/GETNCNT analog, so the parent
proves the child's blocked `msgrcv` by polling
`/proc/<pid>/syscall` -- `sm_syscall_nr` parses the
leading digits of the syscall file's first field and
`sm_wait_msgrcv` polls at most 400 x 5ms; `syc`/`sc2`
emit only after a nr==70 read (70 = sys_msgrcv, twice
on the wire). The go/ack pair serializes both children:
each emits its arm mark then writes `a` on ack; the
parent reads ack before the staged syscall and again
after; `snw`/`rm2` emit post-ack (single COM1 writer).
Wire order confirms the serialization causally
(arm :58565 < syc :59790 < rcv :61114 < snw :62275 <
rp :63816; brm :67797 < sc2 :68991 < drm :70055 <
rm2 :71215 < rp2 :72777). SOUND.

### Claim 5: census machinery, merge scope, negative space

Twenty-three counter decls live in
`vmm_smoke/src/linux_leg.rs` (:12420-12442), scanned at
both uart sites (THR-arm ~:15801+, tail-flush mirror
~:20337+), `w25sm done` printed after the w25se block.
The merge window `e2a359498^1..e2a359498` is exactly
thirteen files: the loader limit line (provenance fold
only -- the syslog-kmsg union had already set
`limit: 4042`; the lane's identical 154-page measure
was a hold, not a bump), the persona trio + pack
script, the leg, and the claims/bookkeeping surfaces.
ZERO kernel/src/shared/libveridian bytes outside the
declared surfaces. Negative space: zero `w25sm fail` /
`w25sn fail` marks, zero vec=0xd, zero panic/Oops/BUG:
(the only `BUG` substrings are three `[TIMER DEBUG]`
lines :209-213). Vec records re-derived: exact
`vec=0xe ` lands six times (five `[HYP] w16 del` ty=3
page-fault deliveries + one `[vmm_smoke] w15 excd`
record :41842) and `vec=0xec` 87 times (w16-del 58,
w17 tail-dup 8, w17 demote 5, w10 inject 16) -- every
record a known HYP-delivery or injector class, zero
foreign. Foreign staged feeds (`w24 m fed` :9522,
`w25fp fed` :107482) are inert -- the persona only
ioctls /dev/ttyS0 for ECHO-off and never reads the
console. Live sibling censuses (w18/w19sb/w21/w23/
w25rtc/w25mf/w25fp/w25fm) print their own counters;
six unstarted persona sets print all-zero fields.
SOUND.

### Claim 6: stage_span chain + gates

The lane's verbatim measure (137 PT_LOAD (112+14+11),
demand 154 -> `limit: 4042`) is honestly recorded in
the loader chain with "lane measure recorded verbatim";
the integrator's fused re-measure (138 PT_LOAD
(113+14+11), demand 155 -> `limit: 4043`, healing the
msq+syslog union) is the live singleton. Re-measured on
this tree: the FEATURED union ELF (agent.ld,
`--features w22-virtio-console`) reads 113+14+11 = 138
PT_LOAD pages -- the heal's numbers are honest. Gates
re-run: real gcc `-Os -Wall -Wextra` persona build
emits exactly two -Wunused-function warnings
(w25_execve :191, w25_dup2 :162 in the shared header --
the sidecar claims warnings exist without a count,
honest); abi-freeze PASS; carrier-runner record
(`iter1_terminal_marker=observed`, misses=0, exit 0)
consistent. SOUND.

## Findings

### F-W25MSQ-REV-1 (n): the uncounted hush chain is
### misordered + under-disclosed

The claims surface names the wrong "first hush mark"
and omits a carrier artifact entirely. Persona emit
order is `w25nz printk-mute` (init.c :104) then
`w25nz echo-off` (:117) then `w25nz mounts` (:126).
On the wire the FIRST mark landed at :43187 mangled
WORSE than any disclosed mangle -- `[guest] ?veridian-ldd
guest:e w25ncz prhintk-omute  rc=1w` (the uncounted
prefix itself shredded to `w25ncz`, the keyword to
`prhintk-omute`, a stray `w` on the rc). Yet:

* TRACK-U `| w25-sysv-msq |` (:1267) calls :44359
  `w25nz echo-off` "**the first hush mark**" -- it is
  the SECOND.
* The impl sidecar's GOAL EVIDENCE (:17-23) opens the
  hush enumeration at :44359 and names only
  :44359/:45348 -- :43187 is absent.
* The lane doc names no hush marks at all.

The mute DID succeed (`rc=1` legible in the mangle --
post-mute printk silence is real), so this is a
disclosure + ordering defect, not an unproven claim
(cf. F-W25SE-REV-6, where the mute mark was absent
entirely). The `w25nz` prefix is uncounted by design
and every counted `w25sm`/`w25sn` mark landed intact --
evidence truth is unaffected. FIXED: the surfaces
enumerate the full three-mark uncounted hush chain
(printk-mute :43187 -> echo-off :44359 -> mounts
:45348) with the mute mark's own mangled wire form,
and no surface calls :44359 the first.
`defect_n_w25sm_rev1_hush_first_mark_misnamed` pins it.

### F-W25MSQ-REV-2 (m, integrator-owned): the post-merge
### heal re-committed the live-literal unsatisfiable class

Integrator heal `01789650c` (landed between the impl
merge and this review cut, to re-measure the
msq+syslog union and re-aim ~26 sibling pin literals
4041/4042 -> 4043) re-committed the
F-W25SE-REV-4(b) defect class a third time:

* `r_corr_w25_posix_mq::corr_rev2_stale_needle_not_live`'s
  tail cross-check now reads
  `assert_eq!(loader.matches("limit: 4043").count(), 0)`
  with the message "a stale 4038 limit row survives" --
  it counts the LIVE limit row, so it is unsatisfiable
  by construction (the same pin was re-committed
  4039 -> 4041 by the sem merge; now 4041 -> 4043).
* The same pin's audit-side assert
  `audit.contains("!loader.contains(\"limit: 4038\")")`
  was left naming a stale literal two supersessions
  old -- the heal itself honestly re-aimed am32's
  stale-side needle to 4042, so the corr assert fails
  on drift, not on the intended check.

The pin is already in audit-merge-34's new-red census
-- carried-red at tip, not a lane-added red (the heal
is part of the audited landing this review reads; the
msq merge's own title flagged the pending re-measure).
The am32 surface itself was honestly healed
(`matches("limit: 4043")==1` AND `!contains("limit:
4042")` -- satisfiable again). FIXED: the corr pin's
loader cross-check names a superseded literal (never
the live one) and its audit-side needle tracks the
current stale literal.
`defect_m_w25sm_rev2_heal_live_literal_recommitted`
pins it.

## Checked and waived

* The `ver1idian` byte-mangle class on the early wire:
  real and disclosed on the sidecar -- but see F-1 for
  the misnamed "first" mark.
* Lane-verbatim vs union-superseded stage_span numbers:
  the 137/154 -> 4042 chain entry is labeled verbatim
  lane measure; the live 138/155 -> 4043 is the
  integrator's fused re-measure -- both honest, and the
  heal's own re-measure reproduces on this tree.
* am34's own live-literal census and n-AM34-2 fd-notify
  tag asserts went red under the same heal's drift
  (frozen literals superseded) -- the documented
  expected-red supersession class; recorded, not
  charged (never edit a prior pin).
* `w25ncz`/`prhintk-omute` are uncounted hush bytes --
  the census machinery needs no guard for them (they
  cannot alias `w25sm`/`w25sn`).
* The `w24`/`w25fp` foreign feeds: inert by code (the
  persona opens /dev/ttyS0 solely for the ECHO-off
  ioctl) and by wire (no persona reads).
* gcc warnings under the -Os build: two real
  -Wunused-function hits on shared-header helpers the
  persona does not call; the sidecar's unquantified
  claim is honest.
* Sidecar "SECOND PASS" paired numbers (HEAD 10389+764
  vs BASE 10433+712 @ merge-base 2bc961864): consistent
  arithmetic (+8 = the impl pin's own test count); the
  raw runs are the lane's own and not re-executable
  verbatim at a different base.

## Defect pins (expected-red until a corr lane)

* `defect_n_w25sm_rev1_hush_first_mark_misnamed` --
  pins F-1: the sidecar must name printk-mute :43187
  and TRACK-U must stop calling :44359 the first hush
  mark.
* `defect_m_w25sm_rev2_heal_live_literal_recommitted` --
  pins F-2: the corr_rev2 tail cross-check must not
  count the live literal and the audit-side needle
  must name the current stale literal.

## Review bookkeeping

`kernel/tests/r01a-host/src/r_rev_w25_sysv_msq.rs` --
15 tests: 13 green re-derivation pins + 2 `defect_*`
pins asserting FIXED states (expected-red until corr).
Evidence: `kernel/logs/rev-w25-sysv-msq/`
(evidence-slices.log, source-audit.log,
suite-failed-diff.txt). Sidecar:
`kernel/logs/solo-integration/rev-w25-sysv-msq.cmd.txt`.
TRACK-U `| w25-sysv-msq-rev |` END row. lib.rs x3
(sorted MODS insert + pair-adjacent ROWS insert + END
decl append). .gitignore +2 negations
`!kernel/logs/rev-w25-sysv-msq/**/*.{log,txt}`.
ZERO kernel/src/shared/init/vmm_smoke/tools bytes
authored; ZERO impl-pin/doc/sidecar edits. US-ASCII on
all authored bytes.

## Corrective addendum (corr-w25-sysv-msq)

Both findings are addressed: F-W25MSQ-REV-1 on
`corr/w25-sysv-msq` (branched off the `wave1/integration`
tip `36c8ac12e` -- this review's own merge) and
F-W25MSQ-REV-2 already healed by the integrator inside
that same merge. Finding text above is unchanged; the
rows name where each correction landed. Every corr-side
fix is claim-text on the declared record surfaces --
zero code bytes in the lane delta, so no corrective
carrier re-run is owed and the committed carrier stays
the runtime evidence under the frozen pins.

| id | status | closure |
| --- | --- | --- |
| F-W25MSQ-REV-1 | CLOSED | All three claims surfaces now enumerate the full three-mark uncounted hush chain and name :43187 as the first hush mark with its own mangled wire form recorded verbatim: the impl sidecar's GOAL EVIDENCE opens the enumeration at :43187 (`[guest] ?veridian-ldd guest:e w25ncz prhintk-omute  rc=1w` -- prefix shredded to `w25ncz`, keyword to `prhintk-omute`, stray `w` on the rc; rc=1 legible = the mute landed) and labels :44359/:45348 the second/third hush marks; the `| w25-sysv-msq |` TRACK-U row names printk-mute (persona init.c :104) the first hush mark at :43187 and quotes the mangled wire verbatim, no longer calling :44359 the first; the lane doc's census+evidence section now enumerates the same chain (printk-mute :43187 -> echo-off :44359 -> mounts :45348) with the verbatim mangle. Re-derived in `corr_rev1_hush_chain_disclosed`. |
| F-W25MSQ-REV-2 | CLOSED (healed-by-integrator) | Integrator merge `36c8ac12e` re-aimed `r_corr_w25_posix_mq::corr_rev2_stale_needle_not_live`'s stale-side needles to superseded literals: the tail cross-check now counts `loader.matches("limit: 4042") == 0` (a superseded literal, never the live 4043) and the audit-side assert names `!loader.contains("limit: 4042")` -- am32's own stale needle, tracking the current supersession. The pin is satisfiable again and green at tip; verified green in this lane's paired run. Residual (recorded, not chased): this review's `defect_m_w25sm_rev2_heal_live_literal_recommitted` keeps its own cut-time re-anchor asserting the buggy shape `loader.matches("limit: 4043")` is present -- the heal falsified it, so the pin is unsatisfiable by construction (the F-W25SE-REV-4(b)/m-AM34-1 self-contradiction class); it stays red at both paired ends as a pin-authoring artifact -- a frozen defect assertion is never edited. Re-derived in `corr_rev2_healed_by_integrator`. |

Defect pins: `defect_n_w25sm_rev1_hush_first_mark_misnamed`
asserts the corrected hush-chain disclosure and flips
green on this branch; `defect_m_w25sm_rev2_heal_live_literal_recommitted`'s
FIXED-side asserts hold at tip (the healed
`r_corr_w25_posix_mq` state) while its own cut-time
re-anchor is unsatisfiable post-heal -- it stays red at
both paired ends, a carried pin-authoring artifact, not
a lane-added red. Zero edits to this file's findings and
zero edits to `kernel/tests/r01a-host/src/r_rev_w25_sysv_msq.rs`.
