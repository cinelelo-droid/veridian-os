# CORR-W25 RTC-WALLCLOCK -- corrective leg

Lane `corr-w25-rtc-wallclock` (corr/w25-rtc-wallclock off
origin/wave1/integration @c202a613e, the tip carrying the
review's merge) closing the four findings of the hostile
review `rev-w25-rtc-wallclock`
(`docs/reviews/REVIEW-W25-RTC-WALLCLOCK.md`, verdict REVISE --
0c/0M/1m/3n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_rtc_wallclock.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum) -- the defect pins flip green via real
fixes. Zero `kernel/src`/`shared`/`init`/`libveridian`/
`vmm_smoke` bytes; the `tools` delta is exactly the w25-rtc
persona `tools/linux-guest/src/w25-rtc-init.c`.

No corrective carrier re-run is owed: F-1 is a claim-text
correction (zero model bytes -- the honest warn-window bound
`sec_ticks >= 32760` stays), F-2/F-3 alter only unexercised
persona paths (the evidence runs `24h=1` and `dm=0`
throughout, so the emitted bytes are identical), and F-4 is
provenance bookkeeping. The committed carriers
(`carrier-release`, `baseline-pre-census`,
`baseline-staging-denied` under `kernel/logs/w25-rtc-wallclock/`)
stay the runtime evidence under the frozen pins, and each
fix's obligation is re-derived host-side by
`r_corr_w25_rtc_wallclock.rs` (the warn-window arithmetic
recomputed live, the persona decode sites re-read, the
`.cmd.txt` sha256 recomputed against the artifact bytes).

## Finding -> fix map

**F-W25RTC-REV-1 (m) -- the UIP claim overstates spec
coverage.** The lane doc claimed reg-A UIP is "asserted per
spec timing" and the impl pin's comment called the 8-tick
bound "the spec's 2 ms update-in-progress window"; the impl
asserts UIP only during the last ~244 us warn window
(`sec_ticks >= 32760`), never through the ~1984 us
update-transfer cycle the spec also covers (~2228 us ~= 73
ticks). CLOSED by the claim-text arm: all four carrying
surfaces now state warn-window-only coverage --

  * `docs/tracku/W25_RTC_WALLCLOCK.md` :39 -- "reg-A UIP
    asserted for the warn window only (... the ~1984 us
    update-transfer cycle is not held)".
  * `kernel/tests/r01a-host/src/r_w25_rtc_wallclock.rs`
    docstring + two comments -- warn-window phrasing; the
    "2 ms update-in-progress window" conflation is gone.
  * TRACK-U `| w25-rtc-wallclock |` impl row -- "reg-A UIP
    warn-window only", naming this corr lane.
  * lib.rs `pub mod r_w25_rtc_wallclock;` END-decl comment
    -- "UIP warn-window timing".

The model is untouched (zero `vmm_smoke/src/boot/rtc.rs`
bytes): the warn-window-only bound is honest -- the defect
was the claim, not the mechanism. Re-derived in
`corr_rev1_uip_claim_corrected` (8/32768 s = 244.14 us
recomputed live vs the ~2.2 ms spec window; all four
surfaces re-read overclaim-free AND naming the warn window;
the `sec_ticks >= 32760` bound re-anchored).

**F-W25RTC-REV-2 (n) -- the 12h-face print drops the
meridian.** `read_wall` masks `rtc_read(0x04) & 0x7f` but
`emit_wall` printed the hour bare -- under reg-B 24H=0 a 2
PM read printed "02" with no meridian and no 24h
conversion. CLOSED in `tools/linux-guest/src/w25-rtc-init.c`:
`read_wall` captures bit7 of the same hour byte into
`w->pm` (a second door read inside the UIP-stable sweep, so
the masked decode stays the single calendar value), and
`emit_wall(w, h24)` appends ` AM`/` PM` only when the 12h
face is in force. Under the exercised `24h=1` path the
emitted bytes are identical. Re-derived in
`corr_rev2_meridian_qualified` (the masked decode re-anchored,
the bit7 capture + meridian emit + `if (!h24)` gate re-read).

**F-W25RTC-REV-3 (n) -- the century byte was decoded per
DM.** `dec(rtc_read(0x32), binary)` treated 0x32 as
DM-scoped, but silicon serves century as a fixed BCD byte
and this model serves it verbatim via `self.cmos[]` -- under
DM=binary the wall print would read year 3226. CLOSED in the
same file: `w->cen = bcd(rtc_read(0x32))` unconditionally.
Under the exercised `dm=0` path the emitted bytes are
identical. Re-derived in `corr_rev3_century_fixed_bcd` (the
model's verbatim `self.cmos[]` serve re-read; the per-DM
decode absent; the fixed-BCD decode present).

**F-W25RTC-REV-4 (n) -- the denied log lacked a run
header.** `baseline-staging-denied.host-smp1-m768.log` was
committed evidence with no `.cmd.txt` -- its sha256 could
not be cross-verified. CLOSED by committing
`baseline-staging-denied.host-smp1-m768.cmd.txt`, a
reconstructed invocation record (the F-W24BG3-REV-2
precedent shape): `iter1_log_sha256` recomputed live equals
the artifact sha256
`5a388cbd6d25af188c428de7a2e08fcbb42083f5df91b6a8a5142bc0dcd543a1`,
the carrier shape is stated from the sibling records, the
denial line and the signal-15 termination are verified off
the log bytes, and un-derivable fields (timestamps, load
average, the exact qemu command, the timeout) are marked
`unrecorded`. Re-derived in
`corr_rev4_denied_cmdtxt_committed` (sha256sum recomputed
live against the committed log and matched to the recorded
field).

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w25_rtc_wallclock.rs` and zero edits to the review
  doc's findings -- the corrective addendum is append-only.
- The four defect pins assert the corrected states and flip
  green by real fixes, not by re-aiming assertions.
- Zero `kernel/src`/`shared`/`init`/`libveridian`/
  `vmm_smoke/src` production bytes; `tools` delta is exactly
  `tools/linux-guest/src/w25-rtc-init.c` (the declared test
  domain for F-2/F-3).
- No corrective carrier re-run owed -- every corrected
  surface either carries no runtime bytes (claim text,
  provenance header) or only unexercised paths (12h face,
  DM=binary); the committed carriers stay the evidence.
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's verbatim gate
  logs committable: `!kernel/logs/corr-w25-rtc-wallclock/
  **/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own pins
  green; `defect_*_w25rtc_rev{1..4}` flip green on the
  committed tree; paired base-vs-head FAILED-name comm
  recorded verbatim in the sidecar; verbatim suite logs +
  sorted FAILED lists in `kernel/logs/corr-w25-rtc-wallclock/`.
- `bash tools/check-abi-freeze.sh` -- FAIL `lost marker:
  ee1cbf3a`, PRE-EXISTING and base-identical (audit-30's
  deaf14cb5 healed the stray `||||||| ee1cbf3a` row out of
  ABI-FREEZE-1.0.md section-13 but the manifest was never
  re-baked; the gated regen refuses absent a naming section-13
  amendment). Integrator-owned, listed not chased -- the
  same classification every lane since audit-30 records.
- Persona compile gate: `gcc -static -O2` on
  `tools/linux-guest/src/w25-rtc-init.c` (the pack script's
  own recipe) -- clean.
- `cargo check -p vmm_smoke --target x86_64-unknown-none`
  not owed -- `vmm_smoke/src` untouched.
- `rustfmt +nightly-2026-09-02 --edition 2021` on the
  authored pin file; lib.rs is NOT rustfmt-normalized (the
  crate tree is not rustfmt-clean at tip; authored hunks
  follow file house style).
- US-ASCII verified on all authored + corrected files.

## Expected-red (classified, not chased)

- The four defect pins were red at base by design and flip
  green on this branch -- the lane's purpose.
- Sibling census-literal drift from the +1 TRACK-U END row,
  the +1 lib.rs decl, and the +1 MODS/ROWS admit (TRACK-U row
  counters, decl-count censuses, `successor_admits`-class
  last-row/last-mod pins on other lanes, including
  `r_ext_smp_ipi::lane_admissions_are_at_end_and_evidence_is_ascii`
  and `r_w24_http_complete`-class hard last-decl asserts)
  -- integrator-owned, re-aimed at the next fuse.
- Head-relative self-purity pins on prior lanes reading this
  lane's docs/TRACK-U/lib.rs/kernel-tests/tools edits as a
  touch inside their frozen scopes
  (`zero_(unowned)_production_bytes` /
  `review_bookkeeping` / `lane_scope_is_evidence_only`
  classes) -- the same class every later lane records;
  integrator-owned, green again at the next fuse.
