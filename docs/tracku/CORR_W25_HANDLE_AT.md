# CORR-W25-HANDLE-AT -- corrective leg of `review/w25-handle-at`

Branch `corr/w25-handle-at` off `origin/wave1/integration` tip
`c58b9028c` -- the tip carrying this review's own merge (`0476b7144`)
plus the integrator heal, so no fuse was needed; the review verdict is
REVISE -- 0C/0M/0m/2nn (`docs/tracku/reviews/w25-handle-at.md`).
Both findings are record-surface mechanism mislabels; nothing in the
measured contract was falsified (the est wire verdict `rc3=7` opens
and the omf fd_pp re-open `rc=7` stand verbatim on the carrier). The
defect pins (`defect_n_w25ha_rev*` in
`kernel/tests/r01a-host/src/r_rev_w25_handle_at.rs`) stand VERBATIM
and flip green by the real fixes below; the review doc's findings
stand verbatim and close via the append-only
`## Corrective addendum (corr-w25-handle-at)` section.

## Findings closed

### F-W25HA-REV-1 (nn) -- CLOSED: tmpfs' shmem_fh_to_dentry named as the decoder

The init.c comments (:74 stage gloss + :889-896 est block), the lane
doc's correction bullet (:56-62), the impl sidecar's est gloss + the
"TWO GROUND-TRUTH CORRECTIONS" block (:176-180 + :264-267), and the
impl pin's `//` est comment (:729-732) all attributed the
advisory-type result to "exportfs_decode_fh rejects only
FILEID_INVALID outright, so the type field is advisory to the
generic_fh decode" -- falsified twice: the host probe opens
handle_type 0xff on a valid tmpfs handle (FILEID_INVALID is the
ENCODE-side sentinel that `shmem_encode_fh` returns when handle space
runs short; nothing rejects it on decode), and tmpfs' fh_to_dentry is
`shmem_fh_to_dentry` (mm/shmem.c), which never reads fh_type -- libfs'
`generic_fh_to_dentry` DOES switch on fh_type but tmpfs does not use
it. The sidecar even named a nonexistent
`fs/exportfs/decode_fh_generic`. The wire verdict `est rc3=7` is
honest; only the named mechanism was wrong.

Fix: every surface now names `shmem_fh_to_dentry`, which never reads
`fh_type` -- the type field is opaque to the decode, and
FILEID_INVALID is recorded as the encode-side sentinel. The falsified
literals (`advisory to the generic_fh decode`,
`rejects only FILEID_INVALID`, `decode_fh_generic`,
`generic_fh decodes only`) are gone from all four defect-scanned
surfaces; the honest `generic_fh` mint/encoding wording (ino8+gen4
handle shape) stands untouched.

### F-W25HA-REV-2 (nn) -- CLOSED: the mount FD + CAP_DAC_READ_SEARCH named as the re-open authority

The lane doc (:28-30) and the `| w25-handle-at |` TRACK-U row said
"the mount_id the caller hands back for re-open authority".
`open_by_handle_at(mount_fd, handle, flags)` has no mount_id
parameter (fs/fhandle.c): the re-open authority is the mount FD --
ANY open fd on the same superblock, the lane's own omf stage proving
it (`w25ha_obh(fd_pp, &fh_a, O_RDONLY)` opens rc=7 while the O_PATH
mount fd refuses -EBADF) -- plus CAP_DAC_READ_SEARCH in the init
userns (the epm stage's setuid(65534) child answers -EPERM). The
mount_id n2h reports is informational output the kernel never reads
back (`mnt` m1=24 m2=25 differ; obh consumes neither).

Fix: doc + row name the mount-FD + CAP_DAC_READ_SEARCH contract and
mark mount_id informational-only. The phrase is gone from the doc and
the whole TRACK-U ledger -- the defect pin scans the file
whole-file, so the `| w25-handle-at-rev |` row's verbatim quote of
the finding's wording carries `*mount_id*` emphasis to break the
needle honestly (the review doc's own finding text stands verbatim,
as does the row's meaning).

## Scope

Declared fix surfaces only:

- `docs/tracku/W25_HANDLE_AT.md` -- the contract paragraph (mount-FD
  authority) + the correction bullet (shmem_fh_to_dentry).
- `TRACK-U-NATIVE-USERLAND.md` -- the `| w25-handle-at |` impl row
  prose corrected in place (both fixes), the `| w25-handle-at-rev |`
  row's quote needle-broken (`*mount_id*` emphasis -- the only edit
  that row carries), `| corr-w25-handle-at |` END row appended.
- `kernel/logs/solo-integration/w25-handle-at.cmd.txt` -- the est
  gloss + the ground-truth-correction block (bounded fix sites).
- `kernel/tests/r01a-host/src/r_w25_handle_at.rs` -- the `//` est
  comment only (comment lines; zero assert/code delta).
- `tools/linux-guest/src/w25-handle-at-init.c` -- the two `/* */`
  est comments only (comment lines; zero code delta).
- `docs/tracku/reviews/w25-handle-at.md` -- append-only
  `## Corrective addendum (corr-w25-handle-at)` section (both
  findings CLOSED + the defect-pins paragraph).
- This doc, the corr sidecar, and
  `kernel/logs/corr-w25-handle-at/*` gate logs (new files).
- `kernel/tests/r01a-host/src/lib.rs` x3 admits -- sorted MODS
  (`r_corr_w25_handle_at` between `r_corr_w25_getrandom` and
  `r_corr_w25_inotify`), pair-adjacent ROWS
  (`| corr-w25-handle-at |` after `| w25-handle-at-rev |`),
  END decl + lane comment.
- `kernel/tests/r01a-host/src/r_corr_w25_handle_at.rs` -- the
  corr pin module (5 tests).
- `.gitignore` +2 negations
  `!kernel/logs/corr-w25-handle-at/**/*.{log,txt}`.

Zero `kernel/src`, `shared`, `libveridian`, `vmm_smoke`, `pm`, `init`
bytes. The frozen review pin, the carrier pair
(`carrier-release.host-smp1-m768.{log,cmd.txt}`), the rev sidecar, and
both `kernel/logs/{w25,rev-w25}-handle-at/` dirs are byte-identical;
the review doc delta is append-only; init.c + impl-pin deltas are
comment lines only.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<isolated> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- paired base-vs-head
  run; FAILED comm diff shows the two `defect_n_w25ha_rev*` pins
  flipping green and the corr module's five tests green; the
  pre-existing expected-red classes stand verbatim.
- `cargo +nightly-2026-09-02 check -p vmm_smoke --target
  x86_64-unknown-none --features w22-virtio-console`.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --edition 2021` on the corr pin file only (the workspace
  fmt is never run).
- US-ASCII on every authored/appended surface.

Verbatim tails: `kernel/logs/corr-w25-handle-at/base-suite.log`,
`head-suite.log`, `base-failed.txt`, `head-failed.txt`,
`suite-failed-diff.txt`, `defect-flip-scoped.txt`; this lane's evidence
tail `kernel/logs/solo-integration/corr-w25-handle-at.cmd.txt`.

[Written by Devin](https://app.devin.ai/sessions/8ed0c62cbca34c9ab8491dea141eb43c)
