# External Contract Review — Phase 23 Driver-Domain Delivery Contract (C1)

**Reviewer:** GLM-5.3 (external, read-only)  
**Date:** 2026-09-17  
**Repository:** `veridian-os`  
**Branch:** `hoplite/parion-f1e092d0`  
**Reviewed HEAD:** `e0658098` (Phase 23.3 amendments; brief commit `402d149d`)  
**Scope:** Phase 23 R0.8 work (`docs/ring0/R0_8_SURFACE_AUDIT.md`, `docs/ring0/R0_8_DRIVER_DOMAINS.md`, `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` amendments, `docs/ring0/decisions/ADR-0011-device-claim-and-authority.md`)  
**Binding context:** `PLAN-PHASE23.md` (rulings R-23-1..4 + ratified DQ table), `docs/ring0/ABI_POLICY.md`

---

## Verdict

**HOLD — CORRECTIVE CYCLE**

The Phase 23 R0.8 contract foundation is exceptionally strong, rigorously reasoned, and faithful to nearly all architect rulings and sandbox provenance obligations. In particular, the capability derivation tree (CDT) single-anchor revocation mechanism was independently re-derived from `kernel/src/cap/cdt.rs` and `kernel/src/cap/space.rs` and confirmed fully expressible with existing kernel machinery.

However, contract ratification must be held for a brief, surgical corrective cycle to address **one gating security finding (F-23-01)** in the delegation gate and three minor consistency/encoding defects (F-23-02, F-23-03, F-23-04):

1. **F-23-01 (MEDIUM — GATING FOR RATIFICATION): Delegation gate omits IPC capability transfer (`SYS_SEND` / `SYS_CALL` / `SYS_REPLY_RECV`).**  
   The engagement brief explicitly instructed: *"The contract claims SEND cap transfer inherits the same gate — verify the claim is explicit."* Independent re-derivation from `kernel/src/cap/space.rs:3580` (`deposit_ipc_caps_transactional`) reveals that IPC capability transfer creates and deposits derived capabilities directly into the receiver's root CNode across CSpaces. While `R0_8_DRIVER_DOMAINS.md` §1.4 and `R0_E1_RING3_ABI_CONTRACT.md` rows 7, 21, and 22 explicitly gate `CNODE_COPY`, `CNODE_MINT`, and `CNODE_MOVE` against the device-ownership table, the contract text and ABI rows 1, 33, and 34 **completely omit IPC capability transfer**. Without an explicit contract mandate that `deposit_ipc_caps_transactional` enforce `receiver_root == OwningRoot` for device-resource caps and unconditionally reject `Authority` caps, any driver domain holding an `IoMem` cap (which carries the `GRANT` right) can transfer it over IPC to an arbitrary non-owning root, creating a full delegation laundering bypass of INV-DD-3.
2. **F-23-02 (LOW): Stale error band bound in ABI contract §2.**  
   `R0_E1_RING3_ABI_CONTRACT.md:84` still states that typed errors reside in `u64::MAX-1 ..= u64::MAX-10`, despite the table immediately below allocating `SYS_ERR_DEVICE_*` in `MAX-11 ..= MAX-15` and line 105 correctly recording `MAX-16+` as free/reserved.
3. **F-23-03 (LOW): Erroneous row citations for CNode delegation syscalls in R0.8 §1.4.**  
   `R0_8_DRIVER_DOMAINS.md:100` cites `CNODE_COPY` / `CNODE_MINT` / `CNODE_MOVE` as `(ABI §3.1 rows 4–6)`. In `R0_E1`, rows 4–6 are `SYS_PRINT`, `SYS_THREAD_ID`, and `SYS_THREAD_ARG0`. The actual rows are 7, 21, and 22.
4. **F-23-04 (LOW / INFORMATIONAL): Unspecified reserved bits in `SYS_DEVICE_CLAIM` RDI packing.**  
   `R0_E1_RING3_ABI_CONTRACT.md` row 70 and §3.6 item 9 define RDI as packing namespace in bits 63:56 and target ID in bits 47:0, leaving bits 55:48 unmentioned. Under fail-closed ABI conventions, bits 55:48 must be explicitly defined as reserved-zero, returning `SYS_ERR_CLAIM_INVALID` (`MAX-15`) if non-zero.

Once these four contract-level amendments are landed, the contract will be fully ratifiable as **CONFORMANT**.

---

## Findings Table

| ID | Severity | Axis | Target Files & Sections | Summary |
|---|---|---|---|---|
| **F-23-01** | **MEDIUM (Gating)** | 3 (Soundness), 1 (Fidelity) | `R0_8_DRIVER_DOMAINS.md` §1.4, §8; `R0_E1_RING3_ABI_CONTRACT.md` §3.1 rows 1, 33, 34, §4.1; `ADR-0011` | Delegation gate omits IPC capability transfer (`SYS_SEND` / `SYS_CALL` / `SYS_REPLY_RECV`); permits cross-domain device-cap laundering unless explicitly gated on `receiver_root == OwningRoot`. |
| **F-23-02** | **LOW** | 2 (Consistency) | `R0_E1_RING3_ABI_CONTRACT.md` §2 line 84 | Stale error band upper bound `..= u64::MAX-10` conflicts with newly allocated `MAX-11..15` band and §2 line 105 (`MAX-16+`). |
| **F-23-03** | **LOW** | 2 (Consistency) | `R0_8_DRIVER_DOMAINS.md` §1.4 line 100 | Parenthetical citation error: lists `(ABI §3.1 rows 4–6)` instead of rows 7, 21, and 22 for `CNODE_COPY`/`MINT`/`MOVE`. |
| **F-23-04** | **LOW** | 4 (Encoding) | `R0_E1_RING3_ABI_CONTRACT.md` §3.6 item 9, §3.7 row 70 | Packed RDI bits 55:48 unmentioned; needs explicit specification as reserved-zero (fail-closed `SYS_ERR_CLAIM_INVALID`). |

---

## 1. Axis 1 — Contract Fidelity

### 1.1 Ratified DQ Table (`PLAN-PHASE23.md`) Conformance

Each ratified decision from `PLAN-PHASE23.md` was cross-checked against `docs/ring0/R0_8_DRIVER_DOMAINS.md`:

- **DQ-23-1 (Ownership at creation AND delegation):**  
  Implemented in §1.1–§1.4. The kernel-maintained device-ownership table `owns(DeviceId, claim_generation) -> OwningRoot` is defined under `CAP_SPACE`. Creation gates are established for `SYS_RETYPE` to IoMem (row 3), `SYS_VIRTIO_BIND` (row 47), `SYS_DMA_DOMAIN_CREATE` (row 60), and the claim operation (§2). Delegation gating is established for `CNODE_COPY`/`MINT`/`MOVE` (§1.4), with one critical omission on IPC cap transfer (filed as **F-23-01**). Exclusivity vs Shared semantics match §1.5.
- **DQ-23-2 (Declarative at spawn, two channels):**  
  Implemented in §3. The child environment block (`DDENV`, §3.1) is contractually frozen with concrete fields (`version`, `device_count`, `phys_base`, `len`, `declared_source_line`, `cap_slot`, `dma_authority_slot`, `handle_slot`) mapped read-only into child VSpace with base pointer delivered in entry `RDI`/`user_arg0`. Init platform inventory publication (§3.2) provides a read-only boot page mapping resource records and authority records. Zero query syscalls are introduced.
- **DQ-23-3 (IRQ singleton bind):**  
  Implemented in §5 and `R0_E1` rows 32 and 36. Requires `start == end` on the Interrupt capability; multi-line range capabilities fail closed with `u64::MAX`. Mint-subdivision is the explicit prerequisite.
- **DQ-23-4 (Fault/recovery + GCP-6 honesty):**  
  Implemented in §4. Broker typestate tracks `Unprovisioned` → `Bound` → `Active` / `Failed` (terminal) / `Revoked`. The driver-death ↔ broker coupling protocol (§4.2) specifies driver fault → `SYS_DMA_DOMAIN_QUIESCE` → SystemManager anchor revocation via `SYS_CNODE_REVOKE` → broker transition rule. GCP-6 `RevokeIndeterminate` is adopted verbatim: unconfirmed containment blocks re-claim and never restores authority.
- **DQ-23-5 (Split the authority):**  
  Implemented in §6, `R0_E1` §4, and `ADR-0011`. Retires the tagged-`VirtioDevice` overload (`VM_AUTHORITY_TAG`). Introduces `CapType::Authority` = 18 with grant classes 1 (`VM_HOSTING`), 2 (`DEVICE_DMA`), and 3 (`BROKER_FACING`). Fixed rights `R|W`, non-retypeable, mint-once, generation-exact, non-delegable. `VirtioDevice` returns to being a pure device handle.
- **DQ-23-6 (DMA domain issuance via claim):**  
  Settled via Direction C in Phase 23.3: claims deliver a `DEVICE_DMA` Authority cap, never a domain object directly. The driver domain executes `SYS_DMA_DOMAIN_CREATE` using the issued `DEVICE_DMA` cap, pre-associated with the declared device DMA scope.
- **DQ-23-7 (TCB split pinned):**  
  Implemented in §9. Kernel-enforced column strictly segregates ownership, exclusivity, creation/delegation gates, generation-exactness, and indeterminate revoke locks from SystemManager policy (device assignment, respawn timing, DDENV publication).

### 1.2 Re-derivation of Source-Level Citations against `kernel/src`

All claims regarding existing kernel behavior were verified directly against source code:

1. **`wiring::freeze_from_madt` (`kernel/src/platform/wiring.rs:160-185`):**  
   Re-derived: In both `not(feature = "pci-program")` (lines 160–180) and `feature = "pci-program"` (lines 260–280), `wiring` populates `PlatformTopology` with CPU nodes and IOAPIC nodes only. `device_tree.register_device` registers only `PlatformDevice::new(DeviceId::platform(0, gsi_base), DeviceType::Generic(0x1), ...)`. No PCI or MMIO device records exist in the current manifest. The contract's claim (GAP-23-1/2) is verified.
2. **`SYS_INTERRUPT_BIND` line truncation (`kernel/src/cap/space.rs:2618`):**  
   Re-derived: `space.rs` line 2618 executes `let irq = (cap.object_ref & 0xFFFF) as u16;` without validating whether the range end equals the range start. A multi-line Interrupt cap silently binds only its first line. The contract's claim (GAP-23-5) and its proposed singleton gate are verified against source.
3. **`register_vm_authority` caller inventory (`kernel/src/vm.rs:1122`):**  
   Re-derived: An exhaustive grep across the repository revealed callers only in `kernel/tests/r01a-host/src/` (`r05_vm_*`, `r06_iommu_*`, `r19_*`). Zero production callers exist in `kernel/src/`. `VM_CREATE` cannot succeed on a real boot today. The contract's claim (GAP-23-4) is verified.
4. **`VM_AUTHORITY_TAG` overload (`kernel/src/vm.rs:71-76`, `space.rs:1680-1700`):**  
   Re-derived: `vm.rs` defines `pub const VM_AUTHORITY_TAG: u64 = 1 << 63;` and installs authority into `VirtioDevice` caps. `space.rs` validates bit 63 on `SYS_VM_CREATE` and `SYS_DMA_DOMAIN_CREATE`. The contract's claim that `VirtioDevice` conflates device handles and VM authority is verified.

### 1.3 Preservation of Sealed-Sandbox Provenance Obligations

The contractual obligations from `R0_8_SURFACE_AUDIT.md` §e were preserved in full:
- `device-broker-core`: Typestate transitions are respected; `Failed` is terminal (§4.1, INV-DD-9); `Revoked→Provisioned` re-provisioning bumps generation (§4.4).
- `INV-SYM`: Single-delivery invariant is preserved at the capability level (§2.2, INV-DD-2); duplicate delivery within a generation is rejected.
- `veridian-platform-model`: PM-I020 interval validity (non-empty, non-overflowing) and PM-INV-022 non-overlapping window constraints are adopted (§1.2, INV-DD-7).
- `guest-control-proto`: GCP-6 supervisor-authoritative grant/revoke, local authority removal before cleanup confirmation, and `RevokeIndeterminate` semantics are adopted verbatim (§4.2, §4.3, INV-DD-8).

---

## 2. Axis 2 — Internal Consistency

### 2.1 Cross-Artifact Harmony

Cross-checking `R0_8_DRIVER_DOMAINS.md`, `R0_E1_RING3_ABI_CONTRACT.md`, and `ADR-0011`:
- **Syscall Number & Placement:** `SYS_DEVICE_CLAIM` is uniformly allocated as syscall 70 in block 70–79 (Provisional).
- **Authority Cap Type:** `CapType::Authority` is uniformly allocated as type 18, with grant classes 1=`VM_HOSTING`, 2=`DEVICE_DMA`, and 3=`BROKER_FACING`.
- **Direction C Adoption:** Both `R0_8` §2.2 and `ADR-0011` adopt Direction C (*"claims deliver authority, never domains"*), matching `R0_E1` row 70 and row 60.
- **Section 11 Tick Marks:** All 7 items listed in `R0_8_DRIVER_DOMAINS.md` §11 are marked `LANDED` and accurately reflect the amendments made in `R0_E1` and `ADR-0011`.

### 2.2 DDENV Corroboration vs Claim Window Layout

The corroboration story between `DDENV` (§3.1) and the claim window (§2.2, `R0_E1` row 70) is consistent:
1. `SYS_DEVICE_CLAIM` receives `base_slot` in the target CNode and deposits capabilities contiguously:
   - Slots `base_slot .. base_slot + mmio_count - 1`: IoMem caps
   - Slots `base_slot + mmio_count .. base_slot + mmio_count + irq_count - 1`: Interrupt singleton caps
   - Slot `base_slot + mmio_count + irq_count`: `DEVICE_DMA` Authority cap (if device declares DMA)
   - Next slot: `VirtioDevice` pure handle
2. The loader populates `DDENV` fields `cap_slot` for each resource with the exact slot indices populated by the claim.
3. The driver never receives the anchor cap: the anchor cap (`Authority` class `BROKER_FACING`) is deposited in `R8` in the *caller's* root CNode (SystemManager), completely outside the driver's window and CSpace.

### 2.3 Internal Drafting Defects (F-23-02 and F-23-03)

Two drafting inconsistencies were identified:
- **F-23-02:** In `R0_E1_RING3_ABI_CONTRACT.md:84`, the text states:
  > *"All failures return `u64::MAX` (`0xFFFF_FFFF_FFFF_FFFF`) or a typed error in the reserved band `u64::MAX-1 ..= u64::MAX-10`:"*
  This was not updated when `SYS_ERR_DEVICE_*` was added. The table contains `MAX-11 ..= MAX-15`, and line 105 states that `u64::MAX-16 and below are free/reserved`. Line 84 must be corrected to read `u64::MAX-1 ..= u64::MAX-15`.
- **F-23-03:** In `R0_8_DRIVER_DOMAINS.md:100`, the text states:
  > *"`CNODE_COPY` / `CNODE_MINT` / `CNODE_MOVE` (ABI §3.1 rows 4–6) of a device-resource cap..."*
  Rows 4–6 in `R0_E1` are `SYS_PRINT`, `SYS_THREAD_ID`, and `SYS_THREAD_ARG0`. The actual rows are 7, 21, and 22.

---

## 3. Axis 3 — Adversarial Soundness Hunt

### 3.1 Delegation Laundering & F-23-01 (CRITICAL ANALYSIS)

The core ownership model asserts invariant **INV-DD-3**: *"Device-resource caps never reach a non-owning root."*

The review inspected all capability movement paths:
1. `SYS_CNODE_COPY` (row 7): Explicitly amended to reject if destination CSpace root != `OwningRoot`. Unconditionally rejects `Authority` caps.
2. `SYS_CNODE_MINT` (row 21): Explicitly amended to reject if destination CSpace root != `OwningRoot`. Unconditionally rejects `Authority` caps.
3. `SYS_CNODE_MOVE` (row 22): Explicitly amended to reject if destination CSpace root != `OwningRoot`. Unconditionally rejects `Authority` caps.
4. **IPC Capability Transfer (`SYS_SEND` row 1, `SYS_CALL` row 33, `SYS_REPLY_RECV` row 34):**  
   **DEFECT CONFIRMED.** In VeridianOS, capabilities are transferred between processes via synchronous IPC messages carrying up to 3 capabilities (`extra_caps`). Re-derivation from `kernel/src/cap/space.rs:3580-3675` (`deposit_ipc_caps_transactional`) shows that the kernel deposits derived capabilities directly into `receiver_root` across CSpace roots:
   ```rust
   // kernel/src/cap/space.rs:3613-3626
   if !cap.has_right(CapRights::GRANT) {
       return Err("IPC capability missing GRANT right");
   }
   if cap.cap_type == CapType::SharedFrame {
       return Err("SharedFrame IPC transfer requires a separate transaction");
   }
   if cap.cap_type == CapType::Frame {
       let owner_root = self.frame_owner_cspace_root(cap.object_ref)...;
       if owner_root != receiver_root && !cap.has_right(CapRights::REVOKE) {
           return Err("Frame IPC transfer across CSpaces requires REVOKE");
       }
   }
   ```
   Notice that `deposit_ipc_caps_transactional`:
   - Checks `GRANT` on the transferred capability.
   - For `Frame` caps across CSpaces, checks `REVOKE`.
   - **Does NOT check device-ownership table for device-resource caps.**
   - **Does NOT reject `Authority` caps.**

   Now consider the normative contract text:
   - `R0_8_DRIVER_DOMAINS.md` §1.4 names ONLY `CNODE_COPY`, `CNODE_MINT`, and `CNODE_MOVE`. It does not mention IPC transfer at all.
   - `R0_E1_RING3_ABI_CONTRACT.md` rows 1, 33, and 34 contain NO ownership gate text.
   - `R0_E1_RING3_ABI_CONTRACT.md` §4.1 ("IPC transfer") contains NO ownership gate text.

   **Exploit scenario:**  
   Driver domain A is provisioned with device D and holds an `IoMem` cap for D's MMIO registers. In VeridianOS, `IoMem` caps are granted with `all` rights (`R|W|X|G|V`), which includes `GRANT`. Driver domain A sends an IPC message (`SYS_SEND` or `SYS_CALL`) to unprivileged domain B, passing the `IoMem` cap in `extra_caps`.  
   Because `deposit_ipc_caps_transactional` verifies `GRANT` and live object status, it derives a new CDT child and deposits the `IoMem` cap into domain B's root CNode. Domain B now holds a valid `IoMem` cap. Domain B calls `SYS_VSPACE_MAP_FRAME` (row 30), which checks only `IoMem + WRITE`. Domain B now has direct, full read/write access to device D's hardware MMIO registers!  
   This completely bypasses the ownership boundary, violates INV-DD-3, and breaks the security model.

   **Conclusion:** The claim noted in the engagement brief that SEND capability transfer inherits the delegation gate is **NOT explicit**. This is filed as **F-23-01** and must be resolved by amending §1.4, rows 1, 33, 34, §4.1, and ADR-0011.

### 3.2 Creation Bypass

Can declared device MMIO ranges be reached as IoMem without a claim?
- **Retype Polarity (§1.3, row 3):** `SYS_RETYPE` over a physical range intersecting a declared device MMIO window requires the calling root to own the device under a live claim generation; otherwise it fails closed (`u64::MAX`).
- **Undeclared Foreign Untypeds:** Untypeds outside declared device windows (framebuffer, slot-20 page) produce IoMem without a device binding. Because they carry no device identity, they confer no device authority and cannot be used in device-specific operations.
- **`SYS_VIRTIO_BIND` (row 47):** Gated on device ownership; rejected if already owned.
- **Creation Bypass Verdict:** Sound.

### 3.3 Generation Games & Re-claim

- **Stale Capability Reuse:** Every device-resource capability carries `(DeviceId, claim_generation)`. On `Revoked→Provisioned` re-claim, the broker increments `claim_generation`. Operations consuming capabilities validate against the active generation in the ownership table. Stale caps fail typed with `SYS_ERR_DEVICE_CLAIMED` or `u64::MAX`.
- **Duplicate Claim within Same Generation:** Calling `SYS_DEVICE_CLAIM` for an already-owned device (whether by another root or the same root) returns `SYS_ERR_DEVICE_CLAIMED` (`MAX-12`). Idempotent duplicate success is explicitly rejected, preserving INV-SYM.
- **Generation Games Verdict:** Sound.

### 3.4 Anchor & Revocation Edge Cases

- **Delegation of Anchor Cap:** The anchor cap is `Authority` (grant class `BROKER_FACING`). `Authority` caps are strictly non-delegable (COPY/MINT/MOVE and, per F-23-01, IPC transfer unconditionally reject). The anchor cannot be moved away from the SystemManager's root CNode.
- **Revocation with DMA in Flight:** When SystemManager calls `SYS_CNODE_REVOKE(anchor)`, all descendant capabilities are invalidated via the CDT cascade. However, if hardware DMA is active or quiescent drain is unconfirmed, §4.2 step 4 and §4.3 mandate that the broker enters `RevokeIndeterminate`. Calling `SYS_DEVICE_CLAIM` while in `RevokeIndeterminate` fails closed with `SYS_ERR_DEVICE_INDETERMINATE` (`MAX-13`). Init cannot force `Revoked` early, and authority cannot be resurrected.
- **Anchor & Revoke Verdict:** Sound.

### 3.5 Authority Cap Forgery

- `CapType::Authority` (18) is non-retypeable (`SYS_RETYPE` rejects, `R0_E1` §4).
- `Authority` caps are non-delegable.
- The ONLY issuance path is `SYS_DEVICE_CLAIM` (row 70), which is restricted to the `SystemManager root profile only`.
- Zero forgery vectors exist. Sound.

### 3.6 TCB-Split Honesty

The boundary in §9 was scrutinized to verify whether any "kernel-enforced" guarantee relies on init cooperation:
- Ownership table, exclusivity, creation gates, generation checks, and indeterminate revoke locks are executed under `CAP_SPACE` in kernel mode.
- SystemManager discretion is strictly confined to policy: choosing which domain receives which device, deciding respawn timing, and formatting DDENV payload data (which must corroborate with kernel-installed caps).
- The TCB split is genuine and honest.

---

## 4. Axis 4 — Encoding Review

### 4.1 Target Packing in RDI & Reserved Bits (F-23-04)

In `R0_E1_RING3_ABI_CONTRACT.md` row 70 and §3.6 item 9:
- Target is packed into RDI: bits 63:56 = namespace, bits 47:0 = ID.
- Namespaces:
  - `0`: PCI-BDF (`bus << 16 | dev << 11 | fn << 8`).
  - `1`: Platform device ID (matches `PlatformDevice` platform IDs).
  - `2`: Authority record ID (for claiming `VM_HOSTING`).
- **Defect (F-23-04):** Bits 55:48 (byte 6, 8 bits) are left unspecified in the contract text. To adhere to VeridianOS fail-closed ABI conventions (e.g. §1: "Reserved argument registers... MUST be zero... non-zero reserved arguments return u64::MAX"), row 70 and §3.6 item 9 must specify that bits 55:48 are reserved and must be 0, returning `SYS_ERR_CLAIM_INVALID` (`MAX-15`) if non-zero.

### 4.2 Error Band Placement & Twin-Parity Implications

- `SYS_ERR_DEVICE_*` error codes are allocated contiguously:
  - `MAX-11`: `SYS_ERR_DEVICE_UNKNOWN`
  - `MAX-12`: `SYS_ERR_DEVICE_CLAIMED`
  - `MAX-13`: `SYS_ERR_DEVICE_INDETERMINATE`
  - `MAX-14`: `SYS_ERR_DEVICE_FAILED`
  - `MAX-15`: `SYS_ERR_CLAIM_INVALID`
- There are no collisions with existing codes (`MAX-1 ..= MAX-10`). `MAX-16+` remains free.
- The contract explicitly notes in §2 and §9 that Phase 23 is contract-ahead-of-code, and that `shared/src/syscall_abi.rs` and `kernel/tests/r01a-host/src/abi_gates.rs` pins will be updated alongside the Phase 24 implementation.

### 4.3 Register Deviations & Reserved Registers

- `SYS_DEVICE_CLAIM` is added to §3.6 as item 9:
  - RDI packs claim target `(ns << 56 | id)`.
  - RDX returns `claim_generation` on success (`RAX=0` + `RDX=claim_generation`).
  - This matches the precedent set by item 7 (`SYS_VCPU_RUN` returning in RDX/R8/R9) and item 8 (`SYS_DMA_DOMAIN_GETFAULT` returning in RSI/RDX/R10).
- Reserved registers: R9, R11–R15 must be zero (fail-closed `u64::MAX`).

### 4.4 Anchor-Slot Addressing Asymmetry

In `SYS_DEVICE_CLAIM`:
- `RSI`: Target CNode cptr (caller-addressed walk into the child's CSpace).
- `RDX`: Base slot in the target CNode.
- `R8`: Anchor slot in the **caller's** root CNode.

This asymmetry is architecturally sound and necessary:
1. The caller is SystemManager. SystemManager must custody the anchor cap (`Authority` class `BROKER_FACING`) in its own root CNode to manage the domain's lifecycle and initiate teardown via `SYS_CNODE_REVOKE(R8)`.
2. The child domain receives only the leaf resource caps in its CNode.
3. Specifying `R8` as a raw slot index in the caller's root CNode avoids multi-level CNode walking for the anchor and mirrors the fast-path slot addressing of `SYS_RETYPE` (`RSI=dest_slot`).

---

## 5. Axis 5 — Evidence Classification

The classification table in `R0_8_DRIVER_DOMAINS.md` §10 was evaluated against R-23-4:

- **Host-provable:** Ownership table semantics, creation/delegation gates, claim atomicity, generation-exactness, singleton-bind checks, DDENV struct layouts, authority cap properties, and indeterminate-revoke state transitions are all pure registry/state-machine logic requiring no hardware or emulation.
- **TCG-provable:** End-to-end claim → DDENV injection → driver boot, IRQ notification on emulated IOAPIC, driver fault quiesce/revoke/reclaim, and the VMM exit loop on backend stubs can be demonstrated in QEMU TCG.
- **Hardware-gated (Named Deferrals):** Real PCI BAR discovery, real hardware MMIO access, MSI/MSI-X delivery, physical IOMMU programming with `containment_confirmed=true`, bare-metal `vmlaunch`/`vmrun`, and hardware device controller resets are explicitly designated as hardware-gated deferrals.
- **Honesty Verdict:** Section 10 is completely honest. In particular, §10 notes that under TCG/host, `containment_confirmed` is `false` by construction, so teardown under active DMA remains in `RevokeIndeterminate`. TCG is never misclaimed as evidence for hardware-gated properties.

---

## 6. Axis 6 — Phase-24 Feasibility Smell Test

### 6.1 Re-derivation of CDT Single-Anchor Revocation

The architect ruling required verifying whether the existing CDT topology supports a single-anchor cascade of the entire installed generation.

The mechanism was re-derived from kernel source:
1. **Tree Structure (`kernel/src/cap/cdt.rs:1-70`):**  
   The CDT is a flat array `[CdtEntry; MAX_CDT_NODES]` protected by a global `Mutex<CapDerivationTree>`. Node IDs (`CdtNodeId`) are globally unique across all CSpaces.
2. **Cross-CNode Derivation (`kernel/src/cap/space.rs:1615-1657`):**  
   `mint_cap_to_cnode_slot` demonstrates that a capability in CNode A can serve as the CDT parent for a newly minted capability in CNode B. The claim operation reuses this exact primitive: the anchor cap in caller root slot `R8` is assigned a CDT node, and all capabilities minted into the target CNode window are derived as its CDT children.
3. **Cascade Revocation Sweep (`kernel/src/cap/space.rs:3497-3538`):**  
   When `SYS_CNODE_REVOKE(anchor)` is invoked, `revoke_cap_in_slot`:
   - Calls `cdt.revoke(anchor_node)`.
   - `cdt.revoke` walks the subtree in post-order, setting `valid = false` for the anchor and all descendant nodes (`kernel/src/cap/cdt.rs:183-200`).
   - `space.rs` sweeps the **global CNode pool**:
     ```rust
     for cnode_slot in self.cnodes.iter_mut() {
         let Some(cnode) = cnode_slot.object.as_mut() else { continue; };
         for slot_idx in 0..cnode.num_slots() {
             if let Some(slot_cap) = cnode.get(slot_idx) {
                 if slot_cap.cdt_node != CDT_NODE_NONE
                     && !cdt.is_valid_at(slot_cap.cdt_node, slot_cap.cdt_gen)
                 {
                     cnode.remove(slot_idx);
                     ...
                 }
             }
         }
     }
     ```
   - Any capability in any CNode whose `cdt_node` was invalidated is removed.
4. **Feasibility Verdict:** Single-anchor revocation of the entire generation across multiple CSpaces is **fully expressible** with existing kernel data structures and requires zero structural changes to the CDT engine.

### 6.2 New Mechanism Audit

All new mechanisms required for Phase 24 are explicitly acknowledged and scoped in the contract:
- Device-ownership table (`owns(DeviceId, gen) -> OwningRoot`): flagged as new broker/platform state (§1.1).
- Resource-bearing `PlatformDevice` schema: flagged as data-model extension (§1.2).
- `CapType::Authority` (18): flagged as ABI amendment (§6, ADR-0011).
- `SYS_DEVICE_CLAIM` (70): flagged as ABI amendment (§2, ADR-0011).
- Singleton Interrupt bind check: flagged as gate amendment (§5).
- DDENV and init inventory boot pages: flagged as declarative publication layouts (§3).

No hidden dependencies or unflagged mechanisms were detected.

---

## Corrective Action Plan (Phase 23.4 Corrective Cycle)

To transition the review verdict to **CONFORMANT**, the following four amendments must be applied:

### Action 1: Close Delegation Laundering via IPC Cap Transfer (F-23-01)
1. In `docs/ring0/R0_8_DRIVER_DOMAINS.md` §1.4:
   - Amend the section title to *"Delegation and transfer gates"*.
   - Add explicit wording that IPC capability transfer (`SYS_SEND`, `SYS_CALL`, `SYS_REPLY_RECV` via `deposit_ipc_caps_transactional`) enforces the identical ownership gate: transferring a device-resource cap to a receiver CSpace root that does not own the device under the current claim generation is rejected (fail-closed `u64::MAX`).
   - State explicitly that `Authority` capabilities are unconditionally non-transferable via IPC.
2. In `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md`:
   - Amend Row 1 (`SYS_SEND`), Row 33 (`SYS_CALL`), and Row 34 (`SYS_REPLY_RECV`) Auth columns to include: *"Ownership gate (R0.8 §1.4): transferred device-resource caps deposit only into the owning root's CSpace; Authority caps non-transferable (rejected)."*
   - In §4.1 under "IPC transfer", add an explicit bullet point stating the ownership and Authority transfer gates.
3. In `docs/ring0/decisions/ADR-0011-device-claim-and-authority.md`:
   - Update the non-delegable property description to: *"não-delegável (COPY/MINT/MOVE e transferência IPC rejeitam incondicionalmente)"*.

### Action 2: Correct ABI Error Band Bound (F-23-02)
- In `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md:84`, update `u64::MAX-1 ..= u64::MAX-10` to `u64::MAX-1 ..= u64::MAX-15`.

### Action 3: Correct CNode Syscall Citations (F-23-03)
- In `docs/ring0/R0_8_DRIVER_DOMAINS.md:100`, replace `(ABI §3.1 rows 4–6)` with `(ABI §3.1 rows 7, 21, 22)`.

### Action 4: Specify Reserved Bits in `SYS_DEVICE_CLAIM` RDI (F-23-04)
- In `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` row 70 and §3.6 item 9, specify that bits 55:48 of RDI are reserved and must be 0, failing closed with `SYS_ERR_CLAIM_INVALID` (`MAX-15`) if non-zero.

---

## Read-Only Engagement Attestation

In accordance with the review brief instructions:
- This engagement was conducted on a strictly read-only basis.
- No kernel code, shared library, test fixture, or contract document was modified.
- All checks were read-only (`cargo check`, `git diff`, `git log`, `grep_search`, `view_file`).
- Exactly one file was authored: this report at `REVIEW-EXTERNAL-PHASE23-C1-2026-09-17.md` at the repository root.
- The known Windows host build-std issue (`scroll` / `r01a-host-invariants` duplicate `sized` lang item `E0152`) was encountered and verified to be purely environmental, and was not treated as a finding.
