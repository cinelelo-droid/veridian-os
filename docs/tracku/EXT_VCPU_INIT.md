# ext-vcpu-init -- target delivery contract

Assigned base: 9c098e0c1981b9cde0919d279a9e9fc1861169a7. Final paired base:
72815418418f9551a6d0feb73e1781c13e7484c3. Branch: feat/ext-vcpu-init.

The approved row 94 SYS_VM_VCPU_INIT is additive to row 93. Its register map,
authority, refusal codes, BSP policy, WaitSipi fence and SIPI-release phase are
normative in docs/ring0/VM_VCPU_INIT_CONTRACT.md. The new phase occupies RDX in
the new row; no existing signature changes. The section 13 amendment records
the changed const twins, dispatch body/arms/members and freeze doc hash.

The source extractor compiles the live target clear, capability operation,
active-runner refusal, target latch, WaitSipi run gate, SIPI release, VMX
INIT projection and prior merged products into one executable driver. The
preserved F-SMP-1 assertion is copied verbatim and evaluated after the live
operation. Its fixed witness covers 512 vector/reporter cases. The 24,576
guard cases cover root, cap, CDT, rights, selector, phase, active, dying,
entered and kicked states across three vCPUs; every refusal is unchanged.

The target delivery product closes at 10,268 states and 726,876 attempted
transitions. It preserves the VM shadow and byte-equal sibling state. The
merged lock extension closes at 513 states/1,373 transitions, with 130 active
refusals and 40 protected half-commit states; the focused target protocol is
105/170 with 9 active refusals and 63 protected partial states. The INIT
lifecycle is 613/3,404 and extended VMCS closure is 2,278/19,532, with zero
nested-NMI or stale-CR violations. The prior 4,178/289,896 delivery,
244/710 lock, 4,032 IPI, 256 reflection and 2,040 capacity products re-pass.

The fused carrier solicited warm INIT after 12 AP exits. Phase 0 discarded one
staged head and one nonzero age, set WaitSipi, and left the BSP progressing
(3,534 to 3,538 exits). Phase 1 released the fence and re-entered at vector
0x99. The final census has warm-attempts=1, warm-commits=1, warm-restarts=1,
warm-refused=0 and ap-failures=0. After restart the AP reached preemption-timer
exits at RIP 0x101c/0x1018. The honest bound is entry-budget: there is no claim
of post-INIT AP userspace or complete architectural register reset. Carrier
ASCII evidence sha256 is
51178d208a4dd0f1837c39a82593de36f0693a90f762643b39611d8794219261. The
runner-recorded raw hash and the mechanical transliteration receipt are in
hashes.txt; the cited ext-smp lines are unchanged.
An earlier integration also advanced the AP carrier telemetry and entry
budget. Its union preserves the warm-INIT path and the new AP telemetry.
The paired full suite at source HEAD c3dc41cf559a9a99c0de47331212b2f9afcb57ed
was repeated: base 9838 passed / 656 failed / 19 ignored; head 9823 passed /
678 failed / 19 ignored. Sorted comparison gives 23 added, one healed, and
655 shared failures. Incoming TCP-listen correction heals all five review
defects on both sides and adds one shared head-relative scope pin:
base's merge-point diff is empty; head rejects authorized row94 production.
Every name is classified in post-tcp-corr-classification.txt below.
Those receipts have the post-tcp-corr- prefix;
the preceding suite receipts remain unchanged.

At the preceding pair all eight TCP bulk pins passed. Five older process/RTC
staging pins now fail on both sides: their 4021 loader limit literals differ
from the incoming 4022 limit. Every name is listed in the shared receipt;
assertions are unchanged. The older defect_am12_1_dup_loader_arm now passes
on both sides: integration re-aimed the census to the live 5127 loader lines.
The defect assertion is unchanged. The preceding TCP pair's shared change
was +5 -1 = +4; both defect-am31 fixed-state pins now also pass on base/head.
The audit adds two shared reds: merge_unions_verified expects 797 TRACK-U
rows versus 806 on base and 807 on head; sanctioned_supersessions_honest
still expects limit: 4021 versus the incoming 4022. Its other eight tests
pass on both sides, including loader recount, sorted MODS and bookkeeping.
These old snapshot literals remain unchanged. The prior audit pair added
two shared failures; the current shell/review pair adds another eight.
The incoming RTC correction makes all four unchanged RTC defect pins green
on both sides. Its seven corrective pins pass on base; six pass on head,
with corr_scope_zero_production_bytes rejecting the authorized row-94
kernel/shared/libveridian/VMM changes relative to the merge-base. This is
the 22nd added scope failure. The process review's impl_scope_and_lane_bookkeeping
is now shared: its 29b796009..HEAD zero-production predicate rejects the RTC
persona on base and that persona plus row-94 changes on head. All seven
process review note pins remain shared expected-red. Exact panic/file lists
are retained in both receipts; no assertion was edited.

The earlier-composition carrier rerun at base 16dd14b4f is
carrier-resumed.log. Verbatim:

```text
[VM] SYS_VM_VCPU_INIT target=1 phase=0 req=1 init=1 sipi=0 busy=0 bsp=0 refused=0 ok=1 head=1 code=0 tail=0 age=1 exc=0 pfq=0 hlt=0 wait=1
[vmm_smoke] ext-smp warm INIT committed: WaitSipi=1 bsp-attempts=2890 ap-exits=12
[VM] SYS_VM_VCPU_INIT target=1 phase=1 req=2 init=1 sipi=1 busy=0 bsp=0 refused=0 ok=1 head=0 code=0 tail=0 age=0 exc=0 pfq=0 hlt=0 wait=0
[vmm_smoke] ext-smp AP entry: cs-base=0x99000 rip=0
```

AP exit 256 is observed after release. This rerun was externally stopped
at 2026-10-04T11:13:57Z: the runner checks its 300-second deadline only
after a read timeout, so continuous VMX output exceeded the budget.
No terminal marker or final AP census was observed. The runner returned 1
before writing its sidecar; carrier-resumed.cmd.txt records the observation
bound. This is additional evidence beside the earlier complete entry-budget
carrier. Scheduled AP userspace and AMD runtime remain unexercised. The raw
hash is retained in raw-normalization-hashes.txt; the normalized rerun hash
is 54d5e71d4a23680059b09ccf8c578e001030f8fb4480308a4fbfdd1fc1602d1a.

The legacy r_ext_smp_ipi F-SMP-1 assertion now passes. Its authorized
extractor adapter executes the source-derived target operation before the
unchanged assertion; the prior two-vcpu.rs evidence and assertion body remain
unchanged. The paired suite records this pin as the single healed failure.
Other residuals are the shared
shadow contract (old external broadcast candidates remain VM-owned), no AMD
runtime carrier, and the named AP frontier. SVM source and feature compilation
cover its delivery-surface reset. Evidence and paired attribution are under
kernel/logs/ext-vcpu-init/. The 18 added failures are frozen review or
corrective scope predicates rejecting this authorized lane, including
W24/W25 predicates whose checked ranges now include these production bytes.
Clippy stops at the same shared sched_gate redundant-comparison error on the
paired base and head; both logs are retained. Kernel checks, all seven INIT
pins and scoped formatting pass. SMP is 10 pass/1 expected-red bookkeeping
literal; VMCS is 4 pass/1 superseded END literal.

The initial gated --amend bake passed. The current freeze guard exits 0 on
both paired base and HEAD: upstream restored the immutable ee1cbf3a marker
as an honest one-cell ledger row. No owned record repair or guard bypass.
Latest receipts are post-tcp-corr-freeze-base.log and
post-tcp-corr-freeze-head.log; both end with frozen surface identical to
committed manifest. The base raw log retains a nonfatal older provenance
diagnostic before final PASS. Historical failed receipts remain unchanged.

The preceding integration carries W25 TCP bulk's packet producer, net persona,
and loader stage span 3888..4022. Kernel/shared/libveridian bytes, target
INIT/startup/VMCS engines, prior assertions and carrier runner remain
byte-identical to 8a40788bc. The TCP producer's added/deleted lines are
byte-identical to integration; the warm solicitation call is retained.
Incoming report, pins, carrier logs, persona and loader are preserved from
integration. All target INIT and regression products were re-extracted
and retain the counts above; the focused results remain 7/0 INIT, 10/1 SMP
and 4/1 VMCS. Previous receipts retain their recorded composition bounds.

The preceding source composition was exercised in post-tcp-carrier.log:

```text
[VM] SYS_VM_VCPU_INIT target=1 phase=0 req=1 init=1 sipi=0 busy=0 bsp=0 refused=0 ok=1 head=1 code=0 tail=0 age=1 exc=0 pfq=0 hlt=0 wait=1
[vmm_smoke] ext-smp warm INIT committed: WaitSipi=1 bsp-attempts=2890 ap-exits=12
[VM] SYS_VM_VCPU_INIT target=1 phase=1 req=2 init=1 sipi=1 busy=0 bsp=0 refused=0 ok=1 head=0 code=0 tail=0 age=0 exc=0 pfq=0 hlt=0 wait=0
[vmm_smoke] ext-smp AP entry: cs-base=0x99000 rip=0
```

Post-release AP exits 13..32 and 128 printed. The external 420-second build/run
wrapper returned 124 at 2026-10-04T13:42:29Z; continuous serial again kept
the runner outside its configured 300-second read-timeout deadline branch.
No terminal marker, final census or AP exit 256 was observed. This is warm
commit/restart evidence with an external observation bound, not a completed
carrier. The runner used existing hash-pinned guest inputs; no new TCP guest
persona exercise is claimed. Exact command and raw/normalized provenance
are in post-tcp-carrier.cmd.txt and hashes.txt. No AP userspace/AMD claim.

The preceding integration adds audit-merge-31 records, pins and bookkeeping,
including its MODS sort repair. Incoming records and every prior assertion
are preserved verbatim. All production, guest personas, carrier runner and
INIT/VMCS engines are byte-identical to 947365caa. The products and gates
were re-derived; no new carrier was run for this audit-only composition.
Runtime evidence retains the exact previous bounds recorded above.

The preceding integration adds W25 guest shell and the TCP bulk review. All
seven shell pins pass on both sides. TCP review is 9 pass/4 fail on both
sides: the three fixed-state note pins stay expected-red; its unchanged
f33dcba50..HEAD zero-production predicate also rejects the incoming shell
loader/persona/pack/VMM on base and that scope plus row 94 on head. Four
older review scope pins (W24 DNS/HVC0/multi-conn and W25 block-write) now
reject the loader provenance on base as well as this lane on head. Exact
names and panic file lists are in post-shell-classification.txt and both
suite receipts. No prior assertion or incoming evidence was changed.

Kernel/shared/libveridian, INIT/VMCS extraction and carrier runner remain
byte-identical to 65708ec8e. Incoming loader/persona/pack/report/pins/logs
are byte-identical to integration; the VMM union differs only by the
previous smp.solicit_warm call. New VMM feed code is w22-virtio-console
gated. The carrier passes only ext-smp-ipi, with no default feature;
post-shell-source.log re-derives that cfg (w22-virtio-console is absent).
Both ext-smp-ipi and ext-smp-ipi,w22-virtio-console VMM checks pass. No new
carrier was run for that composition; its seven pins reparse committed
shell evidence, and prior warm-INIT runtime bounds remain unchanged.

The preceding integration adds W25 exit-freeze instrumentation and replaces
the deadline-paced watchdog with a fused-clock yield nap plus courtesy
receive. This source is active in the ext-smp-ipi carrier. Incoming source,
seven pins, report, sidecar and raw CRLF logs are preserved; the VMM delta
to integration remains exactly smp.solicit_warm. Kernel/shared/libveridian,
runner, INIT/VMCS engines and prior assertions are unchanged from c8717b9c1.
All seven new pins pass on both sides, and all three failure sets are
byte-identical to post-shell: 18 added/1 healed/643 shared. Full products
and plain/feature/console checks re-pass. post-exit-source.log records
equality and hashes. The scoped merge whitespace check passes; a full
merge-base scan reports protected prior CRLF carrier logs, diagnostic
blanks and a focused EOF blank. Those receipts have not been rewritten.
The incoming sidecar's exact W22-console release build also passes:
VMM_SMOKE_FEATURES=w22-virtio-console cargo build -p vmm_smoke
--target x86_64-unknown-none --release --features w22-virtio-console.
Its separate receipt is post-exit-vmm-w25-build.log.

The preceding watchdog composition was rerun in post-exit-carrier.log:

```text
[VM] SYS_VM_VCPU_INIT target=1 phase=0 req=1 init=1 sipi=0 busy=0 bsp=0 refused=0 ok=1 head=1 code=0 tail=0 age=1 exc=0 pfq=0 hlt=0 wait=1
[vmm_smoke] ext-smp warm INIT committed: WaitSipi=1 bsp-attempts=2898 ap-exits=12
[VM] SYS_VM_VCPU_INIT target=1 phase=1 req=2 init=1 sipi=1 busy=0 bsp=0 refused=0 ok=1 head=0 code=0 tail=0 age=0 exc=0 pfq=0 hlt=0 wait=0
[vmm_smoke] ext-smp AP entry: cs-base=0x99000 rip=0
```

Post-release AP exits 13..32 and 128 are observed. The outer 420-second
build/run wrapper returned 124 at 2026-10-04T14:49:28Z; continuous serial
again exceeded the configured 300-second read-timeout-branch deadline.
Runner sidecar, final census, terminal marker and AP exit 256 are absent.
The last vmlaunch line is an observation endpoint, not a proved arm wedge.
post-exit-carrier.cmd.txt pins existing guest inputs and staged artifacts;
latest shell persona was not rebuilt. Target reset/restart was reached;
no post-reboot virtio-stall signature requiring a W20 control was observed.
No new completed-carrier, AP userspace or AMD runtime claim.

The preceding integration adds W25's reverse BSP-to-AP IPI mailbox bridge,
raw LAPIC latch reads and teardown probe. These are active under ext-smp-ipi.
Kernel/shared/libveridian, INIT/startup/VMCS engines, prior assertions and
carrier runner remain byte-identical to 62399e67b. Incoming implementation,
reviews, pins, sidecars and raw logs are preserved; post-inject-source.log
records equality and source hashes. The linux_leg.rs delta to integration
is exactly the warm solicitation call; smp_entry.rs retains target INIT
alongside the incoming bridge and probe. All graph counts remain unchanged.

The preceding paired sets add four failures to the preceding 18: the W25
inject implementation and two new review scope predicates reject the
authorized row-94 kernel/shared/libveridian/VMM files; the inject review's
commit_door_surface_enumerated expects 130 SYS_ constants while row 94
makes 131. Twelve new shared failures consist of eleven incoming fixed-state
defect pins (guest-shell 3, exit-freeze 6, vCPU-inject 2) and guest-shell
review scope rejecting the later incoming AP bridge on both sides. No
assertion is edited to satisfy those predicates. In particular, incoming
exit-freeze review disputes its timer-death explanation and identifies
watchdog-silence ambiguity; this lane makes no claim to resolve those
findings or to prove a VMCS-arm wedge from an observation endpoint.

The active bridge composition was rerun in post-inject-carrier.log:

```text
[VM] SYS_VM_VCPU_INIT target=1 phase=0 req=1 init=1 sipi=0 busy=0 bsp=0 refused=0 ok=1 head=1 code=0 tail=0 age=1 exc=0 pfq=0 hlt=0 wait=1
[vmm_smoke] ext-smp warm INIT committed: WaitSipi=1 bsp-attempts=2901 ap-exits=12
[VM] SYS_VM_VCPU_INIT target=1 phase=1 req=2 init=1 sipi=1 busy=0 bsp=0 refused=0 ok=1 head=0 code=0 tail=0 age=0 exc=0 pfq=0 hlt=0 wait=0
[vmm_smoke] ext-smp AP entry: cs-base=0x99000 rip=0
```

Post-release AP exits 13..32 and 128 are observed. Outer 420-second
wrapper status 124 at 2026-10-04T15:31:48Z; runner sidecar, terminal marker,
final census, AP exit 256 and teardown probe are absent. The final vmlaunch
line is an observation endpoint. post-inject-carrier.cmd.txt pins exact
command, guest inputs and staged artifacts; latest shell persona not rebuilt.
No completed-carrier, AP userspace, AMD or teardown-probe runtime claim.

The preceding integration carries corr-w25-exit-freeze's claim-surface repairs:
the timer bail re-arms and needs sustained contention to freeze the clock;
sentinel silence remains ambiguous outside the deadline-lapse class;
carrier wording and exact census/tail numbers are corrected. All six
unchanged review defect pins pass on paired base and head. Corrective pins
are 9/0 on base and 8/1 on head: corr_scope_zero_production_bytes rejects
this authorized row-94 production scope, becoming the 23rd added failure.
No other failure-set delta from the preceding pair. Incoming fixes, review
addendum, pins, logs and sidecars are preserved; no assertion edits.
All production, persona, runner and INIT/VMCS engine bytes equal f123f6155;
formal products re-pass. No new carrier for this claim/pin-only union:
post-inject-carrier.log remains the bounded restart observation on equal
runtime source. Freeze still fails on exact base and head; push withheld.

The preceding integration adds TCP-listen model/persona/loader stage-span work and
corr-w25-vcpu-inject's comment/claim corrections. Incoming artifacts and
raw logs match integration; no prior defect assertion is changed. Kernel,
shared, libveridian, runner and INIT/VMCS engines equal f8e38df2c; products
re-pass. linux_leg.rs delta to integration is exactly the warm solicitation;
smp_entry.rs retains target INIT beside the corrected comments and bridge.

The two unchanged vCPU-inject review defect assertions now pass on both
sides. Two old impl scopes now fail on base too and move from added to
shared. Added predicates replace them: the new corrective ABI census
expects 130 SYS_ rows versus approved 131; TCP-listen's frozen scope rejects
row-94 production. Three other new shared failures are two old TCP-bulk
4022 staging literals superseded by measured 4024, and the corrective scope
snapshot (base empty comment delta; head row-94 kernel/shared/libveridian).
The added count stays 23; shared 649 + 5 - 2 = 652; healed set unchanged.
INIT 7/0, SMP 10/1 old END, VMCS 4/1 old END, corrective inject 3/2 and
TCP-listen 9/1. Plain/feature/console/release/format checks pass; paired
clippy and freeze retain the same errors. Assertions remain untouched.

Runtime source changed, so the carrier was rerun in post-listen-carrier.log:

```text
[VM] SYS_VM_VCPU_INIT target=1 phase=0 req=1 init=1 sipi=0 busy=0 bsp=0 refused=0 ok=1 head=1 code=0 tail=0 age=1 exc=0 pfq=0 hlt=0 wait=1
[vmm_smoke] ext-smp warm INIT committed: WaitSipi=1 bsp-attempts=2901 ap-exits=12
[VM] SYS_VM_VCPU_INIT target=1 phase=1 req=2 init=1 sipi=1 busy=0 bsp=0 refused=0 ok=1 head=0 code=0 tail=0 age=0 exc=0 pfq=0 hlt=0 wait=0
[vmm_smoke] ext-smp AP entry: cs-base=0x99000 rip=0
```

Post-release exits 13..32 and 128 observed. Outer status 124 at
2026-10-04T16:13:56Z; 420-second build/run bound, continuous serial exceeded
the inner 300-second read-timeout branch. Runner sidecar, terminal marker,
final census, AP exit 256, teardown probe and w25tl done are absent. Last
vmlaunch phys=0x2bf63000 is an observation endpoint, not a proved arm wedge.
No completed-carrier, final AP failure count, userspace, AMD, teardown-probe
or TCP-listen runtime claim. Existing guest images unchanged; latest listen
and shell personas not rebuilt/exercised. Exact command and guest/staged
hashes are in post-listen-carrier.cmd.txt and post-listen-raw-hashes.txt.
That pair withheld publication for the unrepaired historical marker.

The preceding integration adds audit-merge-32 and its integrator heals. Incoming
doc, pin, sidecar and raw evidence are byte-identical; the incoming corrected
RTC ledger prose is retained. Runtime sources, personas, carrier runner,
prior defect assertions and INIT/VMCS engines equal 61f5307f5. Formal counts
re-pass with zero violations. No new carrier for this audit-only union;
post-listen-carrier.cmd.txt remains the latest bounded restart receipt.

Its two unchanged defect assertions pass via incoming loader/ledger heals.
The audit subset is 8/2: merge_unions_verified expects 808 TRACK-U rows vs
base 809/head 810; sanctioned_supersessions_honest expects limit: 4022 vs
measured TCP-listen 4024. These are the only new shared names: 652 + 2 = 654.
Added/healed sets unchanged. INIT 7/0, SMP 10/1, VMCS 4/1; all checks and
format pass. That pair retained freeze/clippy failures; no push at that pair.

The preceding integration adds the TCP-listen review and restores the historical
freeze marker upstream. Incoming review doc/pins/logs/sidecar and audit11-24
literal re-aims are preserved byte-identical. Production, personas, runner,
engines and delivery defect assertion bodies equal f88afb3a7; no new carrier
for this audit-only union. Review 11/6: five expected-red evidence/record
defects shared plus the old zero-production scope rejecting row 94 on head.
Incoming audit11 marker and audit24 loader re-aims heal two shared failures:
654 +5 -2 =657; added 23 +1 =24; healed unchanged. No owned assertion edits.
All formal/build/format gates re-pass; only inherited paired clippy fails.
Freeze blocker cleared upstream; verified branch can now be published.

The preceding integration adds signal personas, UART marker counters and loader
provenance comments. Incoming doc, pins, tooling, sidecar and raw carrier
are preserved; INIT/VMCS doors, engines, runner and delivery assertion bodies
equal ca09f4b23. The linux_leg.rs delta to integration remains only warm
solicitation. A fresh carrier is required for the runtime UART census union;
post-signal receipts record its exact scope. Current paired delta is 657
+1 audit24 loader literal (5135 vs5157) +1 review scope =659 shared; added
24 -1 scope =23; healed unchanged. INIT7/0, SMP10/1, VMCS4/1, signal8/0;
all format/build/formal gates and paired freeze pass; inherited clippy fails.

Fresh runtime receipt post-signal-carrier.log carries:

```text
[VM] SYS_VM_VCPU_INIT target=1 phase=0 req=1 init=1 sipi=0 busy=0 bsp=0 refused=0 ok=1 head=1 code=0 tail=0 age=1 exc=0 pfq=0 hlt=0 wait=1
[vmm_smoke] ext-smp warm INIT committed: WaitSipi=1 bsp-attempts=2901 ap-exits=12
[VM] SYS_VM_VCPU_INIT target=1 phase=1 req=2 init=1 sipi=1 busy=0 bsp=0 refused=0 ok=1 head=0 code=0 tail=0 age=0 exc=0 pfq=0 hlt=0 wait=0
[vmm_smoke] ext-smp AP entry: cs-base=0x99000 rip=0
```

Post-release exits13..32 and128 observed. Outer124 at 2026-10-04T17:14:33Z,
420s build/run bound; inner300s read timeout configured. Own QEMU absent;
no final census, terminal marker, runner sidecar,
AP256, teardown probe, w25tl done or w25sig done. Last vmlaunch
phys=0x2c14b000 is an observation endpoint, not a proved arm wedge. Guest
inputs unchanged; latest signal/listen/shell personas not rebuilt/exercised.
Exact command and guest/staged hashes in post-signal-carrier.cmd.txt and
post-signal-raw-hashes.txt. No completed-carrier, final AP failure count,
scheduled AP userspace, AMD, probe, TCP-listen or signal runtime claim.

The preceding integration carries the TCP-listen correction verbatim: two VMM
print fields, the persona's full39-byte compare, doc/ledger corrections,
five CLOSED addendum rows, new pins/raw logs/sidecar. INIT/VMCS/ABI/engines/
runner/delivery assertions equal2384b29cd; VMM delta to integration remains
warm solicitation. No new carrier, per incoming correction's unchanged
staged-wire semantics and source obligations; prior carrier retains its
exact source/bounds. Current focused namespaces: INIT7/0, SMP10/1, VMCS4/1,
TCP impl9/1, review16/1, corr7/1. Shared659-5+1=655; added/healed unchanged.
Format/build/formal/manifest/persona compile/paired freeze pass; inherited
paired clippy fails. Initial overlapping head/focused builds lost compiler
objects in common engine paths (two extra reds); retained overlap receipt
and isolated full rerun prove these were compile failures, not defect
assertions. Canonical head9823/678/19 comes from the isolated run.

## W25 union and audit34 refresh

The intermediate 2bc961864 pair is retained under post-w25-union-:
base10433/712/19, head10410/742/19, added31/healed1/shared711. Canonical
base/head ran sequentially; earlier parallel failed-name sets match them.
Shared655+56=711, all incoming changes also present on the paired base.
Eight new scope predicates reject the authorized row94 production diff;
the prior23 classifications and sole F-SMP-1 heal remain unchanged.

Current source head285c66370 includes base728154184's SysV-message,
syslog-kmsg, semaphore review and audit34 material. Incoming source,
docs, pins, raw logs and sidecars are byte-identical to integration;
one owned row/module remains at END. Kernel/ABI/INIT/VMCS/engines/
delivery assertions/runner equal db2ab1d4d; VMM delta is warm solicitation.
Source proof: post-am34-source.log. No new production change in this refresh.

Current neutral-/tmp sequential suite, CARGO_INCREMENTAL=0:

```text
BASE 72815418418f9551a6d0feb73e1781c13e7484c3:
test result: FAILED. 10470 passed; 724 failed; 19 ignored; 0 measured; 0 filtered out; finished in 50.17s
HEAD 285c663701ec5e3b0505aa8c16969215752fe4df:
test result: FAILED. 10447 passed; 754 failed; 19 ignored; 0 measured; 0 filtered out; finished in 52.03s
```

31 added/1 healed/723 shared; every name in post-am34-classification.txt.
Added/healed sets equal the 2bc961864 pair. Shared711+13-1=723:
three audit34 predicates, eight semaphore-review defects, its merge-scope
pin and signalfd bookkeeping become shared; the obsolete audit32 loader
marker pin heals on both sides at the incoming4043 stage band. The new/
healed shared sets exactly equal the baseline failure-set deltas.
Incoming claims/assertions remain intact; these are no own defect heals.

INIT7/0, SMP10/1, VMCS4/1; the two reds are historical END literals.
The source-derived counts remain512,24576,10268/726876,513/1373,
105/170,613/3404,2278/19532; all regression products pass, zero nested
NMI/stale-CR violations. Focused TCP impl/review/corrective, signal
impl/review/corrective, SysV-message, syslog and audit34 filters re-run;
exact commands/tails in post-am34.cmd.txt and corresponding logs.
Their failed names are included in the complete paired classification.
Format, kernel plain/VMX/SVM, VMM checks/release, manifest, static persona
compile and paired freeze pass. Paired clippy repeats sched_gate.rs:21.

Initial audit34 host compilations and carrier build hit disk-full before
test/QEMU execution; those logs carry -disk-full and are noncanonical.
Five stale untracked host-build caches were removed; source/evidence kept.
Serial suites and carrier were then repeated with available disk space.

Fresh carrier at285c66370, 2026-10-05T09:52:10Z..09:59:10Z, outer124:

```text
[VM] SYS_VM_VCPU_INIT target=1 phase=0 req=1 init=1 sipi=0 busy=0 bsp=0 refused=0 ok=1 head=1 code=0 tail=0 age=1 exc=0 pfq=0 hlt=0 wait=1
[vmm_smoke] ext-smp warm INIT committed: WaitSipi=1 bsp-attempts=2902 ap-exits=12
[VM] SYS_VM_VCPU_INIT target=1 phase=1 req=2 init=1 sipi=1 busy=0 bsp=0 refused=0 ok=1 head=0 code=0 tail=0 age=0 exc=0 pfq=0 hlt=0 wait=0
[vmm_smoke] ext-smp AP entry: cs-base=0x99000 rip=0
```

Post-release AP13..32,128,256 observed. Last vmlaunch phys0x2bf6e000
is an observation endpoint. No terminal marker, final census, runner
sidecar or teardown probe. Outer420s includes builds; inner300s read
timeout configured. Guest inputs unchanged and staged VMM byte-equal
to built image. No completed-carrier, final AP failure count, scheduled
AP userspace, AMD or new W25-persona runtime claim. No observed virtio
stall signature establishing the W20-control condition. Normalized
driver/serial receipts and original hashes are separately retained.
