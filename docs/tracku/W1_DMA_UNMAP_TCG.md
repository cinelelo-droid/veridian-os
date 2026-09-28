# W1_DMA_UNMAP_TCG — the TCG unmap→reclaim consumer leg

Lane `feat/w1-dma-unmap-tcg` · commits `dma-unmap-tcg: ×N` · base
`wave1/integration` tip `83cfef9f` (= `corr2/echo-gate-defaults-rev2`
tip; `git fetch origin corr2/echo-gate-defaults-rev2` then
`git checkout -b feat/w1-dma-unmap-tcg origin/corr2/echo-gate-defaults-rev2`).

## The named carry, verbatim

`docs/ring0/R0_14_GATE_AUDIT.md` §5 consolidated carry table, **open**:

> **TCG unmap→reclaim consumer** (zero in-tree `virtio_dma_unmap`
> callers post-39.4) — a named carry of the freeze's consumer surface —
> the TCG leg rides the first in-tree consumer.

The first in-tree consumer is already authored: phase41 41-ev's
`vblk_ev_unmap_reclaim` arc (`vmm_smoke/src/pt_leg.rs`), issued inside
`vblk_live` between the live map and the queue arm so the binding's
downstream posture is unchanged. This lane is the carry's TCG leg:
run the authored leg under TCG and commit the serial — the leg's own
named bounds appearing verbatim in the wire log.

## What ran

`tools/run-r38-2-tcg.sh` — the established pt-profile runner that
boots vmm_smoke's pt_leg under `ptvblk` (the vmm's `0x1800` claim
mints the working `VirtioDevice` handle the ev arc rides) — invoked
verbatim:

```
tools/run-r38-2-tcg.sh --run-root kernel/logs/tcg-dma-unmap \
    --init-features ptvblk --intremap 1 --smp 1 --repeat 3 --timeout 300
```

Backend **QEMU-TCG** (evidence class TCG): `qemu-system-x86_64`
6.2.0 (Debian 1:6.2+dfsg-2ubuntu6.31), `-accel tcg -cpu qemu64,+svm,+npt`,
`-machine q35 -m 256M -smp 1` (smp pinned at 1 — the MissingInvariantTsc
bound, never raised), `-device intel-iommu,intremap=on`, e1000e@00:02.0,
virtio-blk-pci@00:03.0 `iommu_platform=on` over a raw test image,
virtio-gpu/kbd/tab @4/5/6, OVMF_CODE_4M + per-run VARS, `-display none`,
COM1 stdio capture. Kernel features
`r02b-i1-logical-topology,pci-program,iommu-program-confirm,hypervisor-svm`;
init feature `ptvblk`. Timeout-124 is the designed exit; each iteration
runs the serial capture to the 300 s window.

## The leg's named bounds — verbatim serial

From the leg's own doc comment (`pt_leg.rs` `vblk_ev_unmap_reclaim`):
the unmap returning success **and** the frame(s) actually being
reclaimed — the reclaim-side marker is the re-claim admitting a fresh
record. Every iteration's wire log carries the ordered chain:

```
[vmm_smoke] pt vblk live map iova=0x40020000
[vmm_smoke] pt vblk ev unmap iova=0x40020000 ok        ← the unmap's success
[vmm_smoke] pt vblk ev remap iova=0x40020000 ok        ← the reclaim side:
                                                        get_or_insert admits
                                                        the fresh record —
                                                        the retire ran live
[vmm_smoke] pt vblk ev unmap-stale iova=0x40021000 ok  ← edge: never-mapped
                                                        range's no-record Ok
                                                        (idempotent)
[vmm_smoke] pt vblk ev unmap-zero refused            ← edge: zero-length
                                                        typed refusal
[vmm_smoke] pt vblk live armed                       ← the queue arm lands
                                                        after the arc —
                                                        posture unchanged
```

The retire itself is the kernel's single-hold arm (`SYS_VIRTIO_DMA_UNMAP`
success path: `unmap_domain_iova` → `dma_release_phys_range` →
`clear_window_on_unmap`); the TCG visibility the carry names is the
consumer reaching that arm on the wire — recorded by the remap's
admission, never claimed beyond the markers above.

## Evidence

`kernel/logs/tcg-dma-unmap/` — committed verbatim:

- `r38-2-pttcg.r1.log` / `.r2.log` / `.r3.log` — the three COM1
  serial captures. Every iteration carries the full ev-arc chain in
  order: `live map` → `ev unmap iova=0x40020000 ok` → `ev remap
  iova=0x40020000 ok` → `ev unmap-stale iova=0x40021000 ok` →
  `ev unmap-zero refused` → `live armed` → `pt legs done`.
- `r38-2-pttcg.cmd.txt` — the runner's evidence sidecar: run metadata
  (backend, command, host), per-iteration chain verdicts, and the
  verbatim evidence extractions.

Lane sidecar `kernel/logs/solo-integration/dma-unmap-tcg.cmd.txt`
carries the verbatim gate commands + tails.

## Downstream wedge — recorded verbatim (not this lane's bound)

The runner's whole-run marker chains record
`iter{1,2,3}_marker_chains=broken`. Every missing marker is
**downstream** of this lane's leg — the leg's own bounds all land —
and the break is one deterministic cause, identical in all three
iterations:

```
[CAP] retype_into_slot: untyped failure source=1 dest_slot=499
      requested_type=Notification size_bits=6 count=1 base=0xc800000
      watermark=4194304 size=4194304 free=0
      error=insufficient memory in Untyped region
[init-choreo] FATAL: doorbell retype failed - pending choreo
      program undelivered; sync-parked drivers wedge
```

wave-a-c4 moved the choreo program to a bootcheck doorbell delivered
through a `Notification` retype — `ce06c7ec` minted the consumer at
slot **498** and `d85ef415` ("slot-498") later bumped it to
`CHOREO_DOORBELL_SLOT = 499` (`init/src/loader.rs`
`deliver_bootcheck_choreo`). The ptvblk fixture's 4 MiB root untyped
pool (`base=0xc800000 size=4194304`) is **fully carved** at that
point — `free=0` — so the doorbell's must-succeed retype fails and
its handler is FATAL. Everything the doorbell would have driven is
absent verbatim: `pt vblk gen1 handle dead`, `pt vblk attach`,
`pt fault domain`/`pt fault attach`, `pt leg complete`, the
`[init-pt]` revoke/re-claim/`choreography complete` arcs.

The pool exhaustion itself is **not** new: the pre-c4 r41-ev
ptvblk-ir1 logs (`kernel/logs/r41-ev/ptvblk-ir1/r38-2-pttcg.r*.log`)
carry the same `free=0` watermark with four tolerated retype
failures each — the difference is that c4 added a must-succeed
consumer with zero headroom. This lane is the first ptvblk TCG
exercise of the doorbell path (wave-a-c4's own sidecar records
"TCG: not run this lane"). Per the runner's own rule a chain break
without the serial-interleave signature is evidence — it is
recorded, not retried around and not laundered. This is an
evidence-only lane: the wedge is a finding for the integrator, not
fixed here.

## Verdicts recorded, not pinned

Every other arc verdict in the window is whatever the log carries —
the e1000's refused attach `rc=…f8`, the DDENV corroboration line,
the `[P33-CHAIN]` probe verdicts, the IOMMU IRTE/context programming
lines. The arcs the doorbell would have driven (gen-2 re-claims,
`pt vblk attach`/`detach`, the `[P35-*]`/`[P37-FAULT]` chains) are
absent in these logs — recorded verbatim, not claimed.

## Class + parked legs

Evidence class: **TCG** (recorded verbatim). No KVM leg exists in
this mission — the leg is TCG-class by design; nothing is parked,
nothing is claimed beyond TCG. The existing `run-r38-2-tcg.sh` drives
the leg, so no new runner was authored; vmm_smoke sources are
untouched (evidence-only lane).

## Bookkeeping

TRACK-U lane table: one `| dma-unmap-tcg |` row appended at END.
`kernel/tests/r01a-host/src/lib.rs`: `pub mod r_w1_dma_unmap_tcg;`
appended at END. Per the W1 convention the integrator batches the
MODS/ROWS admissions and the `rows, N` census re-aims — none are
touched here; the residual host-suite reds on this head are exactly
that batched class.

Note on sidecar provenance: the committed `r38-2-pttcg.cmd.txt`'s
`note=` field is canned boilerplate emitted by `run-r38-2-tcg.sh`
itself (r38-2b/ptgpu milestone prose) — verbatim tool output, not
lane-authored prose; it is disclosed here so it is not mistaken for
this lane's claim.

## Gates

- Host suite: `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=~/repos/veridian-os cargo test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml --lib`
- ABI freeze: `bash tools/check-abi-freeze.sh`
- Kernel check ×4 profiles: `cargo check -p veridian-kernel --target x86_64-unknown-none` with `--features ""` / `virtio` / `bringup-self-tests` / `iommu-program`
- `cargo check` on every other workspace member touched (none — docs/logs/pins only)
- TCG leg: the command in "What ran" — three iterations, `exit_status=0`

Verbatim tails in the lane sidecar.
