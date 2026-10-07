# EXT-CFGSPACE correctness

Branch `feat/ext-cfgspace`, PR base `wave1/integration`. Initial and freshly
fetched integration tip: `1b4ec7f35c6766dd73931165eafdc6d20f50fe41`.
Implementation cut: `dba09fe3ffc1d41132804d7191917f34da41c18b`.
Final production/auxiliary scope cut: `7c8de464f4bb777361f5a97f7bd683ebb5415b83`.
Actual local integration union merge:
`fe67b5034736e64da6e1b7b8e7c7467a16682c79` (parents integration and
implementation). This is measurement provenance, not an assertion that the
PR has been merged into the remote integration branch.

The existing transport was not absent: it already had probe latches and a
RAM-backed MSI-X table. Its composition was incomplete. F-CFG-1 through
F-CFG-7 are fixed in `vmm_smoke`; F-CFG-8 is retained in read-only kernel
production code. No kernel/src, shared, or libveridian bytes are changed.
No VM-entry, event injection, queue service, pending-vector, or kick body is
changed. MSI-X admission decisions are measured, not CPU injection.

## Production anchors and implemented contract

The actual shared virtio transport is `vmm_smoke/src/virtio/pci.rs`; blk,
net, rng, and console delegate cfg accesses to it. `boot/pcihost.rs` owns
the CF8 latch/host bridge. `linux_leg.rs` owns CFC dispatch and the guest
BAR3-to-host-pin mapping. Passthrough uses `pt/cfgshadow.rs`,
`pt/barmirror.rs`, and `pt_leg.rs`. The kernel references are
`kernel/src/pci/{ecam,capchain,device}.rs`,
`kernel/src/platform/iommu_wiring.rs`, and the PCI config/MSI-X doors in
`kernel/src/cap/space.rs`; CfgShadow is a VMM type, not a kernel type.

The read-first contract includes host pins r32_3, r33_2, r33_3, and r36_4,
and tracku W11_VIRTIO_BLK, W12_NET, W13_HOSTBRIDGE, W14_MSIX,
W14_BLK_E2E, W22_CONSOLE and their TRACK-U chains. WriteVerdict/DropClass,
BAR_COUNT/SLOT_COUNT, CfgShadow/ShadowError are preserved. The r32_3
auxiliary overlap fixture is re-aimed from an impossible three-page BAR to
a two-page power-of-two BAR; its overlap assertion still tests overlap.
The r31_2 unassigned-table auxiliary premise is re-aimed from the prior
Inject{0,0} behavior to the corrected Disabled decision (F-CFG-7).
The r_ext_virtq auxiliary source-identity check is also corrected: its
positional 26-input premise was already false at the base (27 inputs,
including boot/eoi_bus.rs). It now compares the complete boot/virtio
source file set plus linux_leg.rs and checks every hash. Product semantics
and delivery/kick helpers are unchanged; the corrected check avoids
poisoning OnceLock and repeating an expensive graph for each dependent pin.

* A1: virtio vendor `0x1af4`; device blk `0x1042`, net `0x1041`, rng
  `0x1044`, console `0x1043`; revision 1, header type 0; class values
  `0x010000`, `0x020000`, `0xff0000`, `0x078000` respectively. Host bridge
  vendor/device `0x8086/0x1237`, class/revision dword `0x06000002`.
  Unimplemented bytes in these synthetic 256-byte cfg images read zero;
  disabled/absent BDF CFC reads use 0xff-fill. Out-of-window/invalid-size
  direct accesses return the existing typed error. Passthrough keeps the
  curated production image, not an invented universal hole-fill value.
* A2/A3: BAR0 is a 256-byte I/O window with immutable I/O bit and a
  16-bit x86 port decode. BAR1/BAR2 form a 64-bit notify BAR, sized to the
  power-of-two ceiling of NQ pages; BAR2 is consumed, not a second region.
  BAR3 is one 4K memory page for MSI-X. Absent BARs read zero. Every BAR
  dword has an independent probe latch. Probe requires all architectural
  address bits to be ones; a legal aligned top page is a commit.
  Byte/word/dword writes merge into committed state, retain type bits,
  align to declared size and retire the touched latch. Region snapshots
  use the same update function as commits. Passthrough deliberately drops
  partial BAR writes with DropClass::BarPartial; nonzero advertised
  extents must be whole-page powers of two, and the mirror refuses chunk
  spans unequal to the advertised size before making door calls.
* A4: trusted virtio constructors bound queue count to 1..127 and device
  cfg length to <=192. Authored capability pointers/lengths remain inside
  256 bytes. MSI-X BIR is 3, table offset 0, PBA offset `0x800`; NQ+1
  16-byte entries fit before PBA. Passthrough follows STATUS, validates
  raw aligned links and complete known structures, tracks visited spans,
  and cuts malformed/exhausted suffixes at the last valid link. Valid
  capability chains are preserved. Its storage bound is 16 cap records.
* A5: writes are actual GuestMem byte writes into the claimed table page;
  production msix_table_entry and msix_decide read the result. Address,
  data and vector-control fields for entry i are disjoint from other
  entries. Vector/function masks suppress the decision and set the
  model's PBA bit; unmasking itself does not replay delivery. Disabled,
  MEM-clear, NO_VECTOR and now unassigned BAR3 suppress delivery.
  Direct vector indices outside NQ+1 return MsixVectorOutOfRange.
* A6: live CFC writes preflight all present devices' I/O, notify and table
  claims. Address-space conflicts/overflow are refused before register
  publication. Moving notify BARs retires installed notify leaves. BAR3
  normalization, zero unassignment, probe/restore, allocation retry and
  map/unmap refusal preserve honest register/map ownership. A failed new
  map restores the old mapping when possible; otherwise it exposes an
  unassigned BAR. Internal host pins remain distinct from guest BARs.

## Falsified premises

Original I2, verbatim:

> I2. Read-back integrity: every implemented register read returns the
>       last committed value or the spec constant -- no read ever observes
>       probe-state (the all-ones mask must not leak as a read-back value
>       after restore).

`SPEC I2 active sizing read` has a two-transition shortest witness: create
the production device, write BAR3 all-ones, read `0xfffff000` while the
committed BAR3 is zero. A2/I1 require that active probe result.
Corrected I2: a read during an active per-dword sizing probe returns its
declared mask; all other implemented reads return the committed value,
accepted masked field value or constant. Restore and later writes retire
the corresponding latch. No mask leaks after restore.

Original I3, verbatim:

> I3. Capability well-formedness: every capability walk terminates within
>       |caps| hops; every MSI-X BIR points at a BAR the model claims;
>       pointer arithmetic stays inside the config window.

`SPEC I3 passthrough curated BIR` has a one-transition witness: build the
documented passthrough curation with a preserved MSI-X capability whose
BIR=3 BAR has no authored window and is hidden. r36_4 explicitly requires
that preservation; hiding the capability would change the standing policy.
Corrected I3: all guest-visible walks terminate within their exposed cap
count and structure arithmetic stays within 256 bytes. Authored virtio
MSI-X BIRs resolve into a claimed BAR. Passthrough BIR resolution is
conditional on an authored advertised BAR; capability preservation alone
does not authorize or map an unclaimed physical region. Native evidence
walking has its own 48-hop bound, refuted by F-CFG-8 below.

## Measured corrected products

`docs/verification/cfgspace_projection.py` reuses the existing
`interrupt_products.rs` exact-prefix driver and the shared
`pm_tests/virtq_graph_products.rs` BFS without changing either. Production
virtio/PT/boot modules are direct path mounts. The live w11_cfg_decode,
W12PciDev, w11_bar3_span, w12_cfg_write/read and native kernel capability
evidence body are compiled byte-identically. Input files, slices and
generated compiler input have SHA256 provenance in the product inputs.

| Product | Seeds / actions / depth | States | Transitions | Violations |
| --- | --- | ---: | ---: | ---: |
| CFG header capability integrity | 4 / 6 / 4 | 6221 | 6220 | 0 |
| CFG BAR per-dword lifecycle | 20 / 8 / 4 | 93621 | 93620 | 0 |
| CFG canonical sizing composition | 6 / 1 / 7 | 49 | 48 | 0 |
| CFG MSI-X table PBA indexing | 2 / 8 / 4 | 9363 | 9362 | 0 |
| CFG passthrough mirror composition | 9 / 6 / 4 | 13996 | 13995 | 0 |
| CFG passthrough hostile capabilities | 8 / 1 / 0 | 9 | 8 | 0 |
| CFG passthrough register readback | 1 / 8 / 4 | 4682 | 4681 | 0 |
| CFG BDF latch lane isolation | 12 / 3 / 4 | 1453 | 1452 | 0 |
| CFG declared claimed extent integrity | 2 / 1 / 0 | 3 | 2 | 0 |
| CFG two-device carrier routing | 2 / 10 / 4 | 22223 | 22222 | 0 |
| Total positive products | | 151620 | 151610 | 0 |

States are exact input-prefix nodes, including the synthetic root; they
are not minimized distinct hardware states. Seed construction is a
transition. Depth-0 positive products have a root and each safe seed terminal. Each
prefix executes twice and compares full state/ordered result snapshots.
The existing runner labels a mismatch I5; in this lane it discharges I6.
Corrected PT snapshots include every shadow/mirror field via Debug. RAM
snapshots include every byte (the carrier uses a lossless nonzero-byte
encoding plus frame identity). No state hashing or probabilistic merge is
used. The baseline lacks those PT Debug/BarRegion APIs; its projection
keeps the same prefix graph and compares public observations without
claiming hidden-state determinism. Baseline BoundRegion is a facade type
only; baseline carrier helpers never consult it.

I1 uses the BAR lifecycle, canonical probe/read/restore/address scripts,
PT mirror and declared/claimed extent products. I2 uses header, lifecycle,
register and carrier readback. Corrected I3 uses header/capability and
hostile PT chain products. I4 uses real table/PBA bytes and entry/mask
decisions. I5 uses BDF lane decoding and the two-device carrier with actual
CPU table writes through its guest mappings, checking the peer frame and
the selected device's internal-pin table reader. I6 compares each prefix
twice, including refusal outcomes and retained mappings.

The two-device routing product uses two real blk transport instances
through the exact generic carrier helpers, with both function orderings.
The full live heterogeneous dispatch is source/compile checked; constructor
identity is executed for all four device classes. The product does not
claim a two-device live guest, exhaustive four-device permutations, a
native vspace/IOMMU implementation, or any VM-entry/kick coverage.
Facades are storage and syscall success/refusal only. Existing notify
leaves are fixture-seeded for rewrite/retirement checks; queue notification
NPF installation is not re-proved here. BARs outside these bounded sizes,
arbitrary 4GB extents, hardware ECAM effects, kernel BAR claiming and
automatic pending interrupt replay are outside the measured graph.

## Findings and shortest witnesses

Full production traces are preserved in `products-base.log` and
`witnesses-base.log`. Each listed witness is shortest in its bounded
product; the directed subproducts isolate secondary failures so the first
violation in a larger product cannot hide them. Numbers include seed
construction, and table reads are observations within the write edge.

| Finding | Production failure and shortest witness | Result |
| --- | --- | --- |
| F-CFG-1 | Virtio byte BAR0 write `0xff` overwrites immutable I/O bits; seed + one write/read (2 transitions). Read `0xff`, expected `0x1`. | Fixed partial merge/type/latch logic. |
| F-CFG-2 | Probe BAR1 low half makes BAR2 read `0xffffffff` despite committed high zero; seed + one probe/read (2). | Fixed independent dword probes in virtio/PT. |
| F-CFG-3 | Aligned top BAR3 base `0xfffff000` is mistaken for a probe and leaves the region stale; seed + one commit (2). | Fixed probe recognition against architectural address bits. |
| F-CFG-4 | PT accepts declared 3-page extent with a nonrepresentable PCI mask (seed, 1); accepts 3-page claimed chunks for declared 4 pages (seed, 1). | Typed extent refusal and exact chunk-span check before mapping. |
| F-CFG-5 | PT advertises a self-loop chain (seed, 1) or MSI-X at `0xfc` extending beyond cfg window (seed, 1). | Validate STATUS, raw links, complete structure spans and cut invalid suffixes. |
| F-CFG-6 | Carrier BAR3 write `0x8007` echoes reserved bits (seed + write, 2); A notify `0x9000` overlaps B table `0x9000` (seed + two writes, 3). Additional shortest subproducts: assigned BAR3 -> zero maps RAM0; map refusal publishes a claim over the peer; unmap refusal leaves an obsolete table route; notify rewrite leaves an installed obsolete route (each seed + two actions, 3). | Normalize/retire/preflight claims; preserve or honestly unassign map state on refusal. |
| F-CFG-7 | Unassigned MSI-X emits Inject with zero address/data (seed + enable decision, 2); table index NQ+1 aliases storage beyond the declared entries (seed + read, 2). | Disable unassigned delivery and bound direct index. |
| F-CFG-8 | Kernel native walk of 48 legal four-byte vendor caps (`0x40..0xfc`, final next=0) marks malformed before reading the final next byte (seed, 1). 1/2/47 cap seeds are valid. Product 4 states / 4 transitions / 1 violation. | FINDING ONLY: kernel/src/pci/ecam.rs read_capability_evidence checks `walked >= MAX_STANDARD_CAP_HOPS` before terminal-next read. |

All fifteen F-CFG-1..7 directed subproducts have zero corrected
violations. The F-CFG-8 fixed-state pin
`defect_m_cfg_8_valid_terminal_capability_chain_never_malformed` asserts
zero violations and is EXPECTED-RED, unignored. A separate green pin
retains the actual native shortest witness. No accepted kernel defect pin
asserts the buggy state as a success criterion.

## Gates, staging, evidence and carrier bound

FEATURED union ELF uses `agent.ld`, `--features w22-virtio-console` and
`readelf -lW`, measured on the actual union merge above. PT_LOAD pages are
156 + 17 + 11 = 184, each computed as
`ceil((VirtAddr % 4096 + MemSiz) / 4096)`. With 16 stack + DDENV the demand
is 201. Armed value at that merge is 4088, base 3888, capacity 200. Graft
onto the existing superset mega-line and re-arm to 4089; fence remains
4096. ELF SHA256:
`c32300ccbdf2a3cfa6b67d41d6578337576091dae54090ef900826c157a47eb6`.
The paired base build is demand 200 with SHA256
`87fd4b09a8cc7dba8296550648c79e66a3ca69d4c60b1ff0f277a36903929161`.
Loader evidence is in `elf-{base,union}-{readelf,span}.log`.

carrier unavailable: no /dev/kvm

guest-mark coverage: not-run

The named BFS products substitute for enumeration coverage on this box;
they do not replace a live guest claim. The host suite is run with -j1,
RUST_MIN_STACK=16777216, CARGO_INCREMENTAL=0 and debuginfo=0. No OOM or
fallback is claimed. Base: 11951 passed, 941 failed, 19 ignored. The paired
failed-test sets and complete new-red classification are in the evidence
directory, with verbatim final tails in both cmd sidecars. The +1 END
TRACK-U row changes the integrator-owned r_rev_w10_guest_tick row census
from 1026 to 1027; a newly red census pin is named as expected, not edited.

Ambient lexical counts are disclosed verbatim in `source-census.log`:

```text
ambient kernel/src: files=250 unsafe=886 asm!=144
ambient shared: files=20 unsafe=0 asm!=0
ambient libveridian: files=6 unsafe=101 asm!=25
```

They include comments and are not represented as a zero unsafe/asm
baseline. Newly authored files/lines and all evidence are US-ASCII.
Inherited compiler/suite Unicode is displayed with backslash escapes;
lossless raw bytes and SHA256 are retained in Base64 text files where
needed. `EXPECTED-RED.log` classifies every newly red pin. Source identity,
literal scope windows, successor `pub mod ` prefix, sorted admits,
TRACK-U END row and .gitignore two negations are executable own pins.

## Final current-integration union

Integration advanced to `33f451b287775706cf941849a29aeb2414b1ff03`
with rseq/perf-event/bpf census additions while gates ran. Actual final
union merge: `9d8f8abce17b5fd8d2444fbb9ba02b9213f7af58`. FEATURED
agent.ld ELF has LOAD pages 158+17+11=186, +16 stack +DDENV = demand
203. Current inherited band 3888..4091 covers it exactly, so HOLD 4091;
no final re-arm. SHA256
`53ef23c5fd4d5dffb3b9a53c4f71ba95df334f3cd8ee73091125403f6d0e88be`.
The original 201/4089 clause is preserved on the superset mega-line as
historical provenance. `elf-final-{build,readelf,span}.log` records the
actual merged tree, not arithmetic added across lane measurements.

The full paired gate is frozen at original base `1b4ec7f35` versus
`f42b44ead`: head 11888 passed, 1023 failed, 19 ignored; base 11951
passed, 941 failed, 19 ignored. All 95 new reds are classified: 34 frozen
scope allowlists, 51 superseded staging literals, 4 BAR/probe lexical
pins, 2 carrier-commit lexical pins, 3 integrator TRACK-U census cascades,
and 1 native F-CFG-8 fixed-state pin. No new positional END-admit failure.
The 13 resolved failures all come from the corrected ext-virtq source
manifest oracle. Final union validation re-executes cfg products and own
pins; the full suite numbers above are scoped to their immutable frozen
commits, not represented as a new full-suite run on the later union.
Imported integration evidence has pre-existing whitespace/Unicode;
source/ASCII checks and new evidence apply to this lane delta against its
current integration parent. Imported logs are preserved without edits.
