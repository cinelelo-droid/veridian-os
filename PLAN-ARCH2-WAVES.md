# PLAN-ARCH2-WAVES — second-architect wave plan (post class-1 cycle)

Base: `hoplite/parion-f1e092d0` @ `ef139f7c` (class-1 chain merged — suite 4966/0/19, freeze PASS).
Lanes run on SWE-2 Max child sessions; the architect merges serially (last-module / last-row
successor re-aims are resolved at integration, never pre-staged).

## Wave 1 — review debt (parallel, read-only)

Every landed lane gets an adversarial review before the next cycle builds on it. Four
merged lanes have none:

| lane | reviews | branch | focus |
|------|---------|--------|-------|
| mm-rev-1 | a-mm-corr (`96ce96be`) | `rev/mm-1` | F-MM-1-1 affinity deletion → `vspace_recorded_live` over every CR3 switch path; reprotect atomicity; MAP_ANON bits |
| shell-r3-rev-1 | g22-r3-corr + U36 + G24 | `rev/shell-r3` | full `dispatch_line` re-entry census incl. trap delivery; getopts bounds; vars staging |
| class-rev-corr-rev-1 | a-class-rev-corr (`66ce378d`) | `rev/class-rev-corr` | set_cspace clear (lost grant?), CAP_MUTATION_EPOCH coverage, retry-exhaustion DoS |

## Wave 2 — correctives (gated on wave 1 verdicts)

One `corr/*` lane per REVISE verdict, each followed by its own `rev/*` lane (the standing
audit → corr → rev → rev-corr chain). SOUND verdicts merge directly.

## Wave 3 — audit-class-2 (second class-scoped cycle)

Closes audit-class-1's declared census gaps rather than re-sampling clusters:
- C9 unchecked arithmetic — exhaustive, not syscall-register-only (`+`/`-`/`*`/`<<` on
  wire/boot-derived values across kernel/src + userland crates; `checked_*`/`wrapping_*`
  classification per site).
- C7 magic literals — all width/capacity literals, not only the recorded signatures.
- C14 doc/code drift — symbol citations and prose claims, not only line numbers.
- New class C15 — epoch/generation revalidation parity (the class-1 chain's own residual
  shape: every capture→release→re-acquire window across CAP_SPACE/THREADS/CORE_QUEUES).

## Wave 4 — 1.x implementation (after waves 1-3 are green)

Ordered by the post-1.0 direction note (`docs/ring0/R0_14_DIRECTION_1.X.md`):
1. **U-5 / ASSIST contract v2 note** — pull-arm generation/epoch tag + `ask` bounded-stale
   drain (latent twin hazard; same class as C15). Userland + shared wire, amendment-backed.
2. **m-38-2 / D-1** — DDENV corroborate-vs-mint precondition divergence; first 1.x ABI
   amendment (§8 gate), paired with R0.1B.4 shared-memory ABI scoping (cap type 12).
3. **U-2** — registry lease/withdrawal sweep (hygiene; R-U-7 owner).
4. **U-4** — kernel debug print gate/throttle over a claimed UART.
K-parked rows (R0.2B, R0.3, R0.4, R0.7) stay parked — user-owned hardware (DQ-RM-6).

## Standing rules

Refusals of §6 of the direction note stand. Each lane: one commit, own report + pins +
ledger row + sidecar, gates (host suite from /tmp, abi-freeze, cargo check), no PR.
