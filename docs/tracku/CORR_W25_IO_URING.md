# CORR-W25 IO-URING -- corrective leg

Lane `corr-w25-io-uring` (corr/w25-io-uring off
origin/wave1/integration tip `aba3c4fc6` -- the merge that
landed the review) closing the single finding of the
hostile review `rev-w25-io-uring`
(`docs/tracku/reviews/w25-io-uring.md`, verdict REVISE --
0C/0M/0m/1n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_io_uring.rs`) and
zero edits to the review doc's findings (append-only
`## Corrective addendum (corr-w25-io-uring)`). The lane
delta is record surfaces plus one persona comment: a
single byte count inside the TRACK-U `| w25-io-uring |`
row, the lane sidecar's `dbg =` gloss, and the persona's
dbg comment block -- no emit loop, wire byte, kernel, leg,
init, or other tools byte.

No corrective carrier re-run or persona re-pack is owed:
the finding is a record-wording overstatement -- the three
claim sites promised more wire coverage than the committed
carrier holds; the committed carrier
(`kernel/logs/w25-io-uring/carrier-release.host-smp1-m768.log`,
sha256
`ce6f27e737457de7c18b1bceef8e81d79935194145dd52a75fa824f6f28188e3`,
119,265 lines) already carries the truth (the `ring=` list
on :58377 holds exactly 70 comma-separated values, indices
0..69) and stays the runtime evidence under the frozen
pins. The healed state is re-derived host-side by
`r_corr_w25_io_uring.rs`.

## Finding -> fix map

**F-W25IU-REV-1 (n, record-only) -- the dbg mark's wire
extent is overstated by 26 bytes.** The TRACK-U
`| w25-io-uring |` row, the lane sidecar
(`kernel/logs/solo-integration/w25-io-uring.cmd.txt`), and
the persona comment (`tools/linux-guest/src/
w25-io-uring-init.c`) all claimed the uncounted `w25iu dbg`
mark dumps "the first 96 bytes" of the ring mapping on the
wire. The emit loop does iterate `k < 96`, but the shared
`w25-proc-uart.h` line budget (`W25_LN_MAX`=240) truncates
the wire line before the loop finishes: the committed wire
line :58377 is 248 bytes and its `ring=` list carries
exactly 70 comma-separated byte values (indices 0..69).
Every load-bearing byte landed (ring_mask=7 @16,
ring_entries=8 @24, both complete offset tables) and the
dropped values 70..95 are all zero -- the
standing-evidence purpose is unaffected. CLOSED: all three
claim sites name the wire truth (the first 70 ring bytes),
and the sidecar gloss + persona comment disclose why the
96-iteration emit lands 70 values on the wire (the
W25_LN_MAX line budget). The emit loop and the wire bytes
are untouched. Re-derived in
`corr_rev1_dbg_ring_bytes_wire_truth` (carrier :58377
verbatim + value count + the load-bearing indices
re-parsed, all three corrected literals present + every
stale literal gone, the emit bound unchanged).

## Discipline kept

- RECORD-DOMAIN ONLY beyond the persona comment: zero
  `kernel/src`, `shared`, `libveridian`, `vmm_smoke`,
  `init` bytes; the `tools` delta is exactly the persona
  comment hunk (a vmm_smoke-carrier C comment = record
  surface, zero functional bytes -- the emit loop's
  `k < 96` bound stands verbatim). The scope pin
  `corr_scope_records_and_persona_comment` asserts the
  committed delta name-list plus append-only on the
  review doc, row-confinement on TRACK-U, single-hunk on
  the lane sidecar, and comment-only on the persona file.
- Frozen surfaces untouched: `r_rev_w25_io_uring.rs`
  byte-identical; the review doc's findings stand (the
  addendum is END-appended); the impl pin and carrier log
  are byte-identical.
- The defect pin flips green by the real fix named in the
  finding's FIXED clause (the three claim sites name the
  wire truth), not by editing the pin.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- paired
  base-vs-head run (base `/tmp/corr-w25iu-base` detached
  at `aba3c4fc6`, head this branch); sorted FAILED-name
  comm = base-only exactly the defect pin
  (`defect_n_w25iu_rev1_dbg_ring_bytes_truncated`)
  flipping green; head-only = sanctioned successor-scope
  classes only. Verbatim logs + sorted lists under
  `kernel/logs/corr-w25-io-uring/`.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `cargo build -p vmm_smoke --target x86_64-unknown-none
  --release --features w22-virtio-console` -- clean (this
  lane authors zero vmm_smoke bytes).
- `rustfmt` on `r_corr_w25_io_uring.rs`; US-ASCII on every
  authored surface.
- Verbatim tails + EXPECTED-RED classification in
  `kernel/logs/solo-integration/corr-w25-io-uring.cmd.txt`.
