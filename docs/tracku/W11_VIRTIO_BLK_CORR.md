# CORR lane: w11-virtio-blk corrective (rev-w11-virtio-blk)

Lane `corr/w11-virtio-blk`, branched off `feat/rev-w11-virtio-blk`
head `71489d683` (the rev head already carried
`origin/wave1/integration` @`4a50e8145`, so the integration merge was
a no-op), PR into `wave1/integration`. Closes all six findings of
`docs/reviews/REVIEW_W11_VIRTIO_BLK.md` (**REVISE — 0c/0M/4m/2n**;
impl PR #129, review PR #133). The six `defect_*_w11vb_rev*` pins in
`kernel/tests/r01a-host/src/r_rev_w11_virtio_blk.rs` assert the fixed
shapes and flip green with **zero edits** to the review file.

## What landed

- **F-W11VB-REV-1 (m)** — *len-0 status desc -> stray write at
  `tail.addr - 1`.* `service` ruled the tail desc on writability only;
  `tail.len == 0` now joins the gate (`vmm_smoke/src/virtio/blk.rs`),
  so a zero-length status descriptor is a routed `StatusBad`
  violation + `DEVICE_NEEDS_RESET` and the status byte can no longer
  be written one byte before the offered desc. A legal len>=1 status
  desc still completes `S_OK` (re-derived by the corr pin).

- **F-W11VB-REV-2 (m)** — *type-table boundary misroutes.* The
  gated-type arm is now the spec's real assigned-behind-features set:
  `9 | 11 | 13..=21` -> `FeatureNotNegotiated` (GET_LIFETIME=9,
  DISCARD=11, WRITE_ZEROES=13, SECURE_ERASE=14, and the full zoned
  family 15..=21 — ZONE_FINISH/RESET/RESET_ALL at 19/20/21 included).
  Unassigned values (10, 12, >=22) fall through to `UnknownType`. The
  stale arm comment (`GET_LIFETIME=10`, `15..=18`) is corrected.
  Behavioral re-derivation: 9/19/20/21 -> `FeatureNotNegotiated`,
  10/12 -> `UnknownType`, all with `NEEDS_RESET` latched.

- **F-W11VB-REV-3 (m)** — *BAR3 splices misindexed byte lanes for
  `off != 0x1C`.* `w11_bar3_span` returns a *value-image* range; the
  three splices now translate it to the BAR3-dword byte lane
  `off + i - CFG_BAR3_LO` in `w11_cfg_write` (shadow accumulate +
  forwarded pin) and `w11_cfg_read` (echo). Sub-dword accesses at
  `0x1D..0x1F` and dword straddles from the `0x18` group now splice
  the correct lanes, keeping `guest_gpa = shadow & !0xFFF` and the
  bit-faithful echo claims true for every mech-1 access shape.

- **F-W11VB-REV-4 (m)** — *MODS/ROWS self-admit skipped.* lib.rs's
  `successor_admits` tables now carry `"r_w11_virtio_blk"` (MODS) and
  `"| w11-virtio-blk |"` (ROWS), admitted sorted — plus this corr
  lane's own `"r_corr_w11_virtio_blk"` / `"| w11-virtio-blk-corr |"`
  in the same pass, per the convention every lane follows.

- **F-W11VB-REV-5 (n)** — *BAR3 honest-bound gaps.* The ADR now names
  all three bounds verbatim under "Remaining bounds":
  - the **probe-lookalike wedge** — a real base write with address
    bits all-ones-in-mask (`(val & !0xFFF) == 0xFFFF_F000`) is
    classified as the size-probe, so `written`/`probe` latch, the
    commit never runs, and guest MSI-X table writes NPF into the
    generic ept-repeat bound while queue service continues
    (guest-reachable only by choosing a `0xFFFFFxxx` base);
  - **BAR3 rewrite can never remap** — the second commit retries
    `vspace_map_frame` at the occupied `W11_GVA_BASE + ram_size` VA,
    fails `w11 bar3 map failed`, and cfg read-back still echoes the
    new shadow base while the first committed GPA stands;
  - the **dead `eager map failed` NPF arm** — `w11_bar3_gpa` is only
    assigned inside the commit's success branch, so no NPF can land
    on it; an NPF on a base that failed to map falls through to the
    generic ept bound. Harmless — named, not removed.

- **F-W11VB-REV-6 (n)** — *doc-vs-code drift.* The ADR names the real
  `W11Disk` type (was `LegDisk`) and the silent-drop irq disposition
  (`Masked`/`Unmapped`/`Disabled` complete the chain silently — no
  log line exists; was "log bounded").

## Scope guard

Only `vmm_smoke/` (blk.rs gate + linux_leg.rs lane indexing),
`docs/adr/W11_VIRTIO_BLK.md`, and bookkeeping files moved — zero
`kernel/src` / `shared/` bytes; `tools/check-abi-freeze.sh` passes at
this head.

## Gates

- `cd / && RUST_MIN_STACK=16777216 cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml --lib` — the six defect pins
  green, lane's 25 pins green, corr pin green; remaining failures are
  pre-existing sibling census literals (classified, not chased).
- `bash tools/check-abi-freeze.sh` — PASS.
- `cargo check -p vmm_smoke --target x86_64-unknown-none` — clean.

Verbatim gate tails: `kernel/logs/solo-integration/corr-w11-virtio-blk.cmd.txt`.
