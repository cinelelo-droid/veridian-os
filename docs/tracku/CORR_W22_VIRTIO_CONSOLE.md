# W22-VIRTIO-CONSOLE CORR -- corrective closure of
# rev-w22-virtio-console

Lane `corr/w22-virtio-console`. Closes all three findings of
the hostile review `rev-w22-virtio-console`
(`docs/reviews/REVIEW-W22-VIRTIO-CONSOLE.md` -- REVISE
0c/0M/1m/2n; review of impl `feat/w22-virtio-console`, merged
at `5a0f1f77f`). Branched `corr/w22-virtio-console` off
`origin/wave1/integration` tip `9de1617fd` (the review merge
is inside). Every `defect_*_w22vc_rev*` pin flips green with
zero edits to
`kernel/tests/r01a-host/src/r_rev_w22_virtio_console.rs` and
zero edits to the review doc's findings (append-only
corrective addendum).

## Per-finding closure

- **F-W22VC-REV-1 (m) -- the canonical log is re-emitted on
  tip.** The committed emitter prints ` st=` after `present=`
  in `w22con_done` but both census lines in the committed log
  lacked the field -- the log predated the emitter, so the
  committed artifact did not verify the committed code. The
  carrier run was re-executed on `9de1617fd`
  (`VMM_SMOKE_FEATURES=w22-virtio-console`,
  `tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu
  host --smp 1 --memory 768 --release --timeout 3600`):
  `terminal_marker=observed`, `marker_misses=0`,
  `exit_status=0`, clean teardown via `SYS_PROCESS_EXIT` --
  the w21-class environment stall did NOT reproduce on this
  box. The new canonical is
  `kernel/logs/w22-virtio-console/carrier-release.host-smp1-m768.log`
  (252,615 lines, sha256 `7a0abce9d464...`): both
  `w22con done:` census lines carry ` st=` (st=1
  pre-exchange, st=15 at teardown) and every pinned census
  field re-derives byte-identical (`bell=2 txk=1 rxk=1
  txc=28 txb=54 rxc=1 rxb=26 rxst=26 rxpend=0`). The one
  sanctioned expected-red is the frozen green pin's literal
  line-count assertion (`252_531` ->
  `closing_census_and_teardown_verbatim`), enumerated in the
  sidecar; the defect pin flips green on the real fix. Every
  record quoting the stale artifact is re-derived:
  `carrier-release.host-smp1-m768.cmd.txt`, the impl
  sidecar, the lane doc, and the TRACK-U impl row (sha256 +
  line count + closing census quote); the review doc's
  findings quote the old sha verbatim and stay frozen --
  this addendum names the supersession.
- **F-W22VC-REV-2 (n) -- the row census names the live count.**
  The `| w22-virtio-console |` TRACK-U row's pin cell claimed
  "; 6 tests)"; the impl pin file carries ten `#[test]` fns.
  The row now reads "; 10 tests)" and the corr pin re-derives
  the count live from
  `kernel/tests/r01a-host/src/r_w22_virtio_console.rs`
  (`count_lines(pin, "#[test]") == 10` and the row carries the
  re-derived claim string, not just the fixed literal).
- **F-W22VC-REV-3 (n) -- the served id is the modern pci id
  `0x1043`.** The lane surfaces mislabeled the device as
  "virtio 1.x legacy, device id 3 / transitional pci id
  0x1003" (the transitional console id is the legacy
  binding); the model serves `CONSOLE_PCI_ID = 0x1040 +
  VIRTIO_DEV_CONSOLE = 0x1043` and the guest's enumerate read
  proves it (`w17 con cfg rd off=0 n=4 v=0x10431af4` in the
  committed log). Every surface that paired the transitional
  label with the wrong id as the served id is corrected to
  name the modern pci id `0x1043`: the lane doc
  `docs/tracku/W22_VIRTIO_CONSOLE.md`, the TRACK-U impl row,
  the impl pin header
  `kernel/tests/r01a-host/src/r_w22_virtio_console.rs` (both
  the comment and the `pci_id_present` needle), the lib.rs END
  decl comment, and the TRACK-U review row's F-3 citation
  (which quoted the mislabel verbatim -- it now says
  "a transitional-id mislabel" and keeps `0x1043`); the
  verbatim wrong id remains in the frozen review doc, which is
  where the citation belongs. The corr pin asserts zero lines
  pairing the transitional label and the wrong id across
  doc/row/pin/lib and re-pins the `0x1043` label + the
  enumerate proof.

## What the lane touched

Docs/records only -- zero `kernel/src`, `shared`, `tools`,
`init/src` bytes and zero `vmm_smoke` bytes: the TRACK-U impl
row (count + id), the TRACK-U review row (F-3 citation), the
lane doc (id label, census quote/sha/line-count per F-1
outcome), the impl pin header + needle, the lib.rs decl
comment, the review doc (append-only corrective addendum),
the corr pin file + doc + sidecar, lib.rs x3 admits, and the
TRACK-U END row.

The canonical carrier log itself
(`kernel/logs/w22-virtio-console/carrier-release.host-smp1-m768.log`,
re-emitted) plus its run record (`.cmd.txt`) and the
log-quoting surfaces re-derived above.

## Defect pins

`defect_m_w22vc_rev1_log_census_shape_stale`,
`defect_n_w22vc_rev2_tracku_test_count`,
`defect_n_w22vc_rev3_transitional_id_mislabel` -- all three
flip green via the artifact fixes; zero pin-file edits.

Lane pin
`kernel/tests/r01a-host/src/r_corr_w22_virtio_console.rs`
(N tests); sidecar
`kernel/logs/solo-integration/corr-w22-virtio-console.cmd.txt`;
TRACK-U END row `| corr-w22-virtio-console |`; lib.rs x3
admits (sorted MODS + sorted ROWS + END decl).
