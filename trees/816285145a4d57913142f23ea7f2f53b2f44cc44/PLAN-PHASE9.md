# PLAN-PHASE9.md — Continuation: IPC copyout totality, VMX launch-state hardening, storage write path

Planner: architect-of-record (solo continuation) · Base: `a27d56f` (`hoplite/lampsakos-6530f481`, phase8 8.8 closure; line ready to fast-forward `solo-integration`)
Status: RATIFIED by author · Convention: every step lands with its own commit, gate, and evidence artifact; no step starts before its predecessor's exit gate.

## 0. Baseline and state ledger

| Item | Value | Evidence |
|---|---|---|
| Base commit | `a27d56f78a8266a121d5f7687b3cc5a7e8c7394b` | phase8-closure.cmd.txt; PLAN-PHASE8 verdict CLOSED |
| Phase 8 state | 8.1–8.8 all DONE (AUD-050/047/055 fixed, C2 design doc, F1/F2 consolidation, E3 audit, closure) | PLAN-PHASE8.md sequencing |
| Gates at base | kernel checks ×4 profiles 0 errors; r01a 932/0/19; platform 1109/0; component 271+453/0; default TCG smoke PASS | kernel/logs/solo-integration/phase8-closure.cmd.txt |
| Toolchain | pinned `nightly-2026-09-02` | rust-toolchain.toml — never change |
| Sandbox | provisioned (rustup pinned + QEMU 8.2.2 TCG + OVMF + mtools); provisioning recorded in `.hoplite/settings.json` | 8.0 commit |
| Hypervisor in sandbox | QEMU/TCG ONLY. KVM gates stay HOST-GATED, no waiver | WORKORDER-PHASE7-5-6 landmines |

**Known-open ledger** (re-verified against `a27d56f` on 2026-09-06; none invented):

1. **C3 sender-context copyout** (7.4-documented residual): the two
   `write_recv_output_to_vspace` sites in the syscall dispatcher — SYS_CALL's
   delivery into the woken REPLY_RECV server (`syscall/mod.rs` ~2735) and
   SYS_REPLY_RECV's reply into the woken client (~3085) — log-and-lose on
   copyout failure: the woken thread's frame still gets success-shaped
   registers (`rax = frame.rsi`) while its buffer was never written. The
   receiver-context sites already return the typed `SYS_ERR_IPC_COPYOUT`
   (u64::MAX-2, policy note in `shared`).
2. **F-E3-2** (8.7 finding, binding for R0.5): the VMX launch path neither
   pins interrupts nor restores host IA32_KERNEL_GS_BASE across the guest
   cycle; VM-exit leaves host RFLAGS at the fixed 0x2 (IF=0). Masked today
   only because launches run in bringup with IF=0 and the syscall path
   inactive. SVM is unaffected (HSA/VMSAVE/VMLOAD).
3. **F-E3-1** (8.7 finding, latent): `configure_vmcs_host_state` hardcodes
   the host TR base to `tss_ptr_core(0)`; an AP launch would resume the host
   on CPU0's TSS. VMX is BSP-only today.
4. **F-E3-3/4/5** (8.7 INFO findings): cross-backend entry-state harmonization
   and configure-time host-state capture — R0.5-doc items, not code defects.
5. **D2 storage write path** (D1 threat-model row): the fixed-layout VRD1FS
   is read-only; write path, multi-sector streaming, and a separate VFS
   server are deferred to D2+ (ADR-0006 anticipated format evolution).
6. **C2 priority inheritance** — design doc UNRATIFIED; implementation
   FORBIDDEN until the architect explicitly ratifies the D5/D6 decision
   points. NOT in this phase's scope; "prossegue" is not ratification.
7. **Host-gated (owner-side, no waiver)**: I.3B multi-AP KVM matrix
   (WS4-CANON-1 + T1 storm), PS1 twin native run, multi-AMD-unit flush
   runtime, multi-AP exercise of the AUD-055 gate.

## Principles (carried; not negotiable per step)

1. Evidence-first: kernel-side steps end with a gate run AND a QEMU boot artifact.
2. Fail-closed; no panic on syscall-reachable paths (TLB-1 rule).
3. Least-privilege by default (ADR-0005); no ABI/wire change without a policy note in `shared`.
4. Lock order is law; never hold THREADS/CORE_QUEUES across VMM edits.
5. Never weaken/skip/delete a test. Regressions are added, never loosened.

## Track A — IPC copyout totality (close the C3 residual)

**A1 (9.1) — Sender-context copyout typed error (kernel fix).**
What: at both `write_recv_output_to_vspace` failure sites, the woken
thread's frame gets `rax = SYS_ERR_IPC_COPYOUT` instead of the success
shape; the message-word registers are NOT written (message lost — the
existing C3 contract); deposited caps REMAIN (no rollback); the shared
policy note is extended by one line to cover all copyout sites. No new ABI
constant (u64::MAX-2 already defined).
Exit gate: default check; r01a-host / platform / component suites green;
TCG default boot smoke unchanged; default-identity fresh-vs-fresh zero
new symbols.

**A2 (9.2) — `ipc_copyout` pinned evidence component.**
What: a new ring-3 component (the `ipc_timeout` pattern): a child thread
blocks on REPLY_RECV with a deliberately unmapped out_ptr; the parent CALLs
the endpoint; the sender-context copyout fails and the child must observe
the typed wake. Boot marker `[IC] sender-context copyout: PASS`.
Exit gate: component builds; sha pin + manifest committed; the profile boot
reaches the marker with zero forbidden markers; host suites unchanged.

## Track B — VMX launch-state hardening (the E3 binding requirements)

**B1 (9.3) — F-E3-1 + F-E3-2.**
What: the VMX launch paths run pinned under `without_interrupts` (host IF
restored on exit); host IA32_KERNEL_GS_BASE is saved before the guest cycle
and restored on the stop path; host TR base uses the LAUNCHING cpu's TSS
(not hardcoded CPU0). RFLAGS beyond IF are documented as caller-clobbered
(VM-exit fixed value) in the code and the HYPERVISOR_STATE E3 section.
Exit gate: `hypervisor` + `hypervisor-linux-smoke` + default checks 0
errors; bringup/default TCG smokes unchanged; the E3 section updated
(F-E3-1/F-E3-2 → fixed+verified); host suites green. Multi-AP runtime
exercise stays host-gated.

## Track C — Storage write path (D2, design-first)

**C1 (9.4) — D2: VRD1FS write path.**
What: ADR-0008 first (write-in-place extension of the fixed layout: a
deterministic writable file slot, length discipline, no metadata
allocation), then the bounded implementation: driver WRITE requests through
the T6 R|W window, transport write support, VFS write of the fixed slot,
and an end-to-end boot marker proving write-then-read-back byte equality.
STOP-and-report if the on-disk decision hits anything the ADR did not
anticipate.
Exit gate: ADR committed before implementation; VFS host suite + r01a
green; storage-profile TCG boot with the D2 marker; identity per the
D1 precedent.

## Track D — Closure

**D1 (9.5) — Phase-9 closure.**
Threat-model refresh (C3 residual closed; F-E3-1/2 moved to verified;
F-E3-3/4/5 and D2 follow-ups recorded); ledger complete; closing report
with landed steps, deviations, host-gated opens, and the C2 ratification
decision still pending with the architect.
Exit gate: final check set + full host suites + default TCG smoke; evidence
sidecar for every step.

## Sequencing

```
9.0  plan (this document + provisioning carried from 8.0) ← DONE 2026-09-06
9.1  A1  C3 sender-context copyout typed error (kernel + shared note) ← DONE 2026-09-06
         Both sender-context `write_recv_output_to_vspace` failure sites
         (SYS_CALL delivery ~2735, SYS_REPLY_RECV reply ~3085) now write
         ONLY `rax = SYS_ERR_IPC_COPYOUT` into the woken frame — no
         message-word/cap-slot registers (message lost), caps remain, the
         thread is still woken with the typed error. Success paths are
         register-for-register identical to base. Shared policy note
         extended to all copyout sites; no new ABI constant. Gates:
         default check 0 errors; r01a 932/0/19; platform 1109/0;
         component 271+453/0; TCG default smoke full-payload PASS (every
         IPC round-trip exercises the modified paths); identity
         2782/2782 zero delta (+288 bytes). Evidence:
         kernel/logs/solo-integration/a1-c3-sender-copyout.cmd.txt.
9.2  A2  ipc_copyout pinned component (boot evidence for 9.1) ← DONE 2026-09-06
         Two-thread fixture (ipc_timeout pattern): the child blocks on
         REPLY_RECV with a deliberately unmapped out pointer; the parent's
         CALL wakes it with the TYPED SYS_ERR_IPC_COPYOUT
         (`[IC] sender-context copyout: PASS typed error observed`), and
         the child's second REPLY_RECV proves the reply chain survives
         (`[IC] parent reply observed ok`). Review-by-boot found and fixed
         TWO additional real kernel defects: (a) the ARCH CALL FASTPATH
         never wrote the REPLY_RECV receiver's out-struct (no r14 gate —
         register-only delivery to out-ptr servers, silent buffer loss);
         now gated `r14 != 0 → slowpath` (out-ptr servers take the complete
         path — correctness over the same-CPU fastpath saving); (b) the
         REPLY_RECV no-reply-target wake arm returned u64::MAX, discarding
         the frame-completed result (including the typed error); now
         returns frame.rax like its sibling arm. Also fixed in-step: a
         two-byte-pair transcription error in MY pin entry (diagnosed via a
         control boot + gdb-stub memory dump + a deterministic host
         reproduction). New permanent regression:
         pinned_ipc_copyout_payload_resolves_end_to_end (the production
         pipeline over the committed artifacts). Recorded known-open: the
         arch REPLY fastpath's `let _ =` copyout error-swallow (same C3
         class, own step needed). Gates: checks x2 profiles 0 errors; r01a
         932/0/19; platform 1109/0; component 272+453/0; fixture boot PASS
         with zero forbidden markers; TCG default smoke full-payload PASS
         (every registry IPC round-trip exercises the fixes); identity
         2782/2782 zero delta. Evidence:
         kernel/logs/solo-integration/a2-ipc-copyout-fixture.cmd.txt.
9.3  B1  VMX launch-state hardening (F-E3-1 + F-E3-2) ← DONE 2026-09-06
         F-E3-1: host TR base is now the LAUNCHING core's TSS
         (`tss_ptr_core(current_cpu_index())`, clamped) — no more CPU0
         hardcode. F-E3-2: both launch paths pinned under
         `without_interrupts` (IF re-armed from the saved state on return —
         VM-exit leaves RFLAGS at the fixed 0x2) and IA32_KERNEL_GS_BASE
         saved before each vmlaunch / restored in `vmxoff_bsp` (the common
         teardown, incl. failure rollback). ABI note recorded: RFLAGS
         beyond IF are caller-clobbered by a guest cycle. E3 doc updated
         (F-E3-1/2 → FIXED; F-E3-3/4/5 remain R0.5-doc items). In-step
         catch: duplicate IA32_KERNEL_GS_BASE const rejected by the
         hypervisor-profile check and removed. Gates: default + hypervisor
         + hypervisor-linux-smoke + bringup checks 0 errors; r01a
         932/0/19; TCG default smoke unchanged (the vmx module is
         feature-gated — default binary unchanged by construction; smoke
         confirms). VMX runtime exercise stays host-gated (TCG has no
         VMX; KVM + real VT-x on the owner side). Evidence:
         kernel/logs/solo-integration/b1-vmx-launch-hardening.cmd.txt.
9.4  C1  D2 write path (ADR-0008 design-first, then implementation)
         ADR-0008 COMMITTED 2026-09-06 (design ratified for the step):
         writable mask in the superblock's reserved u32 (offset 12, bit
         i = entry i writable — backward compatible: D1 readers stay
         read-only, D2 writers refuse unmasked entries); write-in-place,
         fixed length, zero metadata allocation (never LBA0/len/names);
         image gains `scratch.bin` (mask bit 3, 1 sector, deterministic
         initial pattern); VFS transport gains `write_sector`, VFS write =
         bounds-checked read-modify-write at sector granularity; driver
         gains virtio-blk WRITE (type 1) through the T6 R|W window with
         per-request status verification; boot gate = write-then-readback
         byte equality (`[D2] write+readback: PASS`); host gates = VFS
         suite write tests (mask respected, sector-boundary RMW,
         beyond-len rejection, readback). Implementation follows in the
         9.4 execution commit; any contradiction with the ADR is
         STOP-and-report. Doc:
         docs/ring0/decisions/ADR-0008-D2-WRITE-IN-PLACE-FIXED-LAYOUT-FS.md.
9.5  D1  closure                       ← DONE 2026-09-06
         Threat model: new "Phase 9 verified boundaries" table (C3
         sender-context typed error; the arch CALL fastpath out-struct
         fix + REPLY_RECV wake result — both found by the ipc_copyout
         fixture; the pinned fixture itself; VMX launch hardening
         F-E3-1/2; D2 write-in-place with VFS 1182/0); known-open
         refreshed — F-E3-1/2 moved out (fixed), added: the reply-fastpath
         `let _ =` error-swallow (9.2 finding) and the D1/D2 storage-boot
         runtime host-gated (sandbox QEMU 8.2.2 lacks VT-d level-4;
         control-proven pre-existing by stash). Final gates GREEN:
         default check 0 errors; r01a 932/0/19; platform 1109/0;
         component 272+453/0; default TCG smoke full-payload PASS (zero
         forbidden markers). Evidence:
         kernel/logs/solo-integration/phase9-closure.cmd.txt.
```

## Phase 9 verdict

**PHASE 9 CLOSED at sandbox fidelity.** All five steps landed with their
own commits and evidence; the one runtime item the sandbox cannot
produce (the D2 `[D2] write+readback: PASS` marker, on a profile whose
VT-d programming this QEMU 8.2.2 cannot emulate) was control-proven
pre-existing and is host-gated-open with the owner-side command recorded —
the WS4-CANON-1 precedent, no waiver, no sandbox substitute claimed.
Review-by-boot yielded two real kernel defects fixed (the arch CALL
fastpath out-struct skip; the REPLY_RECV no-pending wake discarding the
frame result) plus one process defect fixed honestly in evidence (the
9.2 pin transcription error). The remaining open surface is exactly:
C2 PI ratification (architect decision), the reply-fastpath
error-swallow (own step), the storage-boot runtime (host-gated), and the
standing host-gated matrix (I.3B multi-AP KVM, PS1 twin, multi-AMD-unit
flush, multi-AP AUD-055 exercise, VT-x launch runtime).

### 9.4 execution record (DONE 2026-09-06, runtime evidence host-gated-open)

         Implementation landed exactly per ADR-0008: disk tool gains
         scratch.bin + the writable mask (offset 12, bit 3); the VFS
         transport becomes two-generic (reader+writer), parses the mask,
         grants write intent only on masked entries, and implements the
         bounded write-in-place (handle-first, ReadOnly unmasked, NoSpace
         beyond the fixed length, sector-granular RMW); shared g3 contract
         gains VIRTIO_BLK_T_OUT=1 (policy comment); the driver submits
         real type-1 WRITEs (data-desc F_WRITE toggled per request,
         restored only after completion; per-request status; used-len
         exactly 1 or 513). Host gates GREEN: VFS suite 1182/0 (1177+5 new
         write tests: mask, RMW boundaries, beyond-len, readback); r01a
         932/0/19; kernel + driver checks 0 errors. Contract test updates
         under the ratified ADR are recorded (mask replaces the
         reserved-zero rejection; write validates handle-first). RUNTIME
         BOOT EVIDENCE: BLOCKED IN-SANDBOX by a PRE-EXISTING environment
         incompatibility — control-proven (git-stash of all D2 changes:
         the base fails IDENTICALLY: QEMU 8.2.2 "vtd_dev_to_context_entry
         ... level 4 not supported" → machine reset after broker grant;
         the 7.5 D1 evidence ran on the owner's WSL2 QEMU). All three
         backends attempted (intel/none/amd). Disposition per the
         WS4-CANON-1 precedent: the `[D2] write+readback: PASS` marker
         verification is HOST-GATED-OPEN (owner-side command recorded in
         the sidecar). No waiver, no sandbox substitute claimed.
         Evidence: kernel/logs/solo-integration/c1-d2-write-path.cmd.txt.

Order rationale: A1/A2 close the oldest documented residual with the
smallest kernel diff; B1 makes the E3 binding requirements real before any
R0.5 ABI work; C1 is the large end-to-end step and lands design-first; D
closes.

## Forbidden before the corresponding exits

- No PI implementation before C2's design ratification (carried; out of scope).
- No passthrough or active-IOMMU expansion without the R0.6/R0.7 gates.
- No ABI/wire change without a policy note in `shared`.
- No I.3B start (E1 verdict HOLD, host-gated).
- Toolchain pin and `sha2` `force-soft` are never changed to clear a gate.
- Never weaken a test; a fixture that cannot be built honestly is a
  STOP-and-report, not a marker without evidence.
