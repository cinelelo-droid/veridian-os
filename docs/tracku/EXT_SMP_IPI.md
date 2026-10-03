# ext-smp-ipi: cold AP startup and two-context delivery audit

Base: 90844a1dec8c5e73aabad60e89c6f6f1545ae3b2, wave1/integration.
Branch: feat/ext-smp-ipi. Verdict: bounded AP startup; [DECISAO].

## Carrier contract

Enable `VMM_SMOKE_FEATURES=ext-smp-ipi` with
`tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host --smp 1
--memory 768 --release --timeout 600`. Host SMP remains ONE. Guest ACPI
and CPUID describe TWO CPUs, APIC IDs 0/1. The kernel's `cpu != 0`
guard in vmxrun.rs is a HOST runner restriction, not a guest-vCPU limit.
Both guest vCPUs time-share host CPU 0 through the existing VMX gate.

The opt-in VMM leaves the LAPIC GPA out of EPT and services individual
32-bit MMIO instructions. ICR high writes set destination; EVERY low
write commits an ICR, including identical repeated SIPIs. The old
page-poll change detector is disabled only in this feature. x2APIC MSR
ICR writes use the same startup decoder; the carrier exercises xAPIC.
Physical APIC ID 1 and all-excluding-self route to the AP. Logical
destinations stay unresolved. All-including-self INIT and warm INIT are
counted architectural decisions. Targeted interrupts after startup also
stop the AP at a named decision instead of using the VM broadcast door.

Cold INIT creates a FRESH vCPU at capability slot 9, in the same VM and
guest memory as the BSP. SIPI authors CS.selector=vector<<8,
CS.base=vector<<12, RIP=0, real-mode segment images and CR state using
existing doors. A second SIPI is dropped after startup. Each VMX backend
owns a separate Vmcs, segment image, GPR image and delivery slots.
PDPTR0..3 are fields of the selected VMCS, refreshed by the SAME w20
entry path; the census counter is global. This is source evidence for
per-VMCS storage, not a claim that the AP reached PAE paging at runtime.

The AP services CPUID, supported MSRs, device MMIO and already-emulated
CR-access exits (reason 28). Entry attempts and successful door returns
are counted separately; a return is not proof of successful VM entry.
Entry-failure reason 0x80000021 is counted as failure. Protected/long
and CPL3 fields are observations of the parked segment image, not a
scheduled-userspace marker. AP execution has a 4096-attempt bound.
Once the AP has stopped and both SIPIs have been observed, the carrier
stops the BSP too and prints its census. This avoids treating a stopped
AP as a continuing participant in the VM broadcast injection policy.

Canonical final-tree carrier evidence and hashes are under
`kernel/logs/ext-smp-ipi/`; gate results and reproduction commands are
in `kernel/logs/solo-integration/ext-smp-ipi.cmd.txt`.

Final carrier (runner rc=0; terminal marker observed):

```text
[vmm_smoke] ext-smp AP entry: cs-base=0x99000 rip=0
[HYP] w7 entry image: efer=0xd01 entry_ctls=0x13fb cr0=0x80050033 cr4=0x2000 cs.ar=0xc09b
[vmm_smoke] ext-smp AP exit: n=10 kind=0xf p0=0x1c p1=0x0 rip=0x99fd5 cr0=0x50033 efer=0x901 cs=0x8
[vmm_smoke] ext-smp AP exit: n=11 kind=0x7 p0=0x7000 p1=0x2000000000000000 rip=0x6fff cr0=0x50033 efer=0x901 cs=0x10
[vmm_smoke] ext-smp AP bound: unhandled-AP-EPT
[vmm_smoke] ext-smp done: icr=4 init=1 deassert=1 sipi=2 drop=1 vector=0x99 bsp-attempts=3514 bsp-exits=3514 ap-attempts=11 ap-exits=11 ap-failures=0 rip-changes=11 protected=1 long=0 cpl3=0 bound=unhandled-AP-EPT
```

The two post-CR0 lines disagree on the same exit: hardware VMCS CR0/EFER
already contain PG/LMA, while the door image is pre-emulation. A BSP
entry lies between AP exits 10 and 11. The next AP entry runs vmlaunch
and applies its cached image. The resulting frontier is an EPT read
outside the authored map at GPA 0x7000, not a device MMIO or triple fault.
The lower-level defect is the stale CR/EFER restore; the census honestly
calls the boundary unhandled-AP-EPT. The door census reports long=0
and cpl3=0. VMCS diagnostics show LMA=1 at exit 10, but no subsequent
64-bit or scheduled AP execution is proven.

The agent.ld-linked ELF has 96 PT_LOAD pages + 16 stack + 1 DDENV = 113
staged pages, inside the EXISTING 3888..4002 band (114 pages). No loader
band edit or new boundary row is needed. ELF and source hashes are in
`kernel/logs/ext-smp-ipi/build-identity.log`.

## Graph construction and abstraction

`r_ext_smp_ipi.rs` REUSES the original deep audit PRELUDE encoding.
It extracts the LIVE vm.rs injection/reset methods, the cap/space.rs
occupancy/commit body, the vmxrun.rs consume slice and BOTH relatch
surfaces. It compiles these with the new `two-vcpu.rs` graph visitor.
The original audit and every prior defect pin remain byte-identical.

The state product has TWO delivery objects plus the SHARED VM pending
shadow. Each object retains staged vector/code, capacity-four tail,
age, reported exception/PF qualification and HLT marker. CPU exchange
symmetry canonicalizes the pair only after checking transition effects
on the named sibling. Generation is erased after each atomic reset:
software old-epoch occupants are cleared by the extracted reset code.
Backend entry-event/window clearing is outside that software slice.
The VM injection door deliberately broadcasts external vectors to both
CPUs: the shared pending shadow is not a target-owned mailbox. Isolation
means sibling local-slot equality and fault-reporter-only delivery; it
does not reinterpret a documented VM broadcast as a targeted IPI.

Delivery palette is {14,48}, not all 256 vector identities. Nonterminal
ages 1..31 form one class, with a waiting edge and threshold edge;
age 0 (fresh FIFO arbitration) and 32 remain distinct. Interruptibility
inputs are {0,1,8,read failure}; IF is both 0/1. Exact vector identity,
two distinct external FIFO orderings and all four tail occupants are
not exhausted in this product. Separate source-executed boundary cases
cover all 32 synchronous-class vectors, independent error codes, both
reporter/consume orders, NMI/PF/external and full tail lengths 0..4.
The capacity cases are reachable constructions using target staging
and blocked consume, not a claim that all are guest IPI-door reachable.

| Exhaustion / case sweep | States | Transitions / cases | Result |
| --- | ---: | ---: | --- |
| Software delivery product, symmetry + age quotient | 4178 | 289896 attempted, 0 exclusions | conditional PASS |
| Lock protocol projection | 244 | 710 | PASS; 69 reset refusals, 8 hidden partial commits |
| Startup decoder | 7 | 4032 | PASS; 676 SIPI drops, 672 selective-INIT decisions |
| Reflection class | - | 256 cases | PASS |
| Capacity / interruptibility / relatch | - | 2040 cases | PASS |
| VMCS lifecycle + source consume | 182 | 746 | REFUTED; 56 nested-NMI edges |

Green pins recompute and cite these counts. The software graph checks
sibling object equality on every consume and relatch, reflection-shadow
ownership, staged exception priority despite sibling external activity,
refusal-before-mutation, tail uniqueness and cleared-state non-delivery
after reset. It does not prove whole-machine interruptibility isolation:
the VMCS lifecycle counterexample below refutes that stronger claim.

The lock graph is a MANUAL projection of the source protocol, not the
machine-code execution of spin locks. CAP_SPACE gates runner prepare;
each run owns its latch until return; a door acquires latches in table
order before mutation and releases only after both writes. Reset refuses
any active runner before lock acquisition. An adversary can complete a
pre-existing run while an injection door waits for the second latch.
The model permits an internal first-vCPU write before the second write,
but no runner can observe either until both locks are released. Source
pins check the all-latch acquisition and active-reset guard. Rights/CDT,
teardown, missing objects, generation exhaustion and real host SMP are
outside the finite lock graph. No full unbounded-product proof is made.

## Final gates and suite attribution

At integrated base 113458a0a, all required cargo checks, manifest check
and ABI freeze return rc=0. The four new Rust files pass the pinned
rustfmt; legacy formatting drift is paired, with zero action delta.
Clippy fails before VMM at the same shared expression on both trees.

```text
BASE: test result: FAILED. 8972 passed; 501 failed; 19 ignored; 0 measured; 0 filtered out; finished in 125.50s
HEAD: test result: FAILED. 8970 passed; 514 failed; 19 ignored; 0 measured; 0 filtered out; finished in 128.34s
OWN: test result: FAILED. 8 passed; 3 failed; 0 ignored; 0 measured; 9492 filtered out; finished in 1.46s
```

The full suite is NOT green: 501 failure names retained, 13 new, none
healed. Three are the new fixed-state defects; eight are old census or
prior-lane diff-scope pins, and two are lexical reset readers selecting
the new feature-only reboot refusal before the existing reset block.
Exact names, messages, logs and attribution are committed under
`kernel/logs/ext-smp-ipi-audit/paired/`. No old test or defect pin changed.
The software reset transition is checked by the new executable graph;
the earlier lexical F-DA-6 failure is not evidence of a kernel regression.

## Reachable findings and decisions

Source anchors at integrated base 113458a0a (kernel files unchanged):
- F-SMP-1: vmm_smoke/src/boot/smp.rs (Startup::accept INIT refusal),
  kernel/src/vm.rs (reset_delivery_epoch clears every populated vCPU).
- F-SMP-2: kernel/src/arch/x86_64/vmx.rs:2304 (ensure_current_vmcs),
  :2571/:2611 (configure_vmcs_guest_state, interruptibility=0);
  kernel/src/arch/x86_64/vmxrun.rs:231 (first_entry predicate).
- F-SMP-3: kernel/src/arch/x86_64/vmxrun.rs:1038 (sregs snapshot),
  :1144 (later CR0 emulation), :1234 (later CR4 emulation).

### F-SMP-1: target-only INIT reset unavailable ([DECISAO], M requirement gap)

Active-AP witness: cold INIT -> SIPI(0x99) -> broadcast ext48 -> blocked
AP consume parks ext48 in the AP tail -> warm target INIT. The decoder
returns SelectiveResetDecision, leaving the tail occupied and stopping
the AP. The fixed-contract pin requires the AP's entire delivery state
cleared and WaitSipi, with the BSP untouched. There is NO illegal entry
after refusal: this is an unmet SDM startup contract, not silent reset.

`SYS_VM_RESET` clears ALL vCPUs and the shared pending shadow. It cannot
stand in for AP-only INIT while the BSP runs. Frozen register doors do
not clear staged/tail/age/report/HLT state atomically. A selective door
would also need a decision about VM-level broadcast-shadow ownership,
active-runner exclusion and backend event/window/PDPTR state. We do not
add that ABI or infer that blocked INIT can proceed.

Pin: `defect_smp_warm_init_must_discard_only_target_delivery`.

### F-SMP-2: switching VMCS clears an active NMI block (M, [DECISAO])

Shortest BFS witness, five transitions from empty state:

1. VM NMI door stages vector 2 on both vCPUs.
2. CPU 0 entry arms NMI; hardware NMI entry sets interruptibility bit 3.
3. CPU 1 entry arms its NMI; neither CPU has executed IRET.
4. A second VM NMI door stages vector 2 on both vCPUs.
5. CPU 0 re-entry switches VMCS, clears its active NMI block, arms NMI.

The LIVE `ensure_current_vmcs` returns true after vmclear/vmptrld on
every change of VMCS. `first_entry = vmcs_clear || !ever_entered` then
calls configure_vmcs_guest_state. That function unconditionally writes
VMCS_GUEST_INTERRUPTIBILITY=0, BEFORE consume reads interruptibility.
The lifecycle graph executes the extracted ensure/mark functions and
source-derived first-entry/clear predicates with per-CPU bit-3 state.
NMI entry and IRET are explicit SDM model transitions. The carrier proves
the switch/re-author path reachable, but does NOT observe a nested NMI.

Pin: `defect_smp_vmcs_switch_must_preserve_active_nmi_block` asserts zero
nested-NMI edges. A correct fix must separate VMCS launch state from
guest initialization and preserve guest-evolved interruptibility,
activity/debug/SYSENTER/PAT state across switching. That changes the
kernel delivery boundary; per the task, we STOP rather than select it.

### F-SMP-3: CR emulation follows the parked-image snapshot (M)

`sync_sregs_from_vmcs` executes BEFORE the CR-access fold. At an AP
CR0.PG write, the VMCS is changed from 0x50033 to 0x80050033 and EFER
from 0x901 to 0xd01, while the cached parked image remains pre-write.
A BSP entry displaces the AP VMCS; AP re-entry's first-entry re-author
restores the cached CR0/EFER. The carrier records the hardware w7 entry
image and the AP's pre-write door values on the same exit.

Witness: AP CR0 exit -> snapshot old CR0 -> emulate new CR0 -> BSP
switch -> AP first-entry image writes old CR0. The ordering pin builds
the scalar witness from LIVE source order; it is not a second runtime
trace. It requires the image to include the emulated value before any
future switch. Together with F-SMP-2 this forbids claiming a correct
long-mode transition from a transient w7 LMA print.

Pin: `defect_smp_cr_fold_snapshot_must_include_emulated_write`.
No kernel production edit is made in this lane's decision delivery.

## Decision choices for a follow-up

1. Approve a backend correction separating initial guest authoring from
   clear/launch selection, preserving non-door VMCS state and snapshotting
   every post-exit emulation before it becomes the parked image.
2. Approve a target-vCPU INIT/reset contract, specifying shared pending
   ownership and lock ordering; then implement and re-derive the product.
3. Keep the cold-only bounded carrier and retain these expected-red pins.

No existing ABI byte, kernel/src byte, existing defect pin or prior
evidence is changed. No AP scheduled-userspace or second-boot claim.
