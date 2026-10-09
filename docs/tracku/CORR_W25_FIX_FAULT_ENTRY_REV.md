# CORR-W25-FIX-FAULT-ENTRY-REV -- corrective leg for rev-w25-fix-fault-entry

Lane `corr-w25-fix-fault-entry-rev`, branch
`corr/w25-fix-fault-entry-rev`, PR base `wave1/integration`.
Forked from the `wave1/integration` tip
`734e60bb8eeb7cc2f89402d43ea7bf04c939c423` (BASE) -- the merge
of rev-w25-fix-fault-entry itself (PR #785), so no fuse is
needed.

Review under heal: `docs/tracku/reviews/w25-fix-fault-entry.md`
(rev-w25-fix-fault-entry, merged PR #785) -- REVISE
0C/1M/0m/5n against the merged fix-w25-fault-entry lane (PR
#780). One M-class and five n-class findings; this lane closes
all six.

Corr pin module:
`kernel/tests/r01a-host/src/r_corr_w25_fix_fault_entry_rev.rs`
(10 tests). Sidecar:
`kernel/logs/solo-integration/corr-w25-fix-fault-entry-rev.cmd.txt`;
evidence `kernel/logs/corr-w25-fix-fault-entry-rev/`.

## F-FER-1 (M) -- `copy_to_user` never `stac`s under SMAP

The merged fault-entry heal armed the write door's
epoch/redirect contract (gs:[136]/[96]/[104]/[16]) but left a
tail `test {smap}/jz/clac` with no `stac` before `rep movsb`
-- on SMAP-active hardware (the CR4.SMAP this same merge
enables) every unbuffered user-VA copyout faults into the
armed redirect and returns Err deterministically. TCG never
sees it (`smap_active()==0`).

Heal: the write door now runs the same bracket the read door
runs -- `test {smap}, {smap}` + `jz 6f` + `stac` before the
copy, and the converged `4:` tail re-tests {smap} and runs
`clac` on every exit, so both the normal (`2f`) and recovery
(`3f`) legs drop AC. On a SMAP-less CPU the `jz` skips both
halves of the bracket, preserving the un-bracketed shape a
bare `stac` (which would #UD) forbids.

F-PU-3 publication order verified undisturbed: the arm still
publishes gs:[136] epoch first, then the gs:[96]/[104]
bounds, then gs:[16] `recover_rip` last -- the stac gate sits
after the arm and before the copy, inside the already-armed
window.

## F-FER-2 (n) -- residual locked prints on ~14 vector legs

The finding listed locked `serial_println!` on the kernel
legs of #DE/#DB/#BP/#OF/#BR/#UD/#TS/#NP/#SS/#MF/#AC/#XM/#VE +
unhandled_interrupt, authored against the review's pre-merge
parent window.

CLOSED at base: the corr-w25-fix-irq-ipi-rev conversion
(F-IIRQ-REV-1) landed inside the review's own merge and
already covers this file end-to-end -- zero `serial_println`
text survives in interrupts.rs and every listed handler body
emits through the lock-free `emergency_write_*` idiom with
the `[EXCEPTION]`, `[INT]`, `[#GP DEBUG]`, `[#PF DEBUG]`
markers verbatim. This lane's pin re-derives the healed
state; no production edit was needed.

## F-FER-3 (n, inherited) -- two-hold `take_last_delivered` peer consult

`handle_user_fault`'s Delivered arm stamped `last_delivered`
under hold 1 (`send_fault`) then re-acquired CAP_SPACE for
`take_last_delivered` under hold 2 -- a racing send-side call
between the holds could clear/rewrite the peer, the
`commit_pending_ipc` generation re-verify then refused, and
the already-popped receiver wedged BlockedOnReceive
off-queue.

Heal: the peer consult rides back inside the same hold --
`with_endpoint_mut(&fault_handler, |ep| { (ep.send_fault(..),
ep.take_last_delivered()) })` returns the result AND the peer
atomically, so the function consults the endpoint exactly
once. The match arms now carry `(SendResult::*, peer)`
tuples; the Delivered arm passes `peer.generation` into
`commit_pending_ipc` (unchanged re-verify, now bound to the
peer this hold popped). `ep.send_fault(current_idx, msg, 0)`
is verbatim -- the fix pin's fault-door literal holds.

## F-FER-4 (n) -- `fastpath_armed` (gs:[128]) never cleared

The consume leg and entry backstop disarmed only gs:[112]
(rx_idx); the armed bit it published was never cleared, and
the "disarm the marker" comments named the cleared field
loosely.

Heal: sentinel-first disarm, matching the arm-last publish.
The asm consume leg and the syscall-entry backstop each clear
gs:[128] then gs:[112]; each of the three commit sites stores
`fastpath_armed` = 0 before re-publishing (idx,gen) and = 1
last, so a stale armed bit can never cover a half-rewritten
record. `fastpath_rx_idx`/`fastpath_rx_gen` and the
destroy-side 3-way consult (`consume_in_flight`) are
unchanged; the gs clears sit before the F-22-12
marker->sysretq windows, so the gs-free invariant holds.

## F-FER-5 (n) -- redirected #GPs return silent

The #GP redirect arm returned with no record while the #PF
twin emits `[#PF-EMERG]` + `record_page_fault()` for the
identical recovered class; the in-source comment still
claimed an "unconditional print to catch ALL #GP faults".

Heal: the arm emits `[#GP-EMERG] rip=.. err=.. rsp=.. ->
recover_rip=..` through the lock-free `emergency_write_*`
path, then rewrites `frame.rip`, bumps `record_page_fault()`,
and returns -- the same record class the #PF twin keeps. The
comment is reworded to the post-recovery truth (every
non-recovered #GP still emits unconditionally through
`[#GP DEBUG]`).

## F-FER-6 (n) -- `pending_fault` single-slot overwrite

A second `send_fault` before any receive overwrote the
unconsumed `Option<FaultNotification>` record -- a shared
handler endpoint silently dropped the displaced notification.

Heal (the smallest correct change the dispatch licenses):
the deliberate single-slot boundary is now a named type
`PendingFault` with `PENDING_FAULT_CAPACITY = 1`; its
`record()` stores the newest notification and counts every
displaced record on `pub overwritten: u64`. The coalescing
boundary the review disclosed as possibly deliberate is now
documented, pinned, and observable; `take()` keeps the
receive/receive_nb consult-first order unchanged.

## Discipline kept

- Zero edits to `r_rev_w25_fix_fault_entry.rs`,
  `r_audit_fault_entry.rs`, `r_fix_w25_fault_entry.rs` --
  frozen surfaces stay byte-identical inside the lane window.
- Review doc delta is append-only (`## Corrective addendum
  (corr-w25-fix-fault-entry-rev)`); findings text verbatim.
- Ledger rows were already queued to this lane by the review
  (assignee `corr-w25-fix-fault-entry-rev`, status OPEN) --
  no ledger edit needed; the integrator flips at merge.
- Expected sibling reds (integrator-aimed, not re-aimed in
  place): `r_fix_w25_fault_entry::fix_fe1`/`fix_fe2` Option
  needles and the rev pin's `heal_fe1_fe2_fault_persists_atomic`
  name the pre-F-FER-6 `pending_fault: Option<..>` /
  `pending_fault = Some(..)` representation this heal
  deliberately retires; the rev pin's
  `census_re_derived_at_pin_point` kernel/src cell drifts
  +110 with the heal text; `r_fix_w25_fault_entry::
  fix_findings_verbatim` was already red at base (the
  documented OPEN->MERGED ambient class).
- US-ASCII on every authored surface.

## Records

- Append-only `## Corrective addendum
  (corr-w25-fix-fault-entry-rev)` in the review doc -- one
  `| CLOSED |` row per finding + the defect-pin paragraph.
- TRACK-U +1 END row `| corr-w25-fix-fault-entry-rev |`.
- lib.rs x3: sorted MODS `r_corr_w25_fix_fault_entry_rev`,
  pair-adjacent ROWS `| corr-w25-fix-fault-entry-rev |`
  after `| rev-w25-fix-fault-entry |`, END decl with the
  lane comment block.
- `.gitignore`: the lane's brace negation + unbraced twins +
  sidecar negation.
- AUDIT_FINDINGS.md F-FER-1..6 rows stay `OPEN` -- the
  integrator's bookkeeping commit flips them to `MERGED` at
  merge time.

## Gates

- `cargo test --manifest-path kernel/tests/r01a-host/
  Cargo.toml --lib r_corr_w25_fix_fault_entry_rev` -- PASS
  (own module).
- `cargo test --manifest-path kernel/tests/r01a-host/
  Cargo.toml --lib r_rev_w25_fix_fault_entry` -- all 6
  defect_*_w25fe_rev* pins green; the two integrator-aimed
  reds above expected.
- `cargo check -p veridian-kernel --target
  x86_64-unknown-none` -- PASS.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --edition 2021` on the pin file -- clean.
- US-ASCII on authored surfaces -- PASS.
- Verbatim tails in the sidecar; paired base/head suite
  receipts in the evidence dir.
