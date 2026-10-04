# CORR-W25 BLK-WRITE-PATH -- corrective leg

Lane `corr-w25-blk-write-path` (corr/w25-blk-write-path off
origin/wave1/integration @46efd095a, the tip carrying the
review's merge) closing the five findings of the hostile
review `rev-w25-blk-write-path`
(`docs/reviews/REVIEW-W25-BLK-WRITE-PATH.md`, verdict REVISE --
0c/0M/1m/4n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_blk_write_path.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum) -- the defect pins flip green via real
fixes. All five findings are record/citation defects on the
impl lane's own surfaces -- the lane doc
`docs/tracku/W25_BLK_WRITE_PATH.md`, the impl pin docstring
`kernel/tests/r01a-host/src/r_w25_blk_write_path.rs`, the
TRACK-U impl row, the lib.rs END-decl comment, and the impl
sidecar `kernel/logs/solo-integration/w25-blk-write-path.cmd.txt`.
Zero `kernel/src`/`shared`/`init`/`libveridian`/`tools`/
`vmm_smoke` bytes.

No corrective carrier re-run is owed: the evidence the
findings miscited is already on the committed carriers --
the review re-derived the w25 writeback dump at
`:132118-132126`, the flush `descs=3` at `:74584`, the
`w16intx done` line at `:132138`, and the refuting w21
record (guest `O_RDWR|O_DIRECT` pwrite `W21BLKWR` at sectors
16..23 -> `w11 svc type=1 sector=0x10` :61947 -> fsync
REQ_FLUSH :63539/:64777 -> `match=1` :67723) off
`kernel/logs/w21-blk-write/carrier-release.host-smp1-m768.log`
-- so those carriers stay the runtime evidence under the
frozen pins. Each fix's obligation is re-derived host-side
by `r_corr_w25_blk_write_path.rs`: the w21 record re-parsed
off its doc + carrier, the carrier's wb bytes / descs counts
/ line cites re-asserted, the model's shell-strip rule
re-read off `vmm_smoke/src/virtio/blk.rs`, then the
corrected surfaces re-read.

## Finding -> fix map

**F-W25BWP-REV-1 (m) -- the novelty premise was falsified.**
The impl lane's header premise -- write datapath proven e2e
"for the first time", the guest "never pushed a byte through
its block layer", prior legs "model-side writes only" -- was
carried on five surfaces and is falsified by the merged
`w21-blk-write` record: its doc + committed carrier already
prove a guest `O_RDWR|O_DIRECT` pwrite (`W21BLKWR`, sectors
16..23) served as `w11 svc type=1 sector=0x10`, a real fsync
REQ_FLUSH, and a read-back `match=1` on the same device
model. Guest-driven REQ_OUT -> status -> re-read was already
proven end to end. All five surfaces now name the w21 proof
and claim only the true novelty -- the FIRST write into the
image-backed store (w22 machinery) with host-side writeback
proof (`wb`/`pat`) and a shifted-window re-read:
  * `docs/tracku/W25_BLK_WRITE_PATH.md` :3-12 -- the header
    now reads "the FIRST guest write into the image-backed
    store" and names w21's REQ_OUT e2e chain verbatim.
  * `kernel/tests/r01a-host/src/r_w25_blk_write_path.rs`
    docstring -- now names the w21 proof + the image-backed
    novelty; the overclaim atoms are gone.
  * TRACK-U `| w25-blk-write-path |` row -- the premise cell
    now names `w21-blk-write` and drops the first-time
    premise.
  * lib.rs `pub mod r_w25_blk_write_path;` END-decl comment
    -- now reads "the guest's FIRST virtio-blk WRITE into
    the image-backed store" and names the w21 proof.
  * `kernel/logs/solo-integration/w25-blk-write-path.cmd.txt`
    LANE line -- now names the w21 proof.
Re-derived in `corr_rev1_novelty_premise_corrected` (the w21
doc + carrier re-parsed for `w11 svc type=1 sector=0x10`,
`w11 svc type=4`, `fsync rc=0`, `match=1`; then each surface
re-read atom-free AND naming w21, and the lane doc + sidecar
still claim the image-backed novelty).

**F-W25BWP-REV-2 (n) -- the wb-head quote was a misquote.**
The impl sidecar (:33) quoted the wb dump head as
`5732355752495454` " = `W25WRIT` byte-for-byte"; the
committed dump at :132118 is `5732355752495447` -- `W25WRIT`
(hex `57323557524954`) + the fill byte `0x40+(7&0x3f)` =
0x47 at i=7 (`...5454` would decode to `W25WRITT`). The
sidecar now carries the committed bytes. Re-derived in
`corr_rev2_wb_head_quote_fixed` (the committed dump re-read,
the head arithmetic reproduced live as
`hex("W25WRIT") + 0x47`, then the sidecar re-read -- wrong
quote absent, committed bytes present).

**F-W25BWP-REV-3 (n) -- the chain anatomy skipped the
shell.** The impl sidecar (:78) enumerated the write chain
"(4 descs: hdr+data+data+status)" -- two data descriptors.
The carrier falsifies it: the flush's `descs=3` (:74584) is
shell + hdr + status, proving `c.descs` counts the indirect
shell (INDIRECT negotiated, `facc=0x130000200` bit 28;
`request_descs` in blk.rs strips the last Direct desc iff
any Indirect desc exists), so the write's `descs=4` is
shell + hdr + ONE 4 KiB data desc + status. The sidecar now
reads "(4 descs: shell+hdr+data+status -- the indirect
shell + header + ONE 4 KiB data desc + status)". Re-derived
in `corr_rev3_descs_enumeration_fixed` (the flush/write
descs lines + `facc` re-read off the carrier, the shell-strip
rule re-read off blk.rs, then the sidecar re-read).

**F-W25BWP-REV-4 (n) -- the ledger's test count was stale.**
TRACK-U :1172 recorded "7 tests"; the impl pin compiles 8
`#[test]` fns (the lane's own sidecar says 8). The row now
records "8 tests". Re-derived in
`corr_rev4_tracker_test_count_fixed` (the `#[test]` count
recomputed live at 8, the row re-read for "8 tests" and
against the stale "7 tests").

**F-W25BWP-REV-5 (n) -- the w16intx cite named the wrong
line.** The impl sidecar (:71-72) cited `w16intx done:
vec30=0 noirq=2` at `(:132136)`; :132136 is `w16 done:
pf_exits=42` and the cited line sits at :132138. The cite
now names `:132138`. Re-derived in
`corr_rev5_w16intx_cite_fixed` (carrier :132136 re-read as
`w16 done: pf_exits=42`, :132138 as `w16intx done:`, then
the sidecar re-read).

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w25_blk_write_path.rs` and zero edits to the review
  doc's findings -- the corrective addendum is append-only.
- The five defect pins assert the corrected states and flip
  green by real fixes, not by re-aiming assertions.
- Zero `kernel/src`/`shared`/`init`/`libveridian`/`tools`/
  `vmm_smoke/src` production bytes -- the only touches
  outside lane bookkeeping are the five corrected impl
  surfaces.
- The mechanism was never in doubt -- every REFUSE probe
  held under review; this lane corrects the record, not the
  machinery.
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's verbatim gate
  logs committable: `!kernel/logs/corr-w25-blk-write-path/
  **/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own pins
  green; `defect_*_w25bwp_rev{1..5}` flip green on the
  committed tree; paired base-vs-head FAILED-name comm
  recorded verbatim in the sidecar; verbatim suite logs +
  sorted FAILED lists in `kernel/logs/corr-w25-blk-write-path/`.
- `bash tools/check-abi-freeze.sh` -- PASS (zero kernel/src,
  zero shared/ touch).
- `rustfmt +nightly-2026-09-02 --edition 2021` on the
  authored pin file; lib.rs is NOT rustfmt-normalized (the
  crate tree is not rustfmt-clean at tip; authored hunks
  follow file house style).
- `cargo check -p vmm_smoke --target x86_64-unknown-none`
  not owed -- `linux_leg.rs` untouched.
- US-ASCII verified on all authored + corrected files.

## Expected-red (classified, not chased)

- The five defect pins were red at base by design and flip
  green on this branch -- the lane's purpose.
- Sibling census-literal drift from the +1 TRACK-U END row,
  the +1 lib.rs decl, and the +1 MODS/ROWS admit (TRACK-U row
  counters, decl-count censuses, `successor_admits`-class
  last-row/last-mod pins on other lanes, including
  `r_ext_smp_ipi::lane_admissions_are_at_end_and_evidence_is_ascii`
  and `r_w24_http_complete`-class hard last-decl asserts)
  -- integrator-owned, re-aimed at the next fuse.
- Head-relative self-purity pins on prior lanes reading this
  lane's docs/TRACK-U/lib.rs/kernel-tests edits as a touch
  inside their frozen scopes (`zero_(unowned)_production_bytes`
  / `review_bookkeeping` / `lane_scope_is_evidence_only`
  classes) -- the same class every later lane records;
  integrator-owned, green again at the next fuse.
