# ext-vcpu-init -- target delivery contract

Assigned base: 9c098e0c1981b9cde0919d279a9e9fc1861169a7. Final paired base:
4576030471e0d9ca33e66b796d420a8745e06c9f. Branch: feat/ext-vcpu-init.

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
The latest integration also advanced the AP carrier telemetry and entry
budget. Its union preserves the warm-INIT path and the new AP telemetry.
The final paired full suite at source HEAD daaf78aae36b6985030da72dfb69a1d2db260035
was repeated: base 9700 passed / 630 failed / 19 ignored; head 9686 passed /
651 failed / 19 ignored. Sorted comparison gives 22 added, one healed, and
629 shared failures. The healed name is unchanged; added names are the
original 21 plus r_corr_w25_rtc_wallclock::tests::corr_scope_zero_production_bytes.
Current receipts have the post-rtc-corr- prefix;
the preceding suite receipts remain unchanged.

All eight incoming W25 process lifecycle pins pass on both sides. The one
shared failure from the preceding pair is defect_am12_1_dup_loader_arm's frozen line-count
assertion: expected_count=5088, live loader=5095 on both sides. The incoming
loader comment adds seven lines; the old pin and census arm are unchanged.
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
kernel/logs/ext-vcpu-init/. The 22 added failures are frozen review or
corrective scope predicates rejecting this authorized lane, including
W24/W25 predicates whose checked ranges now include these production bytes.
Clippy stops at the same shared sched_gate redundant-comparison error on the
paired base and head; both logs are retained. Kernel checks, all seven INIT
pins and scoped formatting pass. SMP is 10 pass/1 expected-red bookkeeping
literal; VMCS is 4 pass/1 superseded END literal.

The initial gated --amend bake passed. The freeze guard now fails on both
the paired integration base and HEAD with `lost marker: ee1cbf3a`: the base
removed this record from the freeze document while the committed manifest
retains it. abi-freeze-base.log and abi-freeze.log reproduce the same
failure. A gate PASS on this composition requires an integration repair;
the guard and immutable record have not been bypassed. The latest paired
freeze receipts are post-rtc-corr-freeze-base.log and
post-rtc-corr-freeze-head.log; both reproduce the lost marker and stale
manifest failure. Publication remains blocked by CONTRIBUTING's freeze gate.

The preceding integration added W25 process lifecycle UART telemetry and loader
comment provenance; the stage span remains 3888..4021.
Target INIT production, startup decoding, entry helper, source extractors,
legacy assertions and prior audit artifacts are byte-identical to e061d29d3.
The incoming W25 pins, carrier logs, persona and loader are preserved
byte-for-byte, including the incoming process lifecycle persona and logs.
All target INIT and regression products were re-extracted
and retain the counts above. Kernel checks, the VMX/SVM feature check, the
ext-smp-ipi VMM check and scoped formatting pass. The focused results remain
7/0 INIT, 10/1 SMP and 4/1 VMCS; the two failures are the same superseded
bookkeeping assertions. Current clippy repeats the sched_gate.rs:21 error
on both base and head. No new carrier was run for this telemetry-only update;
the carrier observations above are bounded to their recorded compositions.
The preceding integration adds the W25 RTC review only. All production,
personas and prior source engines are byte-identical to 0855f9771. Incoming
review pins, report and logs are byte-identical to integration. The focused
products and all local checks were repeated on this composition; no carrier
rerun or new runtime claim is made for the review-only update.
The preceding integration adds the W25 process lifecycle review only; all
production, personas and prior source engines are byte-identical to
db310feba. Incoming review report, pins and evidence are byte-identical to
integration. The source products and local gates were repeated with the
paired results above. No new carrier was run for this review-only update.
The latest integration carries the RTC correction: claim/provenance records,
implementation pin comments and the RTC persona's PM/century decode. All
kernel/shared/libveridian/init/VMM bytes, the INIT/startup/VMCS engines and
the carrier runner are byte-identical to 9720a68a9. Incoming corrective
records, tests and persona are preserved byte-for-byte from integration.
The source products and local gates were repeated; the prior carrier
observations retain their recorded composition bounds, with no new run.
