# W16-NOHZ-BROADCAST CORR -- corrective closure of
# rev-w16-nohz-broadcast

Lane `corr/w16-nohz-broadcast`. Closes all six findings of the
hostile review `rev-w16-nohz-broadcast`
(`docs/reviews/REVIEW_W16_NOHZ_BROADCAST.md` -- REVISE
0c/1M/1m/4n; review PR #215 of impl lane PR #214, merged at
`07dbf3ab8` = this branch's `wave1/integration` base). Every
`defect_*_w16nb_rev*` pin flips green with zero edits to
`kernel/tests/r01a-host/src/r_rev_w16_nohz_broadcast.rs` and zero
edits to the review doc's findings (append-only corrective
addendum).

## Per-finding closure

- **F-W16NB-REV-1 (M) -- a commit can no longer clobber a latched
  vector.** The review's door: `vm_inject_interrupt` wrote
  `irq_injection.pending_vector = Some(vector)` and
  `vcpu.staged_inject = Some(vector)` unconditionally, so a
  commit arriving while a run arm's deferral still parked a
  vector in `staged_inject` destroyed it -- after the leg had
  already debited its source (`ioapic.take_pending()` behind the
  `is_ok()` arm). The eat-a-wake class, relocated to the commit
  door.
  Fix (the review's first-listed option -- refuse visibly):
  - `cap::space::vm_inject_interrupt` runs a pure occupancy
    pre-pass under the held latch set, BEFORE any write: the Vm's
    `irq_injection.pending_vector.is_some()` plus
    `vm::VmObject::inject_occupied` per latched vCPU
    (`staged_inject.is_some()` on VMX/ModelOnly; on SVM, `V_IRQ`
    still armed in the VMCB via the new
    `VmcbPage::read_int_control` -- VMCB_CONTROL_INT_CTL 0x060,
    fail closed on a read error). An occupied slot anywhere
    refuses the whole door: `Err(VmmError::InjectOccupied)`,
    atomic, no partial write.
  - `VmObject::inject_interrupt` and every `inject_interrupt_vcpu`
    backend arm refuse `InjectOccupied` on an occupied slot as a
    second line (single-callers still checked).
  - `VmmError::InjectOccupied` maps `SYS_ERR_VM_INVALID` ("an
    occupied slot refuses visibly") and the syscall dispatch
    prints `err.as_return_code()` -- the leg sees the refusal.
  - The leg's drains converted pop-then-commit to
    peek/commit/`take_pending` (`ioapic.peek_pending` /
    `pic.peek_pending` pick, `vm_inject_interrupt` commits, the
    take runs only behind an Ok) -- a refusal keeps the source
    latched and the vector is retried next service pass. The park
    wake pick already rode peek/commit/take; unchanged.
- **F-W16NB-REV-2 (m) -- the window arm is conditioned on what
  the exit can certify.** The arm now keys on
  `deferred_ext = ty == 0 && intst & 0b0100 == 0`, computed in the
  defer arm before the latch write: only a deferred EXTERNAL
  interrupt not blocked-by-SMI arms CPU_BASED bit 2, since the
  window exit certifies exactly that readiness (RFLAGS.IF + no
  STI/MOV-SS). A deferred NMI under blocked-by-NMI (bit 3), an
  exception, or an ext-int under blocked-by-SMI stays latched
  UNARMED and is retried on the next natural exit -- no
  zero-progress window-exit loop. The RMW also now clears the bit
  when no qualifying defer waits (`want = proc & !0b100` vs the
  old unconditional `|`), so the arm is the defer's, not a
  leftover.
- **F-W16NB-REV-3 (n) -- both reads fail closed.** `0x4824`
  (interruptibility) defaults to `u64::MAX`: every block bit set,
  the superset mask defers, the vector retries next entry. The
  `0x4002` read is `if let Ok(proc)` -- a failed controls read
  skips the RMW entirely rather than writing a `want` built on a
  phantom zero.
- **F-W16NB-REV-4 (n) -- the checks section is cited.** Lane doc,
  ADR, and the vmxrun comment now name the guest
  non-register-state checks at SDM Vol.3C 26.3.1.5 for the
  refusal; 26.6.1 stays for the interruptibility-state field's
  semantics.
- **F-W16NB-REV-5 (n) -- the mask is named the superset it is.**
  `intst & 0b0111 == 0` stays (frozen green pins elsewhere) and
  the comment now scopes it: bits[2:0] apply to every type as an
  intentional superset of the 26.3.1.5 table -- an over-block
  defers a boundary, never loses a vector. The "reject every
  injected event" over-claim is gone; the per-type bullets (ext
  needs [1:0]+IF, NMI needs 1+3, exception needs none) are named
  at the site.
- **F-W16NB-REV-6 (n) -- the two instructions are distinct.** The
  ADR now names them separately: the shadowed `hlt` exited
  UNRETIRED (which is why bit 0 survived into the `intst=0x1`
  entry-fail image) while the boundary instruction the window
  exit reports at has not executed (the exit is taken at the
  boundary); the block cleared on the intervening
  `jmp __x86_return_thunk`'s retirement.

## Closure evidence

- `kernel/tests/r01a-host/src/r_corr_w16_nohz_broadcast.rs`
  (new, 12 tests): per-finding re-derivations above -- the door's
  occupancy ordering and visible refusal, the occupied-slot rule
  driven live on a modeled slot, the leg's peek/commit/take
  ordering, the arm region's `deferred_ext` plus a decision
  table over the review's named inputs, fail-closed read
  defaults + defer inputs, the 26.3.1.5 cites, the superset
  naming, the UNRETIRED/unexecuted split -- plus
  `corr_defect_pins_verbatim` (all six pin names in the frozen
  review file, all six finding ids in the review doc, six CLOSED
  rows in the addendum) + `corr_bookkeeping` (TRACK-U END row,
  lib.rs END decl + sorted MODS/ROWS admits, corr doc + sidecar
  presence, US-ASCII on authored files).
- `docs/reviews/REVIEW_W16_NOHZ_BROADCAST.md` -- append-only
  `## Corrective addendum (corr-w16-nohz-broadcast)`; findings
  byte-stable.
- Sidecar `kernel/logs/solo-integration/corr-w16-nohz-broadcast.cmd.txt`
  carries the gate verbatim tails and the EXPECTED-RED
  classification.

## Discipline kept

- The defect pins assert the correct state and flip green with
  zero edits to `r_rev_w16_nohz_broadcast.rs`; the review doc's
  findings are byte-stable under the append-only corrective
  addendum (six CLOSED rows).
- Every frozen green pin the impl+rev lanes carry stays
  satisfied: `staged.or(pending)`, the `ty` expression, the
  `intst` mask literals, `deferred_vector = Some(vector)` +
  `\n                (0, 0)`, the relatch < arm < info-write
  ordering, the census needles, the r_vmm_corr door shape (one
  `.lock()`, one `inject_interrupt_vcpu(`, the doc claims), the
  r_w15_halt_wake park window, `r20_f20_2`'s stale-handle
  `is_err()`. The occupancy pass adds no `.lock()` and no
  `inject_interrupt_vcpu(` call to the door body.
- `vmm_smoke` drain changes are test-domain consume-after-commit
  conversions; the guest-visible behavior is identical on every
  commit that succeeds. `w11_injects`/`w13_pic_injects` now count
  commit attempts (a refused attempt is counted, then retried --
  the canonical logs carry no refusals, so the counters'
  committed values are unchanged).
- The rev pin's own `zero_production_bytes` assert is FROZEN and
  goes expected-red at this lane's tip -- a corr lane must touch
  `kernel/src` to close M/m findings; classified, not chased.
- US-ASCII on every authored line; `rustfmt
  +nightly-2026-09-02 --edition 2021` clean on the new pin file
  (the production files are hand-styled -- hunks match their
  ~64-col convention, no whole-file reformat).

## Gates

- serial host suite (`R01A_HOST_REPO_ROOT` + `RUST_MIN_STACK`,
  run from /tmp -- the repo's build-std config must not apply):
  this lane's pins + all six `defect_*_w16nb_rev*` green; the rev
  lane's other pins green except `zero_production_bytes`
  (expected-red, named above) and the usual census-drift class.
- `tools/check-abi-freeze.sh`: PASS (the `InjectOccupied` arm maps
  to the existing `SYS_ERR_VM_INVALID`; zero `shared/` bytes).
- `cargo test --lib --no-run` (r01a-host): clean compile.
- `cargo check -p vmm_smoke --target x86_64-unknown-none`: clean.
- kernel check with `--features hypervisor-svm` (the SVM arm is
  cfg-gated): clean.
- rustfmt on `r_corr_w16_nohz_broadcast.rs`: clean.
- US-ASCII asserted in `corr_bookkeeping` for the pin file, this
  doc, and the review doc.
