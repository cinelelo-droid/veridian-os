# REVIEW-W1-LINUX_GUEST_KVM

**Target:** lane `linux-guest-kvm` — PR #25 `feat/w1-linux-guest-kvm`
(2 commits `b12b30fa`+`a6e8f6a7`, base `wave1/integration` tip
`83cfef9f`). Hostile independent review on `rev/w1-linux-guest-kvm`;
read-only on production files and the lane's files — this review adds
only pins, doc, ledger row, sidecar.

**VERDICT: SOUND — 0c/0M/2m/2n.** Every claimed PASS/marker appears
verbatim in the committed logs, every parked leg is individually
recorded parked with its reason, the runner diff is minimal and the
TCG control path is untouched, and all three gate claims reproduce
verbatim. The lane's PARTIAL stands on committed evidence. Two
minor findings: an uncommitted quantitative sideband asserted in the
doc, sidecar and ledger verbatim (F-W1-LINUX_GUEST_KVM-1), and an
"environment" label on KV-SMP-1 that its own committed serial
disproves as the whole story (F-W1-LINUX_GUEST_KVM-2). Two nits:
reproduction claims that exceed committed serials (…-3) and an
unnarrated orphan TCG serial (…-4).

## Re-derivation at mechanism level

### 1. Diff surface — VERIFIED minimal

`git diff 83cfef9f..a6e8f6a7` is 34 files: TRACK-U (+1 END row),
`docs/tracku/W1_LINUX_GUEST_KVM.md`, 11 serial/build logs under
`kernel/logs/kvm-linux-guest/`, sidecar
`kernel/logs/solo-integration/linux-guest-kvm.cmd.txt`, lib.rs (+15:
MODS/ROWS sorted inserts + END decl), new pin
`r_w1_linux_guest_kvm.rs` (5 tests), 16 `r_*.rs` census re-aims
(441→442, `Re-aim (linux-guest-kvm)` marked), and
`tools/run-qemu-linux-kvm.sh` (+196). Zero `kernel/src`,
`shared/src`, `init/src`, `bootloader/src`, zero ABI bytes.
`bash tools/check-abi-freeze.sh` re-run here: PASS exit 0.

### 2. Claimed markers — ALL verbatim in committed logs

| claim | file | grep result |
|---|---|---|
| `[HYP] probe complete: HypervisorCapabilities { backend: IntelVmx … Available` + `unrestricted_guest=true`, `EXIT=0` | `hypervisor-probe.kvm-intel.log` | present |
| `[SCHED] Scheduler started` → `[TIMER DEBUG] cpu=0 tick=1..3` → `[ERROR] userland kv smoke did not complete`; no `[init] Initramfs loaded` | `userland-kv-smoke.kvm-intel.log` (:5749-5753) | present |
| ticks 1–3 then silence, killed by timeout | `userland-kv-smoke-long.kvm-intel.log` | present |
| `[SMP] post-INIT AP timeout is terminal` at `smp.rs:1230`, `-m 256`, release build, `kvm_intel nested=Y` | `linux-guest-carrier.kvm-intel.log` (:10226) | present |
| `Failed to create process CSpace root: "failed to allocate agent-memory untyped"` at `loader/mod.rs:219` | `linux-guest-carrier-smp1.kvm-intel.log` | present |
| `-smp 1 -m 512` lands the KV-U-1 wall (ticks 1–3, no ring-3 print) | `linux-guest-carrier-smp1-m512.kvm-intel.log` (:207-210) | present |
| TCG carrier full domain leg: `vm_create OK backend=SVM`, `mapped=960`, overlap/unmap refusals, `VCPU_RUN refused: nrips`, regs/inject/pause/kick matrix, cnode revoke, `exiting; teardown via SYS_PROCESS_EXIT`, `SVM NPT flush (VMCB TLB_CONTROL) is host-gated in A4`, `[A3] process exit: thread 6` | `linux-guest-carrier-release.tcg.log` | present |
| debug-shape TCG refusal `staging demand 405 exceeds declared span 3888..3947; denied` | `linux-guest-carrier-m512.tcg.log` | present |
| build validation `bzImage bytes=14513152 boot_flag=0xaa55 magic=HdrS protocol=0x020f`, initramfs `1881600 magic=070701`, `/init + busybox + usr/bin/vsock-probe`, `[LDD-GUEST] expected outputs`, buildroot sha + `real 20m25s` | `build-run.log` | present — the bzImage/initramfs **sha256 pair** in the doc's E1 quote is NOT in the committed log (→ F-1) |

The `/init` marker `veridian-ldd guest: /init reached (tools/linux-guest
r38-6)` is correctly **absent** from every committed serial — the lane
records it `authored-run-ready-parked`, never claimed emitted. It is
present only at `tools/linux-guest/rootfs-overlay/init` (the authored
marker string the leg targets). Evidence-honesty rule holds.

### 3. Parked legs — honestly parked, each verbatim

The doc's roster table (:185-197) records every KI-2 carried leg
`authored-run-ready-parked` with its reason: 33-K1..3, 34-K1, 35-K1,
36-K1/36-K2, 37-K1/2, 38-K-1, 38-K-4, 39-K1..5 as "same wall" (KV-U-1 +
host-gated VMX run arm), 38-K-2 as the literal twin with its own row,
32-K1..5 correctly attributed to KI-1's bare-payload carrier, 36-K1 and
38-K-4 marked KI-1/KI-2 shared. Checked against
`kernel/logs/r41-k/NOTES.md` (:73-100): attributions match the roster.
Nothing silently skipped.

### 4. Runner changes — minimal and correct; TCG untouched

`--vendor auto|amd|intel`: `svm`→AMD arm keeps the authored shape
verbatim (`-cpu host,+nx,+xsave,+svm,+npt,+nrip-save`, svm/npt/nrip_save
gates); `vmx`→Intel arm adds `-cpu host` + vmx gate + kvm_intel nested
read with degrade-warning. `--linux-guest-carrier`: kernel features
`r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor`
(the authored spec names `hypervisor-svm`; the vendor-neutral
`hypervisor` = [vmx,svm] per `kernel/Cargo.toml` — defensible for the
Intel column), tar `{vmm_smoke.elf, bzImage, initramfs.cpio}` from
`target/linux-guest/`, stops on the teardown marker or the 300s default.
The script never had a TCG path — all TCG controls in the doc are the
manual QEMU invocations it prints; TCG behavior is unchanged by
construction (nothing existed to change).

### 5. KV-U-1 — committed serials support a stall; the characterizing
###    sideband is not committed

Committed serials under `-accel kvm -cpu host` show ring-0 boot
complete, `[SCHED] Scheduler started`, `[TIMER DEBUG] cpu=0 tick=1..3`
(timer interrupts demonstrably delivered — the `t <= 3` print cap at
`kernel/src/arch/x86_64/timer.rs` hides whether they continue), then no
ring-3 print for the whole window, timeout kill. Under `-accel tcg
-cpu max` the same kernel+ESP family reaches `[init] Initramfs loaded
successfully at ring 3!` and executes the full carrier leg. So a
TCG-vs-KVM ring-3 asymmetry is committed and the KV-U-1 finding is
honestly filed.

What is NOT committed: the `-d int,guest_errors` sideband the doc
(:99-103), sidecar (:48-49) and TRACK-U row assert verbatim —
`Invalid read at addr 0xFED40000`, "~833 reads/s for the whole window",
"the guest is executing something … a stall-loop, not a dead CPU".
No committed capture under `kernel/logs/kvm-linux-guest/` carries it.
(A prior lane's `kernel/logs/r26-2/qemu-dbg.log` does carry the same
`0xFED40000/0xFED40030/0xFED40014` reject stream for its own run —
the phenomenon class is corroborated in-tree; this run's
quantification is not.) That sideband is the sole basis for "guest is
executing" (ring-3 entered and polls): committed serials alone cannot
distinguish "entered and silently looped" from "never entered". The
sibling inference "not timer/interrupt delivery" IS committed-
supported (BSP ticks fire). Same class: the E1 sha256 pair
(doc :68-69) sits inside a "Validation tail" quote whose committed
source log ends at `[LDD-GUEST] expected outputs` — the pair is not
in `build-run.log` and unverifiable here (no artifacts on this box).
→ F-W1-LINUX_GUEST_KVM-1.

Related: the kernel's own `loader/mod.rs:219` OOM at `-smp1` default
memory (135 MiB usable — the 22.8 MB initramfs over the budget) is
committed, narrated in E4, and is a different wall from KV-U-1; the
doc keeps them distinct.

### 6. KV-SMP-1 — "environment" understates a kernel-bound marginal

Committed `linux-guest-carrier.kvm-intel.log` (release, `-smp 4 -m 256`):

```
stage 16  cpu=1 PerCpuInitialized  started_mask=0x3
KERNEL PANIC  [SMP] post-INIT AP timeout is terminal  (smp.rs:1230)
[FATAL] System halted. Reset required.
stage 17  cpu=1 LapicInitialized      ← after the "terminal" panic
stage 18  cpu=1 SchedulerReady
stage 19  cpu=1 OnlinePublished  online_mask=0x3
[SCHED] AP Core 1 scheduler idle loop started
```

The panic arm at `kernel/src/arch/x86_64/smp.rs:1230` is the
`#[cfg(not(feature = "r02b-i2-bootstrap-slot"))]` legacy arm — its
budget is `LegacyBootstrapDeadline::new(100_000)`, 100k `spin_loop()`
iterations: a host-frequency-dependent pause, not a wall-clock bound.
The carrier's authored feature set does not select the i2 arm (whose
per-stage 50–250 ms budgets exist in-tree for exactly this class), so
the legacy bound applies even with `r02b-i1-logical-topology` on.
The serial proves the bound fired **on a progressing AP**: cpu 1
continued through stages 17–19 and reached `OnlinePublished` plus its
own scheduler idle loop after the "terminal" halt. (AP2/AP3 never left
`Selected` — a real start stall, plausibly nested-KVM SIPI delivery;
that half of the finding may be environment-bound.) The panic's
premise — bring-up not progressing — was false for AP1. This is a
kernel deadline-policy marginal exposed by nested-KVM timing, not a
pure environment finding; the lane's "environment" label understates
it. → F-W1-LINUX_GUEST_KVM-2.

### 7. Gates — reproduced verbatim

- `bash tools/check-abi-freeze.sh` → PASS exit 0 (claims match).
- Full host suite from /tmp (`RUST_MIN_STACK=16777216`,
  `R01A_HOST_REPO_ROOT=~/repos/veridian-os`) → **6868 passed; 0 failed;
  19 ignored** — matches the sidecar claim exactly.
- Scoped `--lib linux_guest` → 5/5 pass.
- `cargo check -p veridian-kernel` ×4 feature profiles → all Finished
  (E0133 warnings only — kernel code untouched by the lane anyway).
- CI on PR #25: all 18 jobs failed with no logs (BlobNotFound);
  identical 18-job pattern on PR #24 — the sidecar's billing-block
  disclosure is consistent and honest.

## Findings

| ID | sev | site | evidence | disposition |
|---|---|---|---|---|
| F-W1-LINUX_GUEST_KVM-1 | m | `docs/tracku/W1_LINUX_GUEST_KVM.md` :68-69, :99-103, :105-109; sidecar :48-49; TRACK-U :805 | three uncommitted evidence claims presented as committed: (a) the `-d int,guest_errors` sideband (`0xFED40000`, ~833 reads/s "for the whole window") asserted verbatim in doc/sidecar/ledger — no committed capture under `kernel/logs/kvm-linux-guest/` (a prior lane's `kernel/logs/r26-2/qemu-dbg.log` does carry the same `0xFED40000/0xFED40030/0xFED40014` reject pattern for its own run — the phenomenon class is corroborated, this run's quantification is not); (b) the bzImage/initramfs sha256 pair printed inside E1's "Validation tail in kernel/logs/kvm-linux-guest/" quote — `build-run.log`'s actual tail ends at `[LDD-GUEST] expected outputs` + the buildroot sha; the pair is unverifiable here (no artifacts on this box); (c) E3's kv-smoke TCG control serial ("registry and llm_agent spawn", `#PF` RIP 0x2a8) — no committed serial; only carrier-disk TCG logs exist (which do corroborate ring-3-on-TCG for a different ESP). The sideband is the sole basis for "guest is executing / stall-loop not dead CPU" | fix: commit the captures (sideband, TCG control serial, sha256 note) or mark them uncommitted local observations; expected-red pin `defect_m_lgk1_uncommitted_evidence` |
| F-W1-LINUX_GUEST_KVM-2 | m | `docs/tracku/W1_LINUX_GUEST_KVM.md` :208-210 (finding label) vs `linux-guest-carrier.kvm-intel.log` :10219-10233 + `kernel/src/arch/x86_64/smp.rs:197-215,1230` | "environment" label understates: the committed serial shows AP1 at stage 16 when the 100k-spin legacy deadline fired "terminal", then AP1 completing 17–19 + `OnlinePublished` + scheduler idle loop *after* the panic — the bound killed a progressing AP. Kernel-bound deadline-policy marginal (host-frequency-dependent pause, no wall clock); AP2/AP3's never-left-`Selected` half may still be environment | fix: re-label the finding "kernel deadline-policy marginal exposed by nested-KVM AP timing"; expected-red pin `defect_m_lgk2_kv_smp1_environment_overclaim` |
| F-W1-LINUX_GUEST_KVM-3 | n | `docs/tracku/W1_LINUX_GUEST_KVM.md` :15 vs committed serials | "128/256/512 MiB" — no committed run shows the 128-MiB variant (all committed runs are ≥135 MiB usable); the `-smp4 -m256` carrier serial cited as "Debug build … first pass" is the **release** build (`[BUILD] Building kernel (release)` :67) — the claimed debug serial is absent; the `-smp1 -m256` kv-smoke config has no dedicated log | fix: commit the missing serials or drop the variants; expected-red pin `defect_n_lgk3_repro_claims_uncommitted` |
| F-W1-LINUX_GUEST_KVM-4 | n | `kernel/logs/kvm-linux-guest/linux-guest-carrier.tcg.log` | committed (158 lines) but never narrated: a different denial shape — `[INVENTORY] published 0 devices + 0 authority records` → `request does not resolve against inventory; spawn denied` (a pre-topology-feature carrier attempt). Left unexplained in the evidence dir | fix: narrate or remove; expected-red pin `defect_n_lgk4_orphan_tcg_log_unnarrated` |

## Honest limits

- No QEMU re-run from this review — re-derivation is over committed
  serials + code reads + local gate re-runs only (KVM box access is the
  lane session's; the review pins assert evidence presence, not run
  success).
- Whether KV-U-1 is "ring-3 entered then silently looped" vs "never
  entered" is undecidable on committed evidence — precisely the gap
  F-1 files. The TCG-vs-KVM asymmetry itself is committed and
  sufficient for the finding to stand.
- The `~833 reads/s` number and the sha256 pair may well be real on
  the lane box — the finding is that they are not committed, not that
  they are false. `kernel/logs/r26-2/qemu-dbg.log` corroborates the
  sideband phenomenon class on a prior run.

## Gates (this lane)

- `bash tools/check-abi-freeze.sh` → PASS.
- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo
  test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib` →
  expected-red: the four `defect_*` pins fail on this head by design;
  all other tests including the re-aimed census cells pass.
- No kernel check needed beyond the re-run already done in review —
  this lane adds zero kernel bytes.
