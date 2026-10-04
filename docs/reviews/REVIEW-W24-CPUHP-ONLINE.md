# REVIEW: w24-cpuhp-online -- hostile independent re-derivation

Lane `rev-w24-cpuhp-online` (branch `rev/w24-cpuhp-online`).
Subject: `w24-cpuhp-online` merged on `wave1/integration` at
`683cc1ec5` (impl tip `c2da36f3f`, merge parents `c2da36f3f` +
`162de50d6`; impl's own base `99edf8e52`). Doc
`docs/tracku/W24_CPUHP_ONLINE.md`; canonical carrier
`kernel/logs/w24-cpuhp-online/carrier-release.host-smp1-m768.log`;
sidecar `kernel/logs/solo-integration/w24-cpuhp-online.cmd.txt`;
impl pin `kernel/tests/r01a-host/src/r_w24_cpuhp_online.rs`.

Basis: independent re-derivation from the committed carrier bytes
(29,659 lines, sha256
`a9bc28bd607376cf0671a9173a0b9c2bb5711da9fa7887e92a97ec2ccf8a1250` --
byte-exact against the committed `.cmd.txt` record and the impl
sidecar; `iter1_terminal_marker=observed`, `exit_status=0`), the
merged `vmm_smoke/src/linux_leg.rs` +
`vmm_smoke/src/linux_leg/smp_entry.rs` +
`vmm_smoke/src/boot/consumer.rs` sources, the untouched
`kernel/src/cap/space.rs` inject-door contract and the
`libveridian/src/syscalls.rs` syscall surface, and the lane delta
at the impl's own base `99edf8e52..c2da36f3f` -- never the lane
doc's own narration. The impl pin's own gates hold on the merged
tip: all 7 `#[test]`s green under the host suite.

## VERDICT: SOUND -- 0 critical / 0 major / 0 minor / 2 notes

Every load-bearing claim re-derives SOUND from committed bytes
and merged sources: the sync-state walk is byte-exact and ordered
(`w24 sync va=0xffff88800f318018` resolve -> `v=1` KICKED ->
`v=3` ALIVE -> `v=4` SHOULD_ONLINE -> `v=5` CPU_ONLINE); the
AP->BSP call-function IPI is bridged end to end (three `w24
xipi dm=0 vec=0x0xfb` sends, all three delivered -- two via the
park-wake path `w23 inj src=wake vec=0x0xfb`, one via the
serviced path `w23 inj src=ipi vec=0x0xfb @exit=2924`; the w23
ledger closes `ipi=1 wake=4`); the three closed layers are all
vmm_smoke-only with zero kernel/src/shared/init/tools/libveridian
bytes in the lane delta; the census is byte-exact and the
per-vCPU counters are genuinely distinct; the AP-HLT-frontier
bound is mechanism-correct (the inject door takes vm+vector,
every >=32 commit broadcasts by contract) and honestly named (the
run stopped at the HLT exit and said so). Two note-grade findings:
the remote-IPI mailbox is single-slot end to end with silent
overwrite on both ends (F-1), and the bound's absolute phrasing
"no AP-targeted wake source" omits `SYS_VCPU_KICK`, a scoped poke
that exists but carries no vector (F-2). Neither touches the
verdict: no misreport occurred on this run and the bound's
load-bearing conclusion stands.

## Per-claim re-derivation

### (1) THE SYNC-STATE WALK -- VERIFIED verbatim + ordered

Carrier `w24 sync` lines, in order:

```
:27184  w24 sync va=0xffff88800f318018 off=0xffff88808bb8c000
        this_off=0xffff88808bb8c000 apva=0xffff88800f318018
        gs=0x0 alt_this=0x0 altva=0xffffffff8378c018
:27185  w24 sync v=1 n=1            (KICKED)
:27669  w24 sync v=3 n=26           (ALIVE)
:27689  w24 sync v=4 n=27           (SHOULD_ONLINE)
:29263  w24 sync v=5 n=214          (CPU_ONLINE)
```

The probe's VA math re-derives exactly:
`W24_CPUHP_STATE_VA(0xffffffff8378bfe0) + off(0xffff88808bb8c000)
+ 0x38 (the ap_sync_state field offset inside cpuhp_state) =
0xffff88800f318018` -- matches the printed `va=` to the byte.
`apva == va`: the AP's own `gs:this_cpu_off` resolution lands on
the canonical percpu cell -- the LAPIC-id fix made visible. The
cpuhp enum decode (DEAD/KICKED/SHOULD_DIE/ALIVE/SHOULD_ONLINE/
ONLINE = 0..5) is correct: v=1/3/4/5 = KICKED/ALIVE/
SHOULD_ONLINE/ONLINE exactly as the doc narrates. `n=` is the
AP's own entry counter (entries printed on change only);
v=1..v=5 monotonically ordered n=1 < 26 < 27 < 214.

### (2) THE IPI BRIDGE -- VERIFIED, delivery accounting closed

Three `w24 xipi dm=0 vec=0x0xfb` sends: :28982 (n=174), :29291
(n=216), :29515 (n=230). The doc's committed ledger quotes the
first verbatim. All three are delivered:

```
:29127  w23 inj src=wake vec=0x0xfb @exit=2907  (park-wake, fwd #1)
:29264  w23 inj src=wake vec=0x0xec @exit=2910  (park-wake, BSP
                                               own deadline)
:29333  w23 inj src=wake vec=0x0xfb @exit=2913  (park-wake, fwd #2)
:29380  w23 inj src=wake vec=0x0xec @exit=2915  (park-wake, BSP
                                               own deadline)
:29566  w23 inj src=ipi  vec=0x0xfb @exit=2924  (serviced, #3)
```

The `w23 done` ledger closes it: `ipi=1 wake=4` -- four park-path
wake commits (two forwarded call-function vectors vec=0xfb src=3,
two BSP deadline wakes vec=0xec src=2) plus one serviced-path IPI
delivery. 3/3 sends delivered, no coalescing loss on this run.

### (3) THE THREE CLOSED LAYERS -- VERIFIED at merged source

Lane delta `99edf8e52..c2da36f3f`: 15 files -- three production
(`vmm_smoke/src/boot/consumer.rs`, `vmm_smoke/src/linux_leg.rs`,
`vmm_smoke/src/linux_leg/smp_entry.rs`) plus doc, pin, TRACK-U,
.gitignore, sidecar, carrier+gate logs. Zero bytes under
`kernel/src`, `shared`, `init`, `tools`, `libveridian` -- the
broadcast door contract is untouched kernel truth.

1. **Shared-door deadlock fix (park-poll interleave).** The
   kernel contract at `kernel/src/cap/space.rs`: `vm_inject_
   interrupt(root_cnode, vm_cptr, vector)` takes no vCPU arg
   (:11314), refuses `InjectOccupied` while ANY latched vCPU's
   staged slot is occupied (:11404), and every >=32 commit is "a
   broadcast by definition" (:11422) looping `inject_interrupt_
   vcpu` over all latched vCPUs (:11442). The leg's fix runs the
   AP's slice inside the BSP's halt-park poll: `smp.step(..., &mut
   *park.lapic, ...)` at linux_leg.rs:12633-12648, counters
   `w24_park_steps`/`w24_park_commits`/`w24_park_refused`
   (:8883-8887) printed verbatim `park_steps=188 park_commits=4
   park_refused=24` at :29639. The interleave lets the parked
   BSP's AP-side head age the staged ext-int past the door so the
   wake commits land -- 24 refusals counted honestly, 4 commits
   delivered. Prior state at `99edf8e52` had no AP step inside
   the park poll; the interleave is new lane machinery, and its
   honest `park_refused` counter records the door fighting back
   rather than masking it.
2. **LAPIC-id format correctness.** `local_apic_id()` at
   consumer.rs:1331-1338 normalizes `raw >> 24` when
   `!x2apic_enabled()` (apic_base bit 10); the LAPIC_ID MSR read
   at :1262 returns the normalized id; the ICR write encodes `id
   << 24` at :1212 -- read and write round-trip the xAPIC
   format; the physical-destination decode `dest == id & 0xff`
   at :1405 compares like with like. Prior state at `99edf8e52`
   read the raw xAPIC-register shape on the x2APIC path -- the
   fix is present and correct.
3. **Broadcast-storm gate + APIC-bus mailbox.** `ap_broadcast_
   noisy()` at smp_entry.rs:169-171 = `phase == Phase::Active &&
   sync_last < 5`; the recurring-wake commits are parked under it
   at linux_leg.rs:10345-10395 (`rf & 0x200 != 0 && !ap_noisy`),
   :10498, and the park path :12702-12715; NMI rides ungated and
   the `ipi` latch is never gated (`!ap_noisy ||
   pending_ipi().is_some()` at :12715) -- matching the doc's
   claim that the forward carries the AP's own progress signal.
   The mailbox: `remote_ipi: Option<(u8,u8)>` at consumer.rs:920;
   the send arm latches `(dm, vector)` for dm 0|1 (vector>=16)
   and dm 4 (:1497-1511); `take_remote_ipi` :1770 /
   `latch_remote_ipi` :1783; `smp.step()` drains AP->BSP and
   prints `w24 xipi` at smp_entry.rs:342-351. Prior state at
   `99edf8e52` was census-only (`icr_remote` count, no latch) --
   the "no APIC bus" claim and the fix are both verified.

### (4) CENSUS -- VERIFIED byte-exact, per-vCPU distinct

```
:29621  ext-smp done: icr=4 init=1 deassert=1 sipi=2 drop=1
        vector=0x99 bsp-attempts=2926 bsp-exits=2926
        ap-attempts=236 ap-exits=236 ap-failures=0
        rip-changes=186 protected=1 long=1 cpl3=0
        bound=AP-HLT-frontier
```

Matches the doc's committed numbers to the byte. The counters
are genuinely per-vCPU: `smp.bsp_entries += 1` counts BSP vmenters
at linux_leg.rs:9537 while `self.entries`/`self.exits`/
`self.failures` live on the `Ap` struct (smp_entry.rs:197-212).
The AP's 236 exits are real work: the printed AP exits show
real-mode `verify_cpu` at cs=0x9800, LAPIC MMIO exits (SVR/TPR
= `setup_local_APIC` classes), the tsc-sync xipi sends, and the
final HLT. `protected=1 long=1 cpl3=0` is consistent with kernel
code. `rip-changes=186` counts unique-rip transitions among 236
exits -- plausible, and 186 <= 236.

### (5) THE NAMED BOUND -- VERIFIED mechanism-correct + honestly
###     named

The bound is real on both halves:

- **Mechanism**: the only interrupt-delivery door is
  `vm_inject_interrupt(vm_cptr, vector)` (syscalls.rs:1020) --
  vm+vector, no vCPU arg; kernel-side it is "a broadcast by
  definition" for >=32 (space.rs:11422). A BSP->AP call-function
  IPI sent through it would stage the vector on CPU0 as well --
  the spurious-fire the doc names. The bound is a property of
  the untouched kernel contract, not of lane code.
- **Honesty**: the run stopped at the AP's first
  `VCPU_RUN_EXIT_HALT` with `ext-smp AP bound: AP-HLT-frontier`
  printed exactly once (:29620), the census line carries
  `bound=AP-HLT-frontier`, and no fabricated post-HLT progress
  is claimed. The bound names the frontier it hit rather than a
  fabricated success.

### (6) BOOKKEEPING -- VERIFIED

sha256 `a9bc28bd...1250` + 29,659 lines recompute byte-exact
against the committed `carrier-release.host-smp1-m768.cmd.txt`
record and the impl sidecar; sorted MODS/ROWS (mod
`"r_w24_cpuhp_online"` at :12286, row `"| w24-cpuhp-online |"`
at :13164); `pub mod r_w24_cpuhp_online;` END decl at :20677;
`.gitignore` negation `!kernel/logs/w24-cpuhp-online/**/*.log`
present; US-ASCII on all authored files; impl gate logs
(abi-freeze PASS, vmm-check PASS, rustfmt honest declines)
committed; 7 impl pins all green on HEAD.

## Findings

- **F-W24CH-REV-1 (n)** -- the remote-IPI mailbox is single-slot
  end to end with silent overwrite at both ends. Sender side:
  `self.remote_ipi = Some((dm, vector))` (consumer.rs:1506/:1509)
  overwrites an undrained send -- a second ICR write before the
  next `smp.step()` drain silently drops the first. Receiver
  side: `latch_remote_ipi` writes `self.ipi = Some(vector)`
  unconditionally (:1790), overwriting any pending
  different-vector latch (self-IPI, MSI-forwarded, or an earlier
  remote forward) with no drop count and no print. On this run
  nothing was lost -- sends were serialized one ICR per step and
  every send was dm=0 vec=0xfb -- but the machinery the lane
  introduced can silently drop a real send, and same-vector
  overwrite hides behind real APIC IRR coalescing semantics.
  FIXED: a counted/printed drop (e.g. a `w24 ipi_drop` census
  field) or a queued latch that preserves distinct pending
  vectors.
- **F-W24CH-REV-2 (n)** -- the bound's absolute framing "the
  model has no AP-targeted wake source" omits `SYS_VCPU_KICK`
  (syscalls.rs:808): a vCPU-scoped poke exists and the leg
  itself uses it for virtio drains -- but it carries no vector,
  producing only a `VCPU_RUN_EXIT_KICK` exit treated as a no-op
  (smp_entry.rs:331 `{}`), so a kick wakes nothing the guest can
  observe: HLT re-exits on re-entry and the call-function vector
  is never delivered. The bound's load-bearing conclusion (no
  AP-targeted interrupt delivery) is correct; the record should
  name the kick and why it cannot carry the vector so the bound
  is airtight against the syscall table's own surface. FIXED:
  the doc/sidecar bound text names `SYS_VCPU_KICK` as the
  scoped-but-vectorless door.

## Checked and waived

- "calibrate path" in the census narration (doc :112) -- not
  independently evidenced: the `w24 calloops`/`w24 stk` probes
  are gated `entries % 512 == 0` and never fired on this
  236-entry run. Consistent class, not falsified: 203 unprinted
  exits leave ample room and the LAPIC-mmio + tsc-sync + online
  + HLT classes are all evidenced. The claim is
  mechanism-grounded, waived.
- `w24 altsync v=0 n=1` single read (:27186) -- the alt probe
  resolves at entry 1 while the AP's gs is still 0, degenerating
  to the template/BSP cell (`altva=0xffffffff8378c018`); it
  fired once proving it is live, then correctly stayed silent
  (the apsync watch resolved `apva == va`, suppressing it). The
  third-eye heuristic is a guard for the gs-is-garbage case;
  waived.
- Doc ledger quotes `xipi ... n=174` only; the carrier carries
  three sends (174/216/230) all delivered -- the ledger quotes
  the first verbatim, consistent.
- BSP-side `remote_ipi` latch accepts BSP->AP sends into a slot
  nothing drains -- out of scope by the lane's named design
  ("drains only onto `bsp_lapic`"); no regression vs the prior
  census-only behavior (the send still counts `icr_remote`); a
  future reader could misread the stale slot but nothing
  consumes it. Waived under the bound.
- `icr=4` on the census line counts AP-side ICR writes (3 remote
  sends + 1 other class); not independently itemized but
  consistent. Waived.
- rustfmt let-chain declines in the impl gate log -- correct per
  lane rule (no rustfmt on mod-declaring files). Waived.

## Defect pins

`defect_remote_ipi_single_slot` and `defect_bound_names_kick`
assert the FIXED state of the two findings (expected-red until a
corr lane heals them; corr leaves the pin file byte-identical).

## This lane's pins

`kernel/tests/r01a-host/src/r_rev_w24_cpuhp_online.rs` -- green
re-derivation pins (carrier sha/lines recompute, ordered sync
walk, xipi sends + all-three deliveries, storm-gate/LAPIC-id/
park-interleave source needles, per-vCPU census fields, bound
honesty, lane delta zero-production-bytes, docs/sidecar records,
sorted admits, US-ASCII, rev bookkeeping) + the two defect_* pins
above. Evidence: `kernel/logs/rev-w24-cpuhp-online/`
(`evidence-slices.log`, `source-audit.log`, `suite-failed-diff.
txt`); sidecar `kernel/logs/solo-integration/rev-w24-cpuhp-
online.cmd.txt`; TRACK-U row `| w24-cpuhp-online-rev |`.

## Corrective addendum (corr-w24-cpuhp-online)

| id | status | closure |
| --- | --- | --- |
| F-W24CH-REV-1 | CLOSED | the mailbox is no longer a single-slot silent overwrite: the sender's `remote_ipi` head is backed by a bounded FIFO (`remote_ipi_q`, cap 4) that `take_remote_ipi` drains in arrival order, and the receive latch routes fixed/Lowest vectors through an IRR-style pending set (`ipi` front + `ipi_q`, cap 8, same-vector coalescing); a push past either bound counts `remote_ipi_drop`/`ipi_drop`, printed `xipi_drop=`/`ipi_drop=` on the ext-smp census. |
| F-W24CH-REV-2 | CLOSED | the impl lane doc names `SYS_VCPU_KICK` beside the bound: the scoped-but-vectorless poke (`pub fn vcpu_kick(vcpu_cptr: u64)`) is issued only to the BSP vcpu (w15 watchdog), the AP's KICK exits are a counted census field (`kicks=` -- zero on this carrier), and the kick carries no vector so it cannot deliver the call-function IPI; the bound stands. |

Defect pins: `defect_n_w24ch_rev1_remote_ipi_single_slot` and
`defect_n_w24ch_rev2_bound_names_kick` flip green on the real
fixes above. The review pin file and this doc's findings
sections are byte-identical -- this addendum is append-only.
