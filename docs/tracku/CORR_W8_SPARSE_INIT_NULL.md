# CORR lane: sparse-init-null corrective (rev-w8-sparse-init-null)

Lane `corr/w8-sparse-init-null`, base `rev/w8-sparse-init-null`
merged on top of `wave1/integration` (the corr-w7-linux-guest-init
carrier legs fused into the same `vmx.rs`/`linux_leg.rs` hunks this
chain fixes — arbitrated to the union, both sides' features kept),
PR into `wave1/integration`. Closes all four findings of
`docs/reviews/REVIEW_W8_SPARSE_INIT_NULL.md` (**REVISE —
0c/1M/3m/0n**).

## What landed

- **F-W8SIN-REV-1 (M)** — the evidence log the sidecar and three
  lane pins name was never committed. Re-ran
  `tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host
  --smp 1 --memory 512 --release` verbatim at the merged tip and
  committed
  `kernel/logs/w8-sparse-init-null/carrier-release.host-smp1-m512.log`
  under a new `.gitignore` lane block (`.log` whitelisted;
  `esp/`/`ovmf/`/`disks/`/`logs/`/`target/` run-root outputs stay
  ignored — staging artifacts are not evidence). The sidecar's
  overclaiming "committed serial" text was rewritten to name this
  corr leg as the committer and F-W8SIN-REV-1 as the deficit it
  closes.

- **F-W8SIN-REV-2 (m)** — `Pit2::tick`
  (`vmm_smoke/src/boot/consumer.rs`) else arm `reload - (TICKS -
  count)` u64-underflowed for latch < ~11.9k. Replaced with the
  modulo wrap: `while ticks >= count { ticks -= count; count =
  reload }` then `count -= ticks` — release-to-`reload`, exact
  count decrement, works for latches smaller than a whole exit's
  debit and debits spanning several periods.

- **F-W8SIN-REV-3 (m)** — the EFER compose is the union, not a
  side: `sreg_effective`'s EFER arm forwards the authored door
  word AND re-derives LMA architecturally from authored LME &&
  landed CR0.PG — `(value & !EFER_LMA) | lma`. Strictly stronger
  than either parent: w8's door-forward lands the authored bits
  (its strictly-more-correct axis), the sibling re-derive derives
  the architectural bit from the landed field (their
  strictly-more-correct axis — covers fresh-configured images and
  the non-ia32e re-write the field-sticky form missed). Both
  landed-field sync sites kept (apply arm reads the landed field
  into `landed` first, configure tail re-reads inline). Sibling
  carrier legs unioned at the same hunks: EFER MSR door-forward
  kept with the `efer = p1` shadow, the rolling-byte `0x42` read
  arm folded into `Pit2::read`, `SERIAL_PORT + 7` scratch arm kept
  theirs-first.

- **F-W8SIN-REV-4 (m)** — bookkeeping: `(new, 8 pins)` → `(new, 9
  pins)` in the sidecar; `8 tests)` → `9 tests)` in the TRACK-U
  impl row; impl/rev Evidence cells amended `; correction landed
  via corr-w8-sparse-init-null`.

## The unioned bound

The merged carrier evidence is honestly *stronger* than either
parent's bound: the sibling legs (earlycon console + UART device
surface + MSR coverage + flap-skip) unioned with this lane's
zero_runs/compose/Pit2 fixes bring the guest console LIVE —
`[guest]` bytes from `Linux version 6.6.14-0-virt` through
`earlycon: uart0 at I/O port 0x3f8` — and the guest advances past
both prior bounds (w8's silent pre-console `native_halt` park and
the sibling's sparse_init NULL-deref) into a `detected buffer
overflow in memset` → `fortify_panic` → `Kernel panic - not
syncing: Attempted to kill the idle task` bound. The named defect
classes stay absent: zero `reason=0x80000021`, zero `w4 ept
violation`, zero `sparse_init+` lines; `efer=0xd01` entry image +
`w8 msr` census chain intact. The panic is a different,
strictly-later defect class the next lane names. The lane's own
bound pins were re-aimed in place at equal-or-greater strength
(ordered chain re-derived at the unioned bound; the named defect
classes stay pinned-negative AND the panic's presence is pinned;
`/init` marker stays pinned-absent with console-live now
pinned-positive).

## Defect pins green — zero edits

All three `defect_n_w8sin_rev*` pins flip green by tree state with
**zero edits to `r_rev_w8_sparse_init_null.rs`**: F-1's anchor
exists now, F-2's `infinite_release`/`tick` shape re-derives
green, F-3's arm-window needles match the union compose. The
file's `rows == 518` census literal drifts to 525 —
integrator-owned expected-red per the lane's zero-edit constraint,
classified in the sidecar, not re-aimed.

## Re-aims (all marked `Re-aim (corr-w8-sparse-init-null)`)

- Own-chain pin cells: `r_w8_sparse_init_null` `rows, 517` → 525
  plus the three bound pins re-derived at the unioned bound.
- Union-contradicted sibling cells: `r_corr_w7_linux_guest_init`
  leg needle `w7 efer write swallowed` → `w8 efer write failed` +
  forward/shadow + landed-sync predicates; `r_w7_linux_guest_init`
  same leg needle; `r_rev_w7_linux_guest_init` `accommodated`
  predicate's EFER arm → the forward line.
- Global-truth cells: lib.rs `recount:kernel_loc` tip arm
  `156_423` → `156_440`; `r_exit_status{,_r1_rev1,_r2_corr}`
  unsafe recounts 625 → 628; R0_14 `**total**` 156,423 → 156,440
  (unsafe 626 → 628), `arch/` + `arch total` 17,808 → 17,825
  (unsafe 326 → 328).
- lib.rs admits: `"r_corr_w8_sparse_init_null"` sorted into MODS,
  `"| corr-w8-sparse-init-null |"` sorted into ROWS, `pub mod
  r_corr_w8_sparse_init_null;` at END.
- TRACK-U: corr END row (census 524 → 525); impl/rev Evidence
  cells amended.
- Other lanes' census literals (w7 chain `rows, 519`/`loc
  156_110`, rev-w8 `rows, 518`, the prior `rows, 516`/`517`
  families) drift integrator-owned expected-red — classified in
  the sidecar, not chased.
- ABI surface untouched — no §8 amendment, no rebake.

## Gates

`cd /tmp && RUST_MIN_STACK=16777216
R01A_HOST_REPO_ROOT=<worktree> cargo test --manifest-path
<worktree>/kernel/tests/r01a-host/Cargo.toml --lib` +
`bash tools/check-abi-freeze.sh` +
`cargo check -p veridian-kernel --target x86_64-unknown-none` +
the KVM carrier leg verbatim. Verbatim tails in
`kernel/logs/solo-integration/corr-w8-sparse-init-null.cmd.txt`.

**Verdict: CLOSED** — F-W8SIN-REV-1..4 all fixed at the merged
head; the three defect pins flip green with zero edits; gates
green where the lane's own cells are read.
