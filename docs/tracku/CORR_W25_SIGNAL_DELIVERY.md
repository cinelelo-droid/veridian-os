# CORR-W25 SIGNAL-DELIVERY -- corrective leg

Lane `corr-w25-signal-delivery` (corr/w25-signal-delivery
off origin/wave1/integration @de260a897, the tip carrying
the review's merge) closing the six findings of the hostile
review `rev-w25-signal-delivery`
(`docs/reviews/REVIEW-W25-SIGNAL-DELIVERY.md`, verdict SOUND
-- 0c/0M/0m/6n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_signal_delivery.rs`)
and zero edits to the review doc's findings (append-only
corrective addendum). Zero `kernel/src`/`shared`/`init`/
`libveridian` bytes; the `vmm_smoke` delta is exactly the
census-arm narrowing in `vmm_smoke/src/linux_leg.rs`; the
`tools` delta is exactly the w25-sig persona's derived
aggregate emit in `tools/linux-guest/src/w25-sig-init.c`.

No corrective carrier re-run is owed: every change lands on
surfaces the committed carrier does not record byte-wise
new output -- F-REV-1's derived emit prints the identical
line this run produced (`w25sg all ins=1 snd=1 dlv=1 hdl=1
ret=1 seg=1 ok=1`, every recorded counter is 1), F-REV-5's
exclusion only narrows which lines a census arm counts
(the persona's emitted bytes are unchanged), F-REV-6
strengthens a pin's needle list, and F-REV-2/F-REV-3/
F-REV-4 are claim-text. The committed carrier
(`kernel/logs/w25-signal-delivery/
carrier-release.host-smp1-m768.log`, sha256 `58e34cd...`)
stays the runtime evidence under the frozen pins, and each
fix's obligation is re-derived host-side by
`r_corr_w25_signal_delivery.rs`.

## The F-W25SIG-REV-1 pin-shape caveat (read first)

`defect_n_w25sig_rev1_all_stage_fields_literal` cannot pass
under any tree state. Its re-anchors require the source to
contain `"w25sg all ins=1 snd=1"` and
`" dlv=1 hdl=1 ret=1 seg=1 ok="` while its FIXED assert
requires the same source to NOT contain `"all ins=1 snd=1"`
or `"dlv=1 hdl=1 ret=1 seg=1"` -- each re-anchored string
literally contains a forbidden substring, so the four
conditions are mutually exclusive. The finding's semantic
obligation -- no compile-time `=1` stage literals -- is met
by the real fix below and re-derived in
`corr_rev1_all_stage_fields_derived`; the pin-shape
contradiction is integrator-owned (the review pin file is
frozen) and is named explicitly in the addendum, the
TRACK-U corr row, and the sidecar's EXPECTED-RED class.

## Finding -> fix map

**F-W25SIG-REV-1 (n) -- the aggregate printed compile-time
`=1` literals.** The `w25sg all` line emitted
`ins=1 snd=1 dlv=1 hdl=1 ret=1 seg=1` as a compile-time
string inside a verbatim chain whose sibling fields ARE
measured. CLOSED in `tools/linux-guest/src/w25-sig-init.c`:
every stage field is derived from recorded state -- `ins`
from `rc_act == 0 && rc_blk == 0` (install + mask rcs),
`snd` from `rc_ack == 1` (the sender's ack byte -- newly
captured before the parent's go-write, so the field is
derivable at all), `dlv` from `w25sg_hit > 0` (handler
entries), `hdl` from `w25sg_ok` (the latched payload
verdict), `ret` from `rc_unb == 0` (the unblock rc), `seg`
from `ok_seg` (the fatal decode). A skipped or repeated
stage changes the printed number; `ok=` still binds the
real chain verdict. The emitted wire bytes stay
byte-identical to the frozen carrier's line. Re-derived in
`corr_rev1_all_stage_fields_derived` (the emit window
re-checked operand-by-operand, the ack capture re-read,
the literal chains verified gone, the frozen line re-read
as evidence).

**F-W25SIG-REV-2 (n) -- `ret rc=`'s provenance was never
named.** `w25sg ret rc=0` binds `rc_unb` -- the
rt_sigprocmask(SIG_UNBLOCK) return code -- not the resume
the mark names (rt_sigreturn yields no user-visible rc).
CLOSED in `docs/tracku/W25_SIGNAL_DELIVERY.md`: every
`w25sg ret rc=` mention now names the unblock procmask
within a short window -- the flow bullet, chain item 6,
and the verbatim-chain split note all carry the label.
The field's binding is unchanged; the correction is
doc-side provenance. Re-derived in
`corr_rev2_ret_rc_provenance_labeled` (every mention's
window re-checked for the label, the unblock callsite
re-anchored, the frozen ret line re-read).

**F-W25SIG-REV-3 (n) -- the hush sentence claimed three
emitted marks.** The doc enumerated "(printk-mute /
echo-off / mounts) emit under the uncounted `w25sz`
prefix"; the carrier carries only echo-off + mounts --
the mute emit is gated on the /proc/sys/kernel/printk open
which fails in-guest (the packaged initramfs lacks the
sysctl node, the same absence sibling w25pz shows). CLOSED
in the same doc: the sentence now names `w25sz printk-mute`
as conditional and absent this run; the enumeration is
gone. Re-derived in
`corr_rev3_printk_mute_conditional_named` (the emit still
`fd >= 0`-gated, the carrier re-read echo-off/mounts-only,
the conditional named at every `printk-mute` mention).

**F-W25SIG-REV-4 (n) -- the impl row omitted the negation
names.** The TRACK-U `| w25-signal-delivery |` row's scope
cell named every authored surface except the `.gitignore`
negations every w25 sibling row carries. CLOSED in
`TRACK-U-NATIVE-USERLAND.md`: the row now names
`!kernel/logs/w25-signal-delivery/**/*.{log,txt}` -- the
real committed rules. Re-derived in
`corr_rev4_tracker_names_gitignore` (the row re-read for
`gitignore`, the .gitignore entries re-anchored).

**F-W25SIG-REV-5 (n) -- the `ins` census needle collided
with the abort mark.** The persona's failure path emits
`w25sg ins fail` -- a line the `w25sg ins ` census needle
would count as an install (latent: this run took the
success path). CLOSED in `vmm_smoke/src/linux_leg.rs`:
both counting arms (the THR-fed line arm and the
tail-flush mirror) now require `w25sg ins ` AND NOT
`ins fail`; the persona's emit is unchanged. Re-derived
in `corr_rev5_ins_fail_excluded` (both arm sites
re-anchored with the exclusion, the increment sites
recounted, the persona's abort mark re-read).

**F-W25SIG-REV-6 (n) -- the impl pin never needled the
reap mark.** The doc's verbatim chain includes
`w25sg reap rc=46 st=00000000` at :51974; every other
chain mark was needled or re-derived, the sender-reap was
asserted only by order of mention. CLOSED in
`kernel/tests/r01a-host/src/r_w25_signal_delivery.rs`: the
verbatim mark joins the needle list and the wire-order
asserts gain `snd < reap` + `reap < dlv`. Re-derived in
`corr_rev6_reap_mark_pinned` (the needle + order links
re-read, the carrier line's `st=` decode recomputed --
WIFEXITED with exit code 0 -- `rc=` names the sender pid).

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w25_signal_delivery.rs` and zero edits to the
  review doc's findings -- the corrective addendum is
  append-only.
- Five of the six defect pins flip green by real fixes,
  not by re-aiming assertions; the sixth
  (`..._rev1_...`) is unsatisfiable by shape -- see the
  caveat above.
- Zero `kernel/src`/`shared`/`init`/`libveridian`
  production bytes; `vmm_smoke/src` delta is exactly
  `linux_leg.rs`; `tools` delta is exactly
  `tools/linux-guest/src/w25-sig-init.c`.
- No corrective carrier re-run owed -- the emitted wire
  bytes on every path the committed run exercised are
  byte-identical (the derived operands differ only in
  what a future run with different events would print).
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's verbatim
  gate logs committable:
  `!kernel/logs/corr-w25-signal-delivery/**/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own pins
  green; `defect_n_w25sig_rev{2..6}` flip green on the
  committed tree; paired base-vs-head FAILED-name comm
  recorded verbatim in the sidecar; verbatim suite logs +
  sorted FAILED lists in
  `kernel/logs/corr-w25-signal-delivery/`.
- `cargo build -p vmm_smoke --target x86_64-unknown-none
  --release --features w22-virtio-console` -- the leg
  edits compile clean.
- Persona compile gate: `gcc -static -nostdlib` on
  `tools/linux-guest/src/w25-sig-init.c` -- clean.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt +nightly-2026-09-02 --edition 2021` on the
  authored pin file; lib.rs is NOT rustfmt-normalized
  (the crate tree is not rustfmt-clean at tip; authored
  hunks follow file house style).
- US-ASCII verified on all authored + corrected files.
