# CORR-W25-VIRTIO-DEV-REV -- corrective leg for rev-w25-virtio-dev

Lane `corr-w25-virtio-dev-rev`, branch
`corr/w25-virtio-dev-rev`, PR base `wave1/integration`. Forked
from `origin/wave1-integration` tip
`62d4475e9e464b96cd4eabbba30767b1a013bd2f` (BASE) -- the merge
of rev-w25-virtio-dev itself (PR #734), so no fuse is needed.

Review under heal: `docs/tracku/reviews/rev-w25-virtio-dev.md`
(rev-w25-virtio-dev, PR #734) -- CLEAN 0C/0M/0m/5n against the
merged audit+fix chain (PR #724 audit, PR #727 heals,
integrator re-aims `c64338e53`/`56bb0c814`). All five findings
are n-class; four are records/pin-fidelity nits and one is a
structural residual in the vmm_smoke `in` leg. This lane
closes all five.

Corr pin module:
`kernel/tests/r01a-host/src/r_corr_w25_virtio_dev_rev.rs`
(9 tests). Sidecar:
`kernel/logs/solo-integration/corr-w25-virtio-dev-rev.cmd.txt`;
evidence `kernel/logs/corr-w25-virtio-dev-rev/`.

## F-VR-1 (n) -- durable records restated the pin count as "8"

The fix module `r_fix_w25_virtio_dev.rs` carries 10 tests but
three durable records said 8: the FIX_W25_VIRTIO_DEV.md gate
line `PASS (8/8)`, the TRACK-U `| w25-virtio-dev |` row's
`8 tests`/`(8/8)`, and the fix lane's commit subject
"8 finding/re-derivation + 3 frozen-window pins".

Heal: both editable records now state the true count -- the
doc reads `PASS (10/10)` and the ledger row `10 tests` +
`(10/10)`. The commit subject is immutable history: rewriting
merged commits would invalidate every frozen window in the
programme, so the stale wording is disclosed here instead --
`git log` of the fix lane carries a subject that understates
its own test count by two (the defect pins
`defect_n_vdrev2/3/4/5` were added late in lane records and
the count tracked the earlier shape).

## F-VR-2 (n) -- F-VD-2 site cell names a nonexistent path

AUDIT_FINDINGS.md F-VD-2's site cell named a `kernel/src/boot/`
path that does not exist; the real file is
`vmm_smoke/src/linux_leg.rs` (the fix doc and sidecar had
already disclosed the drift, but the cell was never
re-anchored).

Heal: the cell now reads `vmm_smoke/src/linux_leg.rs:2880-2990`;
the finding's claim text stays verbatim in the row. The
drifted name is not re-quoted anywhere on the row -- the
defect pin asserts its absence on that row.

## F-VR-3 (n) -- F-VD-4 re-aim needled a comment-satisfiable token

The integrator-flipped F-VD-4 assert needled the bare token
`BUS_MASTER`, which the gate's own `//` comment inside the
pinned `msix_decide` window already carried -- the assert was
satisfiable by comment alone.

Heal: the assert now needles the conjunct
`PCI_COMMAND_BUS_MASTER == 0` (the fix pin's own needle), with
a `Re-aim (corr-w25-virtio-dev-rev, F-VR-3)` disclosure on the
site. A comment can no longer green it.

## F-VR-4 (n) -- F-VD-1 re-aim was presence-only

The flipped F-VD-1 assert was `contains(...)` though its
comment claimed "both chain-walk legs" -- a one-leg heal or
one-leg regression was invisible to it.

Heal: the assert now counts
`q.matches("total_bytes > SPEC_MAX_TOTAL_BYTES").count() == 2`
(the fix pin's two-site check, queue.rs :761 + :844), with a
`Re-aim (corr-w25-virtio-dev-rev, F-VR-4)` disclosure.

## F-VR-5 (n) -- `in`-leg consuming reads commit before the retire

The PIO `in` leg performs consuming device reads -- the UART
RBR drain, the pit/pit2/rtc latch releases, the PIC reads, the
CF8 config read, and the four VirtIO `io_read` sites whose
ISR touch is read-to-clear -- and every one of them committed
device state before the fallible `vcpu_reg_write(RAX)` retire.
A failed writeback replays `in` and drops the consumed state:
the read-side mirror of F-VD-2.

Heal: a replay journal. `w25in_stage:
Option<(u16, u64, u64, u64)>` (port,size,rip,value) is a
leg-local cell; the `in` consult at chain head serves the
staged value when it is armed for this (port,size,rip), the
chain's value arms it ahead of the writeback, and writeback
success retires it. A failed-writeback `break` leaves the cell
armed, so the replayed `in` gets the recorded value without
re-draining the RBR FIFO or re-clearing a pending ISR -- the
F-VD-2 `out` ordering (effect ordered after the fallible
retire) mirrored for `in`.

Why the journal rather than moving the calls: sibling pins in
six other modules require the literal call names
(`uart_rx.reg_read(`, `pit.read_data(0)`, `pit2.read(1)`,
`rtc.read_data()`, `w11_cf8.read(`, `w22_con.io_read(`) to be
present in this file, and the defect pin required every named
call's first occurrence after the retire -- an unsatisfiable
conjunction for read-then-write semantics (the value must
exist before RAX can be written). Peek methods for the boot
devices are outside the dispatch grant
(vmm_smoke/src/boot/*.rs untouched). The journal is the honest
minimum consistent with both constraints and with the
dispatch's permitted "retry-safe consult" alternative; the
defect pin was re-aimed to assert the guarded ordering
(consult < needle < writeback < disarm), which its own
comment sanctions for a differently-shaped heal.

vmm_smoke/src/virtio/*.rs stayed untouched: the grant licensed
them "ONLY if needed" and the journal consult already covers
the `io_read` family.

Census re-aims riding this lane (all tagged
`Re-aim (corr-w25-virtio-dev-rev, F-VR-5)`): the 25-file scope
recount 60,737 -> 60,771 (+34 = the journal text) in
r_audit_virtio_dev.rs and in r_rev_w25_virtio_dev.rs's
reaim_fidelity_honest; the audit pin's `60_737` literal -> `60_771`.
All 21 lexical classes recount unchanged (zero drift).

## Records

- Append-only `## Corrective addendum (corr-w25-virtio-dev-rev)`
  in the review doc with one `| CLOSED |` row per finding and
  the defect-pin paragraph (the findings text is untouched --
  append-only discipline).
- TRACK-U +1 END row `| corr-w25-virtio-dev-rev |`.
- lib.rs x3: sorted MODS `r_corr_w25_virtio_dev_rev`,
  pair-adjacent ROWS `| corr-w25-virtio-dev-rev |` after
  `| w25-virtio-dev-rev |`, END decl with the lane comment
  block.
- `.gitignore`: the lane's brace negation + unbraced twins +
  sidecar negation.
- AUDIT_FINDINGS.md F-VR-1..5 rows stay `OPEN` -- the
  integrator's bookkeeping commit flips them to `MERGED` at
  merge time (convention: lanes never flip their own ledger
  rows).

## Gates

- `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml
  --lib r_corr_w25_virtio_dev_rev` -- PASS (own module).
- `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml
  --lib r_rev_w25_virtio_dev` -- 13/13 PASS (all 5 defect pins
  flipped green).
- `cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml
  --lib r_audit_virtio_dev` -- 7/7 PASS.
- `cargo +nightly-2026-09-02 check -p vmm_smoke --target
  x86_64-unknown-none --features w22-virtio-console` -- PASS
  (4 pre-existing warnings, none new).
- `bash tools/check-abi-freeze.sh` -- PASS.
- US-ASCII on authored surfaces -- PASS.
- Verbatim tails in the sidecar; paired base/head suite
  receipts in the evidence dir.
