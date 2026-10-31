# CORR-W19 Net Traffic -- corrective leg

Lane `corr-w19-net-traffic` (corr/w19-net-traffic off
origin/wave1/integration @6cb0adaff) closing all six
findings of the hostile review `rev-w19-net-traffic`
(`kernel/logs/rev-w19-net-traffic/REVIEW-W19-NET-TRAFFIC.md`,
verdict REVISE 0c/1M/3m/2n, merged via PR #266). Zero edits
to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w19_net_traffic.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum) -- the defect pins flip green via
doc/evidence-honesty fixes on the impl lane's own report
machinery. Zero `kernel/src`/`shared`/`tools`/`vmm_smoke`/
`init` bytes.

## Finding -> fix map

**F-W19NT-REV-1 (m) -- run-evidence not committed.** The
impl's intermediate carrier runs were never committed and
are not recoverable. The sanctioned `qualified` leg is
taken: the impl sidecar now marks the guest-diag sweep
bullet and the bisection block as uncommitted observations
(artifacts never committed; claims stand as recorded), the
impl doc marks the bisect table and the guest-side
corroboration paragraph the same way, and the VERDICT
paragraph marks the acb2fecc9 re-run. The claims' substance
is not left unsupported: the review lane's own committed
re-runs under `kernel/logs/rev-w19-net-traffic/` carry the
endpoint pair byte-exact and the guest-side
registered-never-bound image (E-11). Verified live in
`corr_rev1`: the defect pin's own scan still finds no
impl-side `driver=none`+`netinit` artifact, the markers are
present, and the rev re-run files exist with their diag
needles.

**F-W19NT-REV-2 (m) -- `inj=752` misquote.** The committed
w17 line carries `halt_entries=8440 wake_deliveries=8191`
on `w15 done` and `entered=752` with `inj=0` on the
separate `w16intx done` line; the sidecar had fused the
value under the wrong field's name. The quote now reads
`(halt_entries=8440 wake_deliveries=8191; w16intx
entered=752 inj=0)` -- verbatim field names, both counters
kept distinct. `corr_rev2` parses the committed line live
(entered==752, inj==0) and re-checks the sidecar against
that parse.

**F-W19NT-REV-3 (m) -- mechanism over-located.** The
canonical run is provably a single first boot: `nrst=0` on
the w15net census and zero `w17r` door prints anywhere in
the 84,691-line log (re-derived in `corr_rev3`, not just
asserted). The sidecar's mechanism paragraph and the impl
doc now locate the wedge on the pair's first-boot
guest-visible deltas and enumerate them: (a) the
`w17r_reserve_payload` e820 RESERVED entries over the
staged kernel+initrd spans, (b) the KBD/CF9 reset
intercepts, (c) the starve-bound instrumentation. The
discriminating bound is named verbatim: PCI mmio resource
assignment never ran for the function (zero `bar3
committed` vs 3 at the good endpoint), which starves the
caps' BAR-dependent legs; the diag sweep was the intended
allocator-failure-vs-starved-context discriminator. And
the question is now closed rather than left open:
`feat/w19-probe-wedge` (PR #265) root-caused the wedge as
candidate (a) -- the e820 RESERVED spans overlap the
authored PCI0 `_CRS` DWordMemory `[0x100000,0x3FFFFFFF]`,
the guest's `acpi_dev_filter_resource_type` drops the
host-bridge MEM window, and BAR1/BAR3 stay unassignable.
An allocator denial, not a sleeping context; the fix is
merged and the pin verifies `CRS_MEM_WIN_MIN_OFF`/
`CRS_MEM_WIN_LEN_OFF` in `vmm_smoke/src/boot/acpi.rs`.

**F-W19NT-REV-4 (n) -- cap-walk narration over-read.** The
doc listed `cfg_type@+3, bar@+4, offset@+8, length@+12`
per position; the transcript carries only the vndr/next
walk reads (+0/+1) plus `cfg_type@+3` and `bar@+4` -- the
+8/+12 fields are never reached because each cap is
rejected on its unassigned BAR first. The narration now
matches the transcript (`+3/+4/next@+1` and the skip named
as the unassigned-BAR short-circuit), and the same
correction landed in the impl sidecar's fingerprint
parenthesis. `corr_rev4` re-derives the read set from the
committed log (offsets at cap bases 80/96/116/132 are
exactly +0/+1/+3/+4; +8/+12 absent) instead of trusting
either text.

**F-W19NT-REV-5 (n) -- no committed invocation record.**
`kernel/logs/w19-net-traffic/carrier-release.host-smp1-m768.cmd.txt`
is now committed. The runner-emitted sibling itself was
never committed and is unrecoverable, so the file is an
honest reconstruction in the runner's own key=value
format, marked `reconstructed_by=corr-w19-net-traffic`:
box-local fields (timestamps, uname, cpu_model, load_avg,
the concrete run-root) are `unrecorded` rather than
fabricated; the mode/features/smp/memory/backend fields
re-derive from the impl sidecar's recorded recipe and the
script's emitted constants; `iter1_log_sha256` is the live
digest of the committed artifact; and
`iter1_terminal_marker=absent`, `marker_misses=1`,
`exit_status=1` re-derive from the log itself -- the
wedged run rode to the QEMU timeout and carries no
`exiting; teardown via SYS_PROCESS_EXIT` marker.
`corr_rev5` re-verifies the digest live and re-derives the
marker fields against the committed log.

**F-W19NT-REV-6 (M) -- merged tip dead-boot: ALREADY
HEALED upstream; defect pin machinery-broken.** The
defect was real at the review's merge tip `64bcf1513`
(union ELF demand 111 vs band 3888..3998). Before this
lane branched, the feat/w19-second-boot fusion commit
`13b9cdf54` re-aimed `init/src/loader.rs` stage_span to
`base: 3888, limit: 4001` -- "union ELF demand 113 (96
PT_LOAD + 16 stack + DDENV), inside fence 4001..4096" --
which reached wave1/integration via `f6dcccba1` and was
carried through the rng-bind (`8c47187e5`, "stack 16
covers rng 12; stage_span 4001") and probe-wedge merges.
The healed state is verified, not re-fixed: `corr_rev6`
parses the band directly (the unique `base: 3888`,
limit=4001), checks `13b9cdf54` is an ancestor of HEAD,
and proves the lane diff leaves `init/src/loader.rs`
untouched; the demand was additionally re-measured on the
built union ELF at this tree (3 PT_LOAD segments = 96
pages; 96 + 16 stack + 1 DDENV = 113 = the 113-slot
band). **Defect-pin errata:**
`defect_m_w19nt_rev6_stage_span_headroom` itself can
never go green at any revision: its 4000-byte window
from the FIRST `"vmm_smoke.elf"` (a runtime `elf_name`
equality check at loader.rs:2124) never reaches the
spec's band ~11.5 KiB later at :2533, so it panics on
`expect("vmm_smoke band base")` -- verified by
re-deriving its parse at `64bcf1513`, `13b9cdf54` and
the lane base. A flat-window pin whose needle drifted
out of reach is integrator-owned expected-red (zero
review-file edits is a hard bound); `corr_rev6` proves
the machinery defect in-suite rather than asserting it,
and the finding is closed on the verified healed state.
The review's residual suggestion -- a failsafe against
the silent CNODE_MINT retry spin on denied spawn -- is
noted for the integrator but not taken: it is a
production (`init/src`) behavior change outside this
lane's doc-side mandate, and the healed band makes it
latent rather than blocking.

## Discipline kept

- Zero `kernel/src`, `shared/`, `tools/`, `vmm_smoke/`,
  `init/` bytes -- the findings were doc/evidence-honesty
  items plus one already-healed integrator-window defect;
  no leg change was owed or made.
- The review pin file and the review doc's findings carry
  zero edits; closure is the append-only addendum above
  (marked `corr (w19-net-traffic):`).
- The reconstructed `.cmd.txt` impersonates nothing:
  unrecoverable fields are `unrecorded`, the digest is the
  committed artifact's live sha256, and the marker verdict
  is the honest `absent`.
- US-ASCII on every new/edited file.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<repo> cargo test --manifest-path
  <repo>/kernel/tests/r01a-host/Cargo.toml --lib` --
  serial suite; this lane's pins green, five of six
  `defect_*_w19nt_rev*` flip green via the fixes;
  `defect_m_w19nt_rev6_stage_span_headroom` stays
  machinery-red (its 4000-byte window predates the
  spec's comment growth -- it panics ~11.5 KiB short
  of the band, proven in `corr_rev6`), classified
  integrator-owned expected-red with the census drift
  in the sidecar.
- `bash tools/check-abi-freeze.sh` -- PASS (no gated
  surface touched).
- `cargo check -p vmm_smoke --target x86_64-unknown-none`
  -- PASS.
- `rustfmt --check` on the pin file.
