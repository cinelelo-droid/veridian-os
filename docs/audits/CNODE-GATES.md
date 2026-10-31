# CNODE-GATES — authoritative capability-space gating matrix

The complete verb→right matrix for every capability-space syscall.

Audit of every syscall that takes a capability argument or mutates a
CNode, at gate-code level (`kernel/src/syscall/mod.rs` dispatch +
`kernel/src/cap/{space,transfer_policy,capability}.rs` +
`kernel/src/syscall/{helpers,abi}.rs`). Base: `hoplite/parion-f1e092d0`.

This matrix supersedes the §3 gate enumeration in
`LEAST-PRIVILEGE.md` — it is complete (every cap-taking verb), correct
(the earlier false row — MOVE under source-GRANT — is the row that
motivated this audit), and per-verb it records the verdict on whether
the gate matches the verb's blast radius.

**Reading the table.** `src right` = the right consulted on the
source cap argument; `dest right` = the right consulted on the
destination CNode slot argument; `extra` = non-rights gates (liveness,
type, profile, ownership, confinement). `—` = the argument is a bare
slot index / no right is consulted. `none` = the verb takes no cap.

## 1. CNode-structure verbs

| Verb (ABI#) | src cap | src right | dest | dest right | Extra gates | Verdict |
|---|---|---|---|---|---|---|
| `SYS_CNODE_MINT` (21) | cptr r8 | `GRANT` | cptr rsi → CNode | `WRITE` | Authority refused; CDT node required; minted rights = src ∩ requested; delegation_binding_gate; insert funnel (EXECUTE ban on Vm/DmaDomain, Authority mask R\|W) | sound |
| `SYS_CNODE_COPY` (7) | cptr r8 | `GRANT` | cptr rsi → CNode | `WRITE` | same as MINT minus the rights arg (verbatim copy) | sound |
| `SYS_CNODE_MOVE` (22) | bare slot idx r8 in own root | **— (none)** | cptr rsi → CNode | `WRITE` | liveness + non-Null + non-Authority + `cap_edge_valid` (re-validate, no mint); delegation_binding_gate | intentional — explicit contract ("MOVE does not consult GRANT"; a MOVE is a relocation, not a delegation); residual below |
| `SYS_CNODE_REVOKE` (23) | bare slot idx r9 in own root | **— (none)** | — | — | live CDT edge required (`is_valid_at` gen check); sweeps every cnode for dead edges; Phase-B reclaim runs revoke_exclusion | intentional — blast radius is the caller's own subtree only |
| `SYS_CSPACE_ROOT_RADIX` (11) | none | — | — | — | returns caller's own root radix | n/a |
| cnode delete | — | — | — | — | **no such ABI verb** (REVOKE is the removal verb) | absent |
| cnode save/restore | — | — | — | — | **no such ABI verbs** | absent |

## 2. Untyped / retype

| Verb (ABI#) | src cap | src right | dest | dest right | Extra gates | Verdict |
|---|---|---|---|---|---|---|
| `SYS_RETYPE` (3) | Untyped cptr rdi | `WRITE` | top-level slot idx rsi in own root | — | `validate_retype_request` (size/family/watermark); IoMem window over declared device MMIO requires live claim ownership; created rights = `created_cap_rights` (R/W/G ∩ authority, REVOKE always, EXECUTE family-only) | sound |
| untyped split | — | — | — | — | **no such ABI verb** (RETYPE watermark-carves ranges) | absent |

## 3. Frame / VSpace verbs

| Verb (ABI#) | cap | right | Extra gates | Verdict |
|---|---|---|---|---|
| `SYS_FRAME_MAP` (8) | Frame cptr rdi | `READ` always; `WRITE` iff writable; `EXECUTE` iff exec | `decode_frame_page_flags` (W^X ban); target vspace = caller's own; cross-owner frame → `REVOKE` | sound |
| `SYS_FRAME_UNMAP` (9) | Frame cptr rdi | `WRITE` | selects mappings where caller == owner, OR `REVOKE` + the specific mapping was installed by this caller (`mapper_cspace_root`) — REVOKE alone cannot unmap a foreign-installed mapping | sound |
| `SYS_FRAME_PROTECT` (10) | Frame cptr rdi | `READ` + flag-derived `WRITE`/`EXECUTE` | same owner/self-installed selection as UNMAP | sound |
| `SYS_VSPACE_MAP_FRAME` (30) | Frame\|IoMem cptr rsi | `WRITE` unconditional (coarser than FRAME_MAP — even a read-only map needs WRITE) | vspace root: own, registered-to-root, or a bound-TCB `WRITE` grant; cross-root frame → `REVOKE`; RAM↔Frame / MMIO↔IoMem split; EXECUTE allowed only to the vspace owner | sound — over-gated relative to FRAME_MAP, not under-gated |
| `SYS_VSPACE_CREATE` (29) | none | — | registered to caller root; INIT_KERNEL_ELF exclusion | n/a |
| `SYS_VSPACE_MAP_ANON` (39) | none | — | own vspace only; `[feature vspace-map-anon]` | n/a |

## 4. IPC / endpoint / notification verbs

| Verb (ABI#) | cap | right | Extra gates | Verdict |
|---|---|---|---|---|
| `SYS_SEND` (1) | Endpoint cptr rdi | `WRITE` | extra transfer caps: `GRANT` each at resolve (`resolve_ipc_send_caps`) AND again at deposit | sound |
| `SYS_CALL` (33) | Endpoint cptr rdi | `WRITE` | same send-side gates | sound |
| `SYS_RECV` (2) | Endpoint cptr rdi | `READ` | deposit applies the send-leg gates to the *sender's* caps, not the receiver's | sound |
| `SYS_REPLY_RECV` (34) | Endpoint cptr rdi | `READ` | reply leg narrows Endpoint/Notification caps to ∩{WRITE} after the resident `GRANT` gate | sound |
| `SYS_SIGNAL` (24) | Notification cptr rdi | `WRITE` | — | sound |
| `SYS_WAIT` (25) | Notification cptr rdi | `READ` | — | sound |
| IPC cap deposit (shared) | each transferred cap | resident `GRANT` re-checked | Authority refused unconditionally (self-roots can't transfer what they hold); device-bound caps confined to their OwningRoot; `SharedFrame` refused outright (dead-phase placeholder); cross-CSpace Frame/IoMem → `REVOKE` | sound |

## 5. IRQ verbs

| Verb (ABI#) | cap | right | Extra gates | Verdict |
|---|---|---|---|---|
| `SYS_INTERRUPT_BIND` (32) | Interrupt cptr rdi + Notification cptr rsi | `READ` + `WRITE` | singleton Interrupt range only (`irq_line()`); notification must be `cap_usable` | sound |
| `SYS_IRQ_ACK` (36) | Interrupt cptr rdi | `READ` | singleton range; `irq_ack_allowed` — if bound under a device claim, the bound claim's driver must be this thread (identity via `binding_of`) | sound |

## 6. TCB verbs

| Verb (ABI#) | cap | right | Extra gates | Verdict |
|---|---|---|---|---|
| `SYS_TCB_CREATE` (19) | Tcb cptr rdi | `WRITE` | unbound→bind; thread inherits caller's cspace/vspace | sound |
| `SYS_TCB_DELETE` (20) | Tcb cptr rdi | `WRITE` | `ensure_tcb_target_isolation` (cross-root → `REVOKE`) | sound |
| `SYS_TCB_BIND_CURRENT` (12) | Tcb cptr rdi | `WRITE` | rebind to a *different* thread → `REVOKE` | sound |
| `SYS_TCB_BIND_THREAD` (14) | Tcb cptr rdi | `WRITE` | isolation; rebind → `REVOKE` | sound |
| `SYS_TCB_SET_PRIORITY` (13) | Tcb cptr rdi | `WRITE` | isolation | sound |
| `SYS_TCB_SUSPEND` (15) | Tcb cptr rdi | `WRITE` | isolation | sound |
| `SYS_TCB_RESUME` (16) | Tcb cptr rdi | `WRITE` | isolation | sound |
| `SYS_TCB_CONFIGURE` (17) | Tcb cptr rdi (+ optional CNode cptr r8) | `WRITE` (+ `READ` on r8) | isolation; vspace root arg via `decode_vspace_root_for_caller` (own, registered-to-root, or bound-TCB `WRITE` grant) | sound |
| `SYS_TCB_START` (18) | Tcb cptr rdi | `WRITE` | isolation | sound |
| `SYS_TCB_SET_FAULT_HANDLER` (26) | Tcb rdi + Endpoint rsi | `WRITE` + `WRITE` | isolation | sound |
| `SYS_TCB_FAULT_REPLY` (27) | Tcb cptr rdi | `WRITE` | isolation | sound |
| `SYS_TCB_FAULT_GET_SNAPSHOT` (28) | Tcb cptr rdi | `READ` | isolation | sound |
| `SYS_TCB_EXIT_STATUS` (80) | Tcb cptr rdi | `READ` | bound-thread check; pop-once reap | sound |
| `SYS_SET_AFFINITY` (38) | Tcb cptr rdi | `WRITE` | isolation | sound |
| `SYS_IOPORT_ENABLE` (31) | Tcb rdi + IoPort rsi | `WRITE` + `READ` | isolation; requested range must be covered by the *target's* root IoPort grants | sound |
| `SYS_POLICY_INJECT` (35) | Policy cptr rdi + Tcb cptr rdx | `WRITE` + `WRITE` | isolation; `rules.target_tid` must equal the cap-bound tid | sound — d-CG-1 fixed (corr/cnode-gates-d1) |
| `SYS_TCB_MIGRATE` (37) | Policy cptr rdi + Tcb cptr r10 | `WRITE` + `WRITE` | isolation; `rsi` tid must equal the cap-bound tid | sound — d-CG-1 fixed (corr/cnode-gates-d1) |

## 7. Device / VirtIO verbs

| Verb (ABI#) | cap | right | Extra gates | Verdict |
|---|---|---|---|---|
| `SYS_DEVICE_CLAIM` (70) | dest cptr rsi → CNode | — src | `WRITE` on dest | gate is the caller's **root profile**: only `SystemManager` roots may claim (not a rights check); installs IoMem + Interrupt + DmaDomain-authority + VirtioDevice window | sound — profile gate documented |
| `SYS_DEVICE_CFG` (75) | VirtioDevice cptr rsi | `WRITE` dir=write / `READ` dir=read | claim-owner identity must equal current thread | sound |
| `SYS_VIRTIO_BIND` (47) | dest cptr rdx → CNode | `WRITE` on dest | caller root `SystemManager` profile | sound |
| `SYS_INTERRUPT_MSI_BIND` (77) | VirtioDevice rdi + Notification rsi | `WRITE` + `WRITE` | claim-owner match; mints a `READ`-only Interrupt cap into caller's root out_slot | sound |
| `SYS_VIRTIO_SETUP_QUEUE` (41) / `NOTIFY` (43) / `SET_STATUS` (46) / `DMA_MAP` (48) / `DMA_UNMAP` (49) / `ROUNDTRIP_RESULT` (42) | VirtioDevice cptr rdi | `WRITE` | NOTIFICATION delivery also `cap_usable` | sound |
| `SYS_VIRTIO_READ_ISR` (44) / `GET_STATUS` (45) | VirtioDevice cptr rdi | `READ` | — | sound |
| `SYS_VIRTIO_BIND_ISR` (40) | none (kernel-internal choreo) | — | — | n/a |

## 8. VM / DMA verbs

| Verb (ABI#) | cap | right | Extra gates | Verdict |
|---|---|---|---|---|
| `SYS_VM_CREATE` (50) | Authority cptr rdi | `WRITE` (kind VmHosting) | dest CNode `WRITE` (rsi); one-Vm-per-grant (`AuthorityConsumed`); valid CDT | sound |
| `SYS_VCPU_CREATE` (51) | Vm rdi + dest CNode rsi | `WRITE` + `WRITE` | valid CDT | sound |
| `SYS_VM_DERIVE_GMEM` (59) | Vm rdi + dest CNode r8 | `GRANT` + `WRITE` | valid CDT | sound |
| `SYS_GMEM_MAP` (54) | GuestMemory rdi + Frame rsi | `WRITE` + `WRITE` | cross-root frame → `REVOKE`; valid CDT | sound |
| `SYS_GMEM_MAP_IOMEM` (74) | GuestMemory rdi + IoMem rsi | `WRITE` + `WRITE` | the IoMem object's `owner_cspace_root` must equal the caller's root; one extent ↔ at most one GuestMemory | sound |
| `SYS_GMEM_MAP_RANGE` (73) | GuestMemory rdi + window-CNode rsi + per-frame cptrs | `WRITE` + `WRITE` + `WRITE` each | valid CDT | sound |
| `SYS_GMEM_UNMAP` (55) | GuestMemory cptr rdi | `WRITE` | valid CDT | sound |
| `SYS_VM_INJECT_INTERRUPT` (56) / `SET_MSR_INTERCEPT` (57) / `SET_IO_INTERCEPT` (58) | Vm cptr rdi | `WRITE` | valid CDT | sound |
| `SYS_VCPU_RUN` (52) / `PAUSE` (53) / `KICK` (76) / `REGS` (71) | Vcpu cptr rdi | `WRITE` | valid CDT | sound |
| `SYS_DMA_DOMAIN_CREATE` (60) | Authority(DeviceDma\|VmHosting) or Vm cptr rdi | `WRITE` | dest CNode `WRITE` (rsi); valid CDT | sound |
| `SYS_DMA_MAP` (62) | DmaDomain rdi + Frame rsi | `WRITE` + `READ` (perm R) / `WRITE` (perm W) | valid CDT; rights-amplification check (frame rights must cover DMA perms); domain grant record | sound |
| `SYS_DMA_UNMAP` (63) / `QUIESCE` (61) | DmaDomain cptr rdi | `WRITE` | valid CDT | sound |
| `SYS_DMA_DOMAIN_GETFAULT` (66) | DmaDomain cptr rdi | `READ` | valid CDT | sound |
| `SYS_DMA_ATTACH_DEVICE` (64) / `DETACH` (65) | DmaDomain rdi + VirtioDevice rsi | `WRITE` + `READ` | valid CDT | sound |

## 9. No-cap verbs

`SYS_YIELD` (0), `SYS_PRINT` (4), `SYS_THREAD_ID` (5),
`SYS_THREAD_ARG0` (6), `SYS_PROCESS_EXIT` (72) take no capability and
operate on the calling thread only — excluded from the matrix.

## 10. Under-gated verbs — classification

- **d-CG-1 (defect, FIXED by corr/cnode-gates-d1): `SYS_POLICY_INJECT`
  and `SYS_TCB_MIGRATE` gated authority but not the target.** Pre-fix,
  every sibling TCB-mutating door required the target's `Tcb` cap with
  `WRITE` plus `ensure_tcb_target_isolation`, while these two mutated a
  thread named only by a global TID — a Policy-`WRITE` holder could
  reprioritize or move *any* thread cross-root. The corrective took the
  ABI-change route this audit deferred to: both doors now take a
  `Tcb`+WRITE cptr in a previously spare register word (`rdx` for 35,
  `r10` for 37), resolve the target `(idx, generation)` through
  `bound_tcb_thread_idx`, and apply `ensure_tcb_target_isolation`
  verbatim. The wire TID fields (`rsi` / `rules.target_tid`) survive
  only as fail-closed consistency checks against the cap's binding —
  never the lookup key (§13 amendment `cnode-gates-d1`).

- **SYS_CNODE_MOVE no-source-right: intentional (contract).**
  `move_cap_between_slots` documents the choice (`MOVE does not
  consult GRANT`). Residual noted: the verb relocates a GRANT-less
  cap into any dest CNode the caller holds `WRITE` on; if that dest
  CNode is itself reachable by a foreign domain (a shared interior
  CNode), MOVE acts as a delegation channel GRANT was meant to
  close. Not a defect at this contract revision — recorded so a
  future least-privilege pass can decide whether dest-WRITE-shared
  cnodes are ever a thing the system provisions.

- **SYS_CNODE_REVOKE rightless: intentional.** Blast radius is the
  caller's own derivation subtree only (the CDT sweep touches edges
  the caller's subtree derived; foreign subtrees cannot be named —
  the argument is a bare top-level slot in the caller's own root).

- **`SYS_VSPACE_MAP_FRAME` WRITE-for-readonly vs `SYS_FRAME_MAP`
  flag-derived: intentional asymmetry.** Both doors land the same PTE
  kind; FRAME_MAP is the finer-grained legacy door. VSPACE_MAP_FRAME's
  uniform `WRITE` is coarser but not weaker — a READ-only map through
  FRAME_MAP on a foreign frame still needs `REVOKE`, and same-owner
  READ maps are harmless (the holder can already read the frame).

## 11. Divergences closed vs `LEAST-PRIVILEGE.md` §3

The §3 enumeration was prose with five rows; the authoritative table
above replaces it (LEAST-PRIVILEGE.md now defers to this doc). The
divergences this audit closed:

1. **m-LP-1 (already corrected by corr/least-privilege-r1):** MOVE
   under source-`GRANT` — false; confirmed and pinned again here.
2. **d-CG-2 (doc omission):** `SYS_FRAME_MAP`/`SYS_FRAME_PROTECT`
   cross-owner `REVOKE` gate was unmentioned (the doc credited REVOKE
   only to `SYS_VSPACE_MAP_FRAME`).
3. **d-CG-3 (doc imprecision):** UNMAP/PROTECT's non-owner path needs
   `REVOKE` *and* selects only mappings the caller itself installed —
   "REVOKE on the non-owner path" alone overstated the sweep.
4. **d-CG-4 (doc omission):** the IPC deposit row omitted the
   Authority refusal, the device-binding OwningRoot confinement, and
   the `SharedFrame` refusal.
5. **d-CG-5 (doc omission):** `SYS_IRQ_ACK`'s claim-binding gate
   (`irq_ack_allowed`) was unmentioned.
6. **d-CG-6 (doc incompleteness):** the TCB, VirtIO/device, VM, and
   DMA verb families were absent from the table entirely — the matrix
   above is the complete enumeration.
7. **d-CG-1 (code defect, FIXED by corr/cnode-gates-d1):**
   POLICY_INJECT/TCB_MIGRATE targeted by raw TID without a per-target
   cap — both doors now gate the target's `Tcb`+WRITE cap plus
   isolation — §10.
