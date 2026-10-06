# EXT-IOMMU-DMA correctness

Branch `feat/ext-iommu-dma`, PR base `wave1/integration`. Initial fetch:
`3e585d6c60807cd02a9ce4c985c6fd03a20bb24d`; fused integration base:
`eca5e30549a66fcd58a007b468536aef6990d54b`. Implementation/projection commit:
`aad80d997015998b55c36b428a6ecfe18a11cf47`. The pin scope uses those last two
literal endpoints, never a head-relative merge-base. No kernel/src, shared,
or libveridian bytes are changed.

Seven VMM products prove the corrected, bounded host model: **281814 states,
281807 transitions, zero violations**. A separate native kernel product
refutes permission preservation: a legal write-only request becomes readable.
F-IOMMU-2 is a kernel finding, with an unmodified extracted-body witness and
an expected-red corrected-state pin. Its fix is out of scope.

The model is host-controlled and dormant-compiled. It is not exposed through
DMAR discovery or guest VT-d MMIO and is not connected to existing virtio DMA.
No live guest isolation claim is made. This distinction is material: adding
a software model does not protect the guest's existing direct GuestMem path.

## Production anchors and implementation

Read-only native anchors are `kernel/src/iommu/{domain,tables,mod,intel_vtd,
intel_encoding,intel_caps,intel_invscope,fault}.rs`, the permission block of
`cap/space.rs::dma_domain_map`, and the broker's `DmaPermissions::contains`.
The w6 bind-perms/program, w7 multi-device/unbind, and w9 nested-shadow docs
and their CORR records describe native doors, bound-permission intersections,
separate detach/unbind semantics, and a first-level shadow that is capability
parked. Their historical sidecars are not guest execution evidence for this
new model. `vmm_smoke/src/pt_leg.rs` invokes those native doors; it is not a
VT-d emulation machine. `virtio/pci.rs` explicitly excludes ACCESS_PLATFORM.

F-IOMMU-1 (M, absence): the fetched base has no VMM IOMMU translation model.
All four real production constructors (blk/net/rng/console) execute in the
projection and offer zero ACCESS_PLATFORM bits. The initial and fused bases
have no `vmm_smoke/src/iommu.rs`. The requested minimal model is added there
and mounted by `main.rs`; its table walk, cache, faults and RAM DMA execute
in the products. Guest discovery and device integration remain B-GUEST.

| Part A | Implemented contract | Evidence and remaining bound |
| --- | --- | --- |
| A1 context/DID/TT | Full 16-bit RID lookup; explicit valid bit; DID create/free; attach refuses live cross-DID replacement; detach removes context; free refuses valid attached domains. TE=1 missing/invalid context faults; TT=0 walks, TT=2 explicitly passes through. TE=0 bypasses. | RID/lifecycle, context, DID-reuse products. Same devfn on buses 0 and 1 does not alias. Trusted host metadata represents legacy context entries; no guest root/context-table memory frontend or context cache. TT=1/3 refuse. |
| A2 IOTLB | A real 16-entry cache tagged by DID and IOVA page; global/domain/PSI invalidation; AM=0..9; synchronous eviction and fences; unrelated PSI entries retained byte-for-byte. | Cache/publication, native policy, RR/AM=1 boundary products. Actual CAP/ECAP probe and native scope selection execute. This is not a `no caching model` claim. No asynchronous queued-invalidation/hardware completion or device-quiescence proof. |
| A3 walk/permissions | Actual GuestMem-backed 2/3/4-level, 4 KiB SLPT walk; independent R/W intersection at every level; width, reserved-present-entry, table bounds and RAM-target checks. Read and write copies are refused on permission faults. | Hierarchical R/W product enumerates 48 configurations, including W-only leaves and parents. Large leaves, A/D and 5/6-level tables are bounded out. Native mapper still widens W-only: F-IOMMU-2. |
| A4 overlap | Existing preallocated directories only. `map_page` refuses nonzero live leaves with `AlreadyMapped` before mutation. Unmap/map synchronously publish through page invalidation; malformed install refuses before changing RAM or model state. | Fault/remap product compares complete RAM and Vtd snapshots on refusal; boundary checks cover alignment and capacity. This follows native `map_iova`'s refuse-overlap contract; raw page-table edits deliberately bypass the install API and require explicit invalidation. |
| A5 binding/detach | RID selects context, context DID selects root, cache lookup includes DID. Detach invalidates old DID before removing context. DID reuse cannot resurrect old cache entries. | Three walk-depth configurations and both devices/domains; detach DMA faults with TE=1. Explicit TE=0/TT=2 bypass is documented, never inferred from a missing context. |
| A6 faults/data | Four FRCD-format records, SID/FI/T/AT/PP/PV/FR fields, PPF/FRI, sticky PFO, FRCD.F/PFO W1C. Every refused copy returns a fault and moves zero bytes; cross-page preflight precedes copying. | Context/request, remap, overflow and partial-copy boundary products; real native FRCD decoder checks fields. Unsupported PASID/ATS refusal code 0xff is model-only, not an architected fault reason. No fault-event MSI is modeled. |

The host API has 8 domains, 16 contexts, 16 cache entries and 4 fault records;
capacity refusal precedes mutation. `GuestMem` supplies real bounded memory,
not a translation oracle. Copies are bounded to 16 KiB; exclusive/immutable
borrowing makes preflight-to-copy stable. This transaction-sized no-partial-copy
contract is stronger than physical DMA fragment atomicity and does not claim
physical DMA transactions have that behavior.

## Production execution and graph bounds

`docs/verification/interrupt_projection.py --iommu` extends the existing
interrupt/timer extractor. `iommu_products.rs` imports the same
`products::{Trace, prefixes}` runner and `pm_tests/virtq_graph_products.rs`
BFS. No graph engine is forked. The transition functions call the real Vtd
methods and actual GuestMem copies, not a harness implementation of the walk.
Native encoding/capability/invalidation policy modules are direct path mounts.
The native mapper, broker predicate and cap-door permission block are copied
byte-identically from production into compiler input. Only the native PMM
leaf pointer and cap lookup storage are facades; the actual volatile leaf
write and permission checks run.

Pins compare included production sources with repository bytes, assert the
exact extracted bodies exist in compiler input, and assert product counts
and zero violating edges. Every input and exact slice is SHA-256 recorded.
Every reachable input prefix executes twice; the comparison retains complete
Vtd state, ordered results and every nonzero RAM byte with its original offset.
The graph key is the complete seed/input prefix. Counts are prefix states,
not a claim of distinct minimized hardware states. There are no probabilistic
hash merges. Shortest violating edges are reported by the shared BFS; violating
edges are not expanded. Every positive state can reach a terminal by safe edges.

| Product | Configurations / actions / depth | States | Transitions | Violations |
| --- | --- | ---: | ---: | ---: |
| IOMMU RID domain lifecycle | 3 walk depths / 8 / 5 | 112348 | 112347 | 0 |
| IOMMU cache scope publication | global, DID, page scope / 8 / 5 | 112348 | 112347 | 0 |
| IOMMU hierarchical R/W | 3 depths x 4 leaf masks x 4 parent masks / 5 / 4 | 37489 | 37488 | 0 |
| IOMMU fault remap copies | R, W, RW / 8 / 4 | 14044 | 14043 | 0 |
| IOMMU context TT refusal | valid x TT x known/missing DID / 4 / 4 | 5457 | 5456 | 0 |
| IOMMU boundaries reuse overflow | 6 named scripts / 1 / 12 | 79 | 78 | 0 |
| IOMMU native invalidation policy | 16 capability/DID cases / 2 / 1 | 49 | 48 | 0 |
| F-IOMMU-2 native write-only widening | caller grant then exact mapper + DMA read | 2 | 2 | 1 |
| SPEC I1 bypass premise | counterexample macro-input | 1 | 1 | 1 |
| SPEC I3 publish premise | counterexample macro-input | 1 | 1 | 1 |
| SPEC I5 omitted context | counterexample macro-input | 1 | 1 | 1 |

The cache oracle tracks fixture mappings and the previously published cache
entry, including generation and permissions. A raw edit before invalidation
may legally leave the old cached translation visible. After invalidation the
oracle retires precisely the selected entries. A fresh walk through an
unchanged table may return the same GPA: I2 forbids a pre-invalidation cache
derivation, not equal output addresses. Translation origin and cache generation
make that distinction observable. No counter is subtracted to hide an edge.
Boundary-script completion edges count checked script phases, not DMA bytes.

| Invariant | Verdict in the corrected product | Products |
| --- | --- | --- |
| I1 isolation | Proven for TE=1, valid TT=0 contexts; full RID/DID routing and explicit bypass bound. | lifecycle 112348/112347/0; context 5457/5456/0; boundaries 79/78/0 |
| I2 invalidation completeness | Proven for modeled global/domain/page scope, with unrelated PSI retention and native fallback policy. | cache 112348/112347/0; policy 49/48/0; boundaries 79/78/0 |
| I3 permission soundness | Proven for the VMM's authorized published hierarchical permissions and no faulted movement. Native requested-mask preservation is refuted, not fixed. | R/W 37489/37488/0; remap 14044/14043/0; native 2/2/1 |
| I4 lifecycle | Proven for attach/refusal/detach/free/reuse and no detached-DID cache resurrection. | lifecycle 112348/112347/0; boundaries 79/78/0; remap 14044/14043/0 |
| I5 determinism | Proven by exact-prefix double execution from identical complete initial state across all seven products. | 281814/281807/0 aggregate; omitted-context original refuted 1/1/1 |
| I6 fault/remap honesty | Proven: no failed RAM/buffer copy and remap uses the new frame; overflow remains visible. | remap 14044/14043/0; boundaries 79/78/0 |

## Native finding F-IOMMU-2 [DECISAO]

Classification M: silent authority amplification on the hardware leaf-programming
path. The existing Phase 26.6 F-20 comment in `intel_vtd.rs` states that write
without read is inexpressible. That premise is false for VT-d second-stage
paging. Intel's CAP.ZLR description explicitly discusses write-only pages;
first-stage paging and zero-length-read errata must not be conflated with
second-stage permission encoding. Primary references:

- Intel VT-d specification, Rev. 5.0, D51397-017:
  <https://cdrdv2-public.intel.com/831418/vt-directed-io-spec.pdf>.
- Intel CAP.ZLR register description:
  <https://edc.intel.com/content/www/us/en/design/publications/13th-generation-core-processor-datasheet-volume-2-of-2/capability-register-cap-reg-0-0-0-vtdbar-offset-8/>.
- Intel SPR28 distinguishes an affected ZLR erratum from ordinary W-only
  second-stage permissions:
  <https://edc.intel.com/content/www/us/en/design/products-and-solutions/processors-and-chipsets/eagle-stream/sapphire-rapids-specification-update/002/errata-details/>.
- QEMU's independent second-stage R/W encoding and reserved masks:
  <https://github.com/qemu/qemu/blob/master/hw/i386/intel_iommu_internal.h>.

Shortest BFS witness (2 transitions):

1. Execute the real SYS_DMA_MAP frame permission block with `perms=2`,
   Frame rights WRITE only, plus broker `DEVICE_WRITE.contains(DEVICE_WRITE)`.
   Both admit the request; no READ authority is required.
2. Execute exact `map_domain_page(..., read=false, write=true)`. Its
   `encode_slpt_leaf_entry(hpa.0, true, perms.write)` writes `0xa003`, rather
   than W-only `0xa002`. The real new VMM walk consumes this native leaf;
   `dma_read` returns `Ok(())`, buffer `[145]`, `dma_bytes=1`.

This refutes install-mask preservation; the leaf itself now contains R, so a
leaf-only read check is behaving correctly. It would be dishonest to report
this as a read passing an R=0 leaf. The witness does not execute the whole
CSpace/CDT/PMM/MMIO door stack or prove host hardware delivery. Those boundaries
are explicit. The legal caller's permission block and native leaf body do
execute. A correction lane must preserve/reject W-only instead of silently
adding R and resolve any policy around hardware ZLR errata. No kernel fix is
attempted here.

`defect_m_iommu_2_write_only_never_adds_read` asserts **zero** violations;
it is ignored by default with the named EXPECTED-RED/[DECISAO] reason. The
explicit ignored run must fail with actual 1, expected 0. A separate witness
pin asserts 2/2/1 to preserve evidence. Neither assertion is weakened.
`defect_m_iommu_1_absent_host_model_is_implemented` is green by the new
production model and re-derived products, while B-GUEST remains explicit.

## Rulings on missing premises in the brief

Preserved original I1: "DMA(d in A, gpa) translates only through A's page tables --
no cross-domain resolution for any (device, gpa, domain-set) trace."
Counterexample: a context remains bound to A, but TE=0; address 0x4000 passes
through as 0x4000 rather than A's leaf 0xa000. Explicit TT=2 is also a bypass.
Ruling: active TE=1 and valid TT=0 are premises of translated-domain isolation.
The context product proves the separate bypass behavior. This is not a device
using B's root without an attach edge.

Preserved original I3: "DMA read requires leaf R; DMA write requires leaf W;
every denied access produces a fault, never data movement."
Counterexample: cache a readable leaf, raw-write it W-only without invalidation,
then read through the old published IOTLB entry. Ruling: the effective published
translation's permissions govern until required invalidation. After publication,
new leaf permissions govern. This preserves I2 rather than pretending live leaf
memory alone overrides hardware caching. Install-mask preservation is separately
refuted by F-IOMMU-2.

Preserved original I5: "identical (map-set, dma-trace, invalidation-trace)
produces identical fault/translation outcomes -- no arbitration order."
Counterexample: identical domain map-set and one DMA read, no invalidation
trace, but different initial RID binding: A returns 0xa000, B returns 0xc000.
Ruling: identical complete initial context/TE/cache/fault/RAM state and the
complete control/DMA/invalidation input prefix produce identical outcomes.
No arbitration occurs inside this exclusive-borrow synchronous model.
The three counterexamples are one macro-input each, with internal production
calls disclosed above; they are not claimed as one physical hardware event.

## Explicit bounds

- B-GUEST: no guest DMAR table/VT-d MMIO frontend, no ACCESS_PLATFORM negotiation,
  and no virtio/device dataplane integration. Host-model proof is not a deployed
  guest DMA-isolation claim. Guest-mark coverage is not-run.
- B-CARRIER: `carrier unavailable: no /dev/kvm`. The one real carrier attempt
  exits because qemu-system-x86_64 is also absent. Production products are the
  accepted carrier substitute; no guest PASS marks were added.
- B-WALK: 4 KiB leaves, AW=0..2, fixed 52-bit output-address mask, RAM targets.
  PS large leaves, A/D, 5/6-level, physical MMIO DMA, nested/first-stage and AMD
  IOMMU are not implemented. Interrupt-address output is refused explicitly.
- B-ROUTING: one segment, full 16-bit RID. No PASID, ATS, scalable mode,
  translation-request service or hardware fault MSI. Unsupported host requests
  refuse with model-only FR=0xff; this is not a fabricated PASID fault code.
- B-CONCURRENCY: synchronous single-owner control/data APIs; no physical device
  outstanding-DMA races, asynchronous QI, hardware status-polling or context cache.
  IOTLB caching is real and verified; context caching is absent.
- B-MEMORY: existing SLPT directories only; 16 KiB transaction copies, exclusive
  RAM view, no PMM allocator/unwind/device-quiescence proof. Zero-length host
  buffer copies are no-ops, not physical ZLR requests.
- B-BFS: exact bounded prefixes above; engine ceiling <500000 states per product.
  No claim of unbounded schedules, counter overflow or all hardware encodings.
- B-NATIVE: extracted kernel gate/mapper/policy scope only. Kernel finding is
  delivered with witnesses; protected production bytes remain untouched.

## Census and measured ELF

At fused base eca5e3054, kernel/src/iommu is 14 Rust files / 9024 lines /
59 `unsafe` word occurrences / 2 `asm!` occurrences. cap/space.rs is 17016
lines / 29 `unsafe` / 1 `asm!`; broker/authority.rs is 584 lines / 1 `unsafe`
/ 0 `asm!`. These are lexical counts, including comments, not a executed-unsafe
coverage claim. All native bytes are read-only. New iommu.rs is 653 lines /
0 `unsafe` words / 0 `asm!`. TRACK-U has 1001 `| ` rows at base and 1002
at this lane head. Existing nonzero native counts are disclosed, not edited.
Historical native DMA/IOMMU sidecars remain historical; current guest census
is not-run, not zero successful guest operations.

FEATURED union ELF was built on the fused base and this lane tree with the
lane's exact agent.ld RUSTFLAGS and `--features w22-virtio-console`.
`readelf -lW` LOADs are VirtAddr 0x400000 / MemSiz 593920 / 145 pages,
0x491000 / 64472 / 16 pages, and 0x4a1000 / 43464 / 11 pages. The formula
is `ceil((VirtAddr%4096+MemSiz)/4096)` for each LOAD, plus 16 stack and one
DDENV: 172 + 16 + 1 = demand 189. Both ELF SHA-256 values are
`088a0fa90488fbcfd1c42e7ec35a5c8d7bd2ebe6d66f58fc2d8b2d0b09e38c91`.
The new host module is dormant-linked and has no page delta. The armed band
3888..4077 exactly covers demand. Only an append-only measurement clause is
grafted onto the loader's existing superset mega-comment; prior clauses and
the armed `limit: 4077` remain byte-identical.
