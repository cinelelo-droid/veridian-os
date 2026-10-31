# REVIEW-W1-DMA_UNMAP_TCG — hostile independent review of lane `dma-unmap-tcg`

Date: 2026-09-28. Branch `rev/w1-dma-unmap-tcg` off `feat/w1-dma-unmap-tcg`
(head `1f8eb1b2`, base `wave1/integration` tip `83cfef9f` = merge-base,
verified). PR under review: https://github.com/cinelelo-droid/veridian-os/pull/23.
Review lane — read-only on production files and the lane's files;
review artifacts only, no defects fixed.

Subject: evidence-only lane discharging the R0_14 gate audit §5's named
carry "**TCG unmap→reclaim consumer** (zero in-tree `virtio_dma_unmap`
callers post-39.4) — the TCG leg rides the first in-tree consumer" —
41-ev's `vblk_ev_unmap_reclaim` arc (`vmm_smoke/src/pt_leg.rs`) run under
QEMU-TCG via `tools/run-r38-2-tcg.sh --init-features ptvblk --intremap 1
--smp 1 --repeat 3 --timeout 300`, serial committed under
`kernel/logs/tcg-dma-unmap/`.

## Verdict

**SOUND** — `0c/0M/0m/2n` (0 critical / 0 major / 0 minor / 2 notes).

Every self-reported claim re-derived independently and held: the committed
serial triad carries the leg's named bounds verbatim and in order in all
three iterations; the runner sidecar's exit codes, chain verdicts, sha256
digests, and line-cited verbatims all reproduce; the downstream wedge is
real, downstream, and preexisting; all lane conventions landed; the ABI
freeze passes; and the host-suite failure class is exactly the claimed
batched re-aim set.

## Findings

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|-------------------------------------------|------------------|
| F-W1-DMA_UNMAP_TCG-1 | nit | `docs/tracku/W1_DMA_UNMAP_TCG.md:109-111` + `kernel/logs/solo-integration/dma-unmap-tcg.cmd.txt:31-32` | **Slot-value attribution compresses two commits.** The prose says wave-a-c4 (`ce06c7ec`) delivers the choreo program "via a Notification retype at init slot `CHOREO_DOORBELL_SLOT=499`". `ce06c7ec` minted the consumer at slot **498** (`+const CHOREO_DOORBELL_SLOT: u64 = 498;`); `d85ef415` ("slot-498", 2026-09-27 21:28Z) bumped it to 499. The mechanism attribution (c4 = the must-succeed consumer) is correct; the `=499` literal belongs to the later commit. The wedge narrative is unchanged either way. | Name both commits (c4 = the consumer, d85ef415 = the 498→499 bump) or drop the `=499` literal from the attribution clause. |
| F-W1-DMA_UNMAP_TCG-2 | nit | `kernel/logs/tcg-dma-unmap/r38-2-pttcg.cmd.txt:15` | **The committed runner sidecar's `note=` field is canned 38.2b/ptgpu boilerplate.** It describes "the ptgpu milestone completed … riding the 38.1 chunk-granular IoMem machinery" — the runner's own emitted text, verbatim, which the lane cannot alter without touching the tool. But neither the lane doc nor the lane sidecar flags it as boilerplate, so a cold reader of the cell can misread it as this leg's purpose. | One clause in the lane sidecar or doc noting `note=` is the runner's canned milestone string, not lane-authored prose. |

## Verification ledger (claim → evidence → result)

**Gates re-run on this head (`rev/w1-dma-unmap-tcg` @ lane head):**

- `bash tools/check-abi-freeze.sh` → all three PASS lines, `exit=0`.
  Matches the sidecar's gate-2 claim verbatim.
- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml
  --lib w1_dma_unmap` → `ok. 5 passed; 0 failed` (the lane's own
  pin module).
- Full `--lib` suite → `FAILED. 6458 passed; 410 failed; 19 ignored` —
  byte-identical to the sidecar's gate-1 claim. Failure names sampled:
  every panic is the batched re-aim class — "an unexpected U-ledger row
  follows …", "must be the lib.rs END decl or a successor", "TRACK-U
  |-row census drifted (442 vs 441)". None name this lane's logic.
- `cargo check -p veridian-kernel --target x86_64-unknown-none
  --features ""` → `Finished`. (Zero kernel bytes in the lane; one
  profile re-run as a spot check.)

**Markers verbatim — each claimed bound grepped in all three committed
serials, ordered positions verified:**

| marker | r1 | r2 | r3 |
|--------|----|----|----|
| `pt vblk live map iova=0x40020000` | 615 | 617 | 615 |
| `pt vblk ev unmap iova=0x40020000 ok` | 618 | 620 | 618 |
| `pt vblk ev remap iova=0x40020000 ok` | 620 | 622 | 620 |
| `pt vblk ev unmap-stale iova=0x40021000 ok` | 623 | 625 | 623 |
| `pt vblk ev unmap-zero refused` | 624 | 626 | 624 |
| `pt vblk live armed` | 626 | 628 | 626 |

Ordering is strictly increasing in every iteration; `pt legs done`
follows in r1/r2 and precedes the doorbell FATAL in r3 (serial
interleave — consistent, not a defect). The bounds match the leg's doc
comment at `pt_leg.rs:1163-1177` verbatim: the unmap's success, the
re-claim's admission proving the live retire, the never-mapped
no-record `Ok`, and the zero-length typed refusal.

**Runner sidecar re-derived:** `backend=QEMU-TCG`, `init_features=ptvblk`,
`intremap=1`, `smp=1`, `repeat=3`, `timeout_s=300`,
`iter{1,2,3}_exit_status=124` + `timeout_status=timed_out`,
`iter{1,2,3}_marker_chains=broken`, `exit_status=0`. The runner's own
source (`tools/run-r38-2-tcg.sh:1275-1300`) confirms marker chains do
not gate `exit_status` — 124 is the designed exit and `broken` is
recorded, not laundered. All three `iter*_log_sha256` values reproduce
byte-for-byte (`sha256sum` on the committed logs). Line-cited verbatims
checked against the logs: iter1 462/489/498, iter2 463/490/499, iter3
462/471/496 — the DRIVER_DOMAINS claim, the spawn, and the
DEVICE_CLAIMED refusal land at the cited lines exactly; the
`iter*_vblk_verbatim` map/armed cites reproduce likewise.

**Downstream wedge sanity — owned vs. not owned:**

- `init/src/loader.rs:3899` `const CHOREO_DOORBELL_SLOT: u64 = 499;`;
  `retype_notification(CHOREO_DOORBELL_SLOT)` at :4014 inside
  `deliver_bootcheck_choreo` — introduced by `ce06c7ec` (wave-a-c4, at
  498; bumped to 499 by `d85ef415`).
- All three serials carry `[CAP] retype_into_slot: untyped failure …
  dest_slot=499 requested_type=Notification … free=0` → `[init-choreo]
  FATAL: doorbell retype failed` verbatim.
- Every runner-listed missing marker is genuinely absent from all three
  logs (`pt vblk gen1 handle dead`, `pt vblk attach`, `pt fault
  domain`/`attach`, `pt leg complete`, all `[init-pt]` choreo markers —
  each greps 0).
- **Preexisting**: `kernel/logs/r41-ev/ptvblk-ir1/r38-2-pttcg.r*.log`
  (committed 2026-09-23, five days before c4's 2026-09-27 merge) carry
  the same `base=0xc800000 watermark=4194304 size=4194304 free=0` pool
  signature with exactly four tolerated retype failures each — the
  lane's claim reproduces verbatim.
- **First-exercise claim**: `grep -rl "init-choreo] FATAL"
  kernel/logs` returns only this cell's logs (the lane sidecar quotes
  the line; no other committed serial contains it) — the tcg-dma-unmap
  cell is the only post-c4 TCG evidence in the tree. wave-a-c4's own
  sidecar carries "TCG: not run this lane (no KVM on box; not required
  by lane spec)" verbatim.
- Verdict: the wedge is real, downstream of this lane's bounds, and
  not owned by this lane. The lane's attribution is accurate.

**Conventions landed:** pin file `r_w1_dma_unmap_tcg.rs` (5 `#[test]`s,
all green); `pub mod r_w1_dma_unmap_tcg;` appended at lib.rs END after
the hatch comment; TRACK-U END row `| dma-unmap-tcg | …` present
(census 441→442 — base recounts 441, head recounts 442); lane sidecar
`kernel/logs/solo-integration/dma-unmap-tcg.cmd.txt` with
BASE/BRANCH/GATES fields; lane doc `docs/tracku/W1_DMA_UNMAP_TCG.md`
naming the carry, bounds, class, and evidence paths. Diff scope:
`git diff --name-only 83cfef9f..HEAD` shows 9 files, all docs/logs/host
pins — zero production/tool bytes, 2663 insertions / 0 deletions.

**Honesty surface:** evidence class TCG only — nothing parked, nothing
claimed beyond the wire markers; the doc scopes the claim exactly
("recorded by the remap's admission, never claimed beyond the markers
above"); the wedge is disclosed in the pin module, the doc, the sidecar,
and the TRACK-U row rather than hidden; the audit's `**open**` row is
quoted, not altered (integrator owns the carry table).
