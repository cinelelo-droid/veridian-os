# CORR-W24 Virtio-RNG -- corrective leg

Lane `corr-w24-virtio-rng` (corr/w24-virtio-rng off
origin/wave1/integration @e537abc0c, the tip carrying the
review's merge) closing all three findings of the hostile
review `rev-w24-virtio-rng`
(`docs/reviews/REVIEW-W24-VIRTIO-RNG.md`, verdict REVISE --
0c/0M/2m/1n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w24_virtio_rng.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum) -- the defect pins flip green via real
fixes. Every closure is doc/record-side: the impl lane doc,
the impl sidecar, the impl TRACK-U row, the impl pin file's
extraction + comments, and the lib.rs END-decl comment. Zero
`kernel/src`/`shared`/`init`/`tools`/`vmm_smoke` bytes.

No corrective carrier re-run is owed: every finding is an
evidence-attribution or claim defect against
already-committed artifacts -- the committed canonical
carrier log
(`kernel/logs/w24-virtio-rng/carrier-release.host-smp1-m768.log`,
sha256
4111b10c07f86f8b01b3e6fdcd38032c9f0925f353ba7b231da6c5eee86c84c1,
332,494 lines) stays the runtime evidence under the frozen
pins. Each fix's obligation is re-derived host-side by
`r_corr_w24_virtio_rng.rs` (the committed logs are
re-censused live, not paraphrased).

## Finding -> fix map

**F-W24VR-REV-1 (m) -- the MSI-X data-vector citation now
names rng's real delivered word, `0x24`, with the
queue-attribution proof.** In the committed carrier the four
`w14 irq inject addr=0xfee00000 data=0x24` lines are the rng
requestq's deliveries: each lands exactly one line before
its `w13 rng head=` chain print (:42431->42432,
:42463->42464, :53677->53678, :258924->258925) and the rng
`msi=4` census field accounts for exactly those. The
attribution is a complete partition of the run's 35 injects:
the console rx queue owns the single `0x21` (:41763 -> `w22
rx head=0`), the console tx queue the 28 `0x22` injects, blk
the 2 `0x25` (`w11 svc`), net 0 -- matching `w14 con done
msi=29`, `w14 blk done msi=2`, `w14 net done msi=0`. The
prior `0x21` citation was stale from the w19-era doc, where
rng genuinely received `0x21` in a console-less run. The
impl pin's check is fixed for real: `vec=` prints the MSI-X
TABLE-ENTRY indices the guest programmed, not data words, so
the pin now extracts rng's own deliveries -- every inject
whose next device print is a `w13 rng head=` -- and asserts
each data word `== 0x24` with the count `==` the `msi`
census; it can no longer pass on the console's delivery and
now fails if rng delivers zero interrupts. Corrected
surfaces: `docs/tracku/W24_VIRTIO_RNG.md` (mechanism bullet
+ evidence needles), `kernel/logs/solo-integration/
w24-virtio-rng.cmd.txt` (VERDICT + EVIDENCE + SCOPE), the
TRACK-U `| w24-virtio-rng |` row, and
`kernel/tests/r01a-host/src/r_w24_virtio_rng.rs`
(`carrier_log_msix_completion` + comments). Re-derived live
in `corr_rev1_msix_vector_attributed`.

**F-W24VR-REV-2 (m) -- the unqualified "FIRST real
virtio_rng entropy read" headline is retitled honestly.**
w19-rng-bind's committed carrier
(`kernel/logs/w19-rng-bind/carrier-release.host-smp1-m768.log`)
already logs the byte-identical `dd rc=64 bytes=64
hex=c78ba3cd9abd352b...` userspace read (same probe binary,
same seeded stream, re-matched live in this lane's pins).
What is genuinely new on w24: the byte-exact fp-ring
verification (the xorshift64* stream re-derived and matched
against every printed `fp=` and the dd block), and the first
userspace read on the shipped cmdline since w19's own gated
proof -- w20 dropped `rngprobe`, so every tip boot between
showed kernel-side fills only. The doc title line, the
TRACK-U `| w24-virtio-rng |` claim cell, the impl pin
header, and the lib.rs END-decl comment now name that
novelty; the unqualified FIRST headline and the "no guest
data path through it had ever been proven" phrasing are
gone. The merged impl commit subject (`w24-virtio-rng:
guest's first real virtio_rng entropy read e2e`) and its
verbatim quote in the impl sidecar's `PR:` field are
immutable history -- named as such in the review's
corrective addendum. Re-derived live in
`corr_rev2_first_claim_retitled`.

**F-W24VR-REV-3 (n) -- every surface names the real booted
artifact.** "The shipped initramfs" named the wrong
artifact: the only committed initramfs,
`kernel/payloads/linux/initramfs.cpio` (the w15-era stock
pair), is a single glibc static init plus dev nodes and
carries zero probe strings (re-scanned byte-wise in this
lane's pin: no `rngprobe`, `rng-probe`, `hwrng`, or `dd
rc=`). The payload the carrier actually boots is the
runtime-built `target/linux-guest/initramfs.cpio` of the
tools/linux-guest Buildroot recipe -- `post-build.sh`
stages `/usr/bin/rng-probe` from `src/rng-probe.c` -- which
is what the doc means and what is unmodified. Corrected
surfaces: `docs/tracku/W24_VIRTIO_RNG.md` (`## The path`),
`kernel/tests/r01a-host/src/r_w24_virtio_rng.rs` (header +
bind-evidence comment),
`kernel/logs/solo-integration/w24-virtio-rng.cmd.txt`
(SCOPE note), and the lib.rs `r_w24_virtio_rng` END-decl
comment. Re-derived live in
`corr_rev3_initramfs_artifact_named`.

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w24_virtio_rng.rs` and zero edits to the review
  doc's findings -- the corrective addendum is append-only.
- The defect pins assert the corrected states and flip
  green by real fixes, not by re-aiming the assertions.
- Zero `kernel/src`/`shared`/`init`/`tools`/`vmm_smoke`
  production bytes -- every touch is a doc, ledger, sidecar,
  pin-file, or comment surface.
- US-ASCII on every authored/corrected file.
- No `.gitignore` change -- this lane authors no log files.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own pins
  green; the three `defect_*_w24vr_rev*` pins flip green on
  the committed tree; paired base-vs-head FAILED-name diff
  recorded verbatim in the sidecar.
- `bash tools/check-abi-freeze.sh` -- PASS (zero kernel/src,
  zero shared/ touch).
- `cargo check -p vmm_smoke --target x86_64-unknown-none` --
  clean.
- `rustfmt +nightly-2026-09-02 --edition 2021` on the new
  pin file -- clean; lib.rs is NOT rustfmt-normalized (the
  crate tree is not rustfmt-clean at tip; authored hunks
  follow file house style).
- US-ASCII verified on all authored + corrected files.

## Expected-red (classified, not chased)

- The three defect pins were red at base by design and flip
  green on this branch -- the lane's purpose.
- Sibling census-literal drift from the +1 TRACK-U END row,
  the +1 lib.rs decl, and the +1 MODS/ROWS admit
  (TRACK-U row counters, decl-count censes,
  `successor_admits`-class last-row/last-mod pins on other
  lanes) -- integrator-owned, re-aimed at the next fuse.
- Head-relative self-purity pins on prior lanes reading
  this lane's doc/record edits as a production touch of
  their own scope -- classify per the frozen predicates,
  never chase.
