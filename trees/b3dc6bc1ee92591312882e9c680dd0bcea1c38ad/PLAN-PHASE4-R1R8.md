# PLAN-PHASE4-R1R8.md — Corrective plan mandated by architect re-review (ultrathink)

Date: 2026-08-27. Branch: `phase4-user-space-sandboxing`. Real base: `00bc98ddf8519fb8398db988ea123a80ecf2e6a0` (`phase3(N-3)` Phase 3 closure tip).

Reviewer mandate: SEQUENCE **R-6 → R-1 → R-2/R-3 → R-4/R-5/R-7/R-8** → fresh reviewer
ultrathink verifying *runtime evidence against the repo*, then resubmission.
RULES: one commit per correction; stop-on-red; no self-waivers; no fast-path closure.

Note on workflow: this environment exposes no subagent invoker; the planner/reviewer
passes required by CLAUDE.md are performed in-session with ultrathink rigor and their
artifacts are this file plus the final REVIEW/APPROVED update.

## Established ground truth from repo inspection

The previous submission's G3 evidence is not real:

- `kernel/src/virtio/boot_selftest.rs` emits `[PHASE4] ring-3 driver active`,
  `dma translation verified (IOVA != HPA)`, `single round-trip PASS`,
  `clean shutdown / revocation PASS` unconditionally from ring-0 — no user process,
  no hardware readback, no DMA, no verified completion.
- Raw sidecar shows `dry_run=true`, `te_enabled_units=0`, Phase-3 self-test
  `SKIP reason=translation-not-enabled`, and `exit_status=124 timed_out`.
- G3 ran WITHOUT `iommu-program-confirm`, so translation was never enabled; the four
  PASS prints fired anyway.
- `handoff::revoke_device` does no IOMMU unmap/flush (S3 commit message claims otherwise);
  the unmap lives in `boot_selftest`, not the broker-mediated revoke path.
- The ring-3 crate `crates/virtio-blk-driver` exists but was never in the initramfs,
  never spawned.
- `assign_device()` records assignments with `hardware_programmed=false` and writes no
  VT-d context entry for the authorized domain — translated device DMA could not work.
- Base hash recorded as `017977a9…` (a `phase2 docs` commit) instead of `00bc98d` in
  MANIFEST, REVIEW, `.claude/APPROVED` content, TEST-ACCOUNTING S0 row, and both
  validators' CHECK-1.
- Matrix `kernel/logs/phase4/boot/matrix` was produced with Phase-4 markers as GREEN
  criteria under `features=pci-program,iommu-program` — NOT WS4-CANON-1.
- Fuzz stats quote 6 s / 5 s walls vs `-max_total_time=300`; no raw campaign logs exist.
- Dead reference: `MANIFEST-PHASE4.md` lists `kernel/docs/phase4/PLAN-PHASE4-VIRTIO.md`
  which does not exist.
- `.gitignore` ignores `*.log`; zero phase-4 serial logs are tracked.

## Design of the corrected G3 path (real proof)

All changes are additive to the closed substrate; nothing outside phase-4 files.

### Kernel bootstrap (pre-userland, `boot_selftest.rs` rewritten)

1. Locate virtio-pci blk device → print `[PHASE4] virtio-pci transport initialized`
   (unchanged emitter).
2. Broker provisioning (REAL):
   - build authority ranges over the fixed driver DMA window
     `G3_DMA_VADDR_BASE..+G3_DMA_WINDOW_LEN` (constants shared in `veridian_shared`);
   - `create_authorized_domain(authority)` → GuestCandidate domain;
   - **attach_device(domain, virtio_bdf)** and NEW `program_context_for_device()` —
     writes Root Entry(bus)=present → Context Entry[dev,fn] `{P=1, DID=domain_id,
     AW=48-bit-capable width per CAP.SAGAW check, SLPTPTR=second_level_root>>12}`,
     then SRTP + context-cache + IOTLB invalidations;
   - register handoff entry idx 0 → print `[PHASE4] broker provisioned virtio-blk`.
   No capability/handoff/active/PASS prints here anymore.
3. Self-test ordering: run AFTER `iommu::program` with confirm in the G3 profile.

### Syscalls (all `#[cfg(feature="virtio")]`, new ids 47/48 mirrored in shared ABI)

- `SYS_VIRTIO_BIND(cnode_cptr, slot, rights, handle)`: resolve caller-owned CNode cap;
  require entry active ∧ device-registered by broker ∧ NOT yet handed off; mint
  `CapType::VirtioDevice` cap into `(cnode, slot)`; mark handed-off (mint-once);
  NOW print `[PHASE4] capability handoff complete`.
- `SYS_VIRTIO_ROUNDTRIP_RESULT(cap_cptr, verdict_code, observed_used_idx, checksum)`
  used by the driver to report its local verification; kernel independently cross-checks
  device-visible memory before accepting (see below); sole allowed emitters of the
  round-trip PASS/FAIL/SKIP verdict markers stay deterministic and fail-closed.
- Existing `SYS_VIRTIO_*` handlers kept; `SYS_VIRTIO_DMA_MAP/UNMAP` additionally record
  every successful mapping (domain-rooted PTE table so revocation can unmap everything)
  and UNMAP removes records (fixes the S3 unmap claim properly).

### Ring-3 userland (the actual proof)

- `crates/virtio-blk-driver`: DMA area pinned into a fixed-window linker section
  (`.g3_dma`, agent.ld, `G3_DMA_VADDR_BASE`); flow = status ACK/DRIVER/DRIVER_OK →
  map whole window → build 3-desc read chain (header/data/status) at IOVAs →
  `setup_queue(0,…)` → notify → poll ISR/used-ring bounded → verify
  `used elem id==0 ∧ len>=513 ∧ status_byte==OK ∧ data == expected sector pattern`
  (expected bytes stored in shared crate; runner pre-writes identical pattern into
  `test_blk.img` LBA0 via dd) → report `SYS_VIRTIO_ROUNDTRIP_RESULT` → loop-yield.
  First line printed BY THE PROCESS:
  `[PHASE4] ring-3 driver active` — emitted through `SYS_PRINT` (ring-3 serial/syscall
  path) strictly after userland start.
- Failure anywhere ⇒ distinct `[PHASE4] … FAILED reason=…` diagnostics from the
  driver (yield-loop, no PASS text anywhere).
- Init spawns the driver via the existing loader path (`init/src/loader.rs`):
  new `spawn_virtio_driver()` mirroring `spawn_agent` (retype TCB/CNode, mint self/registry/
  scratch caps, link ELF frames, configure+start) plus a broker-bind call inserting the
  VirtioDevice cap at `CHILD_CSPACE_VIRTIO_DEVICE_SLOT`. Spawn attempts ONLY when
  `virtio_blk_driver.elf` is present in the initramfs tar → default-profile control boots
  (no such file) leak exactly zero markers.

### Verification and revocation (kernel, fail-closed, ordered)

- On first `SYS_VIRTIO_NOTIFY` for the bound device: translation readback Phase-3 style —
  walk root→context→SLPTPTR leaf PTEs for EVERY mapped page of the domain; require
  present ∧ PTE-HPA == recorded HPA ∧ HPA != IOVA; on success print
  `[PHASE4] dma translation verified (IOVA != HPA)`; any miss ⇒ FAIL reason
  (and matrix greps fail → stop-on-red).
- On accepted ROUNDTRIP_RESULT: kernel reads back device-visible memory at the recorded
  HPAs (direct map): used.idx advanced, elem.id==0, len sane, status byte OK,
  data pattern equality recomputed — PASS prints ONLY here; else `FAIL reason=` marker.
  Duplicate/unearned result calls rejected (one-shot latch).
- Broker-mediated revocation (`handoff::revoke_device`) reordered EXACTLY:
  1. queue-reset deferred; FIRST unmap ALL recorded mappings (`unmap_iova` per range,
     each with IOTLB flush) — completes BEFORE any "revoked" observability;
  2. post-unmap leaf-walk proves every former IOVA leaf is not-present (fail-closed);
  3. doorbell the still-routed queue once — device fetch hits unmapped IOVA;
     deterministically expect the IOMMU fault; poll FSTS/FRCD bounded spins; require
     nonzero fault state → print `[PHASE4] clean shutdown / revocation PASS`;
     NO fault observed within bound ⇒ FAIL marker + red (review forbids substitution
     games; QEMU records VT-d faults in FSTS/FRCD — verified empirically during execution;
     if emulated hardware refuses to surface it, we report red rather than fake green);
  4. finally device reset, `entry.active=false`, revoked flag observable last.

### Boot runner additions

`tools/run-phase4-virtio.sh`: `--with-virtio-driver` flag → builds
`virtio-blk-driver` (agent.ld rustflags, x86_64-unknown-none), stages
`virtio_blk_driver.elf` into initramfs.tar, and (when attached) fills LBA0 of
`test_blk.img` with the deterministic pattern; G3 canonical env string
(PHASE4-G3-CANON) = `features=pci-program,iommu-program,iommu-program-confirm,virtio`,
`iommu=intel`, `virtio_blk=1`, `timeout_s=45`, backend/backend fields unchanged.

## Execution order (one commit each)

| # | Correction | Content |
|---|---|---|
| 1 | **R-6 honesty ledger** | `LEDGER-PHASE4.md` row `PHASE4-EVIDENCE-INTEGRITY-1` enumerating every false claim (S6 unconditional markers/fake round-trip/timed-out log presented as evidence; S3 revoke-unmap claim false; S5 IOVA!=HPA simulation-only; step8/APPROVED/MANIFEST/TEST-ACCOUNTING base-hash error; MERGE-MAP §3/§4 claims beyond implemented code; LEDGER verified-invariant downgrade). Original commits untouched. |
| 2 | **R-1 code set** | All code above (kernel iommu/virtio/syscall/main, shared ABI consts+pattern, libveridian bind/result wrappers+slot const, driver main, init loader/initramfs spawn, agent.ld section, runner flags). Green gates: host suite rc=0, default+virtio+pci-program builds, fmt. Then REAL G3 boot captured; seven markers present in order, real-only semantics; red ⇒ fix forward before any other work. Commit includes fresh `phase4-g3-canon.{log,cmd.txt}`. |
| 3 | **R-2 canonical matrix** | `tools/phase4_matrix.sh` rewritten: REAL WS4-CANON-1 (Phase-3 config `r02b-i3ar2-linearizable`, NO iommu/virtio devices, timeout 90s, ws4_env_string sidecar like sealed Phase-1/2 profile), 3×smp1+10×smp2+10×smp4 via `tools/run-r02bi3ar2-kvm.sh`, stop-on-red, GREEN criteria = classification/reservation/broker invariants; commit raw logs + sidecars + RESULT + MANIFEST. |
| 4 | **R-3 control comparison** | Fresh default-profile control boot (same features=r02b-i3ar2-linearizable); machine-compare marker SETS vs G3/extended (Phase-4 markers strictly additive) → `C10.2-MARKER-COMPARISON-PHASE4.md` + committed logs. |
| 5 | **R-4 hygiene** | `.gitignore` negation `!kernel/logs/phase4/**/*.log`; git-add ALL raw logs (G3, control, 23×matrix), validator raw outputs (sh + native PS 5.1), full-form hashes (sha256 full hex, no placeholders) in `MANIFEST-PHASE4.md` regeneration, dead PLAN reference fixed → `PLAN-PHASE4-IMPL.md`. |
| 6 | **R-5 base correction** | `00bc98ddf8519fb8398db988ea123a80ecf2e6a0` in MANIFEST lineage, REVIEW baseline, APPROVED content snapshot text, TEST-ACCOUNTING S0 attribution, and BOTH validators' CHECK-1 label/const (CLOSURE→BASE PHASE3_CLOSURE_HEAD); re-run both validators NATIVELY (bash + Windows PowerShell 5.1 via powershell.exe) committing raw outputs. |
| 7 | **R-7 C-11 anchors** | Extend `tools/audit_iommu_cfg_split.sh` with present-in-pci-program anchors (both-sided: must appear in gated build symbol source, absent from default binary mirror of C-10.1); commit updated script + audit output. |
| 8 | **R-8 fuzz truth** | Re-run both libFuzzer harnesses with `-max_total_time=300` via `tools/fuzz-phase4.sh` (extended to tee raw campaign stderr/log + per-harness stats lines incl. runs/wall-time); commit raw logs; reconcile FUZZ-STATS table rows to measured numbers vs 300 s budgets. |
| 9 | **Fresh reviewer pass** | Update `REVIEW-PHASE4-IMPL.md` + `.claude/APPROVED` with explicit mandate "verify runtime evidence against the repo, not the report"; re-run G2/G3 evidence checks spot-wise; resubmission summary. |

## Gates & discipline

- Stop-on-red: any failing boot/markers/host-test/build halts the sequence; fix-forward
  inside the current correction; NEVER relax checks to pass (no self-waivers).
- Every run logged with the established sidecar format (env string, timestamps, sha256).
- `cargo fmt` clean; C-6 Cargo.lock drift register checked per commit.
- No edits outside phase-4 scope except .gitignore/kernel/tests fuzz wiring noted above.
