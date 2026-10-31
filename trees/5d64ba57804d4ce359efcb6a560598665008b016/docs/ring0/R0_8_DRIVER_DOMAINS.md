# R0.8 — Driver-Domain & Ring-3 Delivery Contract

**State:** normative design contract, Phase 23.2. Implements the ratified
DQ-23-1..7 decisions (`PLAN-PHASE23.md`, committed `f0168d9`) on the
evidence base of `R0_8_SURFACE_AUDIT.md` (`73bf7107`). Nothing here is
implemented yet — Phase 23.3 maps each element to an existing ABI row or
files an A-20-1 amendment; implementation follows in a later phase.

**Baseline:** `hoplite/parion-f1e092d0` @ `f0168d9d`. Source anchors cite
the audit memo (`AUDIT §a–f`) rather than repeating its line anchors; ABI
rows cite `R0_E1_RING3_ABI_CONTRACT.md` (`ABI §n`) without re-specifying
them.

**Evidence boundary (R-23-4):** this contract specifies semantics and
kernel-enforcement points. It claims nothing about real passthrough, real
IRQ lines, IOMMU programming, or real `vmlaunch`/`vmrun` — those remain
named hardware-gated deferrals (§10).

**Binding provenance (audit §e):** the sealed-sandbox invariants are
contractual obligations — device-broker-core typestate honesty
(`Failed` is terminal; `Revoked→Provisioned` re-provisioning bumps the
generation), INV-SYM as the cap-level delivery counterpart, platform-model
PM-I020 interval rules + PM-INV-010..022 inventory bounds, and GCP-6
grant/revoke lifecycle including indeterminate-revoke honesty.

---

## 1. Ownership model (DQ-23-1 — ratified: creation AND delegation)

### 1.1 The ownership relation

The kernel maintains a single authoritative **device-ownership table**,
keyed by `DeviceId` (platform-model identity — PM-INV-021 uniqueness):

```text
owns(DeviceId, claim_generation) -> OwningRoot
```

where `OwningRoot` is the identity of a CSpace root (the registry identity
of the domain's root CNode, generation-exact per ABI §8). The table lives
in the broker/platform layer and is consulted only under `CAP_SPACE` — the
existing funnel that already serializes every cap creation and delegation
(AUDIT §c).

A resource *belongs to* the device that declares it; a cap *covers* a
device resource when its authority range intersects a declared resource
record (§1.2). Every cap covering a device resource is a **device-resource
cap** and carries an implicit `(DeviceId, claim_generation)` binding —
the cap-level counterpart of the sandbox's `(device, generation)` session
check (`receive_mmio`/`receive_irq`).

### 1.2 Resource-bearing platform inventory (Phase-24 data-model mandate)

The ownership model is unenforceable on the current `PlatformDevice`
(GAP-23-2: no resource fields). This contract mandates the extension; the
schema lands in Phase 24 and must satisfy:

- `PlatformDevice` gains a bounded resource list (PM-INV boundedness):
  - **MMIO windows** — `[(phys_base, len)]`, each satisfying PM-I020
    (non-empty, non-overflowing) and globally non-overlapping with every
    other device's windows (PM-INV-022 discipline applied to phys space).
  - **IRQ identities** — declared `InterruptSource` values the claim may
    deliver (singleton lines; §5).
  - **DMA scope** — the IOMMU unit/scope the device resolves to
    (PM-INV-022 exactly-one-unit resolution), or `None`.
  - **Authority records** — non-device grants a domain may claim
    (§6): at minimum the virtualization grant.
- Manifest authoring must become resource-bearing. Today the canonical
  manifest is MADT-only — CPUs + IOAPICs (AUDIT §c); the contract requires
  a declared device to carry its resources, so inventory sources (ACPI/
  PCI/platform tables) are a Phase-24 authoring decision. The framebuffer
  and the slot-20 reserved page — the only IoMem-reachable ranges today
  (AUDIT §b) — MUST be representable: undeclared foreign-untyped ranges
  remain retypeable (they carry no device authority), but any range the
  platform declares as a device resource falls under ownership gating.
- The inventory is **frozen before user space** (the existing S8 install
  point, `wiring::install_from_madt`/`broker_init`) and immutable for the
  boot session. Declaration/consume conflicts surface as errors, never
  silent drops (PM-I026 / F-16 discipline).

### 1.3 Creation gates

**No device-resource cap may exist without a claim.** Every creation
funnel consults the ownership table:

| Creation path | Gate |
|---|---|
| `SYS_RETYPE` → IoMem (ABI §3.1 row 3) over a range intersecting a declared device MMIO window | allowed only into a CSpace whose root owns the device *and* whose claim generation is current; otherwise fail-closed `u64::MAX` |
| `SYS_VIRTIO_BIND` (ABI §3.2 row 47) | claim-equivalent for handoff-table devices: binds ownership of the named device to the destination root; rejected when already owned by another root. The mint-once latch stays as the mechanism, now ownership-backed |
| `SYS_DMA_DOMAIN_CREATE` (ABI §3.5 row 60) | authority cap must carry a grant class the claim issued (§6) — an unclaimed authority cannot exist |
| The claim op (§2) | is itself the primary issuance path; its installed caps are born inside the ownership table |
| `SYS_VSPACE_MAP_FRAME` (row 30), `SYS_IOPORT_ENABLE` (31), `SYS_INTERRUPT_BIND` (32) | unchanged creation gates — these *consume* caps; their authority comes from the cap, whose existence was already gated. (IRQ bind gains the singleton rule, §5.) |

Undeclared ranges are unaffected: retyping an undeclared foreign untyped
to IoMem stays legal — it produces a cap with no device binding, usable
for mapping but conferring no device authority.

### 1.4 Delegation gates

`CNODE_COPY` / `CNODE_MINT` / `CNODE_MOVE` (ABI §3.1 rows 7, 21, 22) of a
device-resource cap to a CSpace whose root does not own the bound device
under the current claim generation → **reject** (fail-closed `u64::MAX`).
This closes the audit's bypass path (AUDIT §f, DQ-23-1 row): ownership
cannot be laundered by copying an existing cap into an unprivileged
domain. Named concretely (23.3, resolving the 23.2 naming debt): a
**domain is exactly one CSpace root** — the `OwningRoot` recorded at
claim is the target CNode's root, and legal delegation stays inside that
root's CSpace (dest CNode's root == OwningRoot). There is no multi-root
domain notion in R0.8: a helper domain needing device access is a
SystemManager policy matter (its own claim or a Shared shape per §1.5),
not a delegation exception.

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

Rights degradation on legal delegation follows existing `mint` semantics
(intersect, `GRANT`-gated); range subdivision for IoPort/Interrupt keeps
its existing rules (§5 makes singleton explicit for bind).

### 1.5 Exclusive vs Shared (GAP-23-9)

`DeviceAccess::Exclusive` — at most one live claim generation per device;
a second claim while any generation is live or indeterminate → typed
error. `DeviceAccess::Shared` — multiple concurrent owning roots are
legal **only where the contract names the sharing shape**: today no
device class has a ratified shared shape, so Shared is declared-but-
unimplemented policy surface; a Shared claim resolves like Exclusive
until a per-class sharing row is amended in. Declared exclusivity that
the kernel cannot enforce is a contract violation — the ownership table
makes it enforceable.

---

## 2. The claim operation

One new syscall is ratified in principle (R-23-2 gap proven by
GAP-23-3/23-4). This section fixes its **semantics**; number, registers,
and error codes are decided in 23.3 as an A-20-1 amendment.

### 2.1 Inputs

- `DeviceId` (or inventory-authority identifier, §6) — the claim target,
  packed as `(namespace, id)` — the R0_E1 §3.7 encoding.
- Target CNode cptr + base slot — a contiguous **slot window** in the
  target CSpace receiving the installed caps; window size is fixed by the
  device's resource record count (contract layout, §3.1).
- **Anchor slot** in the *caller's* root CNode — the claim deposits a
  revocable claim-anchor cap there (an `Authority` cap of grant class
  `BROKER_FACING`, §6), and every installed cap derives **CDT-child of
  the anchor**. `CNODE_REVOKE(anchor)` is therefore the release path —
  §4.2 step 3 made mechanically concrete: one revoke cascades the whole
  generation. (CDT verdict, verified 23.3: the derivation tree is a
  global structure — `mint_cap_to_cnode_slot` already derives
  cross-CNode children, `cdt.revoke` frees the subtree, and the
  `revoke_cap_in_slot` sweep removes invalid caps from *every* CNode —
  so a single-anchor cascade of the installed generation is expressible
  with existing machinery. No STOP.)
- Requested access (`Exclusive`; `Shared` per §1.5).

### 2.2 Installed set — atomic

On success the claim installs, in the named slot window, generation-exact
caps bound `(DeviceId, claim_generation)`:

| Window entry | Cap installed | Content |
|---|---|---|
| MMIO caps (0..n) | IoMem, one per declared MMIO window | exact `(phys, len)` of the record — the new *source* that closes GAP-23-3 (no untyped round-trip; the kernel mints IoMem directly under ownership) |
| IRQ cap | Interrupt, **singleton** per declared source | exact declared line(s); multi-source devices produce one singleton cap per source |
| DMA authority | `DEVICE_DMA` Authority cap (type 18, §6) | per DQ-23-6 / **23.3 direction C** — uniform rule: *claims deliver authority, never domains.* The claimed domain runs `SYS_DMA_DOMAIN_CREATE` itself; the issued cap is pre-associated with the device's DMA scope — the production path `issue_dma_attachment` lacked |
| Device handle | `VirtioDevice`-typed pure device handle (§6) | non-authority; identity + generation exact |
| Authority caps | per §6 grant classes, when the claim carries them | e.g. VM_HOSTING for the virtualization record |

Issuance is single-shot per claim generation — the INV-SYM counterpart:
exactly one valid grant set per resource kind per generation; duplicate
delivery against the same generation is rejected.

### 2.3 Failure atomicity

All-or-nothing: any failure (unknown device, already-owned, exhausted
inventory bounds, slot-window occupied, target CNode unwritable) installs
**zero** caps and creates **no** ownership record. A partially populated
window is never observable — installation either commits the whole set
under `CAP_SPACE` or rolls back before publication.

### 2.4 Caller

`SystemManager` profile only — the claim is init's provisioning verb. A
non-SystemManager root calling claim → fail-closed. Sub-domain
association (a driver domain *spawned by* init into which init claims) is
the normal shape: init claims into the child's CSpace; the child's root
becomes the `OwningRoot`.

### 2.5 Generation-exact issuance

Every installed cap and the ownership record share one claim generation,
bumped on each `Revoked→Provisioned` re-claim (§4.4). Stale-generation
caps — e.g. a delegated copy surviving teardown — fail their resource
verbs with typed errors, never alias the new generation.

### 2.6 Re-claim of an owned device

- Live generation, other root → typed error (ownership conflict).
- Live generation, same root → typed error (duplicate claim — INV-SYM
  single-delivery), not idempotent success.
- Indeterminate generation (§4.3) → typed error (cleanup unconfirmed).
- `Revoked` (cleanup confirmed) → legal; new claim, new generation.
- `Failed` → typed error, terminal (§4.1).

---

## 3. Declarative channels (DQ-23-2 — ratified: spawn-time, two channels)

Both channels are **declarative publication**: data delivered by mapping
and entry registers, no query syscalls.

### 3.1 The child environment block (DDENV)

The driver learns its concrete resources from a contract-defined,
versioned environment block — not by introspecting caps (a cap's
`object_ref` is not Ring-3-readable; AUDIT §f/DQ-23-2):

```text
DDENV := {
    version, device_count,
    device[i] := {
        device_id, class, access, claim_generation,
        mmio_count, mmio[j] := { phys_base, len, cap_slot },
        irq_count,  irq[k]  := { declared_source_line, cap_slot },
        dma_authority_slot, handle_slot
    }
}
```

- The loader maps DDENV read-only into the child's VSpace at spawn and
  delivers its address via the existing entry-register convention
  (initial `RDI` — the `create_user_thread` rdi/rsi/`user_arg0` channel
  already exists; `SYS_THREAD_ARG0` remains the read-back door).
- `cap_slot` values name the claim-installed window slots (§2.2), so
  every DDENV entry is corroborated by an actual cap; a DDENV entry
  without its cap present is a loader bug, fail-closed at the driver.
- Layout is contract-frozen like `shared/src/slot_layout.rs` —
  versioned, never silently extended.

### 3.2 Init-facing platform-inventory publication

The kernel publishes the claimable subset of the platform inventory to
init's boot environment: a read-only page (or bounded page set) mapped
into the SystemManager VSpace at boot, containing the resource-bearing
device records of §1.2 plus authority records (§6). This is how init
learns which `DeviceId`s exist to resolve `DeviceCapabilityRequest`s
against — the manifest↔platform join record the audit found missing
(GAP-23-1/2) now exists as *data the contract defines*:

- Request-side join: `DeviceClass`/`DeviceAccess` resolve to
  `DeviceType`/resource records by a contract-named class mapping +
  instance selector — the abstract request gains a concrete resolution
  target.
- Publication is boot-frozen with the inventory (§1.2); init gets no
  device-query syscall.

---

## 4. Lifecycle

### 4.1 Broker typestate as observed from Ring 3

```text
Unprovisioned --claim--> Bound --first-delivered-cap-use--> Active
Bound/Active --revocation-complete--> Revoked --claim--> Bound(new gen)
Bound/Active --containment-failure/fatal--> Failed   [terminal]
```

- `Unprovisioned`/`Provisioned` are kernel-internal phases of the claim
  op; a Ring-3 domain first observes `Bound` (caps installed, session
  bound to its root).
- `Bound→Active` fires on the owning domain's first use of a delivered
  resource cap (first `INTERRUPT_BIND`, first `VSPACE_MAP_FRAME` of a
  claimed IoMem cap, first DMA map on the claimed domain) — an observable
  kernel event, no new surface.
- `Failed` is **terminal** (device-broker-core honesty): no re-claim, no
  promise of Failed→reuse. Only a hardware reset path (none exists;
  hardware-gated) could clear it.
- `Revoked` is re-claimable via generation bump — ratified sandbox
  behavior, adopted.

### 4.2 Driver-death ↔ broker coupling (GAP-23-8 — the defined link)

The observable coupling events, in order:

1. Driver fault → fault model delivers to the domain's bound handler
   (ABI §6) → SystemManager observes driver death (fault notification or
   CSpace teardown).
2. SystemManager performs `SYS_DMA_DOMAIN_QUIESCE` (row 61) on the
   claimed domain — fail-closed `Quarantined` semantics already ratified.
3. SystemManager revokes the claim's **anchor cap** via
   `CNODE_REVOKE(anchor)` — the whole installed generation is CDT-child
   of the anchor, so one revoke cascades every delivered cap
   (resource caps, handle, authority caps); or process teardown does it
   via CSpace destruction.
4. **Kernel transition rule:** when (a) every delivered cap of the claim
   generation is dead *and* (b) DMA containment is confirmed
   (quiesce + R-19-3 drain complete), the broker moves the device to
   `Revoked`. Containment unconfirmed ⇒ the generation is
   *indeterminate* (§4.3), not revoked.
5. Re-provisioning (`Revoked→` claim) and respawn are SystemManager
   policy — the kernel guarantees only that no stale-generation cap
   survives into the new generation.

### 4.3 Indeterminate revoke (GCP-6 — adopted verbatim)

Cross-domain revocation is **never** modeled as synchronous certainty:

- Local authority removal precedes everything — the revoking domain loses
  the caps first; the device-generation record enters
  `RevokeIndeterminate` until cleanup confirmation.
- `RevokeIndeterminate` **never restores authority** and blocks re-claim
  (§2.6). A late confirmation can only move the record to `Revoked`.
- Confirmation = cap-death + containment (§4.2 rule 4). Absent an IOMMU
  backend, containment is `containment_confirmed=false` → generations
  under active DMA stay indeterminate — honest, fail-closed, and the
  hardware-gated row of §10.

### 4.4 Re-provisioning legality

`Revoked → claim` is legal and bumps `claim_generation`; every cap of the
old generation is permanently stale (generation-exact identity, ABI §8).
The new claim's DDENV carries the new generation — a respawned driver can
distinguish its own instance from the dead one's.

---

## 5. IRQ semantics (DQ-23-3 — ratified with the singleton row)

- **Singleton-bind requirement (new contract row):**
  `SYS_INTERRUPT_BIND`/`SYS_IRQ_ACK` require an Interrupt cap whose range
  is exactly one line (start == end). A multi-line range cap → fail-closed
  reject; the silent-start-only behavior the audit found (GAP-23-5) is
  contractually removed. Multi-line authority is mint-subdivided into
  singletons first — existing `mint` range subdivision is the mechanism.
- **Declared-source-only routing:** a claim delivers only the
  `InterruptSource`s the device declares (the `deliver_irq` /
  `IrqNotDeclared` discipline at cap level). Binding a line outside the
  delivered singletons is impossible — no cap exists for it.
- **Fixed configuration (current, honest):** bind programs the IOAPIC
  masked, fixed/physical/edge/active-high/dest-APIC0; delivery signals
  the bound Notification (badge = IRQ), `IRQ_ACK` unmasks
  (mask-on-arrival → ACK is the flow-control rule, ABI §7).
- **Deferrals (unchanged, hardware/policy-bound):** trigger/polarity
  selection, destination/affinity control, shared lines, MSI/MSI-X
  delivery — `PciMsi`/`PciMsiX` sources exist in the model but have no
  door; a claim declaring them delivers no IRQ cap until a contract
  amendment names the MSI path.

---

## 6. Authority-cap model (DQ-23-5 — ratified: split the authority)

The tagged-`VirtioDevice` overload is retired. The contract defines a
dedicated kernel-issued **authority cap** with a **grant-class
discriminator**:

| Grant class | Issued by | Authorizes |
|---|---|---|
| `VM_HOSTING` | claim against the inventory's virtualization record (§1.2 authority records; the manifest's CPU nodes carry VMX/SVM capability) | `SYS_VM_CREATE` (row 50); `SYS_DMA_DOMAIN_CREATE` |
| `DEVICE_DMA` | device claim, when the device declares DMA scope | `SYS_DMA_DOMAIN_CREATE` (domain creation authority for the claimed scope) |
| `BROKER_FACING` | every claim — deposited as the **claim anchor** in the caller's root CNode (§2.1) | broker/claim mediation: held only by the claiming SystemManager; never installed into a driver domain's window; revoking it releases the claim |

Properties — all kernel-enforced:

- **Issuance exclusivity:** authority caps are born only inside the
  claim/provisioning path. No other door creates one.
- **Non-retypeable:** `SYS_RETYPE` cannot produce an authority cap.
- **Mint-once:** each claim issues each grant class at most once per
  generation (INV-SYM at authority level).
- **Generation-exact:** bound to `(record, claim_generation)`; stale
  generations fail typed.
- **Non-delegable:** COPY/MINT/MOVE of an authority cap is rejected —
  stronger than §1.4's owner-scoped delegation; authority never moves
  between roots at all.

`VirtioDevice` returns to a **pure device handle** — identity +
generation, authorizing the 40–48 device verbs and serving as the
`ATTACH`/`DETACH` device argument (rows 64/65 keep the device-handle
requirement). Consequences for existing rows:

- `SYS_VM_CREATE` (row 50): authority argument becomes the `VM_HOSTING`
  authority cap — same mint-once claim semantics, distinct type.
- `SYS_DMA_DOMAIN_CREATE` (row 60): accepts `DEVICE_DMA` or `VM_HOSTING`.
- **Today's gap, now the defined path:** no production caller issues any
  VM/DMA authority (GAP-23-4; `register_vm_authority` /
  `bind_vm_authority_to_cnode_slot` are test-only). This contract makes
  the claim op that issuance path — `VM_CREATE`/`DMA_DOMAIN_CREATE`
  become reachable exactly when a domain holds the claimed grant.

---

## 7. VMM Ring-3 model (DQ-23-5)

### 7.1 The `vcpu_run` loop

Normative loop over the ratified exit contract (ABI §3.4 row 52,
§3.6 item 7; exit classes per AUDIT §d — this contract does not
re-specify the 14-class RDX/R8/R9 encoding):

1. `VM_DERIVE_GMEM` → `GMEM_MAP` frames at GPAs → `VCPU_CREATE` → program
   intercepts (`VM_SET_IO_INTERCEPT`, `VM_SET_MSR_INTERCEPT`).
2. `VCPU_RUN` blocks the runner thread; on exit, dispatch on `RDX` kind:
   `Io`/`Msr`/`Cpuid` handled in-VMM or routed to a device model;
   `EptViolation`/`Npf` resolved against guest-memory and model policy
   (no instruction-length or region-id is delivered — the VMM decodes
   from guest memory; this is **intentional**, recorded here rather than
   amended);
   `Exception`/`ExternalInterrupt`/`Timer`/`Halt`/`Pause`/`Shutdown`/
   `Debug`/`InvalidInstruction`/`NestedPagingFailure`/`Unknown` per VMM
   policy.
3. `VM_INJECT_INTERRUPT` / intercept reprogramming, then resume.
4. No async channel and no exit deadline exist — a paused VMM learns of
   pending device work only via Notification + inject on next entry
   (AUDIT §d). Ratified as provisional-surface limitation; an irqfd-like
   door would be an amendment, not assumed here.

### 7.2 Device models as separate Ring-3 domains (R-23-3)

- Device models are ordinary driver domains: spawned by SystemManager,
  provisioned by claim (for pass-through-facing resources) and by IPC
  endpoints/notifications to the VMM domain. The kernel sees only caps —
  the VMM↔model protocol (virtqueue-doorbell calls, completion signals)
  is Ring-3 policy over Endpoint/Notification (ABI §3.1 IPC rows), not
  contract surface.
- virtio-core obligations (EN-03 no raw pointers, typed errors on guest
  input, no silent success, PQ-00 packed-queues-gated) bind the **model
  crates**, not the kernel — recorded here as the consumer contract.

### 7.3 Guest memory for device models — SharedFrame disposition

**Decision: the R0.1B.4 `SharedFrame` deferral STANDS.** A model domain
reaches guest memory through **delegated Frame caps**: the VMM domain
holds the guest-RAM Frames it installed via `GMEM_MAP` and delegates
copies (rights-degraded as policy dictates) to the model domain, which
maps them with `VSPACE_MAP_FRAME`. No new type, no new door — the
existing cap machinery carries it.

**Honesty row this forces:** a delegated Frame exposes host-physical
backing to the model domain — the model is in the guest-RAM TCB at the
same privilege class as the VMM for every frame it holds. Per-device GPA
scoping is VMM-side delegation policy (delegate only the frames a model
needs), not a kernel boundary; in practice virtqueue access makes models
broadly trusted for guest memory. `VM_DERIVE_GMEM` into a model's CNode
is *not* a memory path — no door maps a GuestMemory into a local VSpace.
If a future phase needs kernel-enforced GPA scoping for models, that is
the SharedFrame amendment — flagged as a contract-level architect
decision, not made here.

---

## 8. Security invariants

| ID | Invariant | Enforcement point |
|---|---|---|
| INV-DD-1 | No device-resource cap exists without a live claim generation | creation gates §1.3 under `CAP_SPACE` |
| INV-DD-2 | Exclusive ⇒ ≤1 live/indeterminate generation per device | ownership table, claim op §2.6 |
| INV-DD-3 | Device-resource caps never reach a non-owning root | delegation gates §1.4 — CNode verbs **and** IPC deposit (`deposit_ipc_caps_transactional`) |
| INV-DD-4 | Installed caps are `(device, generation)`-exact; stale generations fail typed | generation-exact identity (ABI §8) + claim record |
| INV-DD-5 | Claim is all-or-nothing; partial windows unobservable | single `CAP_SPACE` commit/rollback §2.3 |
| INV-DD-6 | IRQ delivery only on declared singleton sources; bind requires singleton caps | §5 + `deliver_irq` declared-source rule |
| INV-DD-7 | MMIO windows globally non-overlapping across claims | inventory non-overlap (PM-INV-022) + `issued_mmio` discipline |
| INV-DD-8 | DMA teardown: quiesce + containment precede `Revoked`; indeterminate never restores authority | §4.2/§4.3 (R-19-3 drain + `Quarantined`) |
| INV-DD-9 | `Failed` is terminal | broker typestate (device-broker-core) |
| INV-DD-10 | Authority caps: claim-issued only, non-retypeable, mint-once, non-delegable | §6 |
| INV-DD-11 | DDENV/inventory publication is read-only, boot-frozen, versioned | §3 |
| INV-DD-12 | Undeclared ranges carry no device authority (retype-legal ≠ device-authorized) | §1.3 declared-range polarity |
| INV-DD-13 | Re-claim during live or indeterminate generation fails | §2.6, §4.3 |
| INV-DD-14 | No Ring-3 query syscall for inventory/env — declarative channels only | §3 (zero new surface beyond claim) |

## 9. TCB split (DQ-23-7 — ratified)

| Kernel-enforced (a malicious init cannot violate) | SystemManager policy (init's discretion) |
|---|---|
| Ownership table: exclusivity, claim-gated creation, ownership-checked delegation (INV-DD-1..5, 13) | **Which** domain gets which device — assignment decisions |
| Type/rights checks, W^X, IoMem/RAM polarity, untyped watermark, generation-exact identity, mint-once, singleton-IRQ bind (ABI §4/§8 + §5) | Respawn/restart policy after driver death |
| Declared-source IRQ routing, inventory non-overlap, fail-closed declaration gates (F-16) | DDENV contents are *published* by init — it can lie to its own children about values it legitimately installed, but cannot fabricate caps: every DDENV claim is corroborated by a real cap (§3.1) |
| Authority-cap issuance exclusivity + non-delegability (INV-DD-10) | Model-domain trust assignment (§7.3 — delegating guest-RAM Frames is init's/VMM's policy call) |
| Indeterminate-revoke honesty — init cannot force a device to look `Revoked` before containment confirms (INV-DD-8) | |

A malicious init can violate only the policy column: starve domains,
mis-assign devices within its authority, or refuse respawns. It cannot
break exclusivity, forge device-resource caps, delegate across ownership,
or fabricate authority — those are kernel rows. **Nothing in this
contract removes init from the TCB**; it narrows what init can break.

---

## 10. Evidence classification

| Class | Invariants / elements |
|---|---|
| **Host-provable** (source + host tests, no emulation) | ownership-table semantics, creation/delegation gate logic, claim atomicity, generation-exactness, singleton-bind reject, DDENV layout, authority-cap properties, typestate transition rules, indeterminate-revoke state machine — all pure registry/table logic |
| **TCG-provable** (emulated boot) | end-to-end claim→DDENV→driver-boot path; IRQ bind→notify→ack on the emulated IOAPIC; driver-fault→quiesce→revoke→reclaim cycle; VMM loop on the model/backend-stub path |
| **Hardware-gated** (named deferrals, R-23-4) | real PCI enumeration/BAR discovery feeding the inventory; real MMIO device behavior behind claimed IoMem; level-trigger/MSI delivery; IOMMU programming + `containment_confirmed=true`; real `vmlaunch`/`vmrun` exit delivery; `Failed` recovery via hardware reset |

TCG success is never evidence for the hardware-gated rows — the Phase-22
boundary discipline (F-22-11's TCG-clears-DF lesson) applies: emulation
can mask exactly the paths this contract defers.

---

## 11. Open items for 23.3 / deferrals

For the ABI decision record (each becomes an existing-row mapping or an
A-20-1 amendment) — **all seven landed in Phase 23.3 / ADR-0011:**

1. ~~**Claim op**: number, register map, typed-error set,
   classification.~~ → **LANDED:** `SYS_DEVICE_CLAIM`=70, §3.7 block
   70–79 Provisional; `SYS_ERR_DEVICE_*` = `MAX-11..15`.
2. ~~**Authority cap**: `CapType` discriminant + grant-class
   encoding.~~ → **LANDED:** `CapType::Authority`=18, grant class in
   `object_ref` (1=VM_HOSTING, 2=DEVICE_DMA, 3=BROKER_FACING anchor),
   rights `R|W`, non-retypeable/non-delegable/mint-once.
3. ~~**`INTERRUPT_BIND`/`IRQ_ACK` singleton requirement**.~~ →
   **LANDED:** rows 32/36 amended (multi-line → `u64::MAX`).
4. ~~**`SYS_VM_CREATE`/`DMA_DOMAIN_CREATE` authority rows**.~~ →
   **LANDED:** rows 50/60 re-pointed to `Authority` grant classes;
   64/65 noted pure-handle.
5. ~~**`SYS_VIRTIO_BIND` ownership-check row**.~~ → **LANDED:** row 47
   claim-equivalent ownership.
6. ~~**`SYS_RETYPE` IoMem declared-range gate**.~~ → **LANDED:** row 3.
7. ~~**Delegation-gate rows** for `CNODE_COPY`/`MINT`/`MOVE`.~~ →
   **LANDED:** rows 7/21/22 (ownership gate + Authority non-delegable).

Named deferrals carried forward: MSI/MSI-X door, IRQ trigger/polarity/
destination control, shared-IRQ semantics, Shared-access per-class
shapes (§1.5), SharedFrame for GPA-scoped model access (§7.3 — flagged
architect-level if ever lifted), async VMM event channel / exit deadline,
`Failed` hardware-reset path, real-inventory authoring sources (Phase 24).

---

*Normative sources: `PLAN-PHASE23.md` (ratified DQ table — binding),
`docs/ring0/R0_8_SURFACE_AUDIT.md` (evidence base + provenance),
`docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` (cited ABI rows), sealed
sandboxes `device-broker-core` @ `143fb827`, `veridian-platform-model`,
`virtio-core`, `guest-control-proto` (invariant obligations §e).*
