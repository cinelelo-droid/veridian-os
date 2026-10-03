# ext-vmcs-state: post-emulation VMCS image correctness

Base: 34d1cb3b6187bfef467c61378d1214f305a68dda (wave1/integration).
Branch: feat/ext-vmcs-state. Production scope: kernel/src only.

## Mechanism and closure

F-SMP-2 CLOSED: VcpuSregImage owns a private VmxGuestState containing
interruptibility, activity, pending debug exceptions, DR7, SYSENTER CS/ESP/EIP,
PAT and DEBUGCTL. The constructor uses the previous reset literals. Exit
capture reads the nine fields from the current VMCS. Clear-state re-author
restores that vCPU's stored values, including interruptibility bit 3.
Guest NMI entry sets bit 3; switching to a sibling and back cannot clear it.
IRET is the modeled hardware transition that clears active NMI blocking.

F-SMP-3 CLOSED: move the existing full sreg capture to after CR0/CR4 emulation
and its PDPTR repair, before mov-from-CR exit reporting. There is exactly one
full capture, with no second snapshot. Its existing 40-field loop includes
CR0, CR3, CR4 and EFER, so CR0's LMA fold and CR4's fixed-window fold both land
in the parked image. VMX_RUN_GATE remains held throughout the exit fold.

The WRMSR/EFER path in vmxrun validates legality and synthesizes #GP; it does
not write guest EFER. The subsequent userspace sreg write already authors the
image; apply_sregs_to_vmcs derives LMA from LME and landed CR0.PG and updates
entry controls. The new engine executes that existing fold and round-trip.
advance_guest_rip mutates RIP, outside the sreg image; the existing
sync_regs_from_vmcs runs after the advance and before reporting the exit.
No represented guest field is mutated after the relocated sreg capture.

SYSENTER is guest-writable through W15's passthrough MSR bitmap and per-VMCS
load/store areas; its VMCS fields must survive re-author too. DR7, PAT and
DEBUGCTL are conservatively captured as opaque VMCS values. This lane does
not enable additional debug/PAT hardware save/load controls or add MSR
emulation: its invariant concerns what the VMCS carries, not unsaved hardware
registers. The existing VMCS link pointer is structural, not guest-evolved;
SMBASE is unused by this payload's non-SMM delivery path.

SVM unchanged: its VMCB save area is the parked state itself. The SVM run arm
reads that same VMCB after VMRUN, and the sreg door reads/writes it directly;
there is no clear-state re-author from a separate stale software snapshot.

SYS_VM_RESET unchanged: its documented delivery-epoch contract clears
software delivery cells and the three backend entry/window surfaces, not
architectural guest registers. Neither its signature nor its transaction
changes here. Warm target INIT remains F-SMP-1 and requires the separate
approved target reset contract.

## Re-proof and bounds

The new r_ext_vmcs_state extractor mechanically reuses r_ext_smp_ipi's engine
builder and deep-audit PRELUDE. Prior files and defect assertions are untouched.
It additionally extracts the live VcpuSregImage/VmxGuestState definitions and
constructor/methods, field encodings, sreg map, effective/shadow helpers,
configure_vmcs_guest_state, sync_sregs_from_vmcs, both CR emulators and the
EFER door apply. A source-order gate requires the single full capture to follow
both emulators, and requires regs capture to follow RIP advancement.

The extended BFS reuses Life/System, source-extracted ensure/mark and consume,
then adds each vCPU's CR0.PG dimension. Each entry chooses no CR fold, PG clear
or PG set; its post-exit image and clear-state restoration execute the live
capture/configure/emulator functions in a register-bank hardware abstraction.
This is a scheduled source replay, not execution of all vmxrun assembly.
VMREAD/VMWRITE succeed; fixed MSR windows are NE-only for CR0 and VMXE for CR4.
The CR projection fixes LME=1 and PAE=1 and explores PG=0,1 (hence LMA=0,1);
the replay also compares full CR0/CR4/EFER words before and after restoration.
Hardware entry validation, nested-host faults and unsaved hardware state are
outside this product. NMI entry/IRET effects are the same explicit SDM
projection as the audit, with nonterminal ages quotiented to 31. The separate
software/capacity products retain their original vector/capacity/flag bounds.

Verbatim graph output (kernel/logs/ext-vmcs-state/graph.log):

```text
VMCS state closure: 1394 states; 10261 transitions; 0 nested-NMI violations; 0 stale-CR restores; live capture/re-author/CR0 fold; 2 CPUs; PG=0,1; NMI/IRET; age quotient
evolved field roundtrips: 72 checks; 9 fields; 2 CPUs; reset/evolved palettes; paging=0,1; live CR0/CR4/EFER folds; 0 mismatches
VMCS lifecycle closure: 354 states; 1408 transitions; 0 nested-NMI violations; source ensure_current_vmcs; source first-entry/init interruptibility predicate; SDM NMI entry sets bit3, IRET clears; age quotient
delivery closure: 4178 CPU-symmetric two-vCPU states; 289896 attempted transitions; 0 exclusions; capacity=4; vectors=14,48; age=0/nonterminal/32; intst=0,1,8,read-fail; IF=0,1
lock closure: 244 states; 710 transitions; 69 active reset refusals; 8 half-commit states unobservable; owners=free/door/run; CAP_SPACE prepare gate; slot-order acquire; release after both writes
IPI closure: 7 states; 4032 transitions; 676 SIPI drops; 672 selective-INIT decisions; phases absent/wait/active/stopped; xAPIC+x2APIC; physical+logical; all shorthands; vectors 0x99/0x9a; blocked=0,1
reflection class: 256 cases; all 32 exception-class vectors; both targets; both consume orders; single and simultaneous reporters; independent codes 5/7
capacity/relatch: 2040 cases; both CPUs; tail lengths 0..4; NMI/PF/external; all intst 0..15+read-fail; IF=0,1; both fail surfaces
```

The original F-SMP-2 and F-SMP-3 defect pins turn green through the corrected
source predicates and graph. The new executable round-trips strengthen those
predicates by checking the actual capture/re-author functions. The original
warm-INIT defect pin stays red. The prior lane's literal END-placement pin
necessarily turns red after this successor is admitted; it is not edited.

## Live carrier and residual frontier

Same command and unchanged carrier production; host CPU 0, two guest CPUs:

```sh
VMM_SMOKE_FEATURES=ext-smp-ipi bash tools/run-w3-linux-guest-r2.sh \
  --linux-guest-carrier --cpu host --smp 1 --memory 768 --release \
  --timeout 600 --run-root "$HOME/.devin-files/ext-vmcs-state-final" \
  --log "$HOME/.devin-files/ext-vmcs-state-final.log"
```

At AP exit 10 the formerly contradictory lines now agree, consecutively:

```text
[HYP] w7 entry image: efer=0xd01 entry_ctls=0x13fb cr0=0x80050033 cr4=0x20b0 cs.ar=0xc09b
[vmm_smoke] ext-smp AP exit: n=10 kind=0xf p0=0x1c p1=0x0 rip=0x99fd5 cr0=0x80050033 efer=0xd01 cs=0x8
```

The next AP exit executes at RIP 0xffffffff812a058b, CS 0x10 with EFER 0xd01;
the unchanged carrier now reports long=1. This proves progress beyond the
previous 0x7000 EPT frontier, not scheduled AP userspace. Final census:

```text
[vmm_smoke] ext-smp done: icr=4 init=1 deassert=1 sipi=2 drop=1 vector=0x99 bsp-attempts=3540 bsp-exits=3540 ap-attempts=36 ap-exits=36 ap-failures=0 rip-changes=30 protected=1 long=1 cpl3=0 bound=entry-budget
```

AP entries exhaust the existing budget while RIP revisits
0xffffffff812ffbab/0xffffffff812ffbad. No new budget, VMM behavior or userspace
claim is introduced. The guest/BSP carrier completes and prints SYS_PROCESS_EXIT.

## Reproduction and gates

From neutral cwd /tmp, RUST_MIN_STACK=16777216 and R01A_HOST_REPO_ROOT=<repo>:
`cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml --lib
r_ext_vmcs_state -- --nocapture` regenerates the engine from live source and
checks all graph counts. The original r_ext_smp_ipi subset also runs separately.
Generated engine: target/ext-vmcs-state-host/transitions.rs. The committed
transitions.rs is its US-ASCII-normalized snapshot; reproduction builds from
live source. Normalization escapes non-ASCII as \\u{hex}, converts CRLF to LF
and removes trailing whitespace, preserving diagnostic and source text.
Raw hashes are recorded separately in hashes.txt.

Kernel target check, VMX/SVM feature check (with acpi) and ABI freeze pass.
Kernel-only Clippy (--no-deps) passes. Including dependency lints is blocked
identically at base and head by shared/src/sched_gate.rs's denied
redundant_comparisons; that file is outside scope. Formatting compares base/head
formatter hunks with pinned nightly rustfmt without rewriting unrelated drift.
No new production formatter hunk is introduced. New Rust files are
fully formatted. Full-suite failure deltas are attributed in paired-delta.txt;
exact commands, counts and hashes live in the sidecar and gate logs.

Paired committed suites: base 8998 passed / 512 failed / 19 ignored;
head 8995 passed / 520 failed / 19 ignored. Exactly 510 failures are shared,
two heal (F-SMP-2/F-SMP-3), and ten are added: the superseded
pre-emulation sync-order literal, and nine historical review
purity guards for kernel production/docs changes. Every added name and failure
is attributed in paired-delta.txt; no old assertion is edited. All five new
lane pins pass. This is classified expected-red, not an all-green suite claim.

Integration refresh: only bookkeeping conflicted. The incoming ARP correction
changes no kernel/carrier production source; all three corrected kernel file
hashes match the carrier's source and the graph counts are unchanged. The
existing carrier evidence is retained on those identical source hashes.
The incoming correction's five pins pass. The old ext-smp-ipi END literal is
now baseline-carried, rather than a new delta.

Remote CI bound: the eighteen checks recorded in ci-bound.log never started.
GitHub annotations name failed account payments or an Actions spending limit;
no runner log exists. Local gates above ran; remote CI is not claimed green.

No ABI frozen record, boundary row, manifesto, prior pins/logs, docs/ring0,
shared/libveridian/init/vmm_smoke production or TRACK-U history rows changed.
