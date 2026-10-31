# R0.1E: Base boot stabilization and TCB page-fault diagnosis

## Scope and root cause

The base boot previously stopped with `#PF RIP=0x7005`. Three disposable
reproductions recorded error code zero (non-present, read, supervisor), CR2
`0x8056ac01`, and the active kernel CR3. Symbol/disassembly correlation
identified `0x7005` as the low 32-bit portion of
`0xffff_ffff_8000_7005`, the return after a call in
`CapabilitySpace::alloc_object<TcbObject>`. CR2 was similarly a truncated
kernel-stack address. Neither was a valid user RIP, physical address used as
virtual, payload entry, mapping, trampoline, or stale user translation.

The first divergent state was kernel-stack underflow. The debug frame for
`syscall::dispatch` reserves 0xb798 bytes and the managed-TCB constructor
reserves 0x53c0; the old 64 KiB stack could not contain that nesting. A 128
KiB stack, compile-time lower bound plus 8 KiB interrupt reserve, and
`no-redzone` are the minimal correction. No low-memory identity map,
user-accessible kernel mapping, NX relaxation, RIP skipping, or test
suppression was introduced.

## Diagnostic and TLB relation

Feature `r01e-tcb-pf-diagnostic` records TCB creation, context/vspace setup,
code/stack walks, enqueue, switch-in, user syscall entry, and a best-effort
page-fault snapshot. Normal snapshots walk PML4E/PDPTE/PDE/PTE and leaf frames
for intended RIP/RSP. The fault handler uses only try-lock snapshots.

The original fault predates and is independent of R0.1D. A distinct base-boot
TLB timeout arose because a fixed all-online-CPU vector waited for CPU 3 while
it ran an unrelated VSpace with IF masked in a syscall path. R0.1D ACK
publication, equality, timeout, and reclaim rules remain unchanged. R0.1E
publishes active and pre-switch pending CR3 values; a shootdown targets their
union plus the local CPU. Two pure host regressions cover this union and a
local-only child-VSpace case.

## Evidence and limits

The isolated host harness reports 44 tests. Debug and release R0.1E builds
pass. Three disposable four-vCPU base boots reached LLM and Vision user
programs with R0.1E mapping, Ring 3, payload-completion, subsequent-userland,
and base-stabilization markers; the verifier rejects `#PF`, `#UD`, panic, and
timeout. One isolated R0.1D regression retained ACK, stale-translation,
serialization, and post-ACK reclaim markers.

This does not prove arbitrary SMP topology, CPU hotplug, PCID/INVPCID,
page-table destruction, general TLB concurrency, or positive VMX, SVM, and
IOMMU hardware execution. Those remain separate bounded work.
