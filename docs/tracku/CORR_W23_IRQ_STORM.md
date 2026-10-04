# W23-IRQ-STORM CORR -- corrective closure of
# rev-w23-irq-storm

Lane `corr/w23-irq-storm`. Closes all three findings of the
hostile review `rev-w23-irq-storm`
(`docs/reviews/REVIEW-W23-IRQ-STORM.md` -- REVISE
0c/0M/1m/2n; review of impl `feat/w23-irq-storm`, merged
inside the fused tip `6c39bde8a`). Branched
`corr/w23-irq-storm` off `origin/wave1/integration` tip
`6c39bde8a` (the review merge is inside). Every
`defect_*_w23is_rev*` pin flips green with zero edits to
`kernel/tests/r01a-host/src/r_rev_w23_irq_storm.rs` and zero
edits to the review doc's findings (append-only corrective
addendum).

## Per-finding closure

- **F-W23IS-REV-1 (m) -- the stale narration now describes
  the outcome-gated contract.** Five comment sites in
  `vmm_smoke/src/linux_leg.rs` still narrated the REMOVED
  masked-RTE vec30 fallback as live behavior. Each is
  rewritten to name what the code does: the pick-order prose
  (:8346ish) now says the RTE[2] verdict gates whether a
  vector commits (Inject/DeliverNow drain the programmed
  vector; MaskedDrop/PendLatch/filtered consume the edge on
  the wire) and that the pre-w10 cadence asserts the same
  pin-2 wire while the guest has not armed ch0; the IRQ0-tick
  block (:8588ish) drops "direct-inject 0x30 while it stays
  masked" for "a masked line drops on the wire"; the
  corr-w10-guest-tick note (:8597ish) corrects
  "take_irq0() only runs on the commit path" to the real
  unconditional take on every reached fire (only the IF-clear
  deferral survives); the tick census (:10407ish) is
  re-tense to past form and renamed a tripwire that must
  print n=0; the park pick (:10568ish) drops
  "falls back to the legacy 0x30" for the same verdict-gate
  narration. All four banned phrases are absent and the
  corr pin re-derives the replacements plus the live code
  shape (`let fire_outcome =` at both sites, unconditional
  `take_irq0()` at the fire sites) -- zero executable
  bytes changed, comments only.
- **F-W23IS-REV-2 (n) -- the 0x32 mechanism is named
  UNISOLATED.** The residual was named "guest-internal"
  while the exclusion evidence only rules out MODEL
  producers. `docs/tracku/W23_IRQ_STORM.md` and the
  `| w23-irq-storm |` TRACK-U row now name the mechanism
  unisolated and list the host-edge candidate class
  alongside the in-guest one: `PIN_BASED_EXT_INT_EXITING`
  deliberately off (`pin=0x56`, bit0 clear) means a real
  host wire edge pending at a VM entry vectors into the
  guest IDT invisibly to `w16 del`, and 0x20 is the 8259
  ICW2 base -- a host IR0 edge is the structurally simplest
  producer of that class. The operative claim survives
  (named residual, no model producer, nothing to fix); the
  "guest-internal" name stays as the in-guest candidate
  label rather than an attribution.
- **F-W23IS-REV-3 (n) -- the coverage residual is named.**
  The committed carrier evidence exercises only the drop
  side of the new verdict gate: `out acc=0` in both logs
  (the guest never unmasks RTE[2], so no Inject/DeliverNow
  commit path fired), zero `w16intx park fire` lines and
  `wake_deliveries=0` in both runs (the park arm's gating
  never ran), `io_out=0 io_dlv=0` (the serviced drain
  never served an `out` entry). The lane doc gains a
  "Coverage bound (evidence residual)" section naming each
  unexercised class honestly -- verified structurally
  against the preserved peek/drain mechanics, not
  dynamically by carrier evidence. No evidence was
  fabricated.

## What the lane touched

Comments and docs/records only -- zero `kernel/src`,
`shared`, `tools`, `init/src` bytes and zero executable
`vmm_smoke` bytes (comment text in
`vmm_smoke/src/linux_leg.rs` only): the five narration
sites, the lane doc (0x32 unisolated section, coverage
bound, census line), the TRACK-U impl row (unisolated
naming), the review doc (append-only corrective
addendum), the corr pin file + doc + sidecar, lib.rs x3
admits, and the TRACK-U END row.

## Defect pins

`defect_m_w23is_rev1_stale_fabricator_narration`,
`defect_n_w23is_rev2_guest_internal_overattribution`,
`defect_n_w23is_rev3_coverage_residual_unnamed` -- all
three flip green via the real fixes; zero pin-file edits.

Lane pin
`kernel/tests/r01a-host/src/r_corr_w23_irq_storm.rs`
(5 tests); sidecar
`kernel/logs/solo-integration/corr-w23-irq-storm.cmd.txt`;
TRACK-U END row `| corr-w23-irq-storm |`; lib.rs x3 admits
(sorted MODS + sorted ROWS + END decl).
