# CORR-W25-COPY-FILE-RANGE -- corrective leg of `review/w25-copy-file-range`

Branch `corr/w25-copy-file-range` off `origin/wave1/integration` tip
`d92f5989c` -- the tip carrying this review's own merge (`c2af6b0d6`)
plus the integrator heals, so no fuse was needed; the review verdict is
REVISE -- 0C/0M/0m/4nn (`docs/tracku/reviews/w25-copy-file-range.md`).
All four findings are record-surface prose drift; nothing in the
measured contract was falsified. The defect pins (`defect_n_w25cf_rev*`
in `kernel/tests/r01a-host/src/r_rev_w25_copy_file_range.rs`) stand
VERBATIM and flip green by the real fixes below; the review doc's
findings stand verbatim and close via the append-only
`## Corrective addendum (corr-w25-copy-file-range)` section.

## Findings closed

### F-W25CF-REV-1 (nn) -- CLOSED: first claim scoped to the syscall itself

The lane doc, the `| w25-copy-file-range |` TRACK-U row, the impl
sidecar's LANE section, and the impl pin's header comment all asserted
"the w25 family's FIRST six-argument door". The claim is falsified by
thirteen prior committed `*_sc6` persona doors -- w25-mmap :71 Oct 4;
splice :71, pt :111, rlimit :139, memfd :78, ipv6 :112 Oct 5;
process-vm :61 `w25pv_sc6`, ppoll :113, madvise :83, mremap :75,
userfaultfd :182, io-uring :119, netlink-route :165 Oct 6 -- plus
ext-smp-concurrency's own `sc6` driving mmap(9)+futex(202); the lane's
own `w25-copy-file-range-uart.h`:22 credits `w25pv_sc6` as the shape's
precedent. The true claim is first-as-syscall: nr 326 was never called
anywhere in the corpus.

Fix: every named surface now scopes the first claim to the syscall
itself and names the door-shape precedents (the doc's novelty
paragraph, the row + sidecar LANE glosses, and the impl pin's `//!`
header all re-worded). The merged commit body stands unfixable as
history, disclosed.

### F-W25CF-REV-2 (nn) -- CLOSED: ofx records the true call inputs

The doc + sidecar recorded ofx as "oi=24/oo=20 ... (clamped at psrc's
64-byte EOF -- from off_in 24, request 40 returns 16)". The record
transposed the wire's POST-call pointer values into pre-call inputs and
invented a clamp. The committed call is `oi = 8; oo = 4;
w25cf_cfr(fi, &oi, fo, &oo, 16, 0)` (init.c:278-280) -- a full len-16
copy (8+16=24 < the 64-byte EOF, no clamp); the wire's `oi=24 oo=20`
fields are the post-call pointer values the kernel advanced, and the
lane's real clamp stage is `par`.

Fix: the doc, the sidecar's VERDICT + stage glosses, and the TRACK-U
row now record the true inputs verbatim -- ofx `oi=8/oo=4` len-16 ->
rc=16 full copy, the post-call pointers named as such -- and name
`par` the EOF-clamp stage.

### F-W25CF-REV-3 (nn) -- CLOSED: par is the NULL-offset clamp; pmnt/pdst/pin named

Three phantom names rode the record: the fix gloss laid "pmix + pmpt +
pipe pf[]" (`pmix` appears in zero committed surfaces; the real mount
target is `pmnt`; `w25_pipe(pf)` is created at init.c:540 inside the
`pin` stage, not by `fix`), and the par record said "the second
explicit window: off 48 len 32 into pmix" where par is a NULL-offset
door -- `w25cf_lseek(fi, 48, SEEK_SET)` then
`w25cf_cfr(fi, 0, fo, 0, 4096, 0)` into `pdst`, the 4096 request
clamping to rc=16 at the 64-byte EOF.

Fix: the doc, the sidecar, and the row now name `pmnt` + `pdst`, drop
the phantom `pmix`/`pmpt`, record par's true NULL-offset
lseek-48 + cfr len-4096 -> rc=16 shape, and credit the pipe's creation
to the `pin` stage.

### F-W25CF-REV-4 (nn) -- CLOSED: neg names the negative off_in operand

The neg record said "-EOVERFLOW (off_out beyond ceiling)" / "off_out
beyond the inode ceiling". The committed persona feeds `oi = -8` -- a
negative OFF_IN triggering the uint64 wrap check (pos_in + count <
pos_in in unsigned domain, firing before rw_verify_area's own signed
check) -- with `oo = 8`; the wire `neg rc=-75` is correct, only the
prose operand + mechanism were wrong.

Fix: the doc, the sidecar, and the row now name the negative off_in
operand and the uint64 wrap check; no surface names off_out for neg.

## Scope

Declared fix surfaces only:

- `docs/tracku/W25_COPY_FILE_RANGE.md` -- the novelty paragraph, the
  host-probe enumeration, the fix/offset-protocol/refusal/xdv/cls
  stage glosses (bounded fix sites).
- `TRACK-U-NATIVE-USERLAND.md` -- the `| w25-copy-file-range |` impl
  row prose corrected in place + `| corr-w25-copy-file-range |` END
  row appended.
- `kernel/logs/solo-integration/w25-copy-file-range.cmd.txt` -- LANE
  section, VERDICT gloss, the fix/ofx/par/neg/xdv stage glosses, the
  host-probe enumeration (bounded fix sites).
- `kernel/tests/r01a-host/src/r_w25_copy_file_range.rs` -- the `//!`
  header comment only (comment lines; zero assert/code delta).
- `docs/tracku/reviews/w25-copy-file-range.md` -- append-only
  `## Corrective addendum (corr-w25-copy-file-range)` section (all
  four findings CLOSED + the defect-pins paragraph).
- This doc, the corr sidecar, and
  `kernel/logs/corr-w25-copy-file-range/*` gate logs (new files).
- `kernel/tests/r01a-host/src/lib.rs` x3 admits -- sorted MODS
  (`r_corr_w25_copy_file_range` between `r_corr_w25_chroot_pivot` and
  `r_corr_w25_dns_resolve`), pair-adjacent ROWS
  (`| corr-w25-copy-file-range |` after `| w25-copy-file-range-rev |`),
  END decl + lane comment.
- `kernel/tests/r01a-host/src/r_corr_w25_copy_file_range.rs` -- the
  corr pin module (7 tests).
- `.gitignore` +2 negations
  `!kernel/logs/corr-w25-copy-file-range/**/*.{log,txt}`.

Zero `kernel/src`, `shared`, `libveridian`, `vmm_smoke`, `pm`, `init`,
`tools` bytes -- the init.c comments were already honest (ofx's "16
bytes from src+8", par's "asking 4096 from pos 48", neg's "a negative
off_in", `w25_pipe(pf)` inside the pin stage), so the allowed comment
surface needed no edits. The frozen review pin, the carrier pair
(`carrier-release.host-smp1-m768.{log,cmd.txt}`), the rev sidecar, and
both `kernel/logs/{w25,rev-w25}-copy-file-range/` dirs are
byte-identical; the review doc delta is append-only.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<isolated> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- paired base-vs-head
  run; FAILED comm diff shows the four `defect_n_w25cf_rev*` pins
  flipping green and the corr module's seven tests green; the
  pre-existing expected-red classes stand verbatim.
- `cargo +nightly-2026-09-02 check -p vmm_smoke --target
  x86_64-unknown-none --features w22-virtio-console`.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --edition 2021` on the corr pin file only (the workspace
  fmt is never run).
- US-ASCII on every authored/appended surface.

Verbatim tails: `kernel/logs/corr-w25-copy-file-range/base-suite.log`,
`head-suite.log`, `base-failed.txt`, `head-failed.txt`,
`suite-failed-diff.txt`, `defect-flip-scoped.txt`; this lane's evidence
tail `kernel/logs/solo-integration/corr-w25-copy-file-range.cmd.txt`.

[Written by Devin](https://app.devin.ai/sessions/59063715df66411f8f89fdd8403610d9)
