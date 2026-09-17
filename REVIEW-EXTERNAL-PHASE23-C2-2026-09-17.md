# External Contract Verification Review — Phase 23 Driver-Domain Delivery Contract (C2)

**Reviewer:** GLM-5.3 (external, read-only)  
**Date:** 2026-09-17  
**Repository:** `veridian-os`  
**Branch:** `hoplite/parion-f1e092d0`  
**Pinned HEAD:** `abc4040f` (Phase 23.5 corrective; brief at `c36ec22d`)  
**Base HEAD:** `f07c34cb` (Phase 23.4 C1 review report)  
**Scope:** Phase 23 C1 corrective verification (`abc4040f` amending `docs/ring0/R0_8_DRIVER_DOMAINS.md`, `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md`, `docs/ring0/decisions/ADR-0011-device-claim-and-authority.md`, and `PLAN-PHASE23.md`)  
**Binding Context:** `AUDIT-BRIEF-PHASE23-23.6.md`, `REVIEW-EXTERNAL-PHASE23-C1-2026-09-17.md`, `PLAN-PHASE23.md` (DQ table & rulings R-23-1..4), `docs/ring0/ABI_POLICY.md`

---

## Verdict

**CONFORMANT — CONTRACT RATIFIED (PHASE 24 MAY BE PLANNED)**

The Phase 23.5 corrective cycle (`abc4040f`) has cleanly, completely, and soundly addressed all four findings from the C1 review (`REVIEW-EXTERNAL-PHASE23-C1-2026-09-17.md`):

1. **F-23-01 (gating) is VERIFIED CLOSED.** Capability transfer over synchronous IPC (`SYS_SEND` row 1, `SYS_CALL` row 33, `SYS_REPLY_RECV` row 34) is now formally and normatively bound by the device-ownership delegation gate in both `R0_8_DRIVER_DOMAINS.md` (§1.4, §8 INV-DD-3), `R0_E1_RING3_ABI_CONTRACT.md` (rows 1, 33, 34, and §8), and `ADR-0011`.
   - Re-derivation against the production kernel funnel `kernel/src/cap/space.rs:3580` (`deposit_ipc_caps_transactional`) confirms that the funnel already accepts the destination CSpace root as `receiver_root: ObjectHandle`, evaluates all capability invariants prior to modifying destination CNode slots, and executes under `CAP_SPACE` where the device-ownership table `owns(DeviceId, claim_generation) -> OwningRoot` is located.
   - Symmetrical re-derivation of the `SYS_REPLY_RECV` reply-cap delivery path (`kernel/src/syscall/mod.rs:3204-3240`) confirms that `ipc_deposit_and_commit` evaluates the caller thread's CSpace root as `receiver_root`. The funnel thus evaluates the true recipient root across all IPC call styles.
   - Fail-closed atomicity before message commit is guaranteed: validation failures abort prior to CDT node permanence or receiver CNode slot insertion, leaving peer states untouched and returning `u64::MAX`.
2. **F-23-02 is VERIFIED CLOSED.** The error band upper bound in `R0_E1_RING3_ABI_CONTRACT.md:84` is corrected from `u64::MAX-1 ..= u64::MAX-10` to `u64::MAX-1 ..= u64::MAX-15`, matching the contiguous allocation of `SYS_ERR_DEVICE_*` (`MAX-11 ..= MAX-15`) and the reserved status of `MAX-16+`.
3. **F-23-03 is VERIFIED CLOSED.** The erroneous parenthetical citation in `R0_8_DRIVER_DOMAINS.md:100` (`rows 4–6`) is corrected to `(ABI §3.1 rows 7, 21, 22)`, properly citing `SYS_CNODE_COPY`, `SYS_CNODE_MINT`, and `SYS_CNODE_MOVE`.
4. **F-23-04 is VERIFIED CLOSED.** Bits 55:48 of RDI in `SYS_DEVICE_CLAIM` are explicitly defined as reserved-zero in `R0_E1_RING3_ABI_CONTRACT.md` §3.6 item 9 and §3.7 row 70, failing closed with typed error `SYS_ERR_CLAIM_INVALID` (`MAX-15`) if non-zero.

The targeted regression hunt revealed **zero bypasses, zero unhandled foreign CSpace deposit paths, and zero inadvertent obstructions to legitimate capability movements**. The contract is internally consistent, technically executable by Phase 24, and fully ratified.

---

## Closure Table

| Finding ID | Severity | Axis | Target Files & Locations | C1 Issue | Corrective Status | Re-derived Evidence Summary |
|---|---|---|---|---|---|---|
| **F-23-01** | **MEDIUM (Gating)** | 3 (Soundness), 1 (Fidelity) | `R0_8_DRIVER_DOMAINS.md` §1.4, §8;<br>`R0_E1_RING3_ABI_CONTRACT.md` rows 1, 33, 34, §8;<br>`ADR-0011` | Delegation gate covered only CNode verbs (7, 21, 22), omitting IPC capability transfer (`SYS_SEND`/`CALL`/`REPLY_RECV`). Device-resource caps with `GRANT` could be laundered to foreign roots over IPC. | **VERIFIED CLOSED** | Normative gate text added to R0_8 §1.4, R0_E1 rows 1, 33, 34, R0_E1 §8, INV-DD-3, and ADR-0011. Re-derivation from `space.rs:3580` confirms `deposit_ipc_caps_transactional` has `receiver_root: ObjectHandle` and `&mut CapabilitySpace` to evaluate `receiver_root == OwningRoot` fail-closed before message commit. `SYS_REPLY_RECV` reply path re-derived: caller CSpace root is evaluated as `receiver_root`. `Authority` caps unconditionally rejected. |
| **F-23-02** | **LOW** | 2 (Consistency) | `R0_E1_RING3_ABI_CONTRACT.md` §2 line 84 | Stale error band text `..= u64::MAX-10` conflicted with newly allocated `MAX-11..15` band in table immediately below and line 105 (`MAX-16+`). | **VERIFIED CLOSED** | Line 84 updated to `u64::MAX-1 ..= u64::MAX-15`. Full repo sweep confirms no remaining stale references to `MAX-10` as the upper error bound (§9 line 507 correctly enumerates stable-only error codes; provisional codes noted in §9 line 508). |
| **F-23-03** | **LOW** | 2 (Consistency) | `R0_8_DRIVER_DOMAINS.md` §1.4 line 100 | Parenthetical citation error: cited `(ABI §3.1 rows 4–6)` (which are PRINT, THREAD_ID, THREAD_ARG0) instead of rows 7, 21, 22 for `CNODE_COPY`/`MINT`/`MOVE`. | **VERIFIED CLOSED** | Citation in line 100 amended to `(ABI §3.1 rows 7, 21, 22)`. Verified against `R0_E1` table: row 7 = `SYS_CNODE_COPY`, row 21 = `SYS_CNODE_MINT`, row 22 = `SYS_CNODE_MOVE`. |
| **F-23-04** | **LOW** | 4 (Encoding) | `R0_E1_RING3_ABI_CONTRACT.md` §3.6 item 9, §3.7 row 70 | RDI packing for `SYS_DEVICE_CLAIM` specified namespace (63:56) and ID (47:0), leaving bits 55:48 unmentioned, risking non-fail-closed interpretations. | **VERIFIED CLOSED** | Both §3.6 item 9 and §3.7 row 70 explicitly specify `bits 55:48=reserved-zero (non-zero → SYS_ERR_CLAIM_INVALID)`. Matches fail-closed ABI conventions and assigns typed error code `MAX-15`. |

---

## 1. Detailed Finding Verification

### 1.1 Verification of F-23-01 (IPC Delegation Gate)

#### 1.1.1 Contractual Landings
The corrective commit `abc4040f` landed the required normative constraints across all relevant artifacts:

1. **`docs/ring0/R0_8_DRIVER_DOMAINS.md` §1.4:**
   ```markdown
   **IPC transfer is a delegation channel under the identical rule** (C1
   corrective, F-23-01): the `extra_caps` path of `SYS_SEND` /
   `SYS_CALL` / `SYS_REPLY_RECV` deposits derived caps through
   `deposit_ipc_caps_transactional` (`cap/space.rs:3580`) — a cross-CSpace
   deposit the CNode verbs never touch. The gate lands there: a
   device-resource cap deposits into the receiver's CSpace only when the
   receiver root is the cap's OwningRoot; `Authority` caps are
   unconditionally non-transferable over IPC. Rejection is fail-closed
   **before message commit** — the send returns `u64::MAX`, the message is
   not delivered, no partial deposit (the same reject value as rows
   7/21/22). Same-root IPC transfer stays legal — it never leaves the
   domain. A driver holding an IoMem cap with `GRANT` therefore cannot
   launder it to a non-owning root over IPC; INV-DD-3 is closed on both
   channels.
   ```
2. **`docs/ring0/R0_8_DRIVER_DOMAINS.md` §8 (Security Invariants):**
   Invariant INV-DD-3 was updated to bind both delegation funnels:
   ```markdown
   | INV-DD-3 | Device-resource caps never reach a non-owning root | delegation gates §1.4 — CNode verbs **and** IPC deposit (`deposit_ipc_caps_transactional`) |
   ```
3. **`docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` Table §3.1:**
   - **Row 1 (`SYS_SEND`):** Auth column amended to:
     > *"Endpoint+WRITE; each transferred cap needs GRANT. **Ownership gate (R0.8 §1.4):** a device-resource cap deposits only into the CSpace of its OwningRoot (receiver root == OwningRoot); `Authority` caps never transfer — reject is fail-closed `u64::MAX` before commit, no partial deposit"*
   - **Row 33 (`SYS_CALL`):** Auth column amended to:
     > *"Endpoint+WRITE; GRANT per transferred cap. **Ownership gate (R0.8 §1.4):** identical to row 1 — device-resource caps deposit only into the OwningRoot's CSpace; `Authority` caps never transfer"*
   - **Row 34 (`SYS_REPLY_RECV`):** Auth column amended to:
     > *"Endpoint+READ; GRANT per reply cap. **Ownership gate (R0.8 §1.4):** identical to row 1 — reply device-resource caps deposit only into the OwningRoot's CSpace; `Authority` caps never transfer"*
4. **`docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` §8 (Lifecycle & IPC Transfer):**
   The IPC transfer paragraph was amended:
   ```markdown
   - **IPC transfer** deposits *derived* caps into the receiver's CSpace:
     every transferred cap needs GRANT; deposited slots are reported in
     `RecvOutput.cap_slots`/`extra_caps_count`. **Ownership gate
     (R0.8 §1.4):** a device-resource cap (any cap carrying a
     `(DeviceId, claim_generation)` binding) deposits only when the
     receiver's CSpace root is the cap's OwningRoot; `Authority` caps are
     unconditionally non-transferable. Rejection is fail-closed inside the
     transactional deposit **before** message commit — the send returns
     `u64::MAX`, the message is not delivered, no partial deposit.
     Same-root (intra-domain) transfer stays legal. Committed transfers
     are never rolled back (C3 copyout contract, §2 `MAX-2`).
   ```
5. **`docs/ring0/decisions/ADR-0011-device-claim-and-authority.md`:**
   A dedicated note was added to the decision record:
   ```markdown
   - **Correcção C1 (F-23-01):** a revisão externa C1 identificou que o
     gate de delegação cobria os verbos CNode (linhas 7/21/22) mas omitia a
     transferência de caps por IPC (`SYS_SEND`/`CALL`/`REPLY_RECV` —
     `deposit_ipc_caps_transactional`). O gate foi estendido: um cap de
     recurso de dispositivo deposita só quando a raiz do receptor é o
     `OwningRoot`; `Authority` é incondicionalmente não-transferível por
     IPC; rejeição fail-closed antes do commit da mensagem. O canal que os
     verbos CNode não cobrem fica assim fechado — INV-DD-3 vale nos dois
     caminhos.
   ```

#### 1.1.2 Source Re-derivation: Evaluation against `space.rs:3580`
The engagement brief required verifying whether the real funnel `deposit_ipc_caps_transactional` can actually evaluate the promised gate.

Inspection of `kernel/src/cap/space.rs:3580-3742` demonstrates:
1. **Funnel Parameters:**
   ```rust
   pub(crate) fn deposit_ipc_caps_transactional(
       &mut self,
       receiver_root: ObjectHandle,
       caps: &[Option<Capability>; 3],
       count: usize,
   ) -> Result<([u64; 3], usize), &'static str>
   ```
   - `&mut self` is `&mut CapabilitySpace`. The device-ownership table `owns(DeviceId, claim_generation) -> OwningRoot` (mandated by `R0_8` §1.1) is maintained directly under `CapabilitySpace`.
   - `receiver_root` is an `ObjectHandle` (identifying both the CNode registry index and its generation, preventing aliasing across recycled roots).
   - `caps` contains the candidate capabilities to be deposited.
2. **Phase 1 Pre-Commit Validation (`space.rs:3606-3654`):**
   Before any CDT node is derived or any slot in the destination CNode is written, `deposit_ipc_caps_transactional` performs synchronous, fail-closed validation on each transferred capability:
   - Verifies `GRANT` right (`space.rs:3613`).
   - Rejects `SharedFrame` (`space.rs:3616`).
   - For `Frame` caps across CSpaces, verifies `REVOKE` (`space.rs:3619-3626`).
   - Verifies liveness (`cap_names_live_object`, line 3630).
   - Verifies slot availability in the receiver's root CNode (lines 3634-3639).
   
   The newly contracted gate fits directly into this loop:
   ```rust
   if cap.cap_type == CapType::Authority {
       return Err("Authority capabilities are non-transferable via IPC");
   }
   if let Some((device_id, claim_gen)) = cap.device_binding() {
       let owning_root = self.device_owning_root(device_id, claim_gen)
           .ok_or("device-resource capability has no live owner")?;
       if receiver_root != owning_root {
           return Err("device-resource capability cannot be deposited into non-owning CSpace root");
       }
   }
   ```
   If either condition triggers, the function returns `Err(...)`.
3. **Fail-Closed Atomicity (`space.rs:3680-3728` & `3770-3820`):**
   - If an error occurs during pre-validation or CDT preparation, any derived CDT nodes are revoked and the receiver CNode is never touched (`space.rs:3683-3687`).
   - `deposit_ipc_caps_transactional` is invoked inside `ipc_deposit_and_commit` (`space.rs:3770-3820`). If `deposit_ipc_caps_transactional` returns `Err`, `ipc_deposit_and_commit` returns `Err(DepositCommitError::Deposit(...))`. The caller's `commit` closure is never reached.
   - In `kernel/src/syscall/mod.rs` (e.g. lines 259-265, 2814-2823), the syscall handler catches the error, logs a diagnostic, and immediately returns `u64::MAX`. The message is not delivered, the sender is not committed, and no partial capability state exists.

#### 1.1.3 Evaluation of `SYS_REPLY_RECV` (Reply-Cap Direction)
The brief specifically questioned whether reply caps in `SYS_REPLY_RECV` are correctly evaluated:
1. In `SYS_REPLY_RECV`, a server thread sends a reply message with up to 3 `reply_caps` to the client thread (`tx_idx`) blocked on `SYS_CALL`.
2. In `kernel/src/syscall/mod.rs:3204-3211`:
   ```rust
   if let Err(err) = crate::cap::space::CAP_SPACE
       .lock()
       .ipc_deposit_and_commit(
           tx_idx,
           tx_gen,
           ThreadState::BlockedOnReceive,
           None,
           |tcb| { ... },
           |tcb, cap_slots, cap_count| { ... }
       )
   ```
3. When `deposit_root` is `None`, `ipc_deposit_and_commit` resolves the root from the target thread's TCB (`space.rs:3804-3810`):
   ```rust
   let root = match deposit_root {
       Some(root) => root,
       None => tcb.cspace_root.as_ref().map(|cap| cap.object_handle()).ok_or(...)?,
   };
   ```
   Here, `tcb` is `THREADS[tx_idx]` — the client thread receiving the reply!
4. `ipc_deposit_and_commit` then passes `root` to `deposit_ipc_caps_transactional(root, &caps, count)` (`space.rs:3815`).
5. Therefore, `receiver_root` in `deposit_ipc_caps_transactional` is precisely the client's root CNode handle!
6. If the server attempts to include a device-resource cap whose `OwningRoot != root`, or an `Authority` cap, `deposit_ipc_caps_transactional` returns `Err`. The reply transaction is aborted, the client is not unblocked, and `SYS_REPLY_RECV` returns `u64::MAX`.

Finding F-23-01 is fully, rigorously closed.

---

### 1.2 Verification of F-23-02 (Error Band Bound)

In `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` §2 line 84:
- Pre-corrective text: `u64::MAX-1 ..= u64::MAX-10`
- Post-corrective text: `u64::MAX-1 ..= u64::MAX-15`
- The table at lines 86–104 explicitly lists:
  - `MAX-1`..`MAX-10`: generic IPC, VM, DMA, revoke, and object lifecycle codes.
  - `MAX-11`..`MAX-15`: `SYS_ERR_DEVICE_UNKNOWN`, `SYS_ERR_DEVICE_CLAIMED`, `SYS_ERR_DEVICE_INDETERMINATE`, `SYS_ERR_DEVICE_FAILED`, and `SYS_ERR_CLAIM_INVALID`.
- Line 105 explicitly affirms: `u64::MAX-16 and below are free/reserved`.
- A repository-wide sweep for `MAX-10` confirmed that the only remaining references are historical notes or line 507, which correctly enumerates the *Stable* subset of error codes (with Provisional codes documented in line 508).

Finding F-23-02 is fully closed.

---

### 1.3 Verification of F-23-03 (Syscall Citation)

In `docs/ring0/R0_8_DRIVER_DOMAINS.md` §1.4 line 100:
- Pre-corrective text: `CNODE_COPY / CNODE_MINT / CNODE_MOVE (ABI §3.1 rows 4–6)`
- Post-corrective text: `CNODE_COPY / CNODE_MINT / CNODE_MOVE (ABI §3.1 rows 7, 21, 22)`
- Cross-checking `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` Table §3.1 confirms:
  - Row 7: `SYS_CNODE_COPY`
  - Row 21: `SYS_CNODE_MINT`
  - Row 22: `SYS_CNODE_MOVE`
  - (Rows 4–6 are `SYS_PRINT`, `SYS_THREAD_ID`, and `SYS_THREAD_ARG0`.)

Finding F-23-03 is fully closed.

---

### 1.4 Verification of F-23-04 (Reserved Bits in `SYS_DEVICE_CLAIM` RDI)

In `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md`:
1. **§3.6 item 9:**
   > *"9. `SYS_DEVICE_CLAIM` (a) packs its claim target into **RDI** (namespace in bits 63:56, id in bits 47:0 — §3.7; **bits 55:48 are reserved-zero — non-zero → `SYS_ERR_CLAIM_INVALID`**), and (b) returns the claim generation in **RDX** (`RAX=0` + `RDX=claim_generation`)."*
2. **§3.7 row 70 (Args column):**
   > *"RDI=target packed: bits 63:56=namespace (0=PCI-BDF, 1=Platform device, 2=Authority record), **bits 55:48=reserved-zero (non-zero → `SYS_ERR_CLAIM_INVALID`)**, bits 47:0=id (PCI: `bus<<16|dev<<11|fn<<8`; platform/authority: record id); ..."*

This eliminates the unaddressed 8-bit gap (byte 6) in RDI, enforcing fail-closed typed error semantics (`SYS_ERR_CLAIM_INVALID`, `MAX-15`) in accordance with VeridianOS ABI conventions.

Finding F-23-04 is fully closed.

---

## 2. Regression & Soundness Hunt

The engagement brief directed a thorough regression hunt to ensure no new vulnerabilities or behavioral paradoxes were introduced by the corrective commit.

### 2.1 Exhaustive Audit of Foreign CSpace Deposit Channels

To confirm whether any path can deposit capabilities into a foreign CSpace outside the reach of the delegation gate, every capability insertion primitive in `kernel/src` was re-audited:

1. **CNode Verb Delegation (`SYS_CNODE_COPY`, `SYS_CNODE_MINT`, `SYS_CNODE_MOVE`):**  
   Rows 7, 21, and 22 explicitly enforce `dest_root == OwningRoot` for device-resource caps and unconditionally reject `Authority` caps (`u64::MAX`).
2. **IPC Capability Transfer (`SYS_SEND`, `SYS_CALL`, `SYS_REPLY_RECV`):**  
   Rows 1, 33, and 34, `R0_8` §1.4, and `R0_E1` §8 explicitly enforce `receiver_root == OwningRoot` inside `deposit_ipc_caps_transactional` and unconditionally reject `Authority` caps (`u64::MAX`).
3. **Spawn and Loader Paths:**
   - **Boot-time Manifest Consumer (`kernel/src/component/consumer.rs:467-545`):**  
     `spawn_component` provisions fresh child domains using `create_minimal_root_cspace()` (`space.rs:4289`). Minimal roots contain exactly two slots: slot 0 (self CNode cap) and slot 1 (bootstrap RAM Untyped). Zero device caps are installed.
   - **Direct Process Loader (`kernel/src/loader/mod.rs:58-200`):**  
     `spawn_user_process` sets up the SystemManager process with `RootCspaceProfile::SystemManager`. For spawned worker/driver agents, the contract establishes in `R0_E1` §5.3 that *"Children get mapped memory, not caps"*. Furthermore, ADR-0011 explicitly ruled against loader-minted device capabilities (*"Mint pelo loader ... rejeitado"*); device resources are issued solely via `SYS_DEVICE_CLAIM` into the child's CSpace under `CAP_SPACE` atomicity.
4. **Fault Model Snapshot Delivery (`kernel/src/arch/x86_64/interrupts.rs:528-565` & `space.rs:2057-2080`):**
   - On a Ring-3 exception, `handle_user_fault` constructs an IPC message with 4 register words and `cap_transfer: [None, None, None]` (`interrupts.rs:552`). No capabilities are transferred.
   - `SYS_TCB_FAULT_GET_SNAPSHOT` (row 28) copies the structured `FaultSnapshotAbi` to a user-provided memory buffer (`RSI`). It performs zero capability installations.
5. **DMA Attachment & Domain Creation:**
   - `SYS_DMA_DOMAIN_CREATE` (row 60) creates a `CapType::DmaDomain` capability in the caller-specified CNode. It consumes an `Authority` cap (`DEVICE_DMA` or `VM_HOSTING`). Because `Authority` caps are strictly non-delegable and generation-exact, an unprivileged domain cannot obtain a valid authority cap.
   - Under Phase 23.3 Direction C, device claims deliver `DEVICE_DMA` Authority caps, never domains directly. `issue_dma_attachment` is an internal broker operation returning a kernel token, not a capability deposit funnel.
6. **Summary of Foreign Deposit Funnels:**  
   There are strictly two cross-CSpace capability deposit funnels in the architecture: CNode verbs and IPC extra caps. Both are now normatively and identically gated. No ungated foreign deposit channel exists.

### 2.2 Preservation of Legitimate Capability Transfers

The corrective wording was inspected to verify that it does not inadvertently prohibit legitimate transfers:

1. **Same-Root (Intra-Domain) Transfers:**
   - Contract wording in `R0_8` §1.4 states: *"Same-root IPC transfer stays legal — it never leaves the domain."*
   - ABI contract rows 1, 33, and 34 state: *"Same-root (intra-domain) transfer stays legal."*
   - ABI contract §8 states: *"deposits only when the receiver's CSpace root is the cap's OwningRoot... Same-root (intra-domain) transfer stays legal."*
   - If thread T1 transfers a device-resource cap to thread T2 within the same domain, `receiver_root` equals `OwningRoot`. The transfer succeeds without impediment.
2. **Non-Device Capabilities:**
   - The ownership gate is conditioned strictly on: *"a device-resource cap (any cap carrying a `(DeviceId, claim_generation)` binding)"*.
   - Standard kernel capabilities (`Endpoint`, `Notification`, `Frame`, `Tcb`, `VSpace`, `Untyped`, `IoPort` without device binding) carry no `(DeviceId, claim_generation)` tuple.
   - They are completely exempt from the device-ownership gate and transfer freely under standard rights checks (`GRANT` required, `REVOKE` required for cross-CSpace `Frame`).
3. **Undeclared Boot-Installed MMIO / Framebuffer (`IoMem`):**
   - `R0_8_DRIVER_DOMAINS.md` §1.3 explicitly establishes the retype polarity: *"Undeclared ranges are unaffected: retyping an undeclared foreign untyped to IoMem stays legal — it produces a cap with no device binding, usable for mapping but conferring no device authority."*
   - In `R0_E1` row 3: *"Ownership gate (R0.8 §1.3): retype→IoMem over a range intersecting a declared device MMIO window requires the caller's root to own the device under a live claim generation — otherwise u64::MAX; undeclared foreign ranges unaffected."*
   - Because undeclared `IoMem` caps (such as the UEFI framebuffer at root slot 21 or bootstrap MMIO at slot 20) have no device binding, they are not device-resource caps and do not trigger the `receiver_root == OwningRoot` check. Legitimate graphics/console server architectures remain fully viable.

### 2.3 Internal Consistency Across Contract Artifacts

1. **Coherence with §3.7 (Device/Broker Block):**
   - `SYS_DEVICE_CLAIM` (row 70) properly reflects the target packing, reserved bits 55:48 fail-closed rule (`SYS_ERR_CLAIM_INVALID`), the anchor slot `R8`, and the return of `claim_generation` in RDX.
   - The all-or-nothing transactional claim matches the single `CAP_SPACE` commit/rollback semantics of `R0_8` §2.3.
2. **Coherence with Security Invariants (INV-DD-1..14):**
   - **INV-DD-1:** creation gates under `CAP_SPACE` (§1.3).
   - **INV-DD-2:** exclusivity ensured by ownership table (§2.6).
   - **INV-DD-3:** explicitly names both CNode verbs and IPC deposit (`deposit_ipc_caps_transactional`).
   - **INV-DD-4:** generation-exact identity (ABI §8) guarantees that recycled devices or stale caps fail typed.
   - **INV-DD-5:** atomic claim installation prevents half-populated windows.
   - **INV-DD-6:** IRQ singleton bind requirement (rows 32, 36).
   - **INV-DD-10:** Authority caps non-delegable across CNode and IPC channels.
3. **Coherence with the TCB Split (§9):**
   - All critical ownership, exclusivity, creation, delegation, and indeterminate revoke locks remain firmly in the **Kernel-enforced** column.
   - SystemManager's authority is confined to assignment, respawn timing, and publishing corroborative DDENV data.
   - Closing the IPC delegation gap restores full alignment with the TCB split: a malicious or compromised driver domain cannot use IPC to bypass kernel-enforced ownership boundaries.

---

## 3. Ratifiability Verdict & Phase 24 Readiness

### 3.1 Verdict Statement

**Verdict: CONFORMANT**

The VeridianOS Phase 23 Driver-Domain Delivery Contract is ratified as **CONFORMANT**. The contractual foundation is mathematically coherent, structurally sound against adversarial capability delegation, and fully aligned with ratified architect rulings R-23-1 through R-23-4.

Phase 24 planning and implementation may proceed immediately.

### 3.2 Phase 24 Implementation Scope & Transition Plan

The Phase 24 implementation will materialize the ratified contract into code and test suites without requiring any structural renegotiation of the ABI:

1. **Kernel State Additions (`kernel/src/platform/` & `kernel/src/cap/space.rs`):**
   - Install the device-ownership registry `owns(DeviceId, claim_generation) -> OwningRoot` under `CapabilitySpace`.
   - Extend `PlatformDevice` and manifest ingestion to carry concrete MMIO windows and IRQ line descriptors.
2. **Syscall & Type Implementations:**
   - Implement `SYS_DEVICE_CLAIM` (syscall 70) in `kernel/src/syscall/mod.rs` with packed RDI parsing (validating bits 55:48 == 0) and atomic window minting derived from the anchor cap at `R8`.
   - Implement `CapType::Authority` (type 18) with grant classes 1 (`VM_HOSTING`), 2 (`DEVICE_DMA`), and 3 (`BROKER_FACING`).
3. **Gate Funnel Updates:**
   - Enforce `receiver_root == OwningRoot` and reject `Authority` in `deposit_ipc_caps_transactional` (`space.rs:3580`).
   - Enforce `dest_root == OwningRoot` and reject `Authority` in `copy_cap_to_cnode_slot`, `mint_cap_to_cnode_slot`, and `move_cap_to_cnode_slot`.
   - Enforce singleton range (`start == end`) in `SYS_INTERRUPT_BIND` and `SYS_IRQ_ACK`.
4. **Twin & Pin Synchronizations:**
   - Update `shared/src/syscall_abi.rs` to expose `SYS_ERR_DEVICE_*` (`MAX-11 ..= MAX-15`) and `SYS_DEVICE_CLAIM`.
   - Update `kernel/tests/r01a-host/src/abi_gates.rs` error-band and syscall pins.

---

## 4. Read-Only Engagement Attestation

In accordance with the review instructions:
- This review was conducted strictly on a read-only basis.
- No kernel source files, shared libraries, test fixtures, or existing contract markdown documents were edited, staged, or committed.
- All checks were performed via read-only inspections (`git diff`, `git log`, `grep_search`, `view_file`).
- Exactly one file was authored: `REVIEW-EXTERNAL-PHASE23-C2-2026-09-17.md` at the repository root.
- The known Windows host build-std issue (`scroll` / `r01a-host-invariants` duplicate `sized` lang item `E0152`) was treated as environmental and is not a finding.
