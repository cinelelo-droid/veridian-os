# CORR lane: vCPU sregs live-write corrective (rev-w4-vcpu-sregs-live-write)

Lane `corr/w4-vcpu-sregs-live-write`, base `rev/w4-vcpu-sregs-live-write`
(review tip `39f8b39a`, atop lane head `bc431d4d`), PR into
`wave1/integration`. Closes all three findings of
`docs/reviews/REVIEW_W4_VCPU_SREGS_LIVE_WRITE.md` (**REVISE —
0c/0M/0m/3n**) — evidence/doc-accuracy nits only; zero kernel
production bytes (the diff is `vmm_smoke/src/main.rs`, five runner
scripts' chain needles, `r41_3`'s re-aimed needle, docs, ledger, and
pins).

## What landed

- **F-W4VSL-REV-1 (nit)** — the pause marker is posture-honest.
  `vmm_smoke` printed `vcpu paused (never-entered)` on `vcpu_cptr`,
  a stale TCG-posture label authored on the 30.6 sweep leg — on the
  reviewed leg the paused vCPU had already run six named exits and
  teardown printed `ever_entered=true`. The carrier now tracks a
  `vcpu_entered` flag that mirrors the kernel's `entered_backend`
  predicate (vm.rs:1455-1583 — a `VmExit::Kick` consume returns
  `Ok` having dispatched no backend, so it cannot mark entry; only a
  non-KICK `Ok` exit does) and prints
  `[vmm_smoke] vcpu paused (ever_entered=<bool>)`. Every chain gate
  that carried the stale label re-aimed — split by what consumes
  the needle: the reviewed leg's own gate
  (`run-w4-sregs-live-write.sh`) carries the honest
  `ever_entered=true`; the never-entered TCG legs
  (`run-r30-6-tcg.sh`, `run-r36-1-tcg.sh`) keep
  `ever_entered=false` (`r41_3`'s runner needle re-aimed in place);
  the sibling KVM runners (`run-w1-vmx-kvm.sh`,
  `run-w2-sregs-kvm.sh`) shortened to the posture-neutral
  `[vmm_smoke] vcpu paused` because their chain markers are
  ordered-matched onto committed serials that keep the stale line
  verbatim. The committed serial
  (`kernel/logs/w4-vcpu-sregs-live-write/w4-sregs-live-write.log`,
  sha256-pinned) keeps the stale line verbatim as evidence — the
  rename is noted in its `.cmd.txt` sidecar.
- **F-W4VSL-REV-2 (nit)** — the honest bound names SVM's real shape.
  The lane doc claimed "the SVM VMCB arm shares the staged-image
  contract"; the SVM backend (`VcpuBackendState::Svm { vmcb, asid,
  frame }`) carries no `sregs`/`VcpuSregImage` — `sreg_write` lands
  directly on the VMCB save area, which *is* live guest state (no
  dirty bitmap, no resume-apply; the staged image + dirty-bitmap
  apply is the VMX mechanism). The bound now says exactly that.
- **F-W4VSL-REV-3 (nit)** — the impl ledger row's kick cell reads
  parked-latched. The leg's kicks were latched while `Parked` and
  consumed at generic entry (`VmExit::Kick`, no dispatch) — the
  row's "mid-flight kicks" borrowed vm.rs's defined in-flight term
  ("a kick latched mid-flight is instead consumed at the backend's
  own consume point": latched while `Entered`, dispatched, applied
  first). The kernel's term stays; only the ledger cell moved.

## Verification

The host-model pins re-derive every fixed shape:
`kernel/tests/r01a-host/src/r_corr_w4_vcpu_sregs_live_write.rs`
(5 tests — per-finding closure pins, review-addendum pin, and
evidence/bookkeeping incl. ledger-END row, lib.rs MODS/ROWS/END
admissions, recount cell `153_135` unchanged). The three
expected-red `defect_*` pins in
`r_rev_w4_vcpu_sregs_live_write.rs` flip green against the fixed
text.

Gates (verbatim tails in
`kernel/logs/solo-integration/corr-w4-vcpu-sregs-live-write.cmd.txt`):

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo
  test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib`
  — defect pins green; batched lane-head census drift stands per
  review-lane convention.
- `bash tools/check-abi-freeze.sh` — PASS (no production bytes
  touched).
- `cargo check -p veridian-kernel --target x86_64-unknown-none` —
  clean.

CI is billing-blocked org-wide; local gates only.
