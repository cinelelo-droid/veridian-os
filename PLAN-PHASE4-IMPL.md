# PLAN-PHASE4-IMPL.md — User-space sandboxing (Ring 3 migration)

Planner: ultrathink · Base: `PHASE3_CLOSURE_HEAD` `00bc98ddf8519fb8398db988ea123a80ecf2e6a0`
Branch: `phase4-user-space-sandboxing` · Worktree: `veridian-os-phase4-wt`

## 0. Baseline (Step 0 — evidence in `kernel/logs/phase4/BASELINE-PHASE4.md`)

| Item | Value | Verified |
|---|---|---|
| PHASE3_CLOSURE_HEAD | `00bc98ddf8519fb8398db988ea123a80ecf2e6a0` | ✅ `rev-parse` |
| Seals | `4d69764b…` / `552c5e7d…` | ✅ resolve identical |
| Frozen WIP | `frozen/phase4-inflight` `0956f722…` | ✅ (NOT design input — `MERGE-MAP-PHASE4.md` §0) |
| Porcelain | 0 | ✅ |
| Toolchain | rustc `1.99.0-nightly (11177f223 2026-08-02)` | ✅ |
| QEMU | `10.2.1` | ✅ |
| VirtIO Core sandbox | `veridian-virtio-core-sandbox` `11b09fe3` (main, porcelain 0) | ✅ |

## 1. Decision record (G3 transport — architect/ruling folded in)

**G3 device source: Option 1 — QEMU VirtIO over PCI (virtio-blk-pci preferred).**

1. PCI-virtio transport is a **NEW thin module**; descriptor parsing + queue lifecycle come
   from the sealed VirtIO Core sandbox (transport-neutral) — adapt, do not rewrite.
2. **Device proof scope (bounded):** enumeration → Broker provisioning → capability handoff
   to ring-3 → config-space setup → queue programming → **SINGLE DMA round-trip** (one
   virtio-blk read or serial write) → clean shutdown. No full block stack, no filesystem,
   no MSI-X (INTx/polling only). **MSIX-DEFER-1** recorded as hardening follow-up.
3. **IOMMU end-to-end:** boot config includes `intel-iommu=on`; the ring-3 driver's DMA goes
   through a broker-authorized `DmaDomain`; evidence must show translation actually enforced
   (IOVA ≠ HPA observable, or a deterministic IOMMU fault when the mapping is absent/revoked).
4. **Negative tests:** a ring-3 driver without authority cannot program queues or map IOVA
   (rejected); revocation propagation observable (IOVA unmap + IOMMU flush) **before** the
   capability is reported revoked.

**C-11 (PCI MMIO gated surface, due at transport commit + G6):**
1. All PCI config-space MMIO lives in the new transport module behind a declared gated
   exception surface `pci-program` (same discipline as `iommu-program`):
   `#![forbid(unsafe_code)]` elsewhere, zero ungated MMIO.
2. Extend the C-10.1 cfg-split audit to cover `pci-program` symbols absent from the
   default binary.
3. Default-profile identity: boots without virtio/pci-program produce markers identical to
   Phase 3 closure (additive Phase 4 markers only — standing pre-ruling).

**Boot config separation:**
- `WS4-CANON-1` matrix stays **unchanged** (no virtio device added) for regression
  comparability.
- G3 runs use a documented extended config **`PHASE4-G3-CANON`**
  (q35 + `intel-iommu=on` + virtio device) with its own env string + verifier expectations.

## 2. Architecture summary (what exists vs what's new)

**Already present (Phase 3 closure, reused as substrate):** capability system (`cap/`),
syscall ABI (`syscall/`), sysret trampoline + user GDT segments (`arch/x86_64/{syscall,gdt}.rs`),
ELF loader + `spawn_user_process` (`loader/`), user-thread creation (`sched/`), PCI ECAM
(`pci/`), broker + `DmaDomainAuthority` (`platform/broker/authority.rs`), Intel VT-d + AMD-Vi
with the real authority gate (`iommu/`, complete — no IOMMU hardware changes this phase).

**New this phase:** (1) VirtIO Core port (`virtio/`); (2) gated PCI-virtio transport;
(3) broker→CSpace capability handoff; (4) synthetic ring-3 driver + launch; (5) invariant
proofs + fuzz + validators.

## 3. Steps (one commit per step; stop-on-red; no rerun shopping)

### S0 — Baseline + merge map + plan (this commit)
Evidence pack, merge map + frozen declaration, this plan. No code.

**Gates:** branch == base `00bc98d`; porcelain 0 after commit.

### S1 — VirtIO Core port (Obj 1)
Port `virtio-core` → `virtio/core/`, `virtio-queue` → `virtio/queue/` (split **and** packed;
the packed ring is allocation-free and `forbid(unsafe_code)`, so the full crate ports with
zero exclusions), `virtio-device-model` → `virtio/device/` per `MERGE-MAP-PHASE4.md` §1;
mount the 569 sandbox tests into `r01a-host` test-only.

**C-12 (S1 test accounting):** the 569 mounted tests are accounted as mounted-and-passing
vs excluded, with per-test/per-group justification (reason + risk) for every exclusion.
No silent drops; exclusions without justification ⇒ step FAIL. Accounting table committed;
host invocation is the sealed C-3 form (neutral CWD); `598 + mounted N` reconciles exactly.

**C-13 (authority-parametric core):** ported core/queue/device-model remain
transport-neutral + authority-parametric (accept a domain/authority handle; never perform
concrete DMA or physical-address programming). Concrete DMA binding (IOVA alloc, IOMMU map,
BAR/config MMIO) lives only in the C-11 gated layers (S2 transport + S3 handoff).
`forbid(unsafe_code)` holds across `kernel/src/virtio/` core modules; forbidden-token scan
(no ungated MMIO/unsafe) at the S1 gate.

**Gates:**
- Builds: `default`, `iommu-program`, `iommu-program-confirm` rc=0 (virtio gated so default
  binary stays Phase-3-identical).
- `cargo fmt --all` clean.
- Host suite ≥ 598 + mounted N (C-3: neutral CWD); C-12 table reconciles exactly.
- C-13: zero `unsafe` / zero MMIO in `kernel/src/virtio/`; forbidden-token scan clean.
- Cargo.lock unchanged (core is dependency-free).

### S2 — PCI-virtio transport, gated `pci-program` (Obj 3 + C-11)
New transport module: ECAM enumeration of a virtio-blk device, BAR mapping, common-config
(status/features/queue num/queue desc/avail/used addresses/queue-ready), notify, ISR, INTx.
All MMIO behind `pci-program`; extend cfg-split audit. Host golden/negative tests
(config-space model, bit-exact; no hardware required). Record **MSIX-DEFER-1**.

**Gates:** builds `default` + `pci-program` (+ iommu profiles) rc=0; fmt clean; host suite
grows; C-11 audit PASS (default binary has no `pci-program` symbols; zero ungated MMIO).

### S3 — Broker → CSpace capability handoff (Obj 2/5)
Add `CapType::VirtioDevice` + kernel virtio-device table; broker mints a device capability
bound to its `DmaDomainAuthority`; new syscall(s) re-check authority at the boundary.

**Gates:** host tests — unauthorized mint **REJECTED**; broker-authorized-only binding;
builds + fmt + host suite. Proof statement: kernel cannot grant a capability the broker
did not authorize.

### S4 — Synthetic ring-3 driver + launch (G3)
New user-space ELF crate (synthetic virtio-blk driver: bind → config setup → queue program
→ one DMA round-trip → clean shutdown), loaded via `spawn_user_process`, entered via sysret.
Boot **`PHASE4-G3-CANON`** (q35 + `intel-iommu=on` + `virtio-blk-pci`).

**Gates (G3):** deterministic log + SHA-256; IOMMU translation-enforced evidence
(IOVA ≠ HPA or deterministic fault); zero `#PF`; exit-124 idle terminal.

### S5 — Capability invariants (Obj 5 / G5)
Revocation propagation (queue teardown + IOVA unmap + IOMMU flush) **before** capability
observable as absent; no Ring-3→kernel CSpace escalation (compile-time + runtime proof);
unauthorized ring-3 queue/IOVA programming rejected.

**Gates:** host security tests + boot evidence (revocation sequence observable in log).

### S6 — VirtIO fuzz harness port + run (G4)
Re-target the sandbox deterministic-replay harnesses (`vio6_replay`, `vio8_replay` +
corpus) to `kernel/tests/phase4-fuzz`; run ≥ 1M runs or 300 s per harness, 0 crashes.

### S7 — Validators (G6)
`tools/validate_phase4.sh` + `tools/validate_phase4.ps1`. **Both MUST execute natively**
(bash + native PowerShell 5.1), byte-identical verdicts, 0 tolerance on missing execution
(structural-only verification is forbidden this phase).

### S8 — Closure (G1/G2/G7)
- Host suite ≥ 598 + new, from neutral CWD (C-3 invocation).
- **23/23 `WS4-CANON-1`** regression matrix (modern profile, unchanged).
- C-11 default-profile identity boot (Phase 3 markers identical + additive Phase 4 markers).
- `MANIFEST-PHASE4.md`, `LEDGER-PHASE4.md` (incl. **MSIX-DEFER-1**), reviewer ultrathink →
  `REVIEW-PHASE4-IMPL.md` → `.claude/APPROVED`; architect gate `PHASE4_VERIFIED`.

## 4. Validation-gate mapping

| Gate | Satisfied by |
|---|---|
| G1 | S1–S5 host tests; S8 full suite from neutral CWD |
| G2 | S8 23/23 matrix |
| G3 | S4 boot (`PHASE4-G3-CANON`) |
| G4 | S6 fuzz |
| G5 | S3 + S5 |
| G6 | S7 (native bash + native PS 5.1) |
| G7 | S8 manifest + ledger + review + APPROVED + architect |

## 5. Constraints checklist (closure must confirm)

- `#![no_std]` in kernel core paths (user-space crate is separate; handoff surface sealed).
- Zero heap in kernel ring-transition paths.
- All new MMIO inside `iommu-program`/`pci-program`-gated surface (Phase 3 + C-11).
- `AP_ONLINE_TIMEOUT`, seals, frozen branch immutable.
- VirtIO Core fuzz harnesses preserved + re-targeted.
- No IOMMU hardware changes.

## 6. Key risks + mitigations

1. **Ring-3 launch path assumed-complete** → S1 pre-gate: read-only audit of
   `loader::spawn_user_process` + `sched::create_user_thread` + `syscall`/`gdt`; any gap is a
   documented S1 finding, not a silent assumption.
2. **`pci`/`iommu-program` feature interaction with `pci-program`** → resolved at S2 against
   the existing `kernel/Cargo.toml` feature graph; `pci-program` gating must not widen the
   default binary.
3. **virtio-blk protocol creep** → bounded to one read round-trip (ruling §2); anything more
   is a stop-and-report deviation, never a silent expansion.
4. **QEMU `virtio-blk-pci` determinism** → INTx/polling only (no MSI-X); deterministic log +
   SHA-256 per G3; no silent TCG fallback.
