# Row 94 -- target INIT and SIPI-release

Approved ext-vcpu-init amendment to ABI-FREEZE-1.0 section 13.

| # | Name | Args in | Out | Errors | Authority | Semantics |
| --- | --- | --- | --- | --- | --- | --- |
| 94 | SYS_VM_VCPU_INIT | RDI=vm_cptr, RSI=target table slot, RDX=phase (0 INIT, 1 SIPI-release); remaining registers reserved/ignored | RAX=0 | existing SYS_ERR_VM_*; invalid root MAX | Vm+WRITE, generation-valid cap/CDT; populated nonzero target slot | Target-local transaction, then fenced entry authoring |

The selector is the VM table index returned by SYS_VCPU_CREATE, not the CPtr
where that vCPU capability was installed and not a guest APIC ID. Slot zero is
the BSP. Both phases refuse slot zero: full reset remains row 93's contract.
Bad phase, out-of-range selector or release of a nonwaiting target is
InvalidArgument (SYS_ERR_VM_DENIED). An unpopulated selector is VcpuNotFound
(SYS_ERR_VM_NOT_FOUND); active, entered, dying or kicked target is VmBusy
(SYS_ERR_VM_INVALID). Invalid cap/right/CDT is the existing CapSpace mapping.

INIT scans active target runners under CAP_SPACE before locking the target
latch. The guards precede every delivery write. No sibling latch is acquired.
Success discards target staged head/code, capacity-four tail, age, reported
exception, PF qualification and HLT marker and sets wait_sipi + init_pending.
The shared pending cell and boot_generation are never written. Refusals only
change census counters; neither phase has a fallible step after commit starts.

WaitSipi prevents VCPU_RUN. Existing register and segment doors remain legal
while parked so the VMM can author the SIPI entry. Phase 1 lifts that fence
after authoring and preserves init_pending. The next VMX entry reauthors the
target image even if its VMCS is still current: interruptibility, activity and
pending debug are reset before restore. PAT, DR7, SYSENTER and debugctl retain
their image values; this is the approved delivery reset, not a claim of complete
architectural INIT for every processor register. SVM clears V_IRQ, vector,
interrupt shadow and EVENTINJ before entry. Failed preparation cannot enter
with old delivery state. GPR/CR/segment authoring is the VMM's SIPI obligation;
phase 1 is not a substitute for it.

The VM pending cell is a vector shadow, not a target queue. External vectors
are broadcast candidates. Exception-class candidates require an existing
target staged/reported owner at consume. Clearing that owner leaves a retained
shadow unable to manufacture an old target qualification. This distinction is
source-replayed in the ext-vcpu-init products, including all exception vectors.

Census records requests, INIT commits, SIPI-release commits, busy/BSP refusals,
all refusals and discarded surfaces. `wait` records a successful INIT park
(1), otherwise 0; it is not a readback on refused requests. No new error code
or capability type is introduced. SYS_VM_RESET's body, generation and shared
shadow semantics are unchanged.
