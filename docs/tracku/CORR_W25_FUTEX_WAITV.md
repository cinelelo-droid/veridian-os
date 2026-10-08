# CORR-W25-FUTEX-WAITV -- corrective leg closing rev-w25-futex-waitv findings 2/3/4

Lane: `corr/w25-futex-waitv` off `origin/wave1/integration`
tip `28d0d7dda` (the integrator fence-heal commit itself,
so no fuse was needed). Review:
`docs/tracku/reviews/w25-futex-waitv.md` (verdict REVISE --
1C/1M/1m/1nn). The `defect_F_w25fv_rev{1..4}_*` pins in
`kernel/tests/r01a-host/src/r_rev_w25_futex_waitv.rs` assert
the corrected states; the closures land with zero edits to
the review pin file, zero edits to the review doc's findings
(an append-only `## Corrective addendum
(corr-w25-futex-waitv)` section closes the report), and zero
kernel/src/shared/libveridian/pm/vmm_smoke/init/tools bytes.

## F-W25FV-REV-1 [C] -- armed band breached; clause recorded the lane-tip measure

CLOSED integrator-side before this lane branched: heal
commit `28d0d7dda` re-aimed the GpaMap committed-GPA census
table 224 -> 200 recs, deduped census code, and pooled the
done-banner literals, re-measuring the union ELF at 189
PT_LOAD (161+17+11) = demand 208 sha256 31b211147d2dd774..
-- inside the integrator-frozen armed band 3888..4096. The
loader clause records the merged-tip truth (192 PT_LOAD
162+18+12 = demand 211 over the band before the diet).
`defect_F_w25fv_rev1` verified green on the merged tree at
base + head; no re-diet by this lane.

Residual records heal (this lane): the lane doc's fence
paragraph, the TRACK-U `| w25-futex-waitv |` impl row's
graft clause, and the impl pin's fence doc comments (the
`//!` header sentence + the `///` lead on `stage_span_held`)
still repeated the lane-tip-measure-as-graft and stale
baseline-sha prose. All three now record the merged-tip
union truth and the healed sha. Comment-only on the pin;
zero test/assertion bytes.

## F-W25FV-REV-2 [M] -- host dry-run evidence provenance-impossible

The committed `dry-run.strace` records 45 `write(1,` emit
syscalls and `dry-run.out` carries 46 mark lines -- but the
merged `w25_mark` is COM1-raw/ioperm ONLY
(`w25-proc-uart.h:253-271`): on this host `ioperm(0x3f8)`
is -EPERM, so a faithful host re-run of the committed
source emits ZERO marks on fd 1 (the review's
`kernel/logs/rev-w25-futex-waitv/host-reprobe.*`:
45x ioperm -EPERM, 0 `write(1,`, 43 futex_waitv calls on
the same 6.8.0-1061-aws kernel). The artifacts were
captured from a host-probe build whose marks printed over
stdout -- a source state that exists nowhere in this
history. The strace's syscall-level verdicts remain
genuine observations.

CLOSED: `docs/tracku/W25_FUTEX_WAITV.md` (evidence
paragraph + header) admits the fd-1 provenance and the
zero-mark re-run truth; `kernel/logs/solo-integration/
w25-futex-waitv.cmd.txt` and `kernel/logs/w25-futex-waitv/
host-probe.log` gain append-only corrective notes; the
TRACK-U impl row's gates claim corrected.

## F-W25FV-REV-3 [m] -- strace envelope narration falsified

The committed strace records a PLAIN non-namespaced run:
real host pids 36046-36051, si_uid=1000, mount/printk/
ttyS0 refused (EPERM/ENOENT/EACCES). It is not a capture of
the probe's `sudo -n unshare --fork --pid --mount-proc
-Urn` envelope -- and not even the same run as the .out:
the .out's `ini` reports pid=1 and enters `all`, while the
strace's `ini` records the host pid failing (ok=0) and
drops out of `all`.

CLOSED: the doc's header + evidence paragraph and the
impl row re-narrate the plain envelope; the falsified
envelope-twin phrase is gone everywhere.

## F-W25FV-REV-4 [nn] -- `all` presence-conditional unflagged

`w25fv_all` emits a name iff its verdict bit held
(`init.c:299-305` `if (!v) return;`) -- `all` is a
presence-list aggregate, not a fixed roster. On the guest
`ini` holds (pid=1); on the plain host run it fails and
`all` silently omits it -- the strace's `all` line
demonstrates exactly that.

CLOSED: `all` flagged presence-conditional on the lane
doc (`all` bullet + evidence paragraph), the TRACK-U impl
row, and the host-probe.log corrective note.

## Verdict of the corrective pass

Every falsified narrative/record surface rewritten to the
re-derived truth; the defect pins hold on the healed
surfaces -- F-1 verified green integrator-side at both
ends, F-2/3/4 flip green by this lane's heals. Zero
kernel/src/shared/libveridian/pm/vmm_smoke/init/src/tools
bytes; review pin byte-identical; review doc append-only.

## Discipline kept

- emit discipline: every counted `w25fv <stage>` mark
  emits only after its own rc check; `w25fv fail <s>`
  alias-impossible; `w25xz` hush uncounted; single COM1
  writer (children report over pipes).
- radix-12 fence: records-only lane -- zero graft bytes,
  zero PT_LOAD delta.
- append-only surfaces: review doc, impl sidecar, and
  host-probe.log gain END notes only; the review pin and
  the review doc's findings are byte-identical.

## Gates

- module: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=<isolated>
  cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib futex_waitv`
  -- impl 8 + rev 14 + corr 8 all green at head.
- paired: base detached `28d0d7dda` vs head, sequential
  legs, FAILED comm + classification (verbatim tails in
  `kernel/logs/solo-integration/corr-w25-futex-waitv.cmd.txt`,
  logs `kernel/logs/corr-w25-futex-waitv/`).
- abi: `bash tools/check-abi-freeze.sh`.
- fmt: `rustfmt --edition 2021` on this lane's own pin
  file only.
- ascii: US-ASCII on every lane-authored file and every
  authored diff line.
