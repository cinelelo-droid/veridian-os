# External Review Brief — Phase 23.6 (C2 verification review)

**Engagement:** read-only verification of the C1 corrective cycle.
**Reviewer:** GLM-5.3.
**Pinned HEAD:** `abc4040f` on `hoplite/parion-f1e092d0`.

## Scope

Your C1 review (`REVIEW-EXTERNAL-PHASE23-C1-2026-09-17.md`) returned
HOLD — CORRECTIVE CYCLE with four findings. The corrective commit is
`abc4040f` (`f07c34cb..abc4040f`, contract-space only). Your job:
verify each finding is closed at the pinned HEAD, then re-run the
soundness hunt for any bypass the corrective itself introduced.

## Closure targets

- **F-23-01 (gating — IPC delegation bypass):** the ownership gate must
  now name the IPC channel. Expected landings:
  `R0_E1_RING3_ABI_CONTRACT.md` rows 1/33/34 auth column + the §8
  IPC-transfer paragraph; `R0_8_DRIVER_DOMAINS.md` §1.4 new paragraph +
  INV-DD-3 enforcement point; `ADR-0011` C1 note. Rule required:
  device-resource caps deposit only when receiver root == OwningRoot;
  `Authority` never transfers; fail-closed `u64::MAX` pre-commit, no
  partial deposit; same-root transfer stays legal. Verify against the
  real funnel `kernel/src/cap/space.rs:3580`
  `deposit_ipc_caps_transactional` — confirm the contract's
  pre-commit/fail-closed claim matches what that code can deliver.
- **F-23-02:** §2 band `..= u64::MAX-10` → `..= u64::MAX-15`; sweep for
  other stale band references.
- **F-23-03:** R0_8 §1.4 citation now reads rows 7, 21, 22.
- **F-23-04:** RDI bits 55:48 reserved-zero → `SYS_ERR_CLAIM_INVALID`,
  stated in row 70 and §3.6 item 9.

## Regression hunt

Re-check for new holes opened by the corrective:

- Does the IPC gate text accidentally block legitimate transfers
  (same-root, non-device caps, boot-installed undeclared IoMem)?
- Is "receiver root == OwningRoot" determinable at deposit time under
  the existing funnel — or does the contract promise a check the code
  shape can't evaluate (e.g. reply-caps in REPLY_RECV where the
  "receiver" is the reply target)?
- Any remaining ungated channel: does anything else deposit caps into
  a foreign CSpace (spawn/loader paths, fault snapshot, DMA attach)?
- Consistency: do the amended rows still cohere with §3.7, INV-DD-1..14,
  and the TCB split?

## Output

Create exactly one file `REVIEW-EXTERNAL-PHASE23-C2-2026-09-17.md` at
repo root, same format as C1: verdict header; closure table
(verified-closed / still-open per finding, with re-derived evidence);
regression section; explicit contract-ratifiability verdict —
**CONFORMANT** (contract ratified; Phase 24 may be planned) or
**HOLD — second corrective cycle**; read-only attestation.

## Rules

Read-only except the report file. The Windows `cargo test r01a-host`
E0152 failure is environmental — not a finding. Hardware-gated
deferrals are by design (R-23-4); flag only mislabeled provability.
Nothing on faith — cite what you re-derived.
