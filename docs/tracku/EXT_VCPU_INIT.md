# ext-vcpu-init -- target delivery contract

Assigned base: 9c098e0c1981b9cde0919d279a9e9fc1861169a7. Final paired base:
85793c662a2de00947925406bf3ab908493a5070. Branch: feat/ext-vcpu-init.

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
The final base advances added three review lanes; production and carrier
sources were byte-identical. The paired full suite was repeated: base 9043
passed / 529 failed / 19 ignored; head 9041 passed / 538 failed / 19 ignored.

The legacy r_ext_smp_ipi F-SMP-1 test remains red because its frozen harness
invokes the decoder but never invokes a reset transition on its System state.
This lane does not edit that prior pin or prior two-vcpu.rs evidence. The new
extractor reuses its exact function, inserts the live operation before the
unchanged fixed-state assertions, and passes. Other residuals are the shared
shadow contract (old external broadcast candidates remain VM-owned), no AMD
runtime carrier, and the named AP frontier. SVM source and feature compilation
cover its delivery-surface reset. Evidence and paired attribution are under
kernel/logs/ext-vcpu-init/; no healed failures and nine added failures are
frozen review scope predicates rejecting this authorized lane. The final
addition is r_rev_w22_blk_persist::tests::zero_unowned_production_bytes,
which rejects any kernel/shared/VMM bytes in its HEAD-to-integration range.
Clippy stops at the same shared sched_gate redundant-comparison error on the
paired base and head; both logs are retained. Kernel checks, freeze, new pins
and scoped formatting pass.
