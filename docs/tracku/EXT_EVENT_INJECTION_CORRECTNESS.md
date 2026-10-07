# EXT-EVENT-INJECTION-CORRECTNESS

The new typed host model has nine production-executed products with 370500
states / 370491 transitions / zero violations. The already-integrated kick
consume fix has a separate 3/2/0 regression product. Native production still
refutes conservation on two paths and the designation lifetime across a
non-atomic two-door protocol on a third. F-INJ-2/3/4 are read-only kernel
findings with corrected-state EXPECTED-RED pins. Their correction threads
stop under [DECISAO]; zero kernel/src, shared, or libveridian bytes are edited.

Material bound: this is a host-controlled VMM model, compiled but dormant in
vmm_smoke. The frozen vector-only door does not expose its typed interface.
It does not repair native VMX consumption or establish live guest delivery.
Guest-mark coverage is not-run. The one carrier attempt failed because QEMU
is missing; the environment also has no /dev/kvm. The accepted substitute is
the production-executed BFS composition, with its boundaries below.

## Source and extraction contract

Fetched integration baseline: `8f858235baedacc979a2a958ef005b2b9c6a5178`.
Implementation source: `1fc66fa817c95f01fb663bb4ebe89185d317a5a6`.
First-green pin commit: `de5669f60edeb390f9a487655d89e5125b2b70d5`.
The entire pin file is frozen at SHA256
`3f1bce7662dc386978cbc3c69e1f2ae7500734bc5d728beaa0e6bc9af100b9dc`.
Auxiliary extraction/oracle repairs do not change those assertion bytes.
Scope pins use the literal baseline..source window, not HEAD-relative merges.

`docs/verification/interrupt_projection.py --injection` extends the existing
interrupt/timer/IOMMU compiler facade. `event_projection.py` adds storage and
hardware-read facades. The existing `interrupt_products::prefixes` and
`pm_tests/virtq_graph_products.rs` BFS engine are unchanged. The transition
relation calls the production VMM model directly by path and compiles exact
native source slices; it does not implement a second injection machine in
the harness. Each pin asserts whole production source byte identity against
its compiled include_str snapshot. The generated input must contain every
extracted slice byte-for-byte; its manifest records source, slice, helper,
model and generated-input hashes. Each invariant pin verifies the re-derived
counts. The auxiliary ledger tracks accepted producer tokens and outcomes.

Native anchors, all read-only:

- `kernel/src/vm.rs`: VcpuObject::kick, generic run preflight, ModelOnly
  racing-kick gate, legacy injection latch methods, exception decode/report,
  HaltResident epilogue and wire encoding.
- `kernel/src/cap/space.rs`: vcpu_kick designation tail and
  vm_inject_interrupt commit epilogue. Capability lookup/rights and object
  lifetime are facade boundaries, not newly claimed proofs.
- `kernel/src/arch/x86_64/vmxrun.rs`: staged head/tail/shared-latch consume,
  class encoding and windows, both refused-entry relatches, IDT-vectoring
  read and Claim completion branch.
- `kernel/src/vm/guest_apic_runtime.rs`: actual Claim/claim/complete/Drop;
  real `kernel/src/guest_apic.rs` Bus owns its IRR state.
- `kernel/src/arch/x86_64/vmx.rs`: actual exception bitmap, which constrains
  reflection reachability.
- `shared/src/syscall_abi.rs`: HALT wire constant; linux_leg.rs executes the
  actual HaltResident p0 consumer.

The kick-wedge correction is commit
`5a68c6075aca9eedc21c1d74fc58732457af79c4` (merged by 9eb5ad281).
Historical comparison substitutes only its parent's generic kick gate into
the current production consumer. It is a measured regression witness, not
a claim that a complete historical guest was rerun. Current production
consumes the flag with swap(false), proceeds when delivery is staged, and
reports one naked Kick when it is not. ModelOnly's separate racing gate and
the HaltResident wire-to-VMM-resume leg are also executed.

## Part A verdicts

| Item | Implemented host-model contract | Native or environmental bound |
| --- | --- | --- |
| A1 encoding | Explicit ext-int/NMI/hardware/software interrupt/privileged software/software exception classes; valid bit, unsupported types/reserved bits, vector, paired error code and instruction length validated before mutation. Invalid valid bit ignores other fields. #DF code is zero; protected-mode error vectors are 8,10..14,17,21. Upper error bits 31:16 refuse. | Frozen native API remains vector-only. Native reflected hardware exceptions admitted by the actual bitmap preserve tested codes through both entry refusals. Software reflection 1/3/4 is not bitmap-enabled. Type 7 other-event/MTF is unsupported and refused; it is not claimed architecturally reserved. No RIP advancement or full VM-entry control validation is modeled. |
| A2 pending/injectable | Accepted tokens remain pending while armed; only confirmed delivery removes one. External IF/STI/MOV-SS gates, NMI-active/interruptibility gates, #DB MOV-SS gate, exceptions independent of IF; unreadable state fails closed. | NMI gate conservatively includes STI, as VMX/KVM do. Native shadow mask is 0xf; typed mask is 0xb with SMI bit 2 outside its contract. Full guest activity states are bounded. |
| A3 windows/order | Pending blocked classes independently request supported interrupt or NMI windows. Next prepare reevaluates current guest state; synchronous reinjection before NMI before external, FIFO within class. Ordinary incomplete vectoring replay owns its interrupted transaction. | Full SDM priority and actual hardware window exits are bounded. Native legacy order is the synchronous (<32) group before external (>=32), preserving its age/FIFO policy; native NMI is part of that synchronous group. |
| A4 consume/reentry | Kick consumed even on busy/refused prepare; events retained on entry failure; stage rejects capacity before accepting, keeps repeated-vector tokens distinct. | F-INJ-2 legacy vectoring loss and F-INJ-3 accepted capacity loss need kernel fixes. Prior kick-wedge fix is green by a new production-executed regression. |
| A5 nested events | Ordinary incomplete delivery can replay the same token and metadata before a fresh event. NMI-vectoring refuses without destroying the armed transaction. | No IDT walk, delivery-raised #PF, #DF escalation, triple fault, or NMI-unblocking-on-fault model. No nested-event success is claimed. |
| A6 two vCPUs | Explicit per-CPU pending/armed/replay/kick/NMI state; invalid CPU refuses before mutation. | Committed native recipients are isolated in the atomic designation+commit product. F-INJ-4 separately witnesses the designation lifetime if an entry interleaves between those doors. |

F-INJ-1 is the absence of a typed pending/injectable consumption model in the
baseline VMM. Delivery-side linux_leg vector selection and the native door
exist; that is not typed VM-entry transaction state. This absence is closed
by `vmm_smoke/src/event_injection.rs` plus its dormant module declaration.
The new host API holds up to four tokens on each of two CPUs and explicitly
refuses full queues. It does not fabricate a guest frontend or claim a
native fixed state from a different model's green product.

## Products and invariant verdicts

Counts are verbatim BFS nodes / transitions / violating edges. Nodes are
exact seeded input prefixes, not minimized hardware states. Each prefix
executes twice from the same initial state; full model/semantic native state
and output sequences must match. The native snapshot excludes instrumentation
counters and serial logs, which do not influence the selected predicates.
Bounded safe-terminal reachability has zero unreachable states in all green
products. This is finite-horizon reachability, not an unbounded fairness or
hardware liveness theorem.

| Product | States | Transitions | Violations | Bound |
| --- | ---: | ---: | ---: | --- |
| INJ typed transactions | 222223 | 222222 | 0 | 2 window-cap seeds; 10 actions; depth 5 |
| INJ two-vCPU transactions | 90485 | 90484 | 0 | 4 capability/IF/refusal seeds; 12 actions; depth 4 |
| INJ class blocking windows | 6145 | 6144 | 0 | 6144 class/protected/IF/shadow/NMI-active/readability/window configurations |
| INJ event word census | 32769 | 32768 | 0 | 32768 encodings: 8 types, 256 vectors, error bit, mode, lengths 0/1/15/16 |
| INJ deep retry IRET replay | 81 | 80 | 0 | 8 scripts, 9 phases; capacity, retry, replay, busy kick, mode transition, reserved bit, NMI-vectoring refusal |
| INJ native kick entry composition | 18725 | 18724 | 0 | 4 seeds, 8 actions, depth 4; real designation/kick, both CPUs and entry failure paths |
| INJ native refusal Claim retry | 43 | 42 | 0 | 7 scripts, 5 phases; paired #PF, ModelOnly race, real Claim restore, cli/window |
| INJ native admissible reflections | 16 | 15 | 0 | 12 bitmap-enabled hardware vectors; 3 disabled software trap checks plus native NMI STI/MOV-SS/NMI-shadow retry |
| INJ native HaltResident reentry | 13 | 12 | 0 | 2 CPUs, 5 phases; HLT wire p0=1, actual VMM resume, staged event consumption |
| INJ corrected kick wedge | 3 | 2 | 0 | 2-phase known-fix regression |
| REGRESSION historical kick wedge | 2 | 2 | 1 | pre-fix gate, current consumer; shortest 2 macros |
| F-INJ-2 legacy vectoring loss | 2 | 2 | 1 | shortest 2 macros in script product |
| F-INJ-3 accepted capacity loss | 10 | 10 | 1 | shortest 10 phases in declared alternating stage/blocked-entry script |
| F-INJ-4 designation consumed before commit | 4 | 4 | 1 | shortest 4 protocol steps |
| SPEC priority direction | 1 | 1 | 1 | one macro executes native reflected #PF before earlier IRQ and typed priority counterexample |

The nine composition products sum to 370500/370491/0. Including the corrected
kick regression gives 370503/370493/0. Finding and spec products are separate
objects and are not folded into a green total.

| Invariant | Verdict |
| --- | --- |
| I1 conservation | Proven for accepted typed tokens in the bounded products and native vector-set/coalescing under the declared atomic protocol. Native general claim REFUTED by F-INJ-2 and F-INJ-3. |
| I2 ordering | Proven against the named typed synchronous/NMI/external FIFO policy, with interrupted replay first. Original blanket priority corrected below. Native executes its actual group/FIFO policy; no universal native SDM-priority theorem. |
| I3 blocking | Proven within the tested classes/state census and native hardware/external retry scripts and NMI shadow-clear configurations. Unsupported NMI-vectoring and full guest activity states remain bounds. |
| I4 kick consume | Proven within selected current generic/ModelOnly gates and HaltResident reentry; historical two-step wedge refuted. No full in-flight SVM/VMX scheduling theorem. |
| I5 recipients | Proven for typed per-CPU tokens and native committed recipients in the atomic macro product; designation lifetime across two separate doors REFUTED by F-INJ-4. |
| I6 determinism | Proven for each product's identical complete initial state and exact input prefix, including block/read/refusal outcomes. Mutex scheduling, VMCS access and logging are facades/bounds. |

Native repeated identical IRQ vectors are tracked as a coalescing vector set,
not independent tokens: the production staging predicate deduplicates them.
The typed API deliberately gives accepted events distinct serials. A
native stage macro includes actual kick designation and commit atomically;
F-INJ-4 opens that macro into the actual separate calls. Guest IF/shadow,
VMREAD outcomes, entry refusal and IDT-vectoring information are hardware
inputs supplied by the facade. The Claim projection explicitly selects the enabled guest-apic-bus branch;
its feature-off case is outside this product. Native atomic recipient
composition covers >=32 unicast IRQs, not unreported <32 broadcast NMI.
Actual VMCS load/entry, scheduler locks,
capability checks, dying/lifetime concurrency, SVM backend and the post-entry
VMX mid-flight kick fold are not covered. The historical/current generic
preflight executes the parked, live configuration; it is not a proof over
all latch/scheduler states.

## Findings and preserved shortest witnesses

### F-INJ-2: legacy IDT-vectoring loses the accepted event

1. Native stage A vector 0x40 through real kick designation and door commit.
2. Enter A with IF=1 and clear shadow, then supply valid IDT-vectoring
   information for that event (0x80000040).

Actual output `(Kick=false, information=2147483712, error=0)`; no staged
head, tail or shared VM latch remains. The consumed legacy event occupies
VM-entry, so guest_apic::Claim has no event. The real completion branch only
asks that empty Claim to restore on interrupted vectoring. The legacy event
was removed before delivery and has no equivalent vectoring relatch. In
contrast, the separate real guest-APIC Claim product retains IRR on this
outcome. This is not an oracle replacing the native completion path.

Relevant production: vmxrun.rs consume and vectoring branch around 1111;
guest_apic_runtime.rs claim/complete. [DECISAO] A correct legacy vectoring
requeue needs kernel scope (and potentially richer typed metadata). No edit.
`defect_m_inj_2_legacy_vectoring_is_retained` asserts zero violations and is
EXPECTED-RED with actual count one.

### F-INJ-3: an accepted fifth interrupt is evicted while blocked

1..10 alternate real stage and blocked entry for vectors
0x40,0x41,0x42,0x43,0x44. Each commit returns Ok; each entry has IF=1,
STI blocking (shadow=1) and arms no external event. After the fifth blocked
consume, accepted set `{64,65,66,67,68}` is `{64,65,66,67}`.

Native capacity is four tail slots. Head/latch parking and reinsertion can
run out of tail capacity after the accepting door has succeeded. The
production census diagnoses the drop, but the caller already received Ok.
This is an explicit accepted-event loss, not a duplicate-vector oracle
miscount. The witness is shortest in the documented single alternating
script; no global shortest trace outside that action alphabet is claimed.

[DECISAO] Queue capacity/admission ownership is native kernel code. No edit.
`defect_m_inj_3_accepted_capacity_is_conserved` requires zero and is
EXPECTED-RED with actual one.

### F-INJ-4: a consuming entry clears an uncommitted designation

1. Real vcpu_kick(A) publishes the next-inject designation A.
2. A enters without a staged event: it consumes the kick and clears the
   VM-global inject_dest, returning one naked Kick.
3. Producer commits vector 0x40 through the actual vector-only door.
4. B enters and injects 0x80000040.

This refutes preservation of the producer's destination intent across the
separate designation and commit calls. The commit now sees no destination
and follows its documented broadcast semantics. It does NOT show B stealing
an already-committed pending_dest=A event: that narrower property is green.
The ordinary single-runner VMM calls kick+commit adjacently; its serialized
case is covered by the atomic macro product. This witness requires a
cross-entry/two-CPU interleaving between those two distinct doors. The native
comment promises designation of the next commit, while run clears it when
consuming the wake request. A correction requires a kernel protocol decision
or an explicitly enforced serialization contract; no silent ABI redesign.

[DECISAO] No kernel edit. `defect_m_inj_4_designation_survives_consuming_entry`
requires zero and is EXPECTED-RED with actual one. The witness and its
producer-intent premise are retained for the integrator to resolve.

### Existing kick-wedge regression

Historical generic gate: stage 0x40 (including designate kick), then enter.
It returns Kick with the event still pending. Current gate executes the
consumer and emits 0x80000040, 3/2/0. This is formal coverage of the prior
integrator fix, not a fourth kernel fix authored here.

## Specification and auxiliary rulings

Original brief A3: "NMI > ext-int > exception priority per SDM". The blanket
order cannot be used as this machine's reinjection invariant. A native
reflected #PF is selected before an earlier pending external IRQ. The
one-macro SPEC product executes that source path with code 5 and also shows
the typed model selecting a previously staged synchronous #PF before NMI.
The bounded typed contract is synchronous reinjection > NMI > external,
FIFO within class, with replay first. The native legacy contract is its
existing <32 group before >=32 and its age/FIFO policy. This correction does
not claim one total priority for all Intel events: instruction-boundary
faults/traps, debug conditions, machine check, reset and SMI need the full
SDM context. The preserved original, observed counterexample and narrowed
ruling are deliverables; no invariant assertion was edited down.

An initial auxiliary probe fed software #BP type 6 to native reflection and
observed conversion to hardware type 3. Production's actual deadly exception
bitmap excludes vectors 1/3/4, so that input was outside this reflection
composition. The rejected exploratory output is archived separately. It is
not a reachable F-INJ finding or a corrected-state defect pin. The final
admissible-reflection product compiles the actual bitmap and executes all
12 enabled hardware vectors, with zero error payload for #DF/#AC and
representative code 5 for the other error-bearing vectors. Error generation
from actual guest faults is outside the hardware-input facade. Its three software-absence configurations also
execute an unreported host NMI through the real door, then native blocking
and encoding on CPU 0 (STI/MOV-SS/NMI shadows, IF=0), shadow-clear delivery
and no duplicate. No fault reporter is fabricated for a host NMI. The
actual <32 unreported door broadcasts to both CPU queues; that native
broadcast policy is B-NMI-BROADCAST, not a unicast proof. Software metadata limitation of the vector-only
door remains B-SOFTWARE, with guest coverage not-run. The extractor's unsafe
condition brace handling and storage-facade Vec::is_empty were also repaired
as auxiliary implementation details; production bodies stay byte-identical.

External cross-check: Linux v6.6 arch/x86/kvm/vmx/vmx.c was fetched and used
for VM-entry software length/type, error upper-bit handling, conservative
NMI STI gating and interrupted-vectoring retry. The attempted Intel SDM PDF
fetch returned HTTP 403; no successful PDF read is claimed. Reference
excerpts and hashes are in the evidence directory. No blanket full-SDM
compliance claim is made.

## Gates and evidence

One real carrier attempt:

```
bash tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host --smp 1 --memory 768 --timeout 120 --run-root /workspace/ext-injection-carrier
[ERROR] qemu-system-x86_64 not found
exit=1
carrier unavailable: no /dev/kvm
guest-mark coverage: not-run
```

Own original pin file: 14 passed / 0 failed / 3 ignored; explicit ignored
run: 0 passed / 3 failed, as required by the three fixed-state assertions.
Pinned toolchain is nightly-2026-09-02, rustc 1.100.0-nightly
(5db7f4be8 2026-09-01). Production products emit their completion mark only
after the source paths and checks finish; no guest PASS mark is synthesized.

ABI freeze passes unqualified at head and for explicit literal base/head
PR ranges. VMM check exits 0 with three existing warnings. FEATURED base/head
ELFs are byte-identical: SHA256
`87fd4b09a8cc7dba8296550648c79e66a3ca69d4c60b1ff0f277a36903929161`.
LOAD MemSiz page spans are 155+17+11=183; plus 16 stack and 1 DDENV gives
demand 200. The dormant host model is removed by release dead-code
elimination. One append-only clause preserves the loader mega-comment;
`limit: 4088` and the 3888 base are unchanged.

Lexical census includes comments, and ambient nonzeros are explicit:
vm.rs 4239 lines / 56 unsafe blocks / 1 asm token; vmxrun.rs 1471/52/0;
guest_apic_runtime.rs 348/15/0; cap/space.rs 17047/27/1. New production model
362/0/0. TRACK-U rows base 1023, head 1024. The older row-census assertion
is integrator-owned and any new refusal is classified, not healed here.
Sorted MODS, adjacent ROWS, END pub mod with full `pub mod ` successor prefix,
TRACK END row and two .gitignore negations are present.

Complete paired-suite results, every newly-red name/class, raw/display
hashes, verbatim tails and reproduction commands are finalized in
`kernel/logs/ext-event-injection/cmd.txt` and its solo-integration copy.

## Completed paired-suite red-set gate

Both full lib legs completed at -j2 without SIGKILL: base 11919 passed /
937 failed / 20 ignored (12876 tests); head 11895 passed / 975 failed /
23 ignored (12893 tests). The 937 ambient baseline reds are disclosed, not
healed. LC_ALL=C comm reports zero healed and 38 newly red. All 38 are
classified: 34 SIBLING_SCOPE and 4 STALE_LITERAL row-census assertions.
Zero unexplained reds; zero new implementation-property reds. Own final
original-host-crate run is 14/0/3; explicit corrected-state run is 0/3/0.
The final auxiliary NMI and witness-label refinements were re-derived in
standalone products and the filtered original host crate; the full paired
assertion file and production VMM/kernel source bodies are unchanged.
No suite environment bound is invoked.

Every newly-red pin, with its actual diagnostic archived in
`newly-red-diagnostics.txt`:

| Pin | Sanctioned class |
| --- | --- |
| `r_corr_ext_smp_pins::tests::corr_scope_declared_surfaces` | SIBLING_SCOPE / production or loader guard |
| `r_corr_w24_blk_persist_verify::tests::corr_scope_zero_production_bytes` | SIBLING_SCOPE / production or loader guard |
| `r_corr_w24_boot_gen3::tests::corr_scope_is_records_domain` | SIBLING_SCOPE / production or loader guard |
| `r_corr_w24_dns_udp::tests::corr_scope_zero_production_bytes` | SIBLING_SCOPE / production or loader guard |
| `r_corr_w24_http_complete::tests::corr_scope_zero_production_bytes` | SIBLING_SCOPE / production or loader guard |
| `r_corr_w24_hvc0_input::tests::corr_scope_zero_production_bytes` | SIBLING_SCOPE / production or loader guard |
| `r_corr_w24_post_exec_io::tests::corr_scope_is_records_domain` | SIBLING_SCOPE / production or loader guard |
| `r_corr_w25_blk_write_path::tests::corr_scope_zero_production_bytes` | SIBLING_SCOPE / production or loader guard |
| `r_corr_w25_dns_resolve::tests::corr_scope_records_and_declared_surfaces_only` | SIBLING_SCOPE / production or loader guard |
| `r_corr_w25_eventfd::tests::corr_scope_record_surfaces_only` | SIBLING_SCOPE / production or loader guard |
| `r_corr_w25_exit_freeze::tests::corr_scope_zero_production_bytes` | SIBLING_SCOPE / production or loader guard |
| `r_corr_w25_fifo_pipe::tests::corr_scope_record_surfaces_only` | SIBLING_SCOPE / production or loader guard |
| `r_corr_w25_fileio_persist::tests::corr_scope_record_surfaces_only` | SIBLING_SCOPE / production or loader guard |
| `r_corr_w25_futex::tests::corr_scope_declared_surfaces` | SIBLING_SCOPE / production or loader guard |
| `r_corr_w25_ipv6::tests::corr_scope_declared_surfaces` | SIBLING_SCOPE / production or loader guard |
| `r_corr_w25_madvise::tests::corr_scope_record_surfaces_only` | SIBLING_SCOPE / production or loader guard |
| `r_corr_w25_rtc_wallclock::tests::corr_scope_zero_production_bytes` | SIBLING_SCOPE / production or loader guard |
| `r_corr_w25_sched::tests::corr_scope_zero_production_bytes` | SIBLING_SCOPE / production or loader guard |
| `r_corr_w25_scm_rights::tests::corr_scope_record_surfaces_only` | SIBLING_SCOPE / production or loader guard |
| `r_corr_w25_signalfd::tests::corr_scope_record_surfaces_only` | SIBLING_SCOPE / production or loader guard |
| `r_corr_w25_splice::tests::corr_scope_record_surfaces_only` | SIBLING_SCOPE / production or loader guard |
| `r_corr_w25_sysv_msq::tests::corr_scope_record_surfaces_only` | SIBLING_SCOPE / production or loader guard |
| `r_corr_w25_sysv_shm::tests::corr_scope_record_surfaces_only` | SIBLING_SCOPE / production or loader guard |
| `r_corr_w25_vfs_links::tests::corr_rev6_integrator_healed_at_base` | STALE_LITERAL / row census |
| `r_rev_w10_guest_tick::tests::rev_bookkeeping_end_and_census` | STALE_LITERAL / row census |
| `r_rev_w16_nohz_broadcast::tests::zero_production_bytes` | SIBLING_SCOPE / production or loader guard |
| `r_rev_w16_unsafe_docs::tests::bookkeeping` | SIBLING_SCOPE / records whitelist |
| `r_rev_w20_pdptr_shadow::tests::zero_unowned_production_bytes` | SIBLING_SCOPE / production or loader guard |
| `r_rev_w21_blk_write::tests::zero_unowned_production_bytes` | SIBLING_SCOPE / production or loader guard |
| `r_rev_w21_cf9_reset::tests::zero_unowned_production_bytes` | SIBLING_SCOPE / production or loader guard |
| `r_rev_w21_console_open::tests::zero_unowned_production_bytes` | SIBLING_SCOPE / production or loader guard |
| `r_rev_w22_blk_persist::tests::zero_unowned_production_bytes` | SIBLING_SCOPE / production or loader guard |
| `r_rev_w25_file_mmap::tests::impl_scope_zero_production` | SIBLING_SCOPE / production or loader guard |
| `r_rev_w25_statx::tests::merge_cascade_healed` | STALE_LITERAL / row census |
| `r_rev_w25_vfs_links::tests::defect_n_w25vl_rev6_merge_cascade_misses` | STALE_LITERAL / row census |
| `r_sweep_ext_virtq::tests::t::scope_declared_surfaces` | SIBLING_SCOPE / records whitelist |
| `r_w24_http_complete::tests::lane_scope_is_evidence_only` | SIBLING_SCOPE / production or loader guard |
| `r_w25_vcpu_inject::tests::scope_zero_production_bytes` | SIBLING_SCOPE / production or loader guard |

The native vector-only inference for external vectors 16..31 is outside
the native unicast product (which uses 0x40/0x51). The new typed word
census covers those class/vector combinations only in the host API.
No native type-fidelity theorem for that interval is claimed.

Receipt SHA256: `0db6dd9ee665f8572158001f1b2dc1a89e0bd7074e9f900ca53bd618c14d5513`. Final product stdout SHA256: `b1970399ff65802f34be0c99e949f90f65a715d5e5112000c08e3153d0532e38` (ASCII-equal raw output). All source, extracted-slice, generated-input,
executed-binary and raw/display hashes are in the receipt and manifest files.

## Resolved integration snapshot

The post-publication status check found four conflicts after integration
advanced. The resolved union imports fetched base
`f08df0d8ddfd6987eab9b122218f5f5c179446d9` in merge
`0f97896a456715fd5aa2e0b2d319a6d3938e23f6`; measurement provenance is
`ffcc95e498dbaf9ac27dff905bcca37f5e1943d8`. Upstream records and loader
clauses are preserved, the own END row and declaration follow them, and the
entire assertion file retains its first-green SHA256. The upstream VT-d
read-bit correction is imported, not authored here. The PR diff against
this fetched base has zero kernel/src, shared, or libveridian bytes.

The nine composition products and native witnesses re-derive unchanged.
All 35 extracted slices, generated compiler input, helpers and model hashes
match the initial product manifest; only the whole linux_leg.rs source hash
changes with the upstream perf/BPF census additions. The current manifest
is `kernel/logs/ext-event-injection/union-products-inputs.txt`.

The FEATURED base/head ELF is byte-identical at SHA256
`f497ac2b813b9ed90bdd06d32780bb12bfdcac80574db535c00c1851d52b315e`.
LOAD MemSiz spans are 157+17+11 pages: 185 LOAD +16 stack +1 DDENV =202.
The armed limit remains 4091; no re-arm and no PT_LOAD change. The earlier
demand 200 clause records the initial 8f858235b snapshot and is retained.
TRACK-U row census is 1029 at fetched base and 1030 at the resolved head.

The ABI check with the explicit CI-style PR-base replay range passes:
`ABI_FREEZE_REPLAY_BASE=f08df0d8ddfd6987eab9b122218f5f5c179446d9 bash tools/check-abi-freeze.sh`.
The unqualified local fallback instead walks 110 historical manifest
transitions and fails on five uncovered provenance commits identically at
fetched base and head. That historical replay is not reported as a PASS;
its verbatim output is archived alongside the successful PR-range gate.
The current frozen manifest and derived ABI surface are identical.

B-ADMISSION: the typed host API admits external vectors 16..255 and hardware
exceptions 0..14,16..21 excluding NMI2. Lower external vectors and hardware
vectors outside that declared set refuse. These are model admission bounds,
not a claim that every refused vector form is architecturally invalid for
VM-entry. PIC delivery below 16 and full VM-entry validation remain outside
the contract. Other-event/type 7 is also unsupported rather than claimed
architecturally reserved. The word census proves the declared API contract.

Final paired gate at this resolved snapshot (both from /tmp,
CARGO_INCREMENTAL=0, CARGO_BUILD_JOBS=2, RUST_MIN_STACK=16777216,
R01A_HOST_REPO_ROOT per leg, shared CARGO_TARGET_DIR,
cargo +nightly-2026-09-02 test -j2 --manifest-path <leg>/kernel/tests/r01a-host/Cargo.toml --lib):

```text
base: 11924 passed; 991 failed; 19 ignored; 12934 total
head: 11904 passed; 1025 failed; 22 ignored; 12951 total
comm -23 base-failed.txt head-failed.txt: empty (0 healed)
comm -13 base-failed.txt head-failed.txt: 34 newly-red
own filtered original host crate: 14 passed; 0 failed; 3 ignored; 12934 filtered out
explicit correction pins: 0 passed; 3 failed; 12948 filtered out
```

All34 newly-red pins are SIBLING_SCOPE:32 production/loader guards and2
prior record whitelists. Their names and actual diagnostics are enumerated
below and in the final sidecar. Zero unexplained and zero new implementation-
property reds. The row-census pins are already red at fetched base; the
TRACK+1 request does not introduce another red in this pair. All991 ambient
fetched-base failures are retained. The initial8f858235b pair above remains
an archive of the earlier snapshot, not the final gate basis.

The first merged-head compile failed with ENOSPC; that same interval
contaminated the first merged-base run with temporary-file failures. Both
initial attempts are archived. Only Cargo debug/incremental caches were
removed, and both complete legs were rerun with incremental compilation
disabled. The final runs have no ENOSPC or SIGKILL. There is no paired-suite
execution bound. The explicit expected-red run still fails on precisely
F-INJ-2/3/4 with one violation against each immutable zero assertion.

Own Rust files pass default rustfmt. The main/lib insertion ranges pass
with skip_children=true,reorder_modules=false: module sorting is disabled
for the required chronological END declaration. The default range attempt
that wanted to move the declaration away from END is retained as evidence.
This is a formatter configuration, not an assertion change.

| Final newly-red pin | Class |
| --- | --- |
| `r_corr_ext_smp_pins::tests::corr_scope_declared_surfaces` | SIBLING_SCOPE |
| `r_corr_w24_blk_persist_verify::tests::corr_scope_zero_production_bytes` | SIBLING_SCOPE |
| `r_corr_w24_boot_gen3::tests::corr_scope_is_records_domain` | SIBLING_SCOPE |
| `r_corr_w24_dns_udp::tests::corr_scope_zero_production_bytes` | SIBLING_SCOPE |
| `r_corr_w24_http_complete::tests::corr_scope_zero_production_bytes` | SIBLING_SCOPE |
| `r_corr_w24_hvc0_input::tests::corr_scope_zero_production_bytes` | SIBLING_SCOPE |
| `r_corr_w24_post_exec_io::tests::corr_scope_is_records_domain` | SIBLING_SCOPE |
| `r_corr_w25_blk_write_path::tests::corr_scope_zero_production_bytes` | SIBLING_SCOPE |
| `r_corr_w25_dns_resolve::tests::corr_scope_records_and_declared_surfaces_only` | SIBLING_SCOPE |
| `r_corr_w25_eventfd::tests::corr_scope_record_surfaces_only` | SIBLING_SCOPE |
| `r_corr_w25_exit_freeze::tests::corr_scope_zero_production_bytes` | SIBLING_SCOPE |
| `r_corr_w25_fifo_pipe::tests::corr_scope_record_surfaces_only` | SIBLING_SCOPE |
| `r_corr_w25_fileio_persist::tests::corr_scope_record_surfaces_only` | SIBLING_SCOPE |
| `r_corr_w25_futex::tests::corr_scope_declared_surfaces` | SIBLING_SCOPE |
| `r_corr_w25_ipv6::tests::corr_scope_declared_surfaces` | SIBLING_SCOPE |
| `r_corr_w25_madvise::tests::corr_scope_record_surfaces_only` | SIBLING_SCOPE |
| `r_corr_w25_rtc_wallclock::tests::corr_scope_zero_production_bytes` | SIBLING_SCOPE |
| `r_corr_w25_sched::tests::corr_scope_zero_production_bytes` | SIBLING_SCOPE |
| `r_corr_w25_scm_rights::tests::corr_scope_record_surfaces_only` | SIBLING_SCOPE |
| `r_corr_w25_signalfd::tests::corr_scope_record_surfaces_only` | SIBLING_SCOPE |
| `r_corr_w25_splice::tests::corr_scope_record_surfaces_only` | SIBLING_SCOPE |
| `r_corr_w25_sysv_msq::tests::corr_scope_record_surfaces_only` | SIBLING_SCOPE |
| `r_corr_w25_sysv_shm::tests::corr_scope_record_surfaces_only` | SIBLING_SCOPE |
| `r_rev_w16_nohz_broadcast::tests::zero_production_bytes` | SIBLING_SCOPE |
| `r_rev_w16_unsafe_docs::tests::bookkeeping` | SIBLING_SCOPE |
| `r_rev_w20_pdptr_shadow::tests::zero_unowned_production_bytes` | SIBLING_SCOPE |
| `r_rev_w21_blk_write::tests::zero_unowned_production_bytes` | SIBLING_SCOPE |
| `r_rev_w21_cf9_reset::tests::zero_unowned_production_bytes` | SIBLING_SCOPE |
| `r_rev_w21_console_open::tests::zero_unowned_production_bytes` | SIBLING_SCOPE |
| `r_rev_w22_blk_persist::tests::zero_unowned_production_bytes` | SIBLING_SCOPE |
| `r_rev_w25_file_mmap::tests::impl_scope_zero_production` | SIBLING_SCOPE |
| `r_sweep_ext_virtq::tests::t::scope_declared_surfaces` | SIBLING_SCOPE |
| `r_w24_http_complete::tests::lane_scope_is_evidence_only` | SIBLING_SCOPE |
| `r_w25_vcpu_inject::tests::scope_zero_production_bytes` | SIBLING_SCOPE |
