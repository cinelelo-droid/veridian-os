# External Review Brief — Phase 23.4 (R0.8 contract review)

**Engagement:** read-only external review of the Phase 23 contract work.
**Reviewer:** GLM-5.3.
**Pinned HEAD:** `e0658098` on `hoplite/parion-f1e092d0`.

## What you are reviewing

Three artifacts, produced in order:

1. `docs/ring0/R0_8_SURFACE_AUDIT.md` (23.1, `73bf7107`) — the evidence
   base: broker inventory, Ring-3 device doors, manifest↔platform join
   verdict, VCPU exits, sandbox provenance, GAP-23-1..9, DQ evidence.
2. `docs/ring0/R0_8_DRIVER_DOMAINS.md` (23.2, `f625e328`, amended 23.3)
   — the normative driver-domain contract: ownership model, claim op
   semantics, DDENV/inventory publication, lifecycle incl.
   `RevokeIndeterminate`, IRQ singleton rule, authority-cap model, VMM
   Ring-3 model, INV-DD-1..14, TCB split, evidence classes.
3. `docs/ring0/R0_E1_RING3_ABI_CONTRACT.md` amendments +
   `docs/ring0/decisions/ADR-0011-device-claim-and-authority.md`
   (23.3, `e0658098`) — the ABI encoding: `SYS_DEVICE_CLAIM`=70 (block
   70–79 Provisional), `SYS_ERR_DEVICE_*`=`MAX-11..15`,
   `CapType::Authority`=18, ownership/singleton gates on rows
   3/7/21/22/32/36/47/50/60, claim-anchor release path.

Context: `PLAN-PHASE23.md` (rulings R-23-1..4 + the ratified DQ table —
binding), `docs/ring0/ABI_POLICY.md`, and the audit findings
`AUDIT-EXTERNAL-PHASE22-2026-09-16.md` (Track-E context only).

## Review axes

### 1. Contract fidelity
Does `R0_8_DRIVER_DOMAINS.md` faithfully implement each ratified DQ row
in `PLAN-PHASE23.md`? Does every claim about existing source behavior
(the "current state" citations) match reality — re-derive against
`kernel/src` rather than trusting the doc? Any provenance obligation
from the surface audit §e dropped or weakened?

### 2. Internal consistency
Contradictions across the three artifacts: the contract's semantics vs
the encoded ABI rows (registers, error set, rights masks); ADR-0011's
rationale vs what was actually amended; R0_8 §11 tick marks vs the real
amendment text. Check the DDENV `cap_slot` corroboration story against
the §3.7 claim-window layout.

### 3. Soundness hunt (adversarial)
Try to break the ownership model from Ring 3 or from a malicious init:

- Delegation laundering: any path (COPY/MINT/MOVE, SEND-transferred
  caps, retype chains, foreign-untyped routes) that lands a
  device-resource cap in a non-owning root? The contract claims SEND
  cap transfer inherits the same gate — verify the claim is explicit.
- Creation bypass: can a declared device MMIO range be reached as IoMem
  without a claim (undeclared-range polarity, boot-installed untypeds,
  VIRTIO_BIND before/after a claim)?
- Generation games: stale-generation cap reuse after
  Revoked→re-claim; duplicate-delivery against one generation.
- Anchor/revoke edge cases: anchor cap itself delegated? Anchor revoked
  while DMA in flight (containment unconfirmed ⇒ indeterminate — does
  anything let init force `Revoked` early or resurrect authority)?
- `Authority` cap forgery: any non-claim issuance path?
- TCB-split honesty: is anything in the "kernel-enforced" column
  actually init-policy under the hood?

### 4. Encoding review
- Packed RDI `(ns<<56 | id)` vs the platform model's `DeviceId`
  variants — can every inventory entity be named? Namespace 2
  (authority records) vs §6's claim-against-virtualization-record.
- `SYS_ERR_DEVICE_*` band placement, collisions, twin-parity
  implications (Phase 24 must update both abi twins + the abi_gates
  pin — is that recorded?).
- Register deviations §3.6 item 9 vs the convention; reserved regs.
- Anchor-slot-in-caller-root asymmetry: caller-addressed target CNode
  vs caller-root anchor — coherent addressing model?

### 5. Evidence classes
§10 classification honest? Any host/TCG-provable claim that secretly
needs hardware, or vice versa?

### 6. Feasibility smell test for Phase 24
Anything in the contract that existing machinery cannot express and
that the contract fails to flag as needing new mechanism? (The anchor
CDT verdict is claimed verified against `cdt.rs`/`space.rs` —
re-derive it.)

## Output

Create exactly one file: `REVIEW-EXTERNAL-PHASE23-C1-2026-09-17.md` at
repo root. Format follows `REVIEW-EXTERNAL-PHASE22-C1-2026-09-16.md`:
verdict header; per-axis findings table (each finding: id, severity,
section refs, re-derived evidence); explicit verdict on contract
ratifiability — **CONFORMANT** (contract ratified; Phase 24
implementation may be planned) or **HOLD — CORRECTIVE CYCLE** (named
defects to fix first); read-only attestation.

## Rules

- Read-only: you may read anything and run read-only checks
  (`cargo check`, `rg`, `git`). You write exactly one file — the
  report. No other writes.
- The Windows `cargo test r01a-host` E0152 duplicate-lang-item failure
  is a known environmental (build-std) issue — note it if met, never a
  finding.
- Hardware-gated items are named deferrals by design (R-23-4); flag
  only if a deferral is mislabeled as provable.
- Nothing on faith: every "verified" verdict cites the source you
  re-derived it from.
