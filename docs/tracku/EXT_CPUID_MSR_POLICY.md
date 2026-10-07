# EXT-CPUID-MSR policy: production execution and bounded proof

Repository: cinelelo-droid/veridian-os. Branch: feat/ext-cpuid-msr-policy.
PR base: wave1/integration. Re-derived base:
`a742a967d800386ec258da9be3409b6d66310561`.

This lane exercises the actual CPUID filter, both carrier exit arms, and the
native VMX/SVM MSR interception predicates. Seven enumeration defects are fixed
in vmm_smoke. F-ENUM-6 is an APIC/IRQ overlap retained for the integrator.
No kernel/src, shared, libveridian, init, PCI, injection, IRQ delivery or timer
implementation bytes change. The scope pin compares entire carrier files
outside their MSR arms and all consumer bytes outside the CPUID function.

## Fidelity verdicts (Part A)

The carrier is unavailable: no /dev/kvm. Guest-mark coverage is not-run.
The substitute executes production software with supplied hardware state and
successful register/sreg doors. Actual native RDMSR, hardware instruction
support, VM-entry, exception delivery and MSR swap save/restore are not-run.
No synthetic guest log or claim of a hardware read is made.

CPUID walks every basic leaf 0..0x16 and every extended leaf
0x80000000..0x80000008, with subleaves 0,1,2,3,31,256,0xffffffff, plus eight
unsupported/boundary leaves (0x17,0x40000000,0x7fffffff,0x80000009,
0x8000000a,0xbfffffff,0xc0000000,0xffffffff). Both real carrier handlers write
all four registers over poisoned prior values. Unknown leaves use the VMM's
documented zero policy; no max-leaf clamp or CPUID #GP is invented.

Leaf 4 has one synthetic L1 data cache and terminates at subleaf 1. Leaf 7
has maximum subleaf 0 and now zeroes every greater index. Leaves 0xA and 0xD
are zero, consistent with the absent PMU and XSAVE/OSXSAVE/AVX promises. SMP
leaf 0xB has SMT and core levels; all later indices terminate with a zero
level type, including indices greater than 255. Maxima, brand, cache fields
and frequencies are fixed VMM policy, not host CPUID passthrough.

The model-owned `boot/enumeration.rs::CAPABILITIES` names every feature word
and feeds the live filter. I2 binds to this deliberate advertise subset.
SSE3/PCLMUL/SSSE3/SSE4/MOVBE/POPCNT, FSGSBASE/BMI/SMEP, native integer/FPU,
NX/LM and 1GiB pages require the carrier's native baseline. The table is not
a host detector or an emulator for missing host instructions. x2APIC and TSC
refer to the existing LAPIC and carrier contracts; their timer/IRQ behavior
is outside this lane. VMX/SVM, XSAVE/AVX, PMU, PCID/INVPCID and RDTSCP remain
absent. MCE/MCA/MTRR/PAT promises are removed because the guest MSR dispatcher
only zeroes their reads and drops their writes. Kernel PAT sreg storage alone
does not implement the guest's PAT MSR access.

vCPU symmetry masks only initial APIC ID in CPUID.1.EBX[31:24] and x2APIC ID
in CPUID.0xB.EDX. Processor count, cache geometry and every feature bit agree.
FS/GS/EFER and APIC_BASE.BSP are architecturally per-vCPU state, not symmetry
violations. A single-vCPU profile and a two-vCPU profile are different inputs.

| MSR surface | Production class and measured verdict |
| --- | --- |
| VMX SYSENTER_CS/ESP/EIP, STAR/LSTAR/CSTAR/SFMASK/KERNEL_GS_BASE | The eight real bitmap entries pass through to hardware with per-VMCS swap storage. Bitmap classification executes; actual hardware reads and swaps are not-run. With the bitmap disabled, carrier fallback is zero/drop on both vCPUs. |
| EFER, FS_BASE, GS_BASE | Live sreg reads and door writes. BSP now reads the evolved image, matching AP behavior. Adjacent sregs, other vCPU and another domain are checked after every bounded action. |
| Illegal EFER WRMSR on VMX | The unmodified `efer_wrmsr_illegal` body rejects reserved bits and LME changes under CR0.PG. Supplied vmread state exercises all classes; actual #GP delivery is not-run. The concurrency handler retains its LMA mask. |
| IA32_APIC_BASE | Existing masked read/modify/write policy: base and BSP role pinned; bits 10/11 follow guest writes. AP identity uses the real `Lapic::ap` seed. Invalid hardware mode-transition #GP fidelity is not claimed. |
| 0x6e0 and 0x800..0x8ff | Delegated to the existing LAPIC. Dispatch class and boundaries are checked. Timer/IRQ operation is not exercised or fixed. Read-only VERSION mutation is retained as F-ENUM-6. |
| FEATURE_CONTROL 0x3a | VMX constant-zero read, ignored write. Lock bit is not modeled; writing lock then another value remains zero/drop. This is an unimplemented verdict, not a fake locked register. |
| MISC_ENABLE 0x1a0, TSC 0x10, TSC_ADJUST 0x3b | VMX zero/drop fallback. TSC_ADJUST is not advertised in leaf 7. These are not real TSC reads or adjustment implementations. |
| PERF counters/control, MTRR, MCA, PAT, VMX capability MSRs and unknown boundaries | VMX zero/drop fallback; no adjacent state mutation. PMU and stateful feature promises are absent. Unrecognized MSRs do not #GP through this documented fallback. |
| SVM with guest-apic-bus | The real defaults intercept APIC_BASE, TSC_DEADLINE, EFER, FS/GS and the x2APIC window. Other in-range MSRs execute natively, including TSC/FEATURE_CONTROL/MISC_ENABLE/perf where the host implements them. Hardware values/#GP are not-run. Three MSRPM ranges and invalid programming boundaries execute. |

The MSR log records both direction classifications for 37 representative
indices and boundary values. Exhaustive software classification covers all
16,384 VMX bitmap indices and all 24,576 programmable SVM indices. VMX
out-of-range exits are an architectural boundary interpretation. SVM
out-of-range programming refusal runs the real production predicate and
leaves every bitmap byte unchanged. Scalar fallback writes use all-one
operands; reads verify both EAX and EDX, including stale high-register poison.

## Bounded products (Part B)

The existing `docs/verification/interrupt_projection.py --enum` compiler gate
is extended. `enumeration_projection.py` only supplies compiler input and
hardware/register facades. It does not implement another graph or exit
policy. `pm_tests/virtq_graph_products.rs::graph` retains shortest BFS parents;
`interrupt_products.rs::Trace/prefixes` executes verbatim, twice for every
complete input prefix. Keys include configuration and every action; hidden
production states cannot be merged by an observational key.

The production consumer/SMP modules are direct path mounts. The complete
BSP/AP CPUID and MSR arms, VMX bitmap helper, swap index list, EFER legality
body, and SVM MSRPM programming/default bodies are checked byte-for-byte in
compiler input. Input hashes, exact-slice hashes, generated input hash and
all compiler configurations are retained beside the logs.

Three builds execute: featureless, ext-smp-ipi, and ext-smp-concurrency.
The successful door facade stores authored sreg words. Hardware evolution
is supplied explicitly; the native LMA recomposition, CR0 instruction path
and live CPU MSR storage are outside this facade and are not proved by it.

| Product | Seeds / actions / depth | States / transitions per build |
| --- | --- | --- |
| CPUID I1/I2/I4/I6 | 280 / 2 / 2 | 1961 / 1960 |
| Live MSR I3/I5/I6 | 6 / 6 / 3 | 1555 / 1554 |
| Fallback I3/I4/I5/I6 | 37 / 4 / 2 | 778 / 777 |
| VMX bitmap, all indices | 8 / 4 / 2 | 169 / 168 |
| Consumer classes, all VMX indices | 8 / 2 / 2 | 57 / 56 |
| SVM MSRPM, all indices | 24 / 2 / 2 | 169 / 168 |
| APIC_BASE documented mask | 2 / 5 / 3 | 313 / 312 |
| VMX EFER legality | 4 / 8 / 2 | 293 / 292 |

The eight corrected products total 15,885 prefix states and 15,861 transitions
across three builds, with zero violations and zero terminal-reachability
failures. This is a finite software result, not an unbounded architectural
proof. I3's broader read-only requirement still fails on F-ENUM-6, separately
reported and pinned expected-red. Native pass-through isolation and arbitrary
host support remain unverified hardware boundaries.

Live-MSR actions: 0 WRMSR target, 1 supplied hardware evolution, 2 RDMSR target,
3 WRMSR other vCPU, 4 WRMSR other domain, 5 RDMSR other domain. Three register
seeds times BSP/AP give six configurations. Four independent storage slots
represent two domains with two vCPUs. Fallback actions: 0 BSP read, 1 BSP write,
2 AP read, 3 AP write. All orderings up to the stated depths, repeated reads,
fresh reconstruction and repeated complete-prefix execution are included.
Different writes create different inputs; I6 does not require their final
states to be identical.

## Findings and shortest witnesses

The verbatim pre-fix software run is
`kernel/logs/ext-cpuid-msr-policy/products-base.log`. Every directed witness
includes one configuration edge; the following lengths count guest/hardware
actions after configuration. Dedicated one-action alphabets encode the
sequential witness actions, as named here. BFS retains the shortest violating
prefix; no violating edge is expanded. The general products independently
explore competing prefixes/orderings. The preliminary log is superseded:
its EFER oracle originally omitted the concurrency LMA mask and used an
unreachable LMA-without-LME hardware input. The final base run corrects both;
those preliminary mismatches are not findings.

| Finding | Shortest witness and expected/actual | Disposition |
| --- | --- | --- |
| F-ENUM-1 | CPUID(7,1): zero expected; `(0,189,0,0)` actual (hex). One action. | Fixed: subleaf zero guard. |
| F-ENUM-2 | Supplied live FS_BASE=0x123456789abc; RDMSR(0xc0000100): that value expected, 0 actual. Two actions. GS has the same defect and is included in the general product. | Fixed: live FS/GS sreg read, shadow fallback on door refusal. |
| F-ENUM-3 | Seed EFER=0x901; supplied lawful LMA evolution to 0xd01; RDMSR(EFER): 0xd01 expected, 0x901 actual. Two actions; concurrency already correct for EFER. | Fixed: live EFER read in every profile. |
| F-ENUM-4 | Bitmap-disabled AP RDMSR(STAR): zero/drop live expected; AP stops and leaves poisoned EDX:EAX actual. One action. BSP already implements zero/drop. | Fixed: AP Unsupported joins the existing Swallow fallback. Native bitmap pass-through is unchanged. |
| F-ENUM-5 | CPUID(1,0).EDX: MCE/MTRR/MCA/PAT absent expected; mask 0x15080 set actual while MSRs zero/drop. One action. | Fixed: remove those promises and bind the filter to the named capability subset. No MSR implementation is fabricated. |
| F-ENUM-6 | WRMSR(0x803,0xdeadbeef); RDMSR(0x803): read-only reset VERSION 0x50014 expected, 0xdeadbeef actual. Two actions. | [DECISAO] STOP at APIC/IRQ overlap. No LAPIC or delivery bytes changed. `defect_m_enum_6_read_only_x2apic_version_never_mutates` remains EXPECTED-RED; integrator routing. |
| F-ENUM-7 | AP CPUID(0xb,256): type 0 expected; ECX=0x100 (type 1) actual. One action. | Fixed: terminal ECX retains only level-number bits 7:0. |
| F-ENUM-8 | GenuineIntel CPUID(0x80000001,0).EDX: reserved bits 0/8 zero expected, mask 0x101 actual. One action. | Fixed: remove the extended aliases. Basic CPUID.1 FPU/CX8 remain advertised. Intel SDM Vol.2 CPUID Extended Function Information defines these fields as reserved. |

The `defect_m_enum_{1,2,3,4,5,7,8}_*` pins assert the fixed state and are green.
The F-ENUM-6 pin also asserts the fixed state, without ignore/should_panic or
a weakened predicate, and remains red. Each pre-fix witness is included
verbatim below by the final evidence closure.

SPEC-ENUM-1 refutes blanket raw equality: initial APIC IDs differ in leaf 1
and topology leaf 0xB. I4 masks precisely those fields. This architected
difference remains a spec witness, not a defect. SPEC-ENUM-2 decodes the
existing 0x3028 address-width answer as phys=40/virt=48; the reversed source
comment is corrected while the answer stays unchanged. The CPUID instruction
does not raise #GP merely for an unsupported leaf in this model.

The host user-mode CPUID audit is a separate observation, not the guest carrier.
It found the F-ENUM-8 Intel extended aliases while confirming the basic native
words. After correction, all named native masks have missing=0 on this host;
see host-cpuid.log and its exact source in host-cpuid.rs.txt. This does not
prove guest CR4/EFER programming or a different carrier CPU.

## Verification and footprint

Carrier unavailable; production-executed substitute and limitations are above.
Gate commands, exits, logs and verbatim tails are in
`kernel/logs/solo-integration/ext-cpuid-msr-policy.cmd.txt`. Logs stay verbatim;
authored source/docs/sidecar/diff additions are US-ASCII.

Canonical FEATURED agent.ld rebuild at base and head has exactly 189 PT_LOAD
pages (161+17+11). With the live 18-page stack and one DDENV page, demand is
208. The existing span 3888..4096 remains fence-exact. PT_LOAD delta is zero;
no stack reduction, re-arm, counter graft or init/src change is required.
Base ELF SHA256: 732b61d419bd4194f301c5d8c40c64aed3022a3c55512b4f40df51866d4fc086.
Head ELF SHA256: e1dba958256d15171ef10562986bd0f8137df2f89bf4f5bc3145e6cdc4ee22f8.

The complete host suite runs serially at immutable base and authored head;
failed-name comparison distinguishes inherited failures, F-ENUM-6 and scope/
census cascades. ABI freeze uses the explicitly supplied PR replay base and
checks the unchanged frozen surface. Final gate results are recorded in the
sidecar and PR; no blanket full-suite PASS is inferred from own-pin success.

## Verbatim pre-fix witnesses

Source: products-base.log, raw SHA256 7f1936b5408f35524d6bebab36daa57bdfe0ca4b6452130df7ec34003df316fa.

Compiler profile: single; F-ENUM-1.

```text
WITNESS F-ENUM-1 indexed leaf7: CPUID(7,1) expected=zero actual=(0, 189, 0, 0); 2 transitions
  1: production configuration seed=0
  2: action=0 prefix=[0]
```

Compiler profile: single; F-ENUM-2.

```text
WITNESS F-ENUM-2 FS GS live read: I3 read live sreg MSR=0xc0000100 expected=0x123456789abc actual=0x0; 3 transitions
  1: production configuration seed=0
  2: action=0 prefix=[0]
  3: action=0 prefix=[0, 0]
```

Compiler profile: single; F-ENUM-3.

```text
WITNESS F-ENUM-3 EFER LMA live read: I3 read live sreg MSR=0xc0000080 expected=0xd01 actual=0x901; 3 transitions
  1: production configuration seed=0
  2: action=0 prefix=[0]
  3: action=0 prefix=[0, 0]
```

Compiler profile: smp; F-ENUM-4.

```text
WITNESS F-ENUM-4 AP fallback symmetry: I3/I4 fallback MSR=0xc0000081 write=false cpu=1 expected=zero/drop live actual=0xffffffffffffffff stopped=true; 2 transitions
  1: production configuration seed=0
  2: action=0 prefix=[0]
```

Compiler profile: single; F-ENUM-5.

```text
WITNESS F-ENUM-5 absent MSR facilities: CPUID.1.EDX advertises zero/drop MCE MTRR MCA PAT: 0x15080; 2 transitions
  1: production configuration seed=0
  2: action=0 prefix=[0]
```

Compiler profile: single; F-ENUM-6.

```text
WITNESS F-ENUM-6 APIC read-only overlap: WRMSR x2APIC VERSION=0xdeadbeef; RDMSR expected=0x50014 actual=0xdeadbeef; overlap IRQ/APIC owner; 3 transitions
  1: production configuration seed=0
  2: action=0 prefix=[0]
  3: action=0 prefix=[0, 0]
```

Compiler profile: smp; F-ENUM-7.

```text
WITNESS F-ENUM-7 topology terminator: CPUID(0xb,256) expected-type=0 actual=(0, 0, 100, 1); 2 transitions
  1: production configuration seed=0
  2: action=0 prefix=[0]
```

Compiler profile: single; F-ENUM-8.

```text
WITNESS F-ENUM-8 Intel reserved extended bits: GenuineIntel CPUID.80000001.EDX reserved bits0/8 expected=0 actual=0x101; 2 transitions
  1: production configuration seed=0
  2: action=0 prefix=[0]
```

## Integration closure at f0324a40e

The integration branch advanced to f0324a40e840261b3d1a234023249e3e390a9ec9.
It was merged at e813641a1638c380ffbc3469af5618971756a8a2. Conflicts were
limited to .gitignore, TRACK-U and lib.rs END bookkeeping; both lanes survive,
with this lane's row/declaration last. The MSR-arm merge was automatic.
The scope pin now compares against this integration parent. All original
pre-fix witnesses remain bound to a742a967d and the full-suite pair remains
bound to a742a967d/fbe032ead, before integration changed.

Final FEATURED parent and merged head both have 188 PT_LOAD pages (160+17+11),
18 stack pages and one DDENV page: demand 207 in the existing 208-slot span.
This smaller union is inherited from current integration; this lane's graft
has delta zero. No loader or stack change is authored. Final ELF SHA256 is
e51156ab7f6075e642b851c995539fc6e726c893b00db0a1e78db5ac7f7b944c.

The immutable serial pair completed without SIGKILL: base 12056 passed /
1003 failed / 22 ignored; implementation snapshot 12038 passed / 1038 failed /
22 ignored. All 1003 baseline failures recur, and no baseline failure heals
in that snapshot. The 35 head-only failures are F-ENUM-6, three obsolete
CPUID/MSR premises and 31 historical scope guards. Each failure name is
retained in head-only.txt. The three premises are re-aimed with provenance:
w4 now checks PAE bit 6 and suppressed MCE, w17 binds live u64 sreg replies,
and w9 checks the capability-table feature word plus indexed termination.
All three targeted tests pass at final union. Historical scope guards remain
integrator cascades; they are not presented as base-identical failures.

At final union, all 16 positive own pins pass. The complete 17-pin run has
exactly F-ENUM-6 expected-red; the green-only gate explicitly skips that
unchanged fixed-state assertion. No ignore/should_panic is added. ABI freeze
with the final PR replay base, scoped rustfmt, source diff-check, and source/
ABI scope checks pass. The final full integration superset is not claimed to
have a rerun full-suite PASS; the immutable paired suite and final targeted
checks are separately identified.

Raw logs retain inherited non-ASCII diagnostics and trailing whitespace.
Authored source/docs/sidecar and added source diff lines are US-ASCII.
The source diff-check excludes evidence logs so those raw bytes stay verbatim.

## Publication candidate at 7db54d663

Before publication, integration advanced again to
7db54d66393f89aabf76fa3fdfb3ab2f248f204a (w25-inj-fixes). It was merged at
2737bc846cad9070aab4abe41aa305c43cdfd45c. Only TRACK-U and lib.rs END
bookkeeping conflicted; both incoming records/declarations were preserved
and this lane remains last. No incoming event-injection or kernel assertion
or implementation bytes were edited. The literal scope pin now compares
against 7db54d663; forbidden production delta is still zero.

Canonical FEATURED parent/head builds both pass and retain 188 PT_LOAD pages
(160+17+11), 18 stack pages and one DDENV page: demand 207, capacity 208,
graft delta zero. The head ELF remains SHA256
e51156ab7f6075e642b851c995539fc6e726c893b00db0a1e78db5ac7f7b944c.
elf-measure-latest.py.txt reproduces the page-span calculation from real
headers and reads the provision and armed span from the actual loader.

own-latest.log is the complete 17-pin run: 16 pass and exactly F-ENUM-6 fails.
own-green-latest.log explicitly excludes that unchanged retained fixed-state
pin and reports 16 pass / zero failures. The three re-aims each pass again
in reaim-w4-latest.log, reaim-w17-latest.log and reaim-w9-latest.log. Fresh
production inputs are in inputs-latest.json.txt, with the exact compiled
binary/hash/arguments in latest-tests.cmd.txt. ABI freeze with this exact
parent, scoped rustfmt and source diff-check pass. The carrier recheck still
finds no /dev/kvm. The immutable full serial suite pair above is preserved;
this final integration superset has targeted gates, not a full-suite PASS.

## Final draft PR union at 2dcf8d5df

Draft PR: https://github.com/cinelelo-droid/veridian-os/pull/633.
The base received w25-cfg8-fixes during PR creation and became
2dcf8d5dfe58932e63d43ed0d7f6fd82fcd47340. The bookkeeping conflicts were
resolved at 9cccf7078ee1a1947512137df22a1a19704d0349: incoming .gitignore,
TRACK-U and lib.rs records survive, with enum last. Incoming PCI/kernel
implementation and cfgspace assertion bytes are untouched. The scope pin's
BASE is this exact integration parent; authored forbidden delta remains zero.

own-pr.log again reports 16 passing pins and exactly F-ENUM-6 expected-red.
own-green-pr.log and the three reaim-*-pr.log files are the serial positive
gates; pr-tests.cmd.txt records the exact new binary and arguments, and
inputs-pr.json.txt records the freshly executed production input hashes.
ABI freeze with this parent and scoped rustfmt pass. Canonical parent/head
FEATURED builds remain 188 LOAD +18 stack +1 DDENV=207, graft delta zero,
with unchanged parent/head ELF hashes. elf-measure-pr.py.txt reproduces the
actual measurements. The immutable full-suite pair is not rerun or relabeled.

Local merge-tree confirms no conflicts against 2dcf8d5df. GitHub also confirmed
the open draft mergeable after the bookkeeping merge. Evidence is retained
verbatim with prior records; F-ENUM-6 remains an integrator routing decision.
