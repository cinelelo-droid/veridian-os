# CORR-W20 Net Traffic -- corrective leg

Lane `corr-w20-net-traffic` (corr/w20-net-traffic off
origin/wave1/integration @97a1853a9, the tip carrying the
review's merge) closing all four findings of the hostile
review `rev-w20-net-traffic`
(`kernel/logs/rev-w20-net-traffic/REVIEW-W20-NET-TRAFFIC.md`,
verdict REVISE 0c/0M/2m/2n, merged via PR #276). Zero edits to
the review pin file
(`kernel/tests/r01a-host/src/r_rev_w20_net_traffic.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum) -- the defect pins flip green via
narration corrections on the impl lane's own report machinery:
`docs/tracku/W20_NET_TRAFFIC.md`, the `r_w20_net_traffic` pin
docstring, the `tools/linux-guest/src/net-init.c` comments,
the impl sidecar
`kernel/logs/solo-integration/w20-net-traffic.cmd.txt`, and
the `| w20-net-traffic |` TRACK-U row. Zero
`kernel/src`/`shared`/`vmm_smoke`/`init` bytes; the only
`tools/` delta is comment text.

No corrective carrier re-run is owed: all four findings are
narration defects. The reviewed canonical log at
`kernel/logs/w20-net-traffic/carrier-release.host-smp1-m768.log`
stays byte-identical -- the frozen review pins verify it
verbatim (sha256 `289dfdd63bdab0f7...`, 259,454 lines).

## Finding -> fix map

**F-W20NT-REV-1 (m) -- the wedge transcript ran THREE passes,
not "TWICE".** The committed baseline
(`kernel/logs/w19-probe-wedge/carrier-release.host-smp1-m768.log`)
carries three vq-setup passes: q0 vector writes at
42797/43491/44177, q1 per-vq writes at 43025/43719 plus the
shared-policy write at 44405, three `0xffff` vector-NONE
teardowns at 43085/43779/44465, then status `0x8b` at 44565.
The doc's own quoted census encodes the same count
(`noff=6` = 3x2 `queue_notify_off` reads, `qsz=12` =
3x2x2 size accesses, `qpgm=48` = three full two-queue
programs). The doc now narrates three passes -- two under the
per-vq vector policy, one under the shared-vector fallback --
and `corr_rev1` re-counts the io trace and cross-checks the
census literals.

**F-W20NT-REV-2 (m) -- the bound blamed fields; the cause is
ordering.** The served reply's fields already satisfy the
pending `10.0.2.2` solicitation exactly -- `corr_rev2` parses
the `W15_RX_FRAME` const in `linux_leg.rs` and re-checks
sender proto `10.0.2.2` (the who-has target) and target proto
`10.0.2.15` (the solicitor). The real cause is re-derived
from the canonical log: the reply is served at line 187926 on
the first RX doorbell-page fault at device-open, ~3,479 lines
before the first UDP send at 191405 creates the solicitation;
Linux drops unsolicited ARP replies (`__neigh_lookup(...,
creat=0)` creates no neighbour entry), and `W12Wire` serves
`W15_RX_FRAME` exactly once (`rx_len` returns the frame only
while `rx_armed`, consumed on the first fill), so the entry
sits INCOMPLETE forever. The doc's Bound section, the impl
pin docstring ("pre-seeds the guest ARP cache" is gone), both
`net-init.c` comments ("completes the exchange" is gone from
each), the impl sidecar's NAMED BOUNDS entry, and the TRACK-U
row all attribute the entry to ordering and name
answer-on-demand injection -- a reply served in response to
the solicitation itself (e.g. a second solicitation) -- as
the successor path.

**F-W20NT-REV-3 (n) -- `npf=1 txk=0` was uncommitted-probe
evidence cited as measured.** No committed artifact carries
the intermediate (post-notify-fix, pre-LINK_UP) state:
`corr_rev3` walks the committed `*.log` files under
`kernel/logs` and re-derives that zero committed
`w15net done` census lines pair `dok=1` with `txk=0`
(the only `dok=1` census is the canonical
`npf=2 txk=1 rxk=1` tail). The doc, the impl sidecar, and the
TRACK-U row now cite the intermediate run explicitly as
uncommitted probe evidence -- the w17-class
uncommitted-probe precedent (rev-w17-userspace-bind N-3)
named, rather than a derivable measurement.

**F-W20NT-REV-4 (n) -- the TRACK-U row misquoted
`used=1`.** The committed census line at 259439 reads
`used=12` (used-ring posts across both queues). The
`| w20-net-traffic |` row's RX-evidence quote now reads
`rxb=42 used=12`; `corr_rev4` re-parses `used=` off the
committed census line and checks the row's quote against
that parsed value, not a literal.

## Discipline kept

- Zero `kernel/src`, `shared/`, `vmm_smoke/`, `init/` bytes;
  the only `tools/` delta is comment text in `net-init.c`.
- The review pin file and the review doc's findings carry
  zero edits; closure is the append-only addendum (marked
  `corr (w20-net-traffic):`).
- The frozen canonical logs are untouched; the frozen review
  pins keep verifying them verbatim.
- US-ASCII on every new/edited file.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<repo> cargo test --manifest-path
  <repo>/kernel/tests/r01a-host/Cargo.toml --lib` -- serial
  suite; this lane's 6 pins green, all four
  `defect_*_w20nt_rev*` flipped green; paired FAILED-name
  diff vs the base worktree verbatim in the sidecar.
- `bash tools/check-abi-freeze.sh` -- PASS (no gated
  surface touched).
- `rustfmt --check` on the pin file (own file only;
  lib.rs/mod-declaring files never formatted).
- US-ASCII on authored bytes.
