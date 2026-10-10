# CORR-W25-FIX-VMX-WORLDSWITCH-REV -- corrective leg for rev-w25-fix-vmx-worldswitch

Lane `corr-w25-fix-vmx-worldswitch-rev`, branch
`corr/w25-fix-vmx-worldswitch-rev`, PR base `wave1/integration`.
Branched off the wave1/integration tip `5c06a0f99` (which carries the
review merge itself -- PR #796, `rev-w25-fix-vmx-worldswitch`).

Review doc: `docs/tracku/reviews/w25-fix-vmx-worldswitch.md`
(verdict REVISE -- 0c/0M/2m/1n). This lane heals F-VWS-REV-1,
F-VWS-REV-2, and F-VWS-REV-3 -- all three open production findings.
The ledger rows (`docs/tracku/AUDIT_FINDINGS.md`) were authored
carrying this lane's assignee cell and stay OPEN for the integrator
flip; the review doc closes by an append-only
`## Corrective addendum (corr-w25-fix-vmx-worldswitch-rev)` section.

Corr pin module:
`kernel/tests/r01a-host/src/r_corr_w25_fix_vmx_worldswitch_rev.rs`.
Sidecar:
`kernel/logs/solo-integration/corr-w25-fix-vmx-worldswitch-rev.cmd.txt`;
gate logs `kernel/logs/corr-w25-fix-vmx-worldswitch-rev/`.

## F-VWS-REV-1 (m) -- host CR3 snapshotted once per backend

`vmx::configure_vmcs_host_state` wrote `VMCS_HOST_CR3 = read_cr3()`
inside the `first_entry` gate (vmxrun.rs :248-262) and
`populate_hsave` wrote VMSA.CR3 once at BSP enable -- while the
scheduler's per-thread `mov cr3, pending.new_vspace` makes caller CR3
vary per SYS_VCPU_RUN. A divergent-vspace caller on an armed backend
exited onto the first-captured tables.

Heal: refresh-per-entry on both backends.

- VMX: `configure_vmcs_execution_controls` -- which the run arm
  already calls on EVERY entry, pre-gate -- now vmwrites
  `VMCS_HOST_CR3 = read_cr3()` alongside the per-entry VPID write.
  The first_entry-gated host-state write stays as the seed.
- SVM: `svm_vmrun_stub` writes VMSA.CR3 (0x550) from live `cr3`
  between the RIP write and the host-VMSAVE -- the same per-entry
  block that already rewrites RIP/RSP. The populate-time write stays
  as the enable seed.

The door-check alternative was rejected: host CR3 must track the
entering thread's vspace -- the same tables the door ran under --
so refusing a divergent caller would break the legitimate per-thread
callers the scheduler arms. One vmwrite per run is cheap.

Verified by `corr_rev1_host_cr3_refreshed_per_entry`; the review
pin's `defect_m_vws_rev1_host_cr3_snapshot_once` is green at the lane
head.

## F-VWS-REV-2 (m) -- live XCR0/PKRU crossed the switch

The F-VWS-3 fxsave mirror covers the FXSAVE footprint only; neither
backend armed an xsetbv/wrpkru intercept, while host `fpu_save`/
`fpu_restore` run `xsave64`/`xrstor64` under live XCR0
(`xsave_enabled_mask`, context.rs) at every thread switch. A guest
xsetbv shrink survived the exit and silently reshaped host FPU
saves.

Heal: pin, not intercept -- the smallest honest mechanism.

- `context.rs` gains `xcr0()`/`xcr0_write()`/`pkru()`/`pkru_write()`:
  `xcr0()` exposes the same CPUID-xsave + CR4.OSXSAVE gate
  `xsave_enabled_mask` applies (returning `Option<u64>`); `pkru()` is
  lawful only under CPUID.7:ECX[3] PKU + CR4.PKE (`rdpkru`/`wrpkru`
  #UD with PKE clear). `None` round-trips to a no-op, so the helpers
  never fault on hosts without xsave/PKE.
- Both vmxrun.rs entry closures (vmlaunch + vmresume) and
  `svm_vcpu_run`'s `without_interrupts` window capture the host pair
  pre-entry, run the guest under the host-provisioned bound, and
  restore the host pair first post-exit -- before the guest-fxsave
  leg of the mirror, so every later consumer (guest capture, host
  restore, DR mirror, and the next switch's `fpu_save`) sees host
  values.

No XSS model, no intercept arming. The guest bound IS the
host-provisioned mask -- the only mask the switch can lawfully
produce under this codebase's xsave arm. A guest-side xcr0/pkru
program is now per-slice (bounded residual, disclosed): the bound is
reapplied every entry, so per-slice arming is all the guest can law
expect under a pinned host anyway.

Verified by `corr_rev2_xcr0_pkru_pinned_per_window`; the review
pin's `defect_m_vws_rev2_xcr0_pkru_crosses` is green at the lane
head.

## F-VWS-REV-3 (n) -- VMSA.RFLAGS was the enable-time snapshot

`populate_hsave` wrote `svm_read_rflags()` once; #VMEXIT restores
host RFLAGS from VMSA.RFLAGS, so a capture with IF=1 left the
post-STGI closure tail (fxsave/fxrstor/DR mirror +
`lapic_exit_vector`) interruptible.

Heal: `svm_vmrun_stub` writes VMSA.RFLAGS (0x570) per entry from live
flags with IF masked -- `pushfq`/`pop rcx`/`and ecx, 0xfffffdff`/
store, placed after the CR3 write and before the host-VMSAVE. The
post-#VMEXIT host restore always lands IF=0 regardless of the
capture posture; the populate-time write stays as the enable seed.

Verified by `corr_rev3_vmsa_rflags_per_entry_if0`; the review pin's
`defect_n_vws_rev3_vmsa_rflags_snapshot` is green at the lane head.

## Frozen surfaces and the sanctioned re-aim

Zero edits to `r_rev_fix_vmx_worldswitch.rs`,
`r_audit_vmx_worldswitch.rs`, and `r_fix_w25_vmx_worldswitch.rs`
inside the frozen `LANE_FORK..LANE_HEAD` window; the findings ledger
takes zero edits (rows were authored OPEN with this lane's
assignee). The single permitted frozen-surface touch is the rev
pin's census-cell re-aim (`rows 1_211 -> 1_212`, `decls 1_424 ->
1_425`, `sites base 1_398 -> 1_401`, `kernel/src loc 172_843 ->
173_001`) -- it rides the freeze commit, outside the diffed window,
and the rev pin's own assert messages name this lane for it.

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
CARGO_TARGET_DIR=<isolated> cargo test --manifest-path
<wt>/kernel/tests/r01a-host/Cargo.toml --lib
r_corr_w25_fix_vmx_worldswitch_rev` (this module) AND `--lib
r_rev_fix_vmx_worldswitch` (its three defect pins green); plus
`bash tools/check-abi-freeze.sh`, `rustfmt --edition 2021` on this
pin file, and US-ASCII on every authored surface. Verbatim tails in
the sidecar.
