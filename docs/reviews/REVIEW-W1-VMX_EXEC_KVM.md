# REVIEW-W1-VMX_EXEC_KVM — hostile independent review of lane `vmx-exec-kvm`

Date: 2026-09-28. Branch `rev/w1-vmx-exec-kvm` off `feat/w1-vmx-exec-kvm`
(head `1bffec48`, base `corr2/echo-gate-defaults-rev2` @ `83cfef9f`).
Review lane — findings filed, no code fixed (pin file + this report +
ledger row + sidecar only). Read-only on production files and on the
lane's own files.

Lane under review: `feat/w1-vmx-exec-kvm` (PR #27) — KI-1/KI-5/KI-6
real VMX execution legs under KVM nested VMX; `vmxrun.rs` orchestration
arm; defects d-W1KVM-1/2 fixed, d-W1KVM-3 env bound disclosed.

Verdict: **REVISE** — `0c/1M/1m/3n` (0 critical / 1 major / 1 minor /
3 notes).

Every claimed marker, leg verdict, and gate was independently
re-verified — including a full end-to-end re-execution of BOTH QEMU+KVM
legs on this host (`/dev/kvm` rw, vmx ×16, nested=Y, QEMU 6.2.0+OVMF —
KVM-Intel class confirmed). The evidence is real and honestly labeled.
The lane is not guilty of fabrication anywhere. What it is guilty of:
shipping a VMX run arm with no mutual exclusion over the per-BSP VMX
session across concurrent vCPUs, plus three bookkeeping imprecisions.

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|-------------------------------------------|------------------|
| F-W1-vmx-exec-kvm-1 | **major** | `kernel/src/arch/x86_64/vmxrun.rs:71` (`vcpu_run` — no `static` lock/gate in the file) + shared singletons `kernel/src/arch/x86_64/vmx.rs:231` (`BSP_HOST`), `:412-417` (`current_vmcs_phys`/`vmcs_launched`), `:1764` (`LAST_VMEXIT`), `kernel/src/vm.rs:533` (per-vCPU `latch` is the only lock `run()` holds) | **No BSP-wide serialization spans a `SYS_VCPU_RUN` arm — concurrent vCPUs interleave on the single per-BSP VMX session.** `vcpu_run` mutates the BSP's one loaded-VMCS slot (`ensure_current_vmcs` → `vmclear`+`vmptrld`+`current_vmcs_phys`), reads the global exit stash (`peek_last_vmexit` → `LAST_VMEXIT`), and vmwrites `GUEST_RIP` (`advance_guest_rip`) on whatever VMCS happens to be current — all in separate short lock windows with interrupts on. The scheduler is preemptive mid-syscall (vector-250 IPI → `yield_now` → `execute_switch` saves `tcb.syscall_frame`), and `run()` holds only the per-vCPU latch — two different vCPUs of any VM can be mid-arm on the BSP interleaved in time. Concrete corruptor: A passes `ensure_current_vmcs`/`peek_last_vmexit` (frame_A), is preempted; B runs `vcpu_run` to completion (`vmclear(A)`+`vmptrld(B)`+vmlaunch B+stash B's exit); A resumes and executes `vmresume_entry(&frame_A)` **on B's now-current VMCS with A's GPRs**, then `advance_guest_rip` vmwrites `GUEST_RIP` on B's VMCS, then decodes B's exit record as A's. Silent cross-vCPU state corruption; a second variant deadlocks when a descheduled `LAST_VMEXIT`/`BSP_HOST` holder meets an IRQ-masked spinner (post-vmexit `handle_vmexit` at `vmx.rs:1254-1260` locks with interrupts off). Unexercised by the legs — `vmm_smoke` runs exactly one vCPU, so the evidence never covered the shape. | Serialize the arm: one BSP-wide run mutex/gate spanning `ensure_current_vmcs` → `advance_guest_rip` (or make the whole arm non-preemptible, or refuse concurrent `vcpu_run` — §9.4 latch is per-vCPU only). Expected-red pin `defect_m_w1kvm1_bsp_vmx_run_unserialized` asserts the fixed shape and stays red on this head. |
| F-W1-vmx-exec-kvm-2 | **minor** | `docs/tracku/W1_VMX_EXEC_KVM.md` (whole file — 0 occurrences of `blob`/`e1000`/`passthrough`/`payload`); payload `vmm_smoke/payload/blob.bin` (`0fa2` CPUID, `ee` OUT 0xe9, `0f32` RDMSR, `0f30` WRMSR, `a1 0020` MOV [0x2000]→EPT, `f4` HLT) vs authored leg `kernel/logs/r41-k/NOTES.md` KI-1 | **KI-1's executed trigger is the checked-in traversal blob, not the authored leg's trigger.** The authored KI-1 names "the Phase-29-shape bare guest payload — the no-OS guest blob that reads the passed-through e1000's STATUS at the guest-chosen BAR GPA"; the lane ran vmm_smoke's traversal payload (the A-29-1 exit matrix) — a different, narrower trigger. The mission text compressed KI-1 to "a successful vmlaunch marker chain" and the doc repeats that expectation verbatim — accurate as scoped — but never names the payload that actually ran nor discloses that the authored e1000-STATUS/passthrough shape was never attempted (no vfio/-device leg). Transparency gap, not fabrication. | One disclosing sentence in the lane doc naming `vmm_smoke/payload/blob.bin` and stating the authored KI-1's e1000-STATUS passthrough trigger is unexercised. Expected-red pin `defect_m_w1kvm2_ki1_payload_undisclosed`. |
| F-W1-vmx-exec-kvm-3 | note | `TRACK-U-NATIVE-USERLAND.md` lane row (pins cell) vs `kernel/tests/r01a-host/src/r_w1_vmx_exec_kvm.rs` | Row claims "`r_w1_vmx_exec_kvm` … 7 tests"; the module defines 8 `#[test]` fns and the scoped run reports `8 passed; 0 failed`. Off-by-one in the pins cell only. | Re-aim the cell to `8 tests`. |
| F-W1-vmx-exec-kvm-4 | note | `kernel/logs/solo-integration/vmx-exec-kvm.cmd.txt` (`6340 passed; 531 failed`) vs independent re-run | Re-running the full host suite on this head reports `6341 passed; 530 failed` — ±1 vs the sidecar's claim. Every one of the 530 failures re-classified: all are integrator-batched census cells (END-decl/END-row admission ~380, kernel/src recounts incl. r42_2/r42_6 vmx unsafe/asm + file count 246→247, TRACK-U |-row census, MODS/ROWS unions) — the classification claim verifies; the tail's exact counts don't reproduce (likely a run taken before the final head). | Correct the sidecar tail (or note the run point). |
| F-W1-vmx-exec-kvm-5 | note | `docs/tracku/W1_VMX_EXEC_KVM.md` d-W1KVM-1 narrative vs `kernel/logs/` | The "deterministic post-INIT AP-timeout panic under KVM -smp 4 … observed twice" claim carries no committed failure log — only the post-fix success log is committed (`ki1-carrier`). Plausible and consistent with the fix shape (`100_000`→`50_000_000`), but the evidence-honesty law's own standard favors committing the failing serial alongside the fix narrative; as committed the claim is unverifiable. | Attach/quote the panic tail in the lane doc or commit the failing log. |

## Axis dispositions (verified, not findings)

1. **KI-1 marker chain — real, not fabricated.** All 43 `CHAIN_EXEC`
   markers re-derived from `tools/run-w1-vmx-kvm.sh`'s own array and
   confirmed byte-offset-ordered in the committed
   `kernel/logs/kvm-vmx-exec/ki1-carrier/logs/w1-vmx-kvm.log`. The lane
   was additionally re-executed end-to-end by this review: a fresh run
   produced `[OK] CHAIN_EXEC chain complete (43 markers in order)` +
   `[PASS] w1-vmx-kvm exec leg` with the identical kernel.bin byte size
   (8562984) — the committed log is genuine KVM-Intel evidence.
2. **KI-5 refusal provenance — genuinely pre-arm.** The committed
   `ki5-refusal/logs/w1-vmx-kvm.log` carries all 42 `CHAIN_REFUSAL`
   markers in order, the verbatim typed refusal `VMX vmlaunch is
   host-gated in A3` → `SYS_ERR_VM_UNSUPPORTED`, `ever_entered=false`
   teardown — and ZERO `VMXON`/`vmlaunch`/`VMCS controls` markers, with
   a distinct kernel.bin size (8546600 vs 8562984). Independently
   reproduced by this review on a worktree with the `vm.rs` arm
   reverted: `[OK] CHAIN_REFUSAL chain complete (42 markers in order)`.
3. **KI-6 exit matrix — verbatim.** `vcpu_run[0..5]
   exit=CPUID,IO,MSR,MSR,EPT_VIOLATION,HALT` (reasons
   0xa/0x1e/0x1f/0x20/0x30/0xc) in order, `guest exit matrix observed
   (K-class)`, kicked-run KICK + post-kick EPT re-entry, live-VMCS §9
   teardown (`ever_entered=true`, `run_cpu_mask=0x1`,
   `flush_cpu_mask=0x1`, INVEPT quarantine). No panic in the evidence
   window. `VmExitContext::read()` (`vmx.rs:907`) re-reads RO fields
   via `vmread` — the record is VMCS-derived, never fabricated.
4. **Both defect fixes are correct and minimal.** d-W1KVM-1:
   `smp.rs` `LegacyBootstrapDeadline::new(50_000_000)` with an
   explanatory comment (the pause-iteration bound under KVM AP-startup
   timing). d-W1KVM-2: `"vmwrite {field}, {value}"` /
   `"vmread {value}, {field}"` — matches Intel SDM operand order
   exactly; first-silicon error 12 narrative consistent. d-W1KVM-3:
   `VMCS_GUEST_SMBASE` write honestly dropped — `vmx.rs:1927` comment
   "SMBASE stays at its zeroed-alloc value" — disclosed as an env
   bound, not hidden.
5. **Hard rules held.** `bash tools/check-abi-freeze.sh` → PASS rc=0
   (independently re-run). `git diff 83cfef9f..HEAD` touches zero
   frozen-ABI files (`shared/src/syscall_abi.rs`,
   `conformance/abi-freeze-1.0.manifest.txt` clean). No refusal
   violated (no new native drivers, no Linux-derived code, no datapath
   scope creep; the run arm is inside the ratified `hypervisor-vmx`
   gate). No existing test/pin modified — the diff adds `vmxrun.rs`,
   the pin file, the doc, the runner, the sidecar, the logs, and edits
   `vmx.rs`/`vm.rs`/`smp.rs`/`vmm_smoke` minimally.
6. **Host-suite redness classification — verified.** 530 failures on
   this head, every single one a census cell that fails *because* a new
   pin module/ledger row/source file exists (END-decl/END-row
   admission, `lib.rs` END audits, kernel/src recounts, TRACK-U
   row/`-row` census, MODS/ROWS union cells). Zero semantic failures;
   `r_w1_vmx_exec_kvm` 8/8 green, `r41_1` 18/18 green (the retained
   gate literal keeps the run-gate asymmetry pin green).
7. **Lane conventions landed.** Pin file present; `pub mod
   r_w1_vmx_exec_kvm;` is the lib.rs END decl; one TRACK-U row at END;
   `solo-integration/vmx-exec-kvm.cmd.txt` carries
   TIMESTAMP/BASE/BRANCH/VERDICT/SCOPE/ENV PROBE/LEGS/GATES sections;
   lane doc named per mission; evidence un-ignored via `.gitignore`
   block. Runner `tools/run-w1-vmx-kvm.sh` asserts byte-offset order,
   panic-window gate, and fails closed (exit 3) on missing
   `/dev/kvm`/`vmx` — the K-leg honestly degrades, never fakes a pass.
8. **Arm wiring is census-safe and minimal.** `vm.rs` Vmx arm calls
   `vmxrun::vcpu_run` (all r41_1 census-visible callers isolated in the
   new module; the `host-gated in A3` literal retained verbatim in a
   comment pending the batched re-aim); CAP_SPACE is dropped before
   `VcpuObject::run` (the door holds only the per-vCPU latch — which is
   also what F-1 exploits).
9. **vmm_smoke tolerance is honest, not a hidden pass.** Intercept
   doors printing `refused (unconditional-exit posture)` appear in the
   committed exec log at lines 293-295 — the smoke reports the refusal
   verbatim instead of failing, consistent with provisioned
   unconditional-exit controls; the chain still requires the real exits.

## Corrective addendum — `corr/w1-vmx-exec-kvm`

Per-finding closure on this corrective head:

| Finding | Closure |
|---|---|
| F-W1-vmx-exec-kvm-1 (M, kernel defect) | **Closed at source.** `vmxrun.rs` gains `static VMX_RUN_GATE: Mutex<()>` — a BSP-wide run serialization acquired in `vcpu_run` after the read-only typed gates and before `init_bsp_vmxon`, held through `ensure_current_vmcs` → `vmlaunch`/`vmresume` → `peek_last_vmexit` → `advance_guest_rip` (the whole `current_vmcs_phys`/`vmcs_launched`/`LAST_VMEXIT` session window). The preempted-arm `vmresume`-foreign-VMCS hazard is excluded: only the gate holder can make its VMCS current, observe the exit, and advance RIP. The deadlock variant is closed structurally — `handle_vmexit` runs inside the gate holder's own context (it is the entry-asm's exit path) and never takes the gate, so no IRQ-masked waiter can queue behind a preempted arm. Lock-order: `vcpu.latch → VMX_RUN_GATE → BSP_HOST/LAST_VMEXIT → PMM/SERIAL`, all downstream leaves; no §3.4 forbidden edge, no IRQ-context acquisition (gate spin at IF=1). Expected-red pin `defect_m_w1kvm1_bsp_vmx_run_unserialized` goes green on this head; the serialized arm is re-evidenced end-to-end under KVM nested-VMX — `kernel/logs/kvm-vmx-exec/corr-arm/logs/w1-vmx-kvm.log`, CHAIN_EXEC 43/43 in order. |
| F-W1-vmx-exec-kvm-2 (m, doc) | **Closed.** The lane doc's new "Payload disclosure" section names the executed payload (`vmm_smoke/payload/blob.bin` — the CPUID/OUT 0xe9/RDMSR/WRMSR/EPT-fault/HLT A-29-1 traversal matrix) and discloses the delta vs the authored trigger (a no-OS guest blob reading the passed-through e1000's STATUS at a guest-chosen BAR GPA): the passthrough shape was never attempted — no vfio/`-device` leg exists in the runner — so the doc now says so instead of implying it. Pin `defect_m_w1kvm2_ki1_payload_undisclosed` goes green. |
| nit: TRACK-U "7 tests" | **Closed.** The lane row's pins cell now reads "8 tests" (the module's real `#[test]` census). |
| nit: sidecar tail 6340/531 | **Closed.** The lane sidecar carries a `rederived-on-corr-head` line with the fresh full host-suite counts from this head. |
| nit: d-W1KVM-1 panic claim, no committed log | **Closed by evidence, not downgrade.** The deadline-reverted leg (`LegacyBootstrapDeadline::new(100_000)` restored on a scratch tree, same QEMU-KVM `-smp 4` shape) reproduced the panic verbatim — `[SMP] post-INIT AP timeout is terminal` at `smp.rs:1239` — committed at `kernel/logs/kvm-vmx-exec/d-w1kvm1-panic/logs/w1-vmx-kvm.log` (+ `.cmd.txt` provenance). The lane doc's claim now names the log. |

Corr conventions: pins at `kernel/tests/r01a-host/src/r_corr_w1_vmx_exec_kvm.rs` (8 tests); `pub mod r_corr_w1_vmx_exec_kvm;` at lib.rs END; TRACK-U END row (census 443→444); sidecar `kernel/logs/solo-integration/corr-w1-vmx-exec-kvm.cmd.txt`. Kernel diff is `vmxrun.rs` only (+gate +module-doc bullet); no ABI drift (`tools/check-abi-freeze.sh` rc=0).
