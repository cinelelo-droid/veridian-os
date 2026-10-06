# CORR-W25 MOUNT-API -- corrective leg

Lane `corr-w25-mount-api` (corr/w25-mount-api off
origin/wave1/integration tip `04632c341` -- the review's
own merge `0a408d618` already sits on it) closing the
five findings of the hostile review `rev-w25-mount-api`
(`docs/tracku/reviews/w25-mount-api.md`, verdict
REVISE -- 0C/0M/0m/5nn). Zero edits to the review pin
file (`kernel/tests/r01a-host/src/r_rev_w25_mount_api.rs`)
and zero edits to the review doc's findings (append-only
`## Corrective addendum (corr-w25-mount-api)`). The lane
delta is record surfaces only: the TRACK-U
`| w25-mount-api |` impl row's stage_span + Re-aim
clauses, the impl lane sidecar's ini gloss + uapi
literal, and the two persona sources carrying the pinned
source-of-truth literals (`w25-mount-api-uart.h` mask +
statfs decl, `w25-mount-api-init.c` comment) -- no emit
loop, wire byte, kernel, leg, init, or pm byte.

No corrective carrier re-run is owed: every finding is a
record-surface falsity -- the committed carrier
(`kernel/logs/w25-mount-api/carrier-release.host-smp1-m768.log`,
sha256
`539e373b4c3f2615ed68bfa1b7c6a7cb7b045ec28df4a979b55436ff69c461d0`,
113,095 lines) already carries the truth and stays the
runtime evidence under the frozen pins. The persona
rebuild (gcc, pack script) still yields a 10,984-byte
init whose recorded marks reproduce byte-identically --
every field the persona prints precedes f_fsid in the
wire struct, and the F-3 fix only shrinks the declared
tail. The healed states are re-derived host-side by
`r_corr_w25_mount_api.rs`.

## Finding -> fix map

**F-W25MA-REV-1 (nn, record-only) -- the impl TRACK-U
row labeled the lane-tip stage_span measure as
merged-tip.** The `| w25-mount-api |` END row's
stage_span clause read "FEATURED union ELF re-measure on
this merged tip (128+15+11=154 PT_LOAD, demand 171, band
3888..4059; limit 4057 -> 4059)" and its Re-aim column
claimed "ELF sha 7a879fdb" for the merged tip. Those are
the lane-tip numbers (loader.rs `Re-aim (w25-mount-api)`
clause verbatim); the lane's OWN union clause records
the merged-tip truth -- 156 PT_LOAD pages (130+15+11),
demand 173, band 3888..4061, limit 4060 -> 4061, sha
559838ce -- which this review rebuilt byte-exact.
CLOSED: the row's stage_span clause now records
"130+15+11=156 PT_LOAD, demand 173, band 3888..4061;
limit 4060 -> 4061 on the merged tree" and appends a
"lane-tip verbatim 128+15+11=154/171/3888..4059
superseded honestly at merge" label with a
corr-w25-mount-api re-label note; the Re-aim clause
names sha 559838ce for the merged tip with the lane-tip
sha riding its lane clause. Re-derived in
`corr_rev1_tracku_stagespan_measure` (both loader
clauses verbatim + every merged-tip figure in the row +
the falsified juxtapositions gone + every lane-tip
figure positioned after the row's "lane-tip" marker).

**F-W25MA-REV-2 (nn, record-only) -- the declared
MOVE_MOUNT__MASK carried the pre-6.8 value under a
re-check claim.** `W25MA_MOVE_MOUNT__MASK` was
`0x00000177` in w25-mount-api-uart.h (and the sidecar's
uapi line repeated `MOVE_MOUNT__MASK=0x177`), both under
a "re-checked against linux/mount.h" provenance claim.
The uapi value is `0x00000377`: linux 6.8 joined
MOVE_MOUNT_SET_GROUP 0x00000100 and MOVE_MOUNT_BENEATH
0x00000200 into the mask (host /usr/include headers are
pre-6.8 and still show 0x177 -- not the oracle; the
box's 6.8 kernel headers this review audited carry
0x377, and the staged 7.1.13 guest kernel inherits it).
A dead provenance constant -- zero call sites, zero wire
impact. CLOSED: the header declares 0x00000377 with a
re-verification comment and the sidecar literal reads
0x377 with the 6.8 join noted. Re-derived in
`corr_rev2_move_mount_mask_uapi` (every BENEATH-bearing
uapi mount.h on the box re-parsed: its flag-OR equals
its declared mask equals 0x377; the persona decl parsed
to the same value; the sidecar literal healed).

**F-W25MA-REV-3 (nn, record-only) -- the declared
statfs layout had a 16-byte fsid.** `w25ma_statfs`
declared `long long f_fsid[2]` (16 B) where uapi
`__kernel_fsid_t` is `struct { int val[2]; }` = 8 B;
every field after it stood 8 bytes high (f_namelen real
@64 declared @72, sizeof 128 vs 120). Every field the
persona consumes (f_type @0, f_bsize @8, f_blocks @16)
precedes f_fsid, so the recorded wire bytes were always
right -- the falsity was the declared layout itself.
CLOSED: `int f_fsid[2]`; the header comment now records
the uapi layout (f_fsid @56, f_namelen @64, f_frsize
@72, f_flags @80, f_spare @88, sizeof 120). Re-derived
in `corr_rev3_statfs_layout_uapi` (gcc static_assert
probes compile the real header: every offset + sizeof
120 pinned, and independently cross-checked against the
libc `struct statfs` the uapi defines).

**F-W25MA-REV-4 (nn, record-only) -- the sidecar
glossed `clk=0` as a clock reading.** The lane sidecar
glossed the ini mark's `clk=0` as the
clock_gettime(CLOCK_MONOTONIC) reading "0 ms" at a
"guest ... clock epoch". The field prints `crc` -- the
syscall's RETURN CODE (0 = success), bound at init.c
:154 `w25ma_clock_mono(&t0)` and emitted at :160-161;
the lane's own :152 comment says "a CLOCK_MONOTONIC read
rc". CLOSED: the gloss reads "answered rc 0 at wire
time (clk=0 -- the syscall's return code, 0 = success)"
with a re-gloss note citing the init.c line numbers.
Re-derived in `corr_rev4_sidecar_clk_gloss` (the init.c
emit chain re-walked -- singleton clock bind feeding the
` clk=` emit + the rc comment + the wire's ini mark a
singleton + the healed gloss present + the stale
phrasing gone).

**F-W25MA-REV-5 (nn, record-only) -- the open_tree
fallback comment called /w25ma-src empty.** init.c
:369-370 said the fallback "falls back to cloning the
empty /w25ma-src dir". The dir stage creates
/w25ma-src AND seeds /w25ma-src/tag.txt at :176-183 (the
dir mark's `tg=2` field is that write's rc,
wire-verified at carrier :48053), and the fallback's
witness stat consumes /w25ma-cln/tag.txt exactly when
the fallback fires -- the witness works BECAUSE the dir
is non-empty. CLOSED: the comment now reads "falls back
to cloning the seeded /w25ma-src dir (its tag.txt rides
the clone as the witness inode)". Re-derived in
`corr_rev5_src_comment_seeded` (the seeded wording
present + the "empty" wording gone + the singleton
mkdir/tag.txt/witness-path sites re-walked + the
carrier dir mark re-parsed tg=2).

## Discipline kept

- RECORD-DOMAIN ONLY: zero `kernel/src`, `shared`,
  `libveridian`, `vmm_smoke`, `init`, `pm` bytes -- the
  whole lane delta is .gitignore negations, the TRACKER
  (the impl row's corrected clauses + the new corr END
  row), the review doc's append-only addendum, this corr
  doc, the impl lane sidecar's two fix sites, the two
  persona sources' fix sites, this lane's own sidecar +
  pin file + lib.rs admits, and the paired gate logs
  under `kernel/logs/corr-w25-mount-api/`. The scope pin
  `corr_scope_record_surfaces_only` asserts the
  committed delta name-list plus append-only on the
  review doc, row-confinement on TRACKER, fix-site
  confinement on the impl sidecar + uart.h + init.c, and
  the tools delta == exactly the two persona sources.
- Frozen surfaces untouched: `r_rev_w25_mount_api.rs`
  byte-identical; the review doc's findings stand (the
  addendum is END-appended); the impl pin, pack script,
  carrier log, and both `kernel/logs/{w25,rev-w25}-
  mount-api/` evidence dirs are byte-identical.
- The defect pins flip green by the real fixes named in
  each finding's FIXED clause (the corrected records now
  hold), not by editing the pins.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=/tmp/<leg>-
  target cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- paired
  base-vs-head run (base detached at `04632c341`, head
  this branch); sorted FAILED-name comm = base-only
  exactly the five defect pins flipping green; head-only
  = sanctioned successor-scope classes only. Verbatim
  logs + sorted lists under
  `kernel/logs/corr-w25-mount-api/`.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `cargo build -p vmm_smoke --target x86_64-unknown-none
  --release --features w22-virtio-console` -- clean
  (this lane authors zero vmm_smoke bytes).
- gcc persona rebuild via
  `tools/linux-guest/pack-w25-mount-api-initramfs.sh` --
  clean; init ELF 10,984 B, cpio 12,288 B.
- `rustfmt` on `r_corr_w25_mount_api.rs`; US-ASCII on
  every authored surface.
- Verbatim tails + EXPECTED-RED classification in
  `kernel/logs/solo-integration/corr-w25-mount-api.cmd.txt`.
