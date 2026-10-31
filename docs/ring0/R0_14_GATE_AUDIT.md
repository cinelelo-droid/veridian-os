# VeridianOS — R0.14 gate audit (Phase 42.1)

**Status:** PUBLISHED — Phase 42.1 (lane `p42/1-gate-audit`).

**Authority:** `PLAN-PHASE42.md` row 42.1 verbatim + ruling **P42-R1** (the
verdict trichotomy); scope per **DQ-42-1(a)** — the audit walks R0.1..R0.13
verbatim plus the roadmap's named sub-rows; the pre-R0.1 record (the
Phase-19 external review's accepted range `8713271d..427c7405`, the
Phase-20/21/22 CONFORMANT close-outs) is **cited as provenance, never
re-audited** — re-auditing ratified close-outs rewrites history the phases
already own.

**Base:** `hoplite/parion-f1e092d0` @ `2b04972b` ("phase41 sign-off: R0.13
CLOSED-with-named-carry (41-rev SOUND; m-41rev-1 pin-count prose
corrected)"). Plan ratified `0131c32`; rulings P42-R1..R8 binding.

**Method (per row, verbatim from the lane):** (i) the roadmap row verbatim
plus its phase-plan sign-off; (ii) the row's gates re-run where they exist
cheaply (`tools/check-abi-freeze.sh`, suite counts vs the recorded floors,
deliverable-file presence); (iii) ≥3 resolvable cites per row where cites
exist (commit / file:line / log marker — never prose alone); (iv) every
named carry across all plans lands in §5's consolidated carry table with
owner + disposition status verbatim. A row whose evidence does not
re-derive is flagged for the architect in §7 — never silently downgraded,
never silently upgraded. In-flight work records "in flight at branch state"
— never "done", never pre-staged.

## 1. Gates re-derived at this lane's HEAD — never trusted, re-run

| Gate | Command | Result at `2b04972b` |
| --- | --- | --- |
| ABI freeze | `tools/check-abi-freeze.sh` | `PASS: frozen surface identical to committed manifest` (exit 0) |
| Host suite | `RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml` (from `/tmp`, neutral cwd) | **2858 passed / 0 failed / 19 ignored + 19 doctests** — the 41-rev floor (2853) + the 39.2-cycle pins (`r39_2_audit` ×5, `324c0fe1`) re-derive exactly |
| Kernel check | `cargo check -p veridian-kernel --target x86_64-unknown-none` | clean (exit 0) |
| Kernel check, iommu-program | `cargo check -p veridian-kernel --target x86_64-unknown-none --features iommu-program` | clean (exit 0) |
| Ring-3 crates | `cargo check -p veridian-shared -p init -p libveridian -p vmm_smoke --target x86_64-unknown-none` | clean (exit 0) |

**Deliverable presence at `2b04972b` (all verified in-tree):**
`docs/ring0/R0_13_PLATFORM_MATRIX.md` (PUBLISHED, Phase 41.5);
`docs/ring0/ABI-FREEZE-1.0.md` + `tools/freeze_manifest.py` +
`conformance/abi-freeze-1.0.manifest.txt` (1014 lines) +
`.github/workflows/abi-freeze.yml`; `tools/linux-guest/` (the 38.6
Buildroot recipe set: README.md, build.sh, defconfig, linux.fragment,
post-build.sh, rootfs-overlay, src); `conformance/fuzz/` (the 39.3 corpus
— Cargo.toml, FINDINGS.md, corpus/, src/, tools/); `vmm_smoke/` (the 14.5
Ring-3 skeleton + boot artifact builders); `kernel/logs/r41-k/NOTES.md`
(3883 lines — the two-vendor run-ready silicon record); post-removal
mechanism sizes `kernel/src/arch/x86_64/svm.rs` = **1602 lines**,
`kernel/src/arch/x86_64/vmx.rs` = **1608 lines** (39.4's recorded
1604/1610 measured at HEAD — 2-line drift absorbed into the count's own
measurement, mechanism verbatim). `tools/release.sh` **absent** (42.3's
lane — in flight, never pre-staged). The TCG environment is the
`qemu64,+svm,+npt` bound verbatim (DQ-29-1); no KVM/hardware exists on
this box and none is claimed.

**Suite-floor note (honesty record):** an earlier full-suite invocation
this lane failed 76 tests — the real failure was one test,
`r21_2::tests::xcpu_4_orphan_epoch_cas_never_loses_a_setter`
("at least one drain ran post-marking"), a Phase-21 real-threads race
whose failure poisons the shared `TEST_LOCK` mutex and cascades 75
unrelated tests via `PoisonError`. Isolated re-runs: pass, pass, fail,
pass, pass. The code under test is byte-identical to the tree 41-rev
recorded green (2853/0/19); nothing between `e7d80b04` and `2b04972b`
touches `kernel/src`. Recorded as finding **A-42-1-1** (§7). The floor
row above is the clean re-run.

## 2. The verdict trichotomy (P42-R1, verbatim)

Every R0.x row gets exactly one verdict, machine-derived:

- **CLOSED-verbatim** — the row's close-out stands, evidence pointer cited.
- **CLOSED-with-named-carry** — closed; the carried residual is enumerated
  with its owner.
- **carried-into-1.x** — the roadmap's "explicitly carried with a reason":
  the reason + the owner named in the audit row, and the carry lands in
  42.4's gated list.

There is no fourth state — a row the audit cannot close must name its
carry, and a carry without a named owner is an audit finding, not a
disposition (P42-R1). Per **P42-R3**, a K-parked leg inside a CLOSED row
never re-opens the row, and "carried-into-1.x" covers K legs *with* a
reason — the reason is the gate, never a defect.

## 3. The verdict table — every R0.x row

Columns: `row | exit-text claim | re-derived evidence | verdict | carry/cite`.

### 3.1 The milestone rows (R0.1..R0.13)

| row | exit-text claim (roadmap verbatim) | re-derived evidence (cite or command+result) | verdict | carry/cite |
| --- | --- | --- | --- | --- |
| **R0.1** | "Contrato e threat model — IDs, owners e revisão" | Every named sub-row recorded complete (`RING0_ROADMAP` §R0.1A–E; see §3.2). The cap/object/rights machinery in-tree: `capability.rs` `created_cap_rights`/`mint`, `cdt.rs` revoke, `space.rs` mint/copy/move — all pinned (CAP-001/002/003 discharged-with-evidence, `KERNEL_INVARIANTS` :28–30). External adversarial cycle closed CONFORMANT: `AUDIT-EXTERNAL-2026-09-10.md` F-1..F-17 → accepted range `8713271d..427c7405`, final verdict `a7351c6` (`REVIEW-EXTERNAL-PHASE19-FINAL-2026-09-11.md`). Phase-20 R0.9 gate CONFORMANT `9c5ef7a`. | **CLOSED-with-named-carry** | R0.1B.4 `SharedFrame` — deferred verbatim (`RING0_ROADMAP` :229–241, ADR-0002); cap type 12 frozen-reserved; the 1.x amendment venue is named at 42.5 (DQ-42-4 — the first 1.x amendment candidate). Owner: the 1.x amendment lane. |
| **R0.2** | "Plataforma x86-64 genérica — MADT/topologia/timers" | MADT shadow + temporal reconciliation recorded (`RING0_ROADMAP` :187–201; `tools/verify-r02a-log.ps1` in-tree); timers delivered: I.3A-F.0 HPET prerequisite + F.0W PM-timer watchdog + F.0E temporary enable + I.3A-F calibration CLOSED (host 167/167, verifier 14/14, 3× KVM Success at `-smp 1/2/4` — `R0_2B_I3AF_HPET_TSC_CALIBRATION_CONTRACT.md`); I.LD architecture-closed (Decision C, `R0_2B_ILD_LEGACY_RUNTIME_POLICY_HANDOFF.md`); I.LC CLOSED; I.3A-R2 CLOSED (formal close-out review 2026-09-07, `PLAN-PHASE11.md` 11.5); the post-removal mechanism keeps the MADT/SMP surface (`acpi/madt.rs`, `smp.rs` — 42.2's inventory cites both). | **CLOSED-with-named-carry** | **I.3B** HOLD verbatim — needs fresh multi-AP KVM runtime evidence not producible in the QEMU/TCG sandbox (`R0_2B_I3B_ENTRY_GATE_REVIEW_R2_BASELINE.md`); the re-attempt is authored run-ready in both vendor columns (**I.3B-AMD** + **KI-7**, `kernel/logs/r41-k/NOTES.md`) — the HOLD remains HOLD until evidence lands. Owner: the K legs (DQ-RM-6, user). **R0.2B** the bounded MADT-driven bootstrap phase — planned, not implemented (:203–217); its bounded content realized through the I-path; the remaining gate is I.3B's. Owner: same. |
| **R0.3** | "Estabilizar AMD SVM/NPT — run atual, init ou limite explícito" | The row's exit met at its own weak disjunct: "limite explícito" recorded — `HYPERVISOR_STATE` §AMD: `output.log:1611` Linux version 6.6.36 (historical evidence only; `linux_version=false init=false` at `:3973`; `linux-run2.log:12415` unreconciled). Mechanism kept verbatim post-39.4 removal (P39-R2): `svm.rs` **1602** lines at HEAD (vmentry contract, VMCB setup, NPT leaf machinery, probe, exit-dispatch skeleton). All SVM runtime rows stay **host-gated (K) verbatim** — `HYPERVISOR_STATE` Phase-39/41 tails; the K-leg inventory promoted into `kernel/logs/r41-k/NOTES.md` AMD column (**36 active + 6 closed-as-moot**: K-1..K-5, 31-K1..6 moot, 32-K1..5, 33-K1..3, 34-K1, 35-K1, 36-K1/36-K2/36-K3/36-K4, 37-K1/37-K2, K-36-1/K-36-2, 38-K-1/38-K-2/38-K-3/38-K-4, 39-K-1..5, I.3B-AMD) — every cell `not run — gated on the K-AMD box`. | **carried-into-1.x** | The whole SVM runtime-evidence leg set — reason verbatim: **the gate** (nested-SVM KVM box absent; DQ-29-1's TCG bound `qemu64,+svm,+npt`, never nrip-save). Owner: the user (DQ-RM-6 logistics); park: `r41-k` AMD column. Never a defect — P42-R3. |
| **R0.4** | "Paridade Intel VMX/EPT — hardware Intel evidence" | TCG cannot emulate VT-x — no Intel-silicon evidence exists and none is claimed. What landed: the 41.2 decode-contract parity model (`kernel/src/vm.rs` `VM_VMX_EXIT_REASON_*` twins + `VmxExitRecord` + total `vmx_exit_reason_to_vmexit`, pinned by `r41_2` — H class, contract parity only per P41-R4); the kept VMX mechanism (`vmx.rs` **1608** lines: VMXON lifecycle, EPT leaf machinery, `vmexit_stub`→handler, `vmxoff_bsp`); the KVM-Intel column's 15 `H-verified contract parity (r41_2)` cells in the published matrix. Execution legs authored run-ready: **KI-1..KI-7** (`r41-k` Intel column — bare-payload VMX, `/init` domain form, EPT identity-DMA + VT-d attach `intremap=1`, cross-CPU `vmclear` doorbell, run-gate refusal, decode-keyed exit traversal, I.3B-Intel) — all `not run — gated on Intel silicon`. | **carried-into-1.x** | The Intel execution-evidence set — reason: **the gate** (nested-VMX KVM or rented bare-metal Intel absent). Owner: the user (DQ-RM-6); park: `r41-k` Intel column + matrix KVM-Intel column. |
| **R0.5** | "Interface virtualização comum — VM/vCPU/memory ABI" | **RATIFIED-AMENDED (§7.4) + IMPLEMENTATION CONFORMANT — AS FIXED (§7.5, 2026-09-09)** — `RING0_ROADMAP` :411/:417; Phase-14 landed the object model (`kernel/src/vm.rs`), CapTypes 14–16, syscalls 50–59, the §9 teardown machinery in `destroy_cspace`, the `vmm_smoke/` Ring-3 skeleton (in-tree at HEAD); the §7.5 review's four defects (F-14-A..D) all fixed `118710b` with no contract amendment. The whole VM/VCPU/GMEM surface **frozen implemented**: manifest rows 50–59, 71 (`SYS_VCPU_REGS`), 73–74 (`SYS_GMEM_MAP_RANGE`/`MAP_IOMEM`), 76 (`SYS_VCPU_KICK`) — `conformance/abi-freeze-1.0.manifest.txt`; `tools/check-abi-freeze.sh` re-run green (§1). | **CLOSED-with-named-carry** | All K-bound, each named: real `vmlaunch`/`vmrun` (K-2/A-29-1; KI-1/KI-6); INVEPT — named absence **PG-41-1-11** (no VMCS instruction/field); SVM ASID flush (`TLB_CONTROL` entry-side write, nrip-save-gated on TCG); cross-CPU `vmclear` doorbell (§9.6 `last_cpu` → KI-4); multi-AP §9 teardown (I.3B-AMD/KI-7); forced-exit doorbell §9.4; live-`Vm`-count shutdown §9.6. Park: `r41-k` columns. |
| **R0.6** | "AMD-Vi — design ratified-amended em `R0_6_IOMMU_DESIGN.md`; Phase-18 software surfaces implemented; hardware transitions host-gated" | Design ratified-amended (DQ-1..5, A16-D-1..13, A-16-5 clause, F-15-x dispositions — body never altered). Phase-17 Track-A prerequisites COMPLETE: stable `DeviceId`→BDF (`4c4527a`), pure `IommuAssignmentPolicy`, `DeviceBroker::may_be_assigned`. Phase-18 CLOSED: `CapType::DmaDomain`=17, syscalls 60–66 — all **frozen implemented** in the manifest (map/unmap 62/63, quiesce 61, getfault 66, attach/detach 64/65). `IOMMU_STATE` gates table live — 5 (fault handling) "Implemented — TCG-proven end-to-end no backend VT-d emulado (Phase 37)". Host suite `r06_iommu_b1` 19/19 green at HEAD. | **CLOSED-with-named-carry** | Hardware transitions host-gated verbatim: **F-15-2** (per-device DTE programming), **F-15-12** (real AMD-Vi hardware test), **A-18-a/c + F-8** (bound to real post-IR attach/fault paths — no stubs), **s5.1-ir** (IR gate). Owner: `iommu-program` phase / K+HW legs (DQ-RM-6). |
| **R0.7** | "Intel VT-d — mesmos gates + hardware" | VT-d backend in-tree: `kernel/src/iommu/intel_vtd.rs:108–189` (F-42rev-2 re-aimed) — table programming blocked + translation enable `iommu-program-confirm`-gated, host-gated (`IOMMU_STATE` :27–31). Emulated-VT-d evidence **TCG-proven**: 34.3 `attach=Ok`; the 37.2 containment-verdict chain end-to-end (FRCD → delivered → `Quarantined` + `containment_confirmed` → `SYS_DMA_DOMAIN_GETFAULT` typed record → A-16-5 eligibility — `IOMMU_STATE` :58); MSI/IRTE authored cells (r41-3 `ir0` refusal verbatim / `ir1` IRTE authored — six cells, marker chains in order). | **carried-into-1.x** | Real-silicon legs — reason: **the gate** (real VT-d hardware absent; `37-HW-3` parked run-ready; authored legs **KI-3** + **HWI-2** at `r41-k`). Owner: the user (DQ-RM-6). |
| **R0.8** | "Driver domains/VMM Ring 3 — ownership e ABI" | Design **ratified** Phase 23 — `R0_8_DRIVER_DOMAINS.md` normative (ownership model, `SYS_DEVICE_CLAIM` semantics, DDENV + inventory publication, GCP-6 indeterminate-revoke, singleton IRQ rule, `Authority` cap grant classes, INV-DD-1..14) + `R0_8_SURFACE_AUDIT.md` (GAP-23-1..9) + ADR-0011; external C2 verdict CONFORMANT (`REVIEW-EXTERNAL-PHASE23-C2-2026-09-17.md`); corrective F-23-01 closed-verified. Claims-free service domain **landed** Phase 28 (`vfs` an ordinary domain; `SYS_DEVICE_CLAIM` row 70 **frozen implemented** in the manifest; `DeviceBroker::may_be_assigned` the live lifecycle gate). | **CLOSED-verbatim** | None open on the row itself — the GAP-23 set was evidence records consumed by Phases 24–28; no plan's carries table holds a R0.8 open item. (The surviving in-kernel device knowledge — `virtio/transport.rs`, `pci/` enumerate, PIC — is 42.2's named-delta list, not an R0.8 carry.) |
| **R0.9** | "Caps/IPC/MM audit — invariantes/testes" | Phase-20 gate **CLOSED CONFORMANT** — verdict trail `c3a9189d` HOLD → 20.6a–g corrective → `cc2724f` CONFORMANT-WITH-FOLLOW-UPS → NF-C1-1 `1732597d` → `9c5ef7a` CONFORMANT; accepted range `707ba970..1732597d`; "All R0.9 invariants evidence-backed" (§4 cross-check). Amendment A-20-1 (`SYS_ERR_OBJECT_DESTROYED`) landed under architect review. | **CLOSED-with-named-carry** | Residual carry-overs verbatim at the close-out: **G-19-1** (IF=1 non-IRQ reclaim context — dedicated reclaim thread, ruled R-20-1, impl deferred to the `iommu-program` phase), **G-19-2b** (guest EPT/NPT shootdown evidence — hardware-gated half), **A-18-a/c + F-8** (post-IR attach/fault). Owners named verbatim. |
| **R0.10** | "SMP/concurrency hardening — stress/ack/lifecycle" | Phase-21 **CLOSED CONFORMANT** `d75a669f` — `R0_10_CONCURRENCY_CONTRACT.md` ratified (61 verified lock-order edges, 8 forbidden classes absent, five cross-CPU protocols, lifecycle state machines); adversarial cycle closed F-21-2-1 + F-21-4-1; accepted range `707fd3f4..78abe4a4`; runtime `-smp 4` marker chains landed (r01c2 green). | **CLOSED-with-named-carry** | TCG-boundary carries verbatim: **XCPU-7** (real multi-AP contention) + **L-IRQ-1** (IRQ at IF=1) — KVM-gated under the I.3B HOLD; **≤4-CPU profile** bound unchanged; **`LAST_SWITCHED_OUT`** unguarded for `cpu>=4` on the raw-APIC path (pre-existing, out of audited scope — named). Owner: the K legs. |
| **R0.11** | "Security hardening — threat tests/fuzz plan" | Phase-39 all substantive rows landed: 39.4 THE REMOVAL (`b0379add` — svm.rs 4160→**1602**, vmx.rs 4096→**1608** verified at HEAD; suite re-baselined per the delta table `r39-4-removal.cmd.txt`); 39.5 F-22 pair verdicts (`b448e2e0`); 39.6 fault campaign `5e5446c4` + TCG `a85bdbbe` + 39.6-corr `0fb6ee84` (FINDING-39-6-1/2 closed); 39.7 Navi33 relocated to `tools/navi33_candidates.py`; 39.8 dispositions (IPC-timeout hygiene discharged, `checked_add` `1b09b7e1`); **39-rev SOUND** `703f10f5`/`63e73177` + rev-corr `be0b2ed4`/`2c6b29e9`; `conformance/fuzz/` corpus in-tree. The 39.2 external-audit cycle **delivered**: `AUDIT-REPORT-PHASE39-39.2.md` merged `3638b9be` — verdict `findings-filed` (0c/2M). | **CLOSED-with-named-carry** | **F-39-2-A** (SYS_VIRTIO_DMA_MAP — no SLPT/frame retention, MAJOR) + **F-39-2-B** (STORE_CHUNK wrap panic, MAJOR) → owner: the **39.2-corr corrective lane — in flight at `2b04972b`** (never-touch sets `kernel/src/syscall/`, `kernel/src/iommu/`, `crates/virtio-blk-driver/`, `conformance/fuzz/`, `PLAN-PHASE39.md`). Plus the carried TCG leg: **zero in-tree `virtio_dma_unmap` consumers** — the unmap→reclaim TCG consumer is a named r41-corr carry. |
| **R0.12** | "ABI freeze — compat policy/review" | R0.12 **CLOSED** at the 40.5 sign-off — freeze-effective commit `31dd2a84` (`RING0_ROADMAP` :1016–1030). Re-derived this lane: `ABI-FREEZE-1.0.md` authored (74 rows frozen verbatim + §4 reserved dispositions + §8 amendment gate + §10 dispositions + §13 amendment record); `tools/check-abi-freeze.sh` **exit 0** (§1); manifest `1014` lines committed, byte-derived by `tools/freeze_manifest.py`; `.github/workflows/abi-freeze.yml` armed incl. the rev-corr `abi-gates-pins` job; 40-rev **SOUND** 0c/0M/2m/2n + rev-corr both minors discharged (`REVIEW-INTERNAL-PHASE40-2026-09-22.md`). Sign-off's outstanding items **both landed**: F-40-1-5 → `41-corr` `1b71a17d` (`VirtioDeviceEntry::clear_window_on_unmap`, manifest byte-identical); F-40-3-1/3 → the amendment-or-fix lane `wfix-1` (landed — `PLAN-PHASE40` ledger `40-wfix-1` row: `tcb_configure_rdi` sibling + `ipc_send`/`print` return the code). | **CLOSED-with-named-carry** | **A-30-1** `SYS_VCPU_SREGS` @72 + **A-37-1** `SYS_DMA_DOMAIN_SET_NOTIFY` @67 — named-not-consumed, frozen (the DQ-31-3 trigger unmet; **42.5 names the 1.x venue**); reserved rows 67–69/72/78–79 frozen-as-reserved (zero allocation inside 1.0). |
| **R0.13** | "Matriz multiplataforma — Intel/AMD regressions" (the quoted exit: *"matrix published; every cell either evidenced or named 'not run — gated on X'. No Tier 1 claim without both vendors on HW."*) | **CLOSED-with-named-carry — the architect's own verdict verbatim** at sign-off `2b04972b`; 41-rev SOUND 0c/0M/1m/3n (`REVIEW-INTERNAL-PHASE41-2026-09-22.md`, merge `b786377f`). Re-derived: `docs/ring0/R0_13_PLATFORM_MATRIX.md` PUBLISHED — 79 rows × 5 columns = **395 cells: 63 evidenced (all TCG-SVM, the one live column), 282 gated** (`not run — gated on X` verbatim, incl. the 15 `H-verified contract parity` KVM-Intel cells), **zero Tier 1 rows** (`HARDWARE_SUPPORT_POLICY` Tier rows written from the matrix only — verified); `kernel/logs/r41-k/NOTES.md` 3883 lines — the two-vendor silicon record (AMD 36 active + 6 closed-as-moot; Intel KI-1..7; HW-AMD 38-HW-1..4; HW-Intel HWI-1/2); DQ-41-3's m-38-2 verdict landed verbatim at 41.5/41.6. | **CLOSED-with-named-carry** | The four silicon columns stay gated-named — **user-owned logistics (DQ-RM-6 verbatim)**: the K-AMD box, Intel silicon (nested-VMX KVM or bare metal), the RX-7600 campaign box (P38-R6 — the owner's boot GPU untouched). |

### 3.2 The named sub-rows (the roadmap's own sub-row set)

| sub-row | exit-text claim | re-derived evidence | verdict | carry/cite |
| --- | --- | --- | --- | --- |
| R0.1A | host harness + builds | 14 deterministic tests 2026-07-11; debug/release + feature builds recorded (`RING0_ROADMAP` :89–96) | CLOSED-verbatim | — |
| R0.1B | real-module CSpace/CDT coverage | finite transaction coverage + kernel self-tests; temporary-artifact QEMU run hit IPC + CNode-dispatcher markers (:97–105) | CLOSED-verbatim | — |
| R0.1B.3 | runtime syscall-transfer gate | passed in disposable QEMU checkout: Ring-3 words, cap transfer, usercopy rejection, 7 transactional fault points, no partial wakeup (:106–118) | CLOSED-verbatim | — |
| **R0.1B.4** | SharedFrame phase | **deferred verbatim** (:229–241 — "not complete and is not an implementation phase under the current contract"; ADR-0002 provisional rule) | **carried-into-1.x** | named: future dedicated shared-memory ABI/lifecycle phase; cap type 12 frozen-reserved; venue = the 42.5-named first 1.x amendment candidate (DQ-42-4) |
| R0.1C (incl. C.1/C.2) | SMP concurrency, wakeups, migration | C.1 mailbox contract + MPMC host evidence; C.2 complete 2026-07-13 — 3 loader-created Ring-3 TCBs + migration rollback; seven `-smp 4` markers + ownership/timeout regressions (:119–163) | CLOSED-verbatim | — |
| R0.1D | TLB shootdown ACK + reclaim | complete bounded contract (:164–173); r01d runtime ACK legs; `tlb.rs` protocol anchors | CLOSED-verbatim | guest EPT/NPT half → **G-19-2b** carried K (named under R0.9's carry) |
| R0.1E | base-boot stabilization + TCB fault diagnosis | complete (:174–186): `RIP=0x7005` diagnosis; 44 isolated host tests; 3 temporary base boots; isolated R0.1D ACK | CLOSED-verbatim | — |
| R0.2A | MADT topology shadow | isolated host parser suite + `-smp 1/2/4` serial markers verified by `tools/verify-r02a-log.ps1` (:187–195) | CLOSED-verbatim | — |
| R0.2A.1 | temporal MADT/SMP reconciliation | logical online masks `0x1`/`0x3`/`0xf` proven (:196–202) | CLOSED-verbatim | — |
| **R0.2B** | MADT-driven SMP bootstrap phase | **planned, not implemented** (:203–217 — ADR-0003 + `R0_2B_SMP_BOOTSTRAP_PLAN.md` bounded profile: ≤4 logical CPUs, type-0 APs `apic_id <= 255`) | **carried-into-1.x** | named: realization = the I-path set + the I.3B multi-AP gate (owner: the K legs, DQ-RM-6) |
| R0.2B-T | host models and tests | complete (:218–228): pure `smp_bootstrap_model` + 23 deterministic `r02b_*` tests | CLOSED-verbatim | — |
| R0.2B-I.1 | frozen logical-topology integration | CLOSED in the modern MADT/SMP path (:243–252) | CLOSED-verbatim | I.1 exact historical profile validation-only under I.LD.2 (named) |
| R0.2B-I.2 | serial bootstrap slot | CLOSED in the modern serial bootstrap path (:253–261) | CLOSED-verbatim | I.2 exact historical profile validation-only under I.LD.2 (named) |
| R0.2B-I.3A | pre-IF architectural deadlines | CLOSED via I.3A-F on this backend (:262–277); CPUID-only profile **BLOCKED-EXTERNAL** on Hyper-V (named — backend capability gap, evidence `R0_2B_I3A_KVM_EXTERNAL_VALIDATION.md`) | CLOSED-verbatim | — |
| R0.2B-I.3A-F.0 | HPET prerequisite | contract `R0_2B_I3AF0_HPET_PREREQUISITE_CONTRACT.md` (:278–285) | CLOSED-verbatim | — |
| R0.2B-I.3A-F.0W | ACPI PM timer watchdog | contract `R0_2B_I3AF0W_PM_TIMER_WATCHDOG_CONTRACT.md` (:286–293) | CLOSED-verbatim | — |
| R0.2B-I.3A-F.0E | HPET temporary enable | contract `R0_2B_I3AF0E_HPET_TEMPORARY_ENABLE_CONTRACT.md` (:294–299) | CLOSED-verbatim | — |
| R0.2B-I.3A-F | HPET calibration of invariant TSC | **CLOSED** (:300–307): accepted close-out — host 167/167, synthetic verifier 14/14, 3× KVM Success `-smp 1/2/4`, fault set + R0.1C.2/D/E regressions | CLOSED-verbatim | — |
| R0.2B-I.LD | legacy bootstrap deadline disposition | ARCHITECTURE CLOSED; no runtime implementation (:309–318 — Decision C, `R0_2B_ILD_LEGACY_RUNTIME_POLICY_HANDOFF.md`) | CLOSED-verbatim | — |
| R0.2B-I.LC | A.1 selected-target cardinality corrective | CLOSED (:319–335 — implementation + cardinality both CLOSED; A.1 exact `smp=4` runtime = VALIDATION-ENVIRONMENT-LIMITATION under I.LD.2, named) | CLOSED-verbatim | — |
| R0.2B-I.3A-R | post-INIT deadline reliability corrective | superseded by R2 (:337–345 — R2 implements the linearizable form) | CLOSED-verbatim | superseded — R2's formal close-out 2026-09-07 cited |
| R0.2B-I.3A-R2 | linearizable post-INIT admission | CLOSED — formal close-out review 2026-09-07, PLAN-PHASE11 11.5 (:346–363; `EpochStateWord` CAS authority) | CLOSED-verbatim | — |
| **R0.2B-I.3B** | multi-AP production matrix | **HOLD — R2 baseline, 2026-09-05** (:382–400): entry-gate re-review keeps HOLD — fresh multi-AP KVM runtime evidence host-gated; TCG fail-safe falls back BSP-only on `MissingInvariantTsc` | **carried-into-1.x** | named: re-attempts authored **I.3B-AMD + KI-7** (`r41-k` — "the HOLD remains HOLD until the evidence lands, never promoted by the re-attempt's existence"); TCG `-smp` bound `MissingInvariantTsc` verbatim |

### 3.3 Verdict distribution

- **CLOSED-verbatim:** 1 milestone (R0.8) + 18 sub-rows.
- **CLOSED-with-named-carry:** 9 milestones (R0.1, R0.2, R0.5, R0.6, R0.9,
  R0.10, R0.11, R0.12, R0.13).
- **carried-into-1.x:** 3 milestones (R0.3, R0.4, R0.7) + 3 sub-rows
  (R0.1B.4, R0.2B, R0.2B-I.3B).
- **R0.14** — this phase: out of the audit's subject set (DQ-42-1(a) walks
  R0.1..R0.13); the row's own closure is 42-rev's, never a lane claim.

## 4. The invariants cross-check (KERNEL_INVARIANTS row-by-row)

Every invariant cross-checked against its asserting pin series — the named
pins all exist in the `r01a-host` suite (green at HEAD, §1) or the TCG
legs; each lacuna quoted verbatim.

| invariant | claim (verbatim) | asserting pins / evidence anchors | audit state |
| --- | --- | --- | --- |
| **CAP-001** | Rights never increase by derivation | `r19_rights_a1`, `cap_rights_*`, `cspace_authorization_failures_and_rights_reduction_use_real_operations`, `cspace_move_checks_destination_before_removing_source`, `mint_rejects_inverted_ioport_subrange`, `mint_without_grant_is_rejected`, runtime `cspace_dispatch_self_test`; anchors `capability.rs:318`/`449` (F-42rev-1 re-aimed) | **discharged-with-evidence** (software model; 19.7/A-19-4 + REV-01). Lacuna verbatim: the completeness sweep — every creation site through `created_cap_rights` (the 20.5 item). |
| **CAP-002** | Revoke invalidates descendants + slots | `cdt_revoke_*`, `r19_identity_a2`, `r19_reclaim_a1/a2/a3/b1`, `r19_b4`; anchors `cdt.rs:163`/`:232`, `space.rs:6517`/`8184`/`9188`/`8057` (F-42rev-1 re-aimed); REV-06 generation-authoritative | **discharged-with-evidence**. Lacuna verbatim: reclaim of hardware-bodied objects (DmaDomain quiesce: DTE re-point / IOTLB flush / bounded poll) DEFERRED — **G-19-1**, ruled R-20-1. |
| **CAP-003** | Stale handle never resolves authority | `r19_identity_a1..a4` + CAP-003-A..F (ADR-0001); `ObjectHandle`(id,generation) all use-sides; `cap_usable` `:1474` (F-42rev-1 re-aimed); resolvers revalidate under the `CAP_SPACE` hold | **discharged-with-evidence**. Lacuna verbatim: migration-completeness sweep for bare-id resolvers (the 20.5 item; none known outside the model). |
| **IPC-001** | Endpoint requires authorized capability | `ipc_endpoint_*`, `ipc_cap_deposit_*`, CAP-003-B/D snapshot tests; bringup self-tests; runtime R0.1B.3 | **model-tested — never adversarially audited** (lacuna verbatim; the 20.5 scope). CALL/REPLY_RECV word asymmetry closed ratified as final contract — ADR-0010. |
| **IPC-002** | Sender/receiver never inconsistent | `ipc_rendezvous_interleavings_*`, `ipc_and_notification_cleanup_*`; R0.1B.3 single-CPU runtime; R0.1C mailbox host | **lacuna SMP/timeout verbatim** — live SMP races never executed; wakeup-ownership/timeout paths the 20.5 scope; PI compile+review only. |
| **IPC-003** | Cap transfer validates rights/size | deposit tests (zero/1/3 caps, per-position failures, sparse destinations, 3-cap commit) + R0.1B.3 fault matrix | **fuzzing never done** (lacuna verbatim — 39.3's corpus landed post-record; the campaign's own surface covered, the deposit paths' adversarial fuzz remains the named gap). |
| **SCHED-001** | Thread runs on one CPU | `scheduler_model_*`, `scheduler_placement_*` (29 host); R0.1C.2 `-smp 4` fixture (3 TCBs) | **never adversarially audited** (lacuna verbatim); fixture-bounded proof. |
| **SCHED-002** | Thread never on two run queues | `scheduler_placement_state_machine_*` | same bound verbatim — live migration/wakeup races blocked on SMP integration. |
| **MM-001** | User never maps kernel; W^X | build-level + review (`elf.rs:54–84`, `create_new_vspace:931`, `decode_frame_page_flags`) (F-42rev-1 re-aimed) | **negative tests absent** (lacuna verbatim — malicious-ELF coverage the 20.5 non-DMA MM item). |
| **MM-002** | Mapping revoke needs every online CPU's ACK before reclaim | `tlb_target_selection_*` + `tlb_protocol` model; r01d runtime (two-CPU ACK, stale eliminated, no-reclaim on timeout); 20.6d's `shootdown_pending` + `retry_vspace_shootdown` | **bounded 4-CPU** (`MAX_ONLINE_TLB_CPUS`=4 verbatim); hotplug + page-table-frame reclaim deferred; guest half = **G-19-2b** hardware-gated. |
| **VIRT-001** | VMCS/VMCB belongs to its vCPU | per-vCPU state in `vmx.rs`/`svm.rs`; `VcpuRunState` latch + `active_vcpu` (§9.4); `VcpuInFlight` reclaim pins; R-19-3 pins | **model-only — K-carried** (verbatim): run paths host-gated; the host-gated opens carry. |
| **VIRT-002** | Unknown exit terminates safe | VMX/SVM handlers + guest_control policy — partial | **hardware bound** (verbatim): the exit surface exercised in model/fixture only. |
| **DMA-001** | DMA requires a valid domain | `r06_iommu_b1` 19/19 (map/unmap, exact-range, revoked-domain); `dma_domain_map`/`unmap` `space.rs:3968/:4090` (F-42rev-1 re-aimed); dispatch `:4439+` arg-order pinned (F-6) | **partial — software model** (verbatim): no backend IOMMU programmed (`iommu-program` gated; A-18-a/c no production writer); "DMA requires domain" vs a live DTE never proven on hardware. |
| **DMA-002** | Ownership precedes passthrough | broker token machinery (`issue_dma_attachment`, `attachment_epoch`, `broker_token`, generation-scoped detach) implemented+tested 19.17; `r06_iommu_b1` broker surface | **mechanism exercised (34.3 `attach=Ok`) / system property K-carried** (verbatim): `issue_dma_attachment` has no call site, `attached_devices` no writer — design-gated until `iommu-program`/post-IR attach. |

## 5. The consolidated carry table — every named carry, owner, disposition

Every named carry across `PLAN-PHASE{19..42}` — grep `carry`/`carried`/
`Re-dispositioned` reconciled — lands here with owner + status verbatim at
`2b04972b`. Dispositions: **open** (live work ahead), **in flight** (a lane
owns it now), **named bound** (honest limit, no work scheduled), or
**record-only** (discharged — kept for the audit trail).

| carry | origin | owner (verbatim) | disposition at `2b04972b` |
| --- | --- | --- | --- |
| **F-40-1-5** `entry.window` residual (`SYS_VIRTIO_DMA_UNMAP` never cleared `virtio/handoff.rs:362`'s `get_or_insert` record) | 40.1 census (M) / freeze §10 | `41-corr` (the P42-R4(b) resolved owner — named at `0131c321`) | **record-only — landed** `1b71a17d` (`clear_window_on_unmap`, exact-match retirement on UNMAP success; manifest byte-identical; §8-gated post-freeze fix) |
| **m-38-2** DDENV corroborate-vs-mint precondition divergence | 38-rev | **"41-corr or a 42.x row"** (DQ-41-3 (a) verbatim at PLAN-PHASE41 :358 — 41-corr's subject was F-40-1-5; the re-offer's live target is a 42.x row) | **open** — honestly open at "a 42.x row"; mint side `cap/space.rs` ~:2909, corroborate side `shared/src/ddenv.rs:351–355` + `inventory.rs:267–271` — a frozen-wire amendment-class question |
| **`vbridge` daemon source absent** (`VBRIDGE_ELF` staging unbound; VB1 wire frozen v1 — `VBRIDGE-CONTRACT.md` + `shared/src/vbridge_contract.rs`) | Phase 31+ | the first K-capable phase (its legs all LDD/K by construction) | **open** — carried verbatim; park location named; lands in 42.4's gated list |
| **The K-leg inventory** (`kernel/logs/r41-k/NOTES.md`) | R0.13 / 39.8 re-points | the silicon columns (P41-R1 park doctrine) | **landed at HEAD** — 3883-line two-vendor record: AMD 36 active + 6 closed-as-moot, Intel KI-1..7, HW-AMD 38-HW-1..4, HW-Intel HWI-1/2 — every leg `not run — gated on X` verbatim |
| **IPC-timeout hygiene** (`IPC_TIMEOUT_ARMED` attributed lines; `IPC_ARMED_DOORS` dedup) | Phase 39 | 39.8 | **record-only — discharged** at `kernel/logs/r39-8/` (TCG-proven, one attributed line per door) |
| **G-19-1** (IF=1 non-IRQ reclaim context — dedicated reclaim thread) | Phase-19 external review | the `iommu-program` phase (R-20-1 ruled) | **open** — deferred verbatim; the boundary's gated list names it |
| **G-19-2b** (guest EPT/NPT shootdown evidence) | Phase-19 | the K legs | **open** — carried K verbatim |
| **A-18-a/c + F-8** (bound to real post-IR attach/fault paths — no stubs) | R0.6 contract | the `iommu-program` phase / post-IR legs | **open** — carried K verbatim |
| **s5.1-ir** (IR gate) / **36-K2** (MSI on silicon) / **F-15 set** (AMD-Vi gap: F-15-2 per-device DTE + F-15-12 real hardware test) / **XCPU-7 + L-IRQ-1** / **`LAST_SWITCHED_OUT` cpu≥4 raw-APIC** / **≤4-CPU profile** | phases 5/15/21/36 | the K/HW legs (DQ-RM-6 user-owned provisioning) | **open** — carried K/HW verbatim; gated list + park locations named |
| **37-HW / 38-HW campaigns** (the RX-7600 HW set 38-HW-1..4 + 37-HW-3) | Phase 37/38 | the user (DQ-RM-6; P38-R6 — the owner's boot GPU untouched) | **open** — parked run-ready verbatim (`r37-hw`/`r38-hw` NOTES; promoted into `r41-k` HW-AMD) |
| **Reserved rows 67–69/72/78–79 + cap type 12 SharedFrame** | ABI freeze / DQ-37-2(a) | frozen-as-reserved (zero allocation inside 1.0); **42.5 names the 1.x venue** — SharedFrame = the first 1.x amendment candidate (DQ-42-4) | **named bound** |
| **The 39.2 external-audit cycle** | Phase 39 | the architect (cycle commissioned) | **record-only — cycle delivered** `findings-filed` (0c/2M, `AUDIT-REPORT-PHASE39-39.2.md` merged `3638b9be`); the record moved from "cycle pending" to "cycle delivered" — its findings are the next row |
| **F-39-2-A** (SYS_VIRTIO_DMA_MAP — no SLPT/frame retention, MAJOR) + **F-39-2-B** (STORE_CHUNK wrap panic, MAJOR) | `AUDIT-REPORT-PHASE39-39.2.md` | **the 39.2-corr corrective lane** | **in flight at `2b04972b`** — never-touch sets recorded verbatim: `kernel/src/syscall/`, `kernel/src/iommu/`, `crates/virtio-blk-driver/` (the lane message's `kernel/virtio-blk-driver/` path is absent at HEAD — the driver lives at `crates/virtio-blk-driver`; recorded verbatim, never pre-staged), `conformance/fuzz/`, `PLAN-PHASE39.md` |
| **F-40-3-1/3** (`tcb_configure` R9 `initial_rdi` inexpressible — `init`'s private arm; `ipc_send` `()` swallowing row-1 codes) | 40.3 | the amendment-or-fix lane | **record-only — landed** at `wfix-1` (`PLAN-PHASE40` ledger `40-wfix-1` row: `tcb_configure_rdi` sibling riding `syscall7`; `ipc_send`/`print` return the code; zero ABI surface, contract-internal per P40-R1) |
| **F-40-3-2/4/5/6 + the 40.4 gate-boundary flag** | 40.3/40.4 | record-only by design (DQ-40-4(a)) | **record-only** — F-40-3-4 folded into the wfix-1 `print` fix |
| **TCG `-smp` bound** (`MissingInvariantTsc`; multi-AP unreachable on TCG) | R0.2B-I.3B | the K legs — I.3B's owner is 41.4's authored re-attempt (I.3B-AMD + KI-7) | **open** — carried K; the HOLD stands verbatim |
| **G8 bounds** (SmolLM2 ~91.9 MB staging `timeout_s=3600` mid-stage — host-TCG-throughput; EVIDENCE_PASS-RESET posture) | Track G | Track G (the host property, not a product defect) | **named bound** — recorded verbatim; the boundary's experimental list names both |
| **`MAX_CDT_NODES=2048`** (G8 lifted via 2 MiB frames without raising it) | Track G | record-only | **record-only** — stands as-is |
| **Track-G REVISE owners** (G-rev 4M/8m/9n; m-G2-1/2 + n-set) | Track G | **the G-corr-3 lane** (the REVISE chain's live corrective — G-rev-3 verdict REVISE 0c/1M/5m/4n at `REVIEW-INTERNAL-TRACKG3-2026-09-22.md`; M-G3-1 transcript-file starvation TMPFS_MAX_FILES=8; **m-G3-5** the ASCR-forgery consequence) | **in flight at `2b04972b`** — the ASCR-forgery consequence rides the live lane; never-touch sets `assistant/`, `userland_rt/`, `conformance/assist/`, `shell/`, `user/ask` |
| **Track-U residual set** (write-path/tmpfs posture per R-U-4; registry withdrawal/lease sweep per R-U-7; in-init scaffolding residual) | Track U | Track U continuation | **open** — carried verbatim; the direction note names the continuation, never commits it |
| **In-flight lanes at plan time** (G11 / 41.4 / wfix-1 / 41.5 / 41.6 / 41-rev) | — | their lanes | **landed except the G-corr lineage**: 41.4 `r41-k` authored; 41.5 matrix published; 41.6 landed; 41-rev SOUND merged `b786377f`; wfix-1 landed; G11's live continuation = **G-corr-3 in flight**; Phase-42's own parallel lanes **42.3 (`tools/release.sh`)** in flight — absent at HEAD, recorded verbatim |
| **m-40rev-1/2, n-40rev-1/2** | 40-rev | 40-rev-corr / directional owners | **record-only** — m-40rev-1/2 discharged (watch-set extension + `abi-gates-pins` CI job, ADR-0012); n-40rev-1 = the F-40-1-5 row (landed); n-40rev-2 discharged |
| **OwningRoot/DQ-27-8/F-13/28.6/F-30-05-3/N9/31.2/31.3/n-31-6 + forced-exit/I.3B/25.12/24.7 + n-32/n-34/claim-window sets** | prior sweeps | each carry's own park location (42.6 re-dispositions verbatim) | **open — carried verbatim** (the pin asserts the audit's carried set ⊆ 42.4's gated list) |
| **F-22-12** (syscall-exit-window gs-relative access invariant) | Phase 39 | host-structural (39.5 pinned) | **record-only — closed host-structural** |
| **39.3 fuzz corpus** | Phase 39 | the corpus | **record-only** — `conformance/fuzz/` in-tree; the release's CI row records harness presence, never a green claim beyond its last run |
| **Dead-tool dispositions** (`validate_phase5_guest_control.*` retired; `run-qemu-linux-kvm.sh`/`run-qemu.ps1` re-pointed) | 39.4 | record | **record-only — discharged** |
| **LDD-bridge oracle** | Track G/LDD | the K legs | **open** — K-parked verbatim, gated list |
| **A-30-1 `SYS_VCPU_SREGS` @72 / A-37-1 `SYS_DMA_DOMAIN_SET_NOTIFY` @67** | freeze | named-not-consumed, frozen (DQ-31-3 trigger unmet); **42.5 names the venue** | **named bound** |
| **TCG unmap→reclaim consumer** (zero in-tree `virtio_dma_unmap` callers post-39.4) | r41_corr TCG leg | a named carry of the freeze's consumer surface — the TCG leg rides the first in-tree consumer | **open** — named carry verbatim |
| **PI default-profile enablement** | Phase 11 | the architect (host-gated multi-AP evidence) | **open — DEFERRED verbatim** (roadmap :81–83) |
| **I.3B HOLD** (multi-AP matrix) + **R0.2B bounded profile** | roadmap | the K legs (I.3B-AMD + KI-7 authored; DQ-RM-6) | **open** — carried into 1.x per §3.1/3.2 |

**Consolidated count:** 31 carry rows — 14 open (each owner-named), 3
in-flight (39.2-corr's two findings, G-corr-3, the lane-state record that
carries 42.3), 3 named bounds, 11 record-only/discharged-or-landed (the
K-leg inventory landed into `r41-k`).

## 6. In-flight rows at branch state `2b04972b`

Recorded verbatim, never pre-staged, never "done":

- **39.2-corr** — the corrective lane for `F-39-2-A` + `F-39-2-B` (both
  MAJOR, `AUDIT-REPORT-PHASE39-39.2.md` §verdicts). In flight; the lane's
  never-touch set verbatim: `kernel/src/syscall/`, `kernel/src/iommu/`,
  `kernel/virtio-blk-driver/` (**absent at HEAD** — the actual driver path
  is `crates/virtio-blk-driver`, recorded verbatim at branch state),
  `conformance/fuzz/`, `PLAN-PHASE39.md`.
- **G-corr-3** — the Track-G corrective lane carrying the G-rev-3 REVISE
  set (m-G3-5 the ASCR-forgery consequence; M-G3-1 transcript starvation).
  In flight; never-touch: `assistant/`, `userland_rt/`,
  `conformance/assist/`, `shell/`, `user/ask`.
- **42.3** — `tools/release.sh` absent at `2b04972b` (the lane builds it);
  recorded as absent, never pre-staged.
- **m-38-2** — honestly open at "a 42.x row" (DQ-41-3 (a) verbatim); not a
  lane — the carry's owner phrase is the recorded one.
- **The silicon legs** — all K/HW legs parked run-ready in `r41-k`;
  user-owned provisioning per DQ-RM-6 (a logistics state, never an
  in-flight lane).

## 7. Audit findings for the architect

The audit's own finding disposition (PLAN-PHASE42 42.1): anything the
audit surfaces that is not a claimed-closed row lands here with a named
owner — the audit never fixes, it records.

| finding | class | substance | owner |
| --- | --- | --- | --- |
| **A-42-1-1** | minor — evidence reliability | `r21_2::tests::xcpu_4_orphan_epoch_cas_never_loses_a_setter` is timing-flaky on this box (failure: "at least one drain ran post-marking" — the background drainer clears the pending bit between `stop.store` and its exit, leaving `n=0`; one flake poisons the shared `TEST_LOCK` → `PoisonError` cascade failing 75 unrelated tests). Phase-21 vintage; the code under test is byte-identical to 41-rev's green run — a test-harness race, not a kernel regression. The phase's "0 failures" gate rides this suite: the finding names the flake so a failing run is never misread as a regression. | the architect — disposition at 42.6 (absorb as minor, or name a corrective for the pin's drain-post-marking bound) |
| **A-42-1-2** | minor — doc fidelity | `HYPERVISOR_STATE.md`'s body parity matrix (:38–52) still reads pre-removal postures — e.g. "Per-CPU, VM e vCPU objects: Missing/Scaffold" predates the landed R0.5 object model (`vm.rs`, CapTypes 14–16), and "Linux boot: Historical evidence only" describes the 39.4-removed launch machinery. The doc's own convention carries current posture in the appended phase tails (Phase-39/41 tails verbatim), but the body's rows could mislead a reader who skips the tails — 42.4's boundary statement must read the tails, not the body matrix. | the architect — disposition at 42.6 (a doc-status tail or the 42.2 statement's own caveat) |

**No unnamed deferrals found.** Every row needing a carry named one; every
carry has an owner. **No row's evidence failed to re-derive** (the suite
flake above is a reliability finding about the harness, not a failed
claim — the floor count re-derived clean on re-run).

## 8. Provenance — the pre-R0.1 record (cited, never re-audited)

Per DQ-42-1(a): the Phase-19 external adversarial review's accepted range
`8713271d..427c7405` (final verdict CONFORMANT `a7351c6`), the Phase-20
R0.9 gate CONFORMANT (`9c5ef7a`, accepted `707ba970..1732597d`), the
Phase-21 R0.10 gate CONFORMANT (`d75a669f`, accepted `707fd3f4..78abe4a4`),
and the Phase-22 Track-E gate CONFORMANT (`REVIEW-EXTERNAL-PHASE22-C1-
2026-09-16.md`, accepted `ab9f3f11..722b46f1`) are the provenance the
R0.x rows already consumed — cited here, never re-opened.

## 9. The lane's own pins

`kernel/tests/r01a-host/src/r42_1.rs` — structural pins over this document:
every R0.x milestone row audited (name-diff roadmap rows vs audit rows =
empty), the trichotomy respected (every verdict ∈ the three values), every
CLOSED-verbatim row's evidence chain non-empty, the consolidated carry
table complete (the named needles all present), the in-flight rows recorded
at branch state, the invariants cross-check complete (14 rows), the sidecar
fields present, the ledger row at END.

---

*Sidecar: `kernel/logs/solo-integration/r42-1-gate.cmd.txt`. Suite at
lane HEAD: **2858/0/19 + 19 doctests**; `tools/check-abi-freeze.sh` exit 0;
both cargo checks clean.*
