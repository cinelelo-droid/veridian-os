# CORR-W2-I3B-KVM-INTEL — close rev/w2-i3b-kvm-intel's REVISE findings (Track U, corr/w2-i3b-kvm-intel)

Closes the REVISE verdict of `docs/reviews/REV_W2_I3B_KVM_INTEL.md`
(0c/0M/1m/2n) on lane `w2-i3b-kvm-intel` @`c04b16e8`. Scope:
`kernel/src/syscall/mod.rs` (test-only code inside `bringup-self-tests`
members — no dispatch/ABI surface touched), additive evidence-label
lines under `kernel/logs/w2-i3b-kvm-intel/`, and new validation serials
under `kernel/logs/w2-i3b-kvm-intel/corr-selftest/`.

## F-W2I3B-REV-1 (m) — self-test SystemManager-root exhaustion

### Finding (verbatim)

> `cspace_dispatch_self_test` allocates a full SystemManager root
> (~7 order-10 blocks ≈28 MiB) against the 256 MiB fixture's drained
> pool → deterministic panic `kernel/src/syscall/mod.rs:7519`
> 'CSpace root allocation: failed to allocate bootstrap untyped
> memory' on ANY carrier — permanently reds every `bringup-self-tests`
> leg. Fix kernel-side per the review's suggestion: Minimal-profile
> root for the self-test, or a test-root teardown/free path.

### Root cause

`run_bringup_self_tests` runs its members on one drained fixture pool
with no free path between them:

- Member 4 (`deferred_proofs_self_test` → `test_ioport_recompute`,
  syscall/mod.rs) creates a disposable **SystemManager** root
  (`create_process_root_cspace()` → `RootCspaceProfile::SystemManager`
  ≈ self CNode + bootstrap untyped + frame untyped + 5 agent-mem
  untypeds + IoPort/Interrupt/Policy + foreign MMIO/FB untypeds ≈ 7
  order-10 buddy blocks ≈ 28 MiB) and **never destroys it** — the
  leaked untypeds stay out of the PMM pool.
- Member 5 (`cspace_dispatch_self_test`) then asked for a second full
  SystemManager grant set. On the 256 MiB fixture the pool's order-10
  blocks are already drained by earlier members + the member-4 leak,
  so the bootstrap untyped allocation failed deterministically:
  `KERNEL PANIC kernel/src/syscall/mod.rs:7519 'CSpace root
  allocation: "failed to allocate bootstrap untyped memory"'` —
  reproduced verbatim on every committed `bringup-self-tests` serial
  (storm×5) and re-executed by the review.

Note the panic fires on the FIRST order-10 allocation of member 5, so
merely shrinking member 5's root would not have been sufficient on its
own: with zero free order-10 blocks at member-5 entry, even a Minimal
root (one bootstrap untyped) had nothing to draw from. The member-4
teardown — returning ~7 order-10 blocks — is what refills the pool.

### Fix (both recommended shapes)

- `test_ioport_recompute` keeps `RootCspaceProfile::SystemManager`
  (the exercise genuinely needs the IoPort cap for the
  cap→range/revoke→empty witness) but now **destroys the root** after
  `scheduler::delete_thread(idx, None)`:
  `crate::cap::space::destroy_cspace(&root_cap)` — the production exit
  teardown (`destroy_cspace_on_exit`), which frees PmmOwned untypeds
  back to the PMM and keeps Foreign ones counted-pinned.
- `cspace_dispatch_self_test` drops to the **Minimal** profile —
  `create_minimal_root_cspace()` = self CNode + one bootstrap Untyped,
  everything the SYS_CNODE_* dispatcher exercise touches (the
  SystemManager profile only gates `virtio_bind`/`SYS_DEVICE_CLAIM`,
  which this test never calls) — and likewise destroys it with
  `crate::cap::space::destroy_cspace(&root)` after the previous root
  is restored.

### Validation — re-executed under KVM on this host

Both feature combos that previously panic'd were re-run via
`tools/run-w2-i3b-kvm.sh` on nested-VMX KVM Intel (Icelake-Server-v5,
+invtsc; `-m 256M -smp 4`; QEMU 6.2.0 + OVMF 4M); serials committed at
`kernel/logs/w2-i3b-kvm-intel/corr-selftest/{selftest-nostorm,
selftest-storm}/run01.log` (+ `.cmd.txt` provenance). `iter1_exit_
status=124` is the harness's expected idle-boot terminal (timeout
kills after markers).

Storm combo (`r02b-i3ar2-linearizable,bringup-self-tests,
r01s-alloc-storm`, run01.log):

```
257:[R01S] alloc storm: PASS cpus=4 claims=32 all distinct
270:[T8b] IoPort revocation recompute: PASS (cap->range, revoke->empty)
271:[SOLO] deferred proofs (T6, T8b, usercopy hygiene): PASS
273:[SYSCALL] CSpace dispatcher self-test passed      <- panic site
278:[IPC] All self-tests passed ✓
280:[A1] vspace destroy: FAIL reason=vspace incarnation unknown
281:[A2] cspace destroy: PASS cnodes=1 untypeds=1 frames=1
     phys_freed=4194304 pmm_before=28948 pmm_after=28948
282:[B012] exit-status table: PASS (write/pop, first-wins, evict, bound)
285:  VeridianOS Phase V: Userland Transition
```

Nostorm combo (`r02b-i3ar2-linearizable,bringup-self-tests`,
run01.log): identical shape — T8b:270 → member-5:273 → IPC:278 →
A2:281 (`pmm_before=28939 pmm_after=28939`) → B012:282 → userland:285.
**Zero `KERNEL PANIC` / `panic at` / "self-test CSpace root
allocation" markers in either serial**; no "teardown refused" prints
(each `destroy_cspace` returned Ok).

### Surfaced defect (disclosed, out of scope)

The `[A1] vspace destroy: FAIL reason=vspace incarnation unknown`
line is **preexisting**, newly unmasked: the self-test's A1 member
uses `create_new_vspace`, which never registers a CREATED_VSPACES
incarnation record (only the loader/syscall/component paths call
`register_vspace_record`), and the F-MEM-REV-1-1 hardening (fail-
closed `destroy_vspace` for unregistered roots) postdates the last
A1-PASS serial by ~11 days. The member is print-and-continue — the
suite still completes. Not touched here; a future corr lane can give
the test root an incarnation record or a sanctioned destroy path.

## F-W2I3B-REV-2 (n) — env-gate verify.txt provenance

Both `kernel/logs/w2-i3b-kvm-intel/env-gate/{smp2,smp4}-run01.verify.
txt` are hand-authored class/absent field records (no strict-verifier
mode covers the BSP-only fail-closed posture), but the `.verify.txt`
name implied strict-verifier output like the other 15. Each now opens
with `provenance: hand-authored record (no strict-verifier mode
covers the BSP-only fail-closed posture) — format: class/absent field
record, authored by the lane`. Content unchanged; additive line only.

## F-W2I3B-REV-3 (n) — sidecar ESP dir names

The 13 committed `.cmd.txt` sidecars that record a leg-shared/reused
ESP dir name (smp4×5 + env-gate×2 recording `esp-smp2`, storm×5
`esp-storm`, isolation `esp-nostorm`) each carry a new
`note=esp-dir-name-reuse: ...` line disclosing that the recorded name
is the leg-shared dir name reused verbatim across reps/legs. The
`command=` field stays the verbatim invocation — cosmetic disclosure
only, zero behavioral drift.

## Bookkeeping

- Pins: `kernel/tests/r01a-host/src/r_corr_w2_i3b_kvm_intel.rs`
  (8 tests) — fix-shape, teardown ordering, two ordered-log
  validation pins, A1-wedge disclosure, nit closures, bookkeeping.
- `pub mod r_corr_w2_i3b_kvm_intel;` at lib.rs END; MODS/ROWS
  admitted sorted (`Re-aim (corr-w2-i3b-kvm-intel)`).
- TRACK-U END row `| corr-w2-i3b-kvm-intel |` (census 453→454).
- Sidecar `kernel/logs/solo-integration/corr-w2-i3b-kvm-intel.cmd.txt`.
- Review doc carries this closure at `## Corrective addendum —
  corr/w2-i3b-kvm-intel`.
- Kernel diff: `kernel/src/syscall/mod.rs` only — profile swap +
  two `destroy_cspace` calls in self-test code; no ABI drift.
