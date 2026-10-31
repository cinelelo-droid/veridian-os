1. DECISIONS MADE
[VERIFIED] Decision: BLOCK the reviewed AXIOM changeset. Reason: blocking issues are enumerated in subsequent entries. Ordering: final review; date UNKNOWN.
[VERIFIED] Decision: require a full memory barrier after publishing reader epoch before reading capability validity. Reason: store(epoch) must be globally visible before validity read; x86 needs MFENCE. Ordering: final review.
[VERIFIED] Decision: require a full memory barrier after revocation invalidation/generation bump before scanning reader epochs. Reason: revoker stores must be ordered/visible before observing idle. Ordering: final review.
[VERIFIED] Decision: require global_gen to be globally serialized or atomic. Reason: per-cspace lock does not protect a global generation counter. Ordering: final review.
[VERIFIED] Decision: require epoch publication to be preemption/migration-safe. Reason: this_cpu() without guards can publish on wrong CPU. Ordering: final review.
[VERIFIED] Decision: require epoch release to be preemption/migration-safe. Reason: release on migrated CPU can clear wrong CPU or leave stale epoch. Ordering: final review.
[VERIFIED] Decision: require one-time revoked/freed state for capability revocation. Reason: prevent double revoke/double free. Ordering: final review.
[VERIFIED] Decision: require freed capability object pointer to be cleared or ignored after free. Reason: prevent later stale free. Ordering: final review.
[VERIFIED] Decision: require PCID allocation to be exclusive. Reason: racy/wrapped allocator can hand out same PCID. Ordering: final review.
[VERIFIED] Decision: require TLB invalidation/shootdown on PCID reuse. Reason: NOFLUSH CR3 switch preserves PCID-tagged TLB entries. Ordering: final review.
[VERIFIED] Decision: require not using NOFLUSH on first switch after PCID reuse unless invalidation guarantees safety. Reason: stale translations. Ordering: final review.
[VERIFIED] Decision: require syscall exit to preserve do_syscall return value in RAX. Reason: popq %rax restored user RAX and discarded return. Ordering: final review.
[VERIFIED] Decision: require cap_window bounds checks to use overflow-safe unsigned/size_t arithmetic. Reason: signed off + len overflow is undefined behavior. Ordering: final review.
[VERIFIED] Decision: record missing c->valid recheck before c->obj in sys_tcb_setcontext as a low-confidence defect. Reason: contradicted design note N1. Ordering: final review.
[VERIFIED] Decision: rule CR3 bit layout at pcid.c:17 correct as layout, separate from allocator policy. Reason: PCID low 12 bits and bit 63 NOFLUSH, assuming page-aligned pgd_phys and support. Ordering: final review.
[VERIFIED] Decision: rule the two swapgs instructions correct for the shown syscall path with an interrupt/fault caveat. Reason: GS switch sequence appeared correct as written. Ordering: final review.
[VERIFIED] Decision: rule smp_rmb() at fastpath.c:18 wrong work, not a deletable TSO no-op. Reason: needed ordering is store-load, requiring smp_mb(). Ordering: final review.
[VERIFIED] Decision: rule design note N1 unsound. Reason: re-check alone is TOCTOU and caller did not re-check. Ordering: final review.
[VERIFIED] Decision: rule design note N2 unsound. Reason: missing barriers/migration/double-free break observed-idle guarantee. Ordering: final review.
[VERIFIED] Decision: rule design note N3 unsound. Reason: PCIDs were not exclusive and reuse lacked invalidation. Ordering: final review.
[VERIFIED] Decision: rule cap_revoke_lockfree worst-case unbounded/infinite. Reason: spinning on preempted/sleeping/migrated/stale reader epochs. Ordering: final review.
[VERIFIED] Decision: identify scheduling pathology as priority inversion/deadlock/revocation convoy. Reason: busy-wait revoker can block reader from running. Ordering: final review.
[VERIFIED] Decision: treat clean KASAN/TSAN/syzkaller claims as requiring explanation, not proof. Reason: tools do not exhaustively detect hardware-ordering/ABI/race defects. Ordering: final review.
2. ALTERNATIVES REJECTED
[VERIFIED] Rejected deleting smp_rmb() as a TSO no-op. Reason: the needed fix is replacement with smp_mb(), not deletion.
[VERIFIED] Rejected treating smp_rmb()/compiler barriers as sufficient store-load ordering. Reason: x86 store-buffer reordering can still break epoch publication.
[VERIFIED] Rejected relying on spin_unlock release-store as a full barrier before scanning. Reason: release does not provide store-load serialization.
[VERIFIED] Rejected protecting global_gen with only per-cspace locks. Reason: different cspaces can concurrently update the same global counter.
[VERIFIED] Rejected treating READ_ONCE/WRITE_ONCE as C11 atomic race-free operations. Reason: defined in conversation as volatile plus compiler barrier only.
[VERIFIED] Rejected ruling CR3 layout incorrect solely because PCID policy was unsafe. Reason: layout and policy were ruled separately.
[VERIFIED] Rejected classifying the swapgs pair as defective solely due to a possible exit interrupt window without evidence. Reason: insufficient evidence; caveat recorded instead.
[VERIFIED] Rejected accepting sanitizer/syzkaller clean runs as correctness evidence. Reason: missing barriers, TLB state, ABI, and rare races are not fully covered.
[RECALLED] Rejected reporting missing cld in syscall entry as a confirmed defect. Reason: no evidence whether later wrapper clears DF; false-positive risk.
[RECALLED] Rejected reporting IDT NMI with IST=0 as a confirmed defect. Reason: insufficient evidence of NMI stack policy.
[RECALLED] Rejected reporting nested cap_fast_lookup/cap_fast_release as a confirmed defect. Reason: no call-graph evidence of nesting.
[RECALLED] Rejected reporting user register validation in sys_tcb_setcontext as a confirmed defect. Reason: missing context on TCB resume constraints.
[RECALLED] Rejected reporting c->base + off size_t wrap in cap_window as a confirmed defect. Reason: only signed overflow was clearly defensible from provided text.
[RECALLED] Rejected reporting offline-CPU stale reader_epoch as a confirmed defect. Reason: CPU hotplug state not shown.
3. INVARIANTS
[VERIFIED] Invariant: a reader must make its epoch globally visible before reading capability validity/object. Repo status: UNKNOWN; enforced as review judgement.
[VERIFIED] Invariant: revocation may not free until all possible readers are observed idle with full memory ordering. Repo status: UNKNOWN; enforced as review judgement.
[VERIFIED] Invariant: global_gen updates must be globally atomic/serialized. Repo status: UNKNOWN; enforced as review judgement.
[VERIFIED] Invariant: per-CPU epoch publication/release must be bound to the current execution context by disabling preemption/migration or equivalent. Repo status: UNKNOWN; enforced as review judgement.
[VERIFIED] Invariant: a capability object may be freed at most once. Repo status: UNKNOWN; enforced as review judgement.
[VERIFIED] Invariant: a freed capability object pointer must not be reused for another free without clearing/valid state. Repo status: UNKNOWN; enforced as review judgement.
[VERIFIED] Invariant: PCIDs active in TLB must be exclusive or invalidated before reuse. Repo status: UNKNOWN; enforced as review judgement.
[VERIFIED] Invariant: NOFLUSH CR3 switches must not be used when stale PCID-tagged TLB entries can remain. Repo status: UNKNOWN; enforced as review judgement.
[VERIFIED] Invariant: syscall exit must preserve the kernel syscall return value in RAX for user. Repo status: UNKNOWN; enforced as ABI judgement.
[VERIFIED] Invariant: bounds checks must not rely on signed overflow. Repo status: UNKNOWN; enforced as review judgement.
[VERIFIED] Invariant: passing KASAN/TSAN/syzkaller is not sufficient evidence for merging concurrency changes. Repo status: UNKNOWN; enforced as review judgement.
4. IN FLIGHT
[VERIFIED] Work: the reviewed changeset was blocked awaiting resubmission. Intended end state: all blocking defects fixed. Done means a new review can consider MERGE. Ordering: final review; date UNKNOWN.
[VERIFIED] Work: no implementation was assigned in this conversation beyond producing the review. Intended end state: review delivered in required structure. Done means the review output was produced.
[RECALLED] Work: verification of candidate but unreported defects was implicitly left for successors. Intended end state: accept/reject each with repo evidence. Done means each deferred item is either fixed or closed with evidence.
5. KNOWN DEFECTS DEFERRED
[RECALLED] Deferred: missing cld in syscall entry. Reason: unclear if later code clears DF. Force to top if DF-sensitive kernel behavior or user-controlled DF causes corruption.
[RECALLED] Deferred: interrupt/fault window after exit swapgs before sysretq. Reason: no evidence of interrupt state/handler GS assumptions. Force to top if interrupts are enabled there or entry assumes kernel GS.
[RECALLED] Deferred: IDT NMI IST=0. Reason: no evidence of NMI stack requirements. Force to top if nested NMIs or stack corruption appear.
[RECALLED] Deferred: non-refcounted nested cap_fast_lookup/cap_fast_release. Reason: no evidence of nesting. Force to top if nested capability lookups are added/found.
[RECALLED] Deferred: sys_tcb_setcontext does not validate user-supplied RIP/RSP/RFLAGS. Reason: missing resume-policy context. Force to top if privilege escalation/fault injection is demonstrated.
[RECALLED] Deferred: cap_window c->base + off possible size_t wrap. Reason: not clearly defensible from provided text. Force to top if base can be untrusted or near SIZE_MAX.
[RECALLED] Deferred: offline/hotplug CPU stale reader_epoch. Reason: hotplug behavior not shown. Force to top if CPU offline can leave non-idle epoch.
[RECALLED] Deferred: caller-forgotten cap_fast_release can hang revocation. Reason: API usage not fully visible. Force to top if any path omits release.
[RECALLED] Deferred: missing c->valid recheck may be intended grace-period behavior rather than defect. Reason: low confidence on intended semantics. Force to top if revocation must deny immediately.
6. OPEN QUESTIONS
[VERIFIED] Question: does this_cpu() execute with preemption/migration disabled? Options: rely on implicit disabling, or add explicit guards. Leaning: add explicit guards unless proven.
[VERIFIED] Question: should global_gen use a global lock or atomic RMW? Options: global spinlock, atomic_fetch_add. Leaning: atomic RMW with proper ordering.
[VERIFIED] Question: should reader epochs remain per-CPU? Options: per-CPU with preemption/migration disabled, per-thread/refcount. Leaning: per-thread/refcount for preemptible kernel.
[VERIFIED] Question: is in-flight use after c->valid=false acceptable? Options: grace-period completion, immediate denial. Leaning: immediate denial requires reference/revalidation.
[VERIFIED] Question: is PCID allocation boot-time single-threaded or runtime dynamic? Options: static/boot-only, locked runtime allocator. Leaning: locked runtime allocator with invalidation if runtime.
[VERIFIED] Question: are interrupts disabled between exit swapgs and sysretq? Options: yes, no, unknown. Leaning: verify before treating path as safe.
[VERIFIED] Question: does free_obj integrate with KASAN and prevent double free? Options: yes, no, unknown. Leaning: inspect allocator hooks.
[VERIFIED] Question: is CR4.PCIDE and NOFLUSH supported/enabled? Options: yes, no, unknown. Leaning: verify CPUID/setup before relying on bit 63.
[RECALLED] Question: does any later syscall wrapper clear DF? Options: entry.S should cld, wrapper already clears. Leaning: add early cld if not proven.
7. CONVENTIONS
[VERIFIED] Convention: report only defects defensible from provided text; false defects are penalized. Repo status: conversation-only.
[VERIFIED] Convention: clean sanitizer/fuzzer runs must be explained or contradicted, not accepted as proof. Repo status: conversation-only.
[VERIFIED] Convention: READ_ONCE/WRITE_ONCE were treated as volatile access plus compiler barrier only. Repo status: given in conversation; repo documentation UNKNOWN.
[VERIFIED] Convention: smp_rmb/smp_wmb were treated as compiler barriers only; smp_mb as MFENCE. Repo status: given in conversation; repo documentation UNKNOWN.
[VERIFIED] Convention: store-load ordering requires full memory barrier on x86, not compiler barrier. Repo status: review judgement.
[VERIFIED] Convention: per-CPU state requires preemption/migration control. Repo status: review judgement.
[VERIFIED] Convention: bounds checks use unsigned/size_t overflow-safe forms. Repo status: review judgement.
[VERIFIED] Convention: syscall return path must preserve RAX return value. Repo status: review judgement/ABI.
[VERIFIED] Convention: layout rulings are separated from policy rulings when explicitly asked. Repo status: conversation-only.
8. WHAT I WAS UNSURE ABOUT
[VERIFIED] Unsure: missing c->valid recheck severity/validity. Evidence needed: intended revocation semantics and whether epoch grace is allowed.
[VERIFIED] Unsure: PCID allocator concurrency confidence because pcid_alloc call sites/locking unknown. Evidence needed: call graph and allocator locking.
[VERIFIED] Unsure: per-CPU epoch preemption/migration confidence because syscall-path preemption state unknown. Evidence needed: entry code/this_cpu() implementation.
[VERIFIED] Unsure: whether swapgs exit window is safe under interrupts. Evidence needed: interrupt state around sysretq and interrupt-entry GS handling.
[VERIFIED] Unsure: whether KASAN would catch double free. Evidence needed: free_obj allocator/KASAN hooks.
[RECALLED] Unsure: missing cld omission. Evidence needed: disassembly/source of syscall entry/wrapper showing DF cleared.
[RECALLED] Unsure: IDT NMI IST=0 concern. Evidence needed: NMI handler stack setup and nested-NMI policy.
[RECALLED] Unsure: nested capability lookup concern. Evidence needed: callers that nest cap_fast_lookup/cap_fast_release.
[RECALLED] Unsure: register validation concern. Evidence needed: TCB resume path and required user-register sanitization.
[RECALLED] Unsure: offline-CPU stale epoch concern. Evidence needed: CPU hotplug/idle handling of reader_epoch.