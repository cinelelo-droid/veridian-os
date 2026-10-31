# AGENTS.md — VeridianOS agent guidance

## Principal architectural document

**`kernel/docs/ARCH-DECISION-2.md`** is the ratified, binding target-architecture
decision (scaffolding model: Option 3 as mechanism, Option 2 as destination).
It supersedes the three-option framing and is the principal document to
consult for any critical architectural decision.

Its hard invariants are binding on all downstream work:

- **INV-SYM** — provider symmetry: native driver and driver-domain are
  indistinguishable behind `platform/broker`'s capability-mediated
  interface. Any device-facing resource delivered outside that interface
  is a violation.
- **CRIT-DECAY** — a Linux-hosted function migrates to native only when
  one of (a)–(d) holds; without (d) migration is not authorized.
- **INV-POSIX** — POSIX lives in user space, never in the kernel ABI.
- **F-16 elevation** — Phase-6 consumer MUST call `validate_rights_subset`
  and reject non-subset grants at declaration (fail-closed);
  `Capability::mint` retains `rights.mask` as defense-in-depth. F-16 is a
  hard Phase-6 gate.
- **ABI stability** — the native component ABI is UNSTABLE until Phase 8/9.

When a proposed change conflicts with ARCH-DECISION-2, the decision wins
unless a superseding ARCH-DECISION is ratified.

## Other decision records

- `docs/ring0/decisions/ADR-0001..0003` — ring0-specific ADRs (cptr
  identity, shared-frame lifecycle, MADT-driven SMP bootstrap).
- `kernel/docs/phase5/component-manifest/PHASE5-C4-SCOPE-DECISION.md` —
  Phase 5 / C4 closure under Option B (component-manifest inert, wiring
  deferred to Phase 6).
