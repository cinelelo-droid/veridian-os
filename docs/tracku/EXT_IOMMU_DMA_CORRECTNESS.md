# EXT-IOMMU-DMA correctness

Branch `feat/ext-iommu-dma`, PR base `wave1/integration`. Initial fetch:
`3e585d6c60807cd02a9ce4c985c6fd03a20bb24d`; final fused integration base:
`58a78787dec5d24f9df15bfa8c6cc411c2eb9333`, merged at
`ef02b8bf8cd8e8b9c560f3c9faf4e350f83b5219`. The earlier paired base was
`eca5e30549a66fcd58a007b468536aef6990d54b`. Implementation/projection commit:
`aad80d997015998b55c36b428a6ecfe18a11cf47`. The frozen pin scope uses the
eca5e3054..aad80d997 literal implementation window, never a head-relative
merge-base. The final authored diff against 58a78787d has no kernel/src,
shared, or libveridian bytes; incoming integration IRQ corrections are
preserved byte-identically.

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
| A6 faults/data | Four FRCD-format records, SID/FI/T/AT/PP/PV/FR fields, PPF/FRI, sticky PFO, FRCD.F/PFO W1C. Every refused copy returns a fault and moves zero bytes; cross-page preflight precedes copying. | Context/request, remap, overflow and partial-copy boundary products; real native FRCD decoder checks fields. With TE=1, unsupported PASID/ATS refusal code 0xff is model-only, not an architected fault reason. No fault-event MSI is modeled. |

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

Classification M: silent authority amplification on the `iommu-program`
hardware leaf-programming path. The cfg(test) ledger twins alone do not
execute this encoder; this witness explicitly extracts that production arm. The existing Phase 26.6 F-20 comment in `intel_vtd.rs` states that write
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

Caller boundary: SYS_DMA_MAP is a claim-ledger door and explicitly refuses a
hardware-bound domain. Its extracted frame-permission block is a separate
legal-permission anchor, not an asserted SYS_DMA_MAP-to-SLPT call chain.
`lookup_dma_frame_cap` validates type/CDT without requiring READ in advance.
The real hardware path is `IommuManager::map_iova` (iommu-program), which
validates the range/state, constructs `DmaPermissions` directly from the
requested `DmaPerms`, authorizes them, refuses overlap/capacity, and forwards
the same mask to `intel_vtd::map_domain_range` and `map_domain_page`.
Broker `add_range`/`authorize` admit DEVICE_WRITE; the encoder then adds
R. This supports the requested-mask finding independently of the ledger
door. The graph executes the extracted predicate and encoder, not that
entire hardware caller, as bounded in B-NATIVE. Read-only caller hashes and
verbatim source excerpts are in `fused/native-caller-premises.txt`.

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
- B-ROUTING: one remapping unit and one segment, full 16-bit RID. No PASID, ATS, scalable mode,
  translation-request service or hardware fault MSI. With TE=1, unsupported host requests
  refuse with model-only FR=0xff; this is not a fabricated PASID fault code.
  TE=0 takes the explicit identity bypass before interpreting PASID/AT metadata;
  that metadata is ignored there, not a proof of PASID/ATS service routing.
  Unsupported TT=1/3 refuse with the model TranslationType category; architected
  fault precedence for those unsupported forms is not claimed.
- B-CONCURRENCY: synchronous single-owner control/data APIs; no physical device
  outstanding-DMA races, asynchronous QI, hardware status-polling or context cache.
  IOTLB caching is real and verified; context caching is absent.
- B-MEMORY: existing SLPT directories only; 16 KiB transaction copies, exclusive
  RAM view, no PMM allocator/unwind/device-quiescence proof. Zero-length host
  buffer copies are no-ops, not physical ZLR requests.
- B-BFS: exact bounded prefixes above; hierarchical R/W varies the root parent
  and leaf masks, with other intermediate entries RW. Engine ceiling <500000
  states per product.
  No claim of unbounded schedules, counter overflow or all hardware encodings.
- B-NATIVE: extracted kernel gate/mapper/policy scope only. Kernel finding is
  delivered with witnesses; protected production bytes remain untouched.

## Census and measured ELF

At final fused base 58a78787d, kernel/src/iommu is 14 Rust files / 9024 lines /
59 `unsafe` word occurrences / 2 `asm!` occurrences. cap/space.rs is 17047
lines / 29 `unsafe` / 1 `asm!`; broker/authority.rs is 584 lines / 1 `unsafe`
/ 0 `asm!`. These are lexical counts, including comments, not an executed-unsafe
coverage claim. All native bytes are read-only. New iommu.rs is 653 lines /
0 `unsafe` words / 0 `asm!`. TRACK-U has 1004 `| ` rows at base and 1005
at this lane head. Existing nonzero native counts are disclosed, not edited.
Historical native DMA/IOMMU sidecars remain historical; current guest census
is not-run, not zero successful guest operations.

FEATURED union ELF was re-built on final fused base 58a78787d and this lane tree with the
lane's exact agent.ld RUSTFLAGS and `--features w22-virtio-console`.
`readelf -lW` LOADs are VirtAddr 0x400000 / MemSiz 602112 / 147 pages,
0x493000 / 64832 / 16 pages, and 0x4a3000 / 43512 / 11 pages. The formula
is `ceil((VirtAddr%4096+MemSiz)/4096)` for each LOAD, plus 16 stack and one
DDENV: 174 + 16 + 1 = demand 191. Both ELF SHA-256 values are
`dd506a66e9a773567ccac445c5ead244425f8e8bd47555357795c9a40772affd`.
The new host module is dormant-linked and has no page delta. The armed band
3888..4079 exactly covers demand. Only an append-only measurement clause is
grafted onto the loader's existing superset mega-comment; prior clauses and
the incoming armed `limit: 4079` remain byte-identical. The preceding own
demand189 clause and old ELF artifacts are retained as the historical
eca5e3054 measurement, not claimed as the current tree.

## Frozen pin verdicts and historical selected paired sweep

Assertions were first committed green at
`d6ca89697d37649fa94877f7880f8fd1b00c067f`. Pin SHA-256 is
`18f490ebe2ab2daa1e41d1a0eca98a8fcfa0a039e270b54cb47b059c0d96f04b`;
assertion bytes are unchanged after that commit. Own fallback: 13 passed,
0 failed, 1 ignored. Explicit expected-red run: 0 passed, 1 failed,
13 filtered out; the kernel defect assertion reports left 1, right 0.

The selected native-DMA neighbors and matching shared-foundation tests use
the original host foundation/production mounts and unchanged assertion files,
with only unrelated lane declarations omitted and Cargo filter `r_`. This
is a bounded selection, not the full paired lib test. Base: 415 passed,
13 failed, 3 ignored; head: 414 passed, 14 failed, 3 ignored. `comm` red-set
diff: zero healed, one newly red, zero unexplained newly reds and zero newly
red implementation pins. The only new red is:

| Pin | Sanctioned class | Evidence |
| --- | --- | --- |
| r_rev_w10_guest_tick::tests::rev_bookkeeping_end_and_census | Integrator-owned ambient TRACK-U census | Base 1001 passes; head left 1002 / right 1001 after this END row. The brief explicitly sanctions this red. Assertion is untouched. |

Thirteen unchanged pre-existing reds in this selected sweep:

- r_corr_w6_dma_bind_perms::tests::evidence_and_bookkeeping
- r_corr_w6_dma_bind_perms::tests::tracker_census
- r_corr_w6_sf_dma_program::tests::evidence_and_bookkeeping
- r_corr_w7_iommu_multi_device::tests::tracker_census
- r_corr_w7_sf_dma_unbind::tests::evidence_and_bookkeeping
- r_corr_w7_sf_dma_unbind::tests::tracker_census
- r_corr_w9_iommu_nested_shadow::tests::corr_tracker_census
- r_w6_dma_bind_perms::tests::census_cells_and_bookkeeping
- r_w6_dma_bind_perms::tests::tracker_census
- r_w6_sf_dma_program::tests::tracker_census
- r_w7_iommu_multi_device::tests::tracker_census
- r_w7_sf_dma_unbind::tests::tracker_census
- r_w9_iommu_nested_shadow::tests::tracker_census

They are existing bookkeeping/census failures, not implementation regressions;
none is healed or edited by this lane. F-IOMMU-2 is separately named
EXPECTED-RED, not hidden among those pre-existing failures.

## Historical full paired suite at eca5e3054

The initial base and the fused RAM-backed base both SIGKILLed at -j2 and
-j1 (raw outputs retained). Moving the approximately 4 GiB linked worktree
from RAM-backed /tmp to disk-backed /workspace allowed full compilation.
The final full suite did complete: no final red-set environment bound is
claimed. The /tmp worktree path remains an alias to the disk-backed tree.
No source/evidence bytes were removed; only completed-lane Cargo caches were
cleared for disk space.

- Full base eca5e3054, -j1: 11759 passed, 876 failed, 22 ignored,
  0 filtered out, 12657 tests; exit 101 (test assertions, not compile failure).
- Full head, -j2: 11732 passed, 916 failed, 23 ignored,
  0 filtered out, 12671 tests; exit 101. The extra ignored pin is F-IOMMU-2.
- `LC_ALL=C comm -23`: zero healed pre-existing reds.
- `LC_ALL=C comm -13`: 40 newly reds, all classified below; zero unexplained
  reds and zero newly-red implementation assertions. All 13 default own
  assertions pass in this full run too; the one kernel pin stays ignored.

The 34 scope failures evaluate older lanes against the current HEAD and
reject this lane's permitted VMM model, append-only loader comment or docs.
The protected kernel/src/shared/libveridian diff is empty. The six census
failures compare the unchanged w10 arm 1001 with the required END-row count
1002. This includes the original w10 pin and dependent syncfs/vfs-links
review/corrective pins. None is edited or healed. Failure diagnostics and
both complete red sets are stored in the evidence directory.

| Every newly-red pin | Sanctioned class | Observed cause |
| --- | --- | --- |
| r_corr_ext_smp_pins::tests::corr_scope_declared_surfaces | sibling head-relative scope pin | corr lane authored init bytes: ["init/src/loader.rs"] |
| r_corr_w24_blk_persist_verify::tests::corr_scope_zero_production_bytes | sibling head-relative scope pin | corr lane authored production bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w24_boot_gen3::tests::corr_scope_is_records_domain | sibling head-relative scope pin | corr lane authored production bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w24_dns_udp::tests::corr_scope_zero_production_bytes | sibling head-relative scope pin | corr lane authored production bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w24_http_complete::tests::corr_scope_zero_production_bytes | sibling head-relative scope pin | corr lane authored production bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w24_hvc0_input::tests::corr_scope_zero_production_bytes | sibling head-relative scope pin | corr lane authored production bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w24_post_exec_io::tests::corr_scope_is_records_domain | sibling head-relative scope pin | corr lane authored production bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w25_blk_write_path::tests::corr_scope_zero_production_bytes | sibling head-relative scope pin | corr lane authored production bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w25_dns_resolve::tests::corr_scope_records_and_declared_surfaces_only | sibling head-relative scope pin | corr lane authored production/persona bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w25_eventfd::tests::corr_scope_record_surfaces_only | sibling head-relative scope pin | corr lane authored init bytes: ["init/src/loader.rs"] |
| r_corr_w25_exit_freeze::tests::corr_scope_zero_production_bytes | sibling head-relative scope pin | corr lane authored production bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w25_fifo_pipe::tests::corr_scope_record_surfaces_only | sibling head-relative scope pin | corr lane authored bytes in init: ["init/src/loader.rs"] |
| r_corr_w25_fileio_persist::tests::corr_scope_record_surfaces_only | sibling head-relative scope pin | corr lane authored bytes in init: ["init/src/loader.rs"] |
| r_corr_w25_futex::tests::corr_scope_declared_surfaces | sibling head-relative scope pin | corr lane authored vmm_smoke bytes: ["vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w25_ipv6::tests::corr_scope_declared_surfaces | sibling head-relative scope pin | corr lane authored init bytes: ["init/src/loader.rs"] |
| r_corr_w25_madvise::tests::corr_scope_record_surfaces_only | sibling head-relative scope pin | corr lane authored vmm_smoke bytes: ["vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w25_rtc_wallclock::tests::corr_scope_zero_production_bytes | sibling head-relative scope pin | corr lane authored production bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w25_sched::tests::corr_scope_zero_production_bytes | sibling head-relative scope pin | corr lane authored production bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w25_scm_rights::tests::corr_scope_record_surfaces_only | sibling head-relative scope pin | corr lane authored vmm_smoke bytes: ["vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w25_signalfd::tests::corr_scope_record_surfaces_only | sibling head-relative scope pin | corr lane authored init bytes: ["init/src/loader.rs"] |
| r_corr_w25_splice::tests::corr_scope_record_surfaces_only | sibling head-relative scope pin | corr lane authored init bytes: ["init/src/loader.rs"] |
| r_corr_w25_syncfs::tests::corr_rev5_integrator_healed_at_base | ambient TRACK-U census | 1001 -> 1002 END-row append; integrator-owned w10 census/dependent assertion untouched |
| r_corr_w25_sysv_msq::tests::corr_scope_record_surfaces_only | sibling head-relative scope pin | corr lane authored init bytes: ["init/src/loader.rs"] |
| r_corr_w25_sysv_shm::tests::corr_scope_record_surfaces_only | sibling head-relative scope pin | corr lane authored init bytes: ["init/src/loader.rs"] |
| r_corr_w25_vfs_links::tests::corr_rev6_integrator_healed_at_base | ambient TRACK-U census | 1001 -> 1002 END-row append; integrator-owned w10 census/dependent assertion untouched |
| r_rev_w10_guest_tick::tests::rev_bookkeeping_end_and_census | ambient TRACK-U census | 1001 -> 1002 END-row append; integrator-owned w10 census/dependent assertion untouched |
| r_rev_w16_nohz_broadcast::tests::zero_production_bytes | sibling head-relative scope pin | production byte touched: vmm_smoke/src/iommu.rs |
| r_rev_w16_unsafe_docs::tests::bookkeeping | sibling head-relative scope pin | reviewed-lane byte touched: docs/tracku/EXT_IOMMU_DMA_CORRECTNESS.md |
| r_rev_w20_pdptr_shadow::tests::zero_unowned_production_bytes | sibling head-relative scope pin | rev lane carried production bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_rev_w21_blk_write::tests::zero_unowned_production_bytes | sibling head-relative scope pin | production byte touched: vmm_smoke/src/iommu.rs |
| r_rev_w21_cf9_reset::tests::zero_unowned_production_bytes | sibling head-relative scope pin | rev lane carried production bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_rev_w21_console_open::tests::zero_unowned_production_bytes | sibling head-relative scope pin | rev lane carried production bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_rev_w22_blk_persist::tests::zero_unowned_production_bytes | sibling head-relative scope pin | production byte touched: init/src/loader.rs |
| r_rev_w25_file_mmap::tests::impl_scope_zero_production | sibling head-relative scope pin | rev lane touched production path: vmm_smoke/ |
| r_rev_w25_syncfs::tests::defect_n_w25fs_rev5_merge_cascade_misses | ambient TRACK-U census | 1001 -> 1002 END-row append; integrator-owned w10 census/dependent assertion untouched |
| r_rev_w25_vfs_links::tests::defect_n_w25vl_rev6_merge_cascade_misses | ambient TRACK-U census | 1001 -> 1002 END-row append; integrator-owned w10 census/dependent assertion untouched |
| r_sweep_ext_virtq::tests::t::scope_declared_surfaces | sibling head-relative scope pin | sweep lane touched undeclared surface docs/tracku/EXT_IOMMU_DMA_CORRECTNESS.md |
| r_w10_guest_tick::tests::evidence_and_bookkeeping | ambient TRACK-U census | 1001 -> 1002 END-row append; integrator-owned w10 census/dependent assertion untouched |
| r_w24_http_complete::tests::lane_scope_is_evidence_only | sibling head-relative scope pin | lane authored production bytes: init/src/loader.rs |
| r_w25_vcpu_inject::tests::scope_zero_production_bytes | sibling head-relative scope pin | production bytes changed under the frozen surface: init/src/loader.rs |

## Historical gates and artifact provenance

`bash tools/check-abi-freeze.sh` passes unqualified at head; the
PR-range replay with ABI_FREEZE_REPLAY_BASE=eca5e3054 passes at base and head.
The detached-base unqualified invocation walks all historical manifest
transitions and fails 5 of 110 for inherited uncovered drift; its complete
raw log is retained. No unqualified base-history PASS is claimed. The current
frozen manifest is identical and protected production bytes are untouched.
`cargo +nightly-2026-09-02 check -p vmm_smoke --target x86_64-unknown-none`
exits zero, with the same three pre-existing VMM warnings. Rustfmt passes for
all three new Rust files and the own main.rs/lib.rs insertion ranges.

The one carrier attempt exits 1 (`qemu-system-x86_64 not found`). Its raw
SHA-256 is
`472da5add5965071dcd84c4f44889dc4a61c05e2398d6ff85e1be3b027ae5348`.
The accepted production-product carrier stdout SHA-256 is
`7537488c3a5e3c1861e5773b3783e96f4876f7537cab74d4f976a2d998cbb996`.
Guest-mark coverage is not-run; no guest PASS marks were emitted. Source,
compiled-body and executed-binary hashes are in `products-inputs.txt`,
`raw-and-display-hashes.txt` and `executed-binary-hashes.txt` under
`kernel/logs/ext-iommu-dma/`. Gate commands and verbatim tails are in
`cmd.txt` and the identical solo-integration sidecar. Where old warnings
contain Unicode, an escaped ASCII display and lossless `.raw.b64.txt`
reconstruction are stored separately with both hashes; bytes are not silently
rewritten and called verbatim. The positive and negative product logs remain
plain ASCII verbatim.

## Final fused-tree verification at 58a78787d

The integration merge brings the IRQ6/7 corrections and statx inputs without
changing this lane's native IOMMU bodies. The production projection was
re-executed on the fused tree: every product count in the tables above remains
verbatim, including the native 2/2/1 finding and all three premise witnesses.
The output SHA-256 remains
`7537488c3a5e3c1861e5773b3783e96f4876f7537cab74d4f976a2d998cbb996`.
Baseline `--pre` re-executes native bodies and all four real constructor
negotiation checks. Because the baseline has no VMM IOMMU walk, its native
leaf consumer is explicitly the new head walker; it is not claimed as an
old-model translation result.

Fresh original-file own pins: **13 passed, 0 failed, 1 ignored**. The explicit
ignored run is **0 passed, 1 failed, 13 filtered out**, actual violation count
1 against required 0. The pin remains byte-identical to its first-green
commit. This owns-only run is separate from the full paired suite. The
fallback input manifest's bounded-module notice describes that selected run,
not an inability to run the full suite.

Unqualified head ABI-freeze PASS and explicit
`ABI_FREEZE_REPLAY_BASE=58a78787dec5d24f9df15bfa8c6cc411c2eb9333` base/head
replay PASS. Nightly-2026-09-02 VMM target check exits zero with three existing
warnings; rustfmt of the three new Rust files passes. Source/body manifests,
current ELF segment measurements, ASCII displays and lossless raw logs live
under `kernel/logs/ext-iommu-dma/fused/`. Historical eca5e3054 artifacts and
the one carrier attempt remain intact. The accepted carrier bound remains
`carrier unavailable: no /dev/kvm`; guest-mark coverage is not-run.


## Final full paired-suite red-set verdict

Both complete lib suites ran at -j2 against the final fused base 58a78787d.
There is no final suite compile or red-set environment bound:

- Base: 11733 passed, 928 failed, 19 ignored, 0 filtered out; 12680 tests;
  exit 101 from assertions, 2545.73 seconds.
- Head: 11708 passed, 966 failed, 20 ignored, 0 filtered out; 12694 tests;
  exit 101 from assertions, 1887.79 seconds.
- `LC_ALL=C comm -23 base-failed.txt head-failed.txt`: **0 healed**.
- `LC_ALL=C comm -13 base-failed.txt head-failed.txt`: **38 newly red**,
  **32 sibling head-relative scope pins + 6 ambient TRACK-U census pins**.
  Every observed cause is listed below; **0 unexplained, 0 newly-red
  implementation assertions**. The full head run passes all 13 default own
  pins and ignores only the named corrected-state kernel defect.

The final required END row changes the live TRACK-U count from 1004 to 1005;
all integrator-owned census literals remain unchanged. Sibling scope pins
attribute this lane's allowed VMM, append-only loader comment or report bytes
to their own old lane windows. No protected production bytes are authored.
The two historical newly-red cf9/console scope pins are already red at this
new integration base and are not newly red in this final pair.

Both full runs also retain the pre-existing virtqueue source-manifest mismatch
(expected 26 boot/virtio source files, fused tree has 27). Its failed OnceLock
initialization repeats expensive products; it is not a reason to discard
those test results. No old assertion or source manifest was changed. Complete
logs, red sets and failure diagnostics are in `fused/` with raw/display hashes.

| Every newly-red pin | Sanctioned class | Observed cause |
| --- | --- | --- |
| r_corr_ext_smp_pins::tests::corr_scope_declared_surfaces | sibling head-relative scope pin | corr lane authored init bytes: ["init/src/loader.rs"] |
| r_corr_w24_blk_persist_verify::tests::corr_scope_zero_production_bytes | sibling head-relative scope pin | corr lane authored production bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w24_boot_gen3::tests::corr_scope_is_records_domain | sibling head-relative scope pin | corr lane authored production bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w24_dns_udp::tests::corr_scope_zero_production_bytes | sibling head-relative scope pin | corr lane authored production bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w24_http_complete::tests::corr_scope_zero_production_bytes | sibling head-relative scope pin | corr lane authored production bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w24_hvc0_input::tests::corr_scope_zero_production_bytes | sibling head-relative scope pin | corr lane authored production bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w24_post_exec_io::tests::corr_scope_is_records_domain | sibling head-relative scope pin | corr lane authored production bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w25_blk_write_path::tests::corr_scope_zero_production_bytes | sibling head-relative scope pin | corr lane authored production bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w25_dns_resolve::tests::corr_scope_records_and_declared_surfaces_only | sibling head-relative scope pin | corr lane authored production/persona bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w25_eventfd::tests::corr_scope_record_surfaces_only | sibling head-relative scope pin | corr lane authored init bytes: ["init/src/loader.rs"] |
| r_corr_w25_exit_freeze::tests::corr_scope_zero_production_bytes | sibling head-relative scope pin | corr lane authored production bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w25_fifo_pipe::tests::corr_scope_record_surfaces_only | sibling head-relative scope pin | corr lane authored bytes in init: ["init/src/loader.rs"] |
| r_corr_w25_fileio_persist::tests::corr_scope_record_surfaces_only | sibling head-relative scope pin | corr lane authored bytes in init: ["init/src/loader.rs"] |
| r_corr_w25_futex::tests::corr_scope_declared_surfaces | sibling head-relative scope pin | corr lane authored vmm_smoke bytes: ["vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w25_ipv6::tests::corr_scope_declared_surfaces | sibling head-relative scope pin | corr lane authored init bytes: ["init/src/loader.rs"] |
| r_corr_w25_madvise::tests::corr_scope_record_surfaces_only | sibling head-relative scope pin | corr lane authored vmm_smoke bytes: ["vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w25_rtc_wallclock::tests::corr_scope_zero_production_bytes | sibling head-relative scope pin | corr lane authored production bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w25_sched::tests::corr_scope_zero_production_bytes | sibling head-relative scope pin | corr lane authored production bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w25_scm_rights::tests::corr_scope_record_surfaces_only | sibling head-relative scope pin | corr lane authored vmm_smoke bytes: ["vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_corr_w25_signalfd::tests::corr_scope_record_surfaces_only | sibling head-relative scope pin | corr lane authored init bytes: ["init/src/loader.rs"] |
| r_corr_w25_splice::tests::corr_scope_record_surfaces_only | sibling head-relative scope pin | corr lane authored init bytes: ["init/src/loader.rs"] |
| r_corr_w25_syncfs::tests::corr_rev5_integrator_healed_at_base | ambient TRACK-U census | 1004 -> 1005 required END-row append; integrator-owned w10 census/dependent assertion untouched |
| r_corr_w25_sysv_msq::tests::corr_scope_record_surfaces_only | sibling head-relative scope pin | corr lane authored init bytes: ["init/src/loader.rs"] |
| r_corr_w25_sysv_shm::tests::corr_scope_record_surfaces_only | sibling head-relative scope pin | corr lane authored init bytes: ["init/src/loader.rs"] |
| r_corr_w25_vfs_links::tests::corr_rev6_integrator_healed_at_base | ambient TRACK-U census | 1004 -> 1005 required END-row append; integrator-owned w10 census/dependent assertion untouched |
| r_rev_w10_guest_tick::tests::rev_bookkeeping_end_and_census | ambient TRACK-U census | 1004 -> 1005 required END-row append; integrator-owned w10 census/dependent assertion untouched |
| r_rev_w16_nohz_broadcast::tests::zero_production_bytes | sibling head-relative scope pin | production byte touched: vmm_smoke/src/iommu.rs |
| r_rev_w16_unsafe_docs::tests::bookkeeping | sibling head-relative scope pin | reviewed-lane byte touched: docs/tracku/EXT_IOMMU_DMA_CORRECTNESS.md |
| r_rev_w20_pdptr_shadow::tests::zero_unowned_production_bytes | sibling head-relative scope pin | rev lane carried production bytes: ["init/src/loader.rs", "vmm_smoke/src/iommu.rs", "vmm_smoke/src/main.rs"] |
| r_rev_w21_blk_write::tests::zero_unowned_production_bytes | sibling head-relative scope pin | production byte touched: vmm_smoke/src/iommu.rs |
| r_rev_w22_blk_persist::tests::zero_unowned_production_bytes | sibling head-relative scope pin | production byte touched: init/src/loader.rs |
| r_rev_w25_file_mmap::tests::impl_scope_zero_production | sibling head-relative scope pin | rev lane touched production path: vmm_smoke/ |
| r_rev_w25_syncfs::tests::defect_n_w25fs_rev5_merge_cascade_misses | ambient TRACK-U census | 1004 -> 1005 required END-row append; integrator-owned w10 census/dependent assertion untouched |
| r_rev_w25_vfs_links::tests::defect_n_w25vl_rev6_merge_cascade_misses | ambient TRACK-U census | 1004 -> 1005 required END-row append; integrator-owned w10 census/dependent assertion untouched |
| r_sweep_ext_virtq::tests::t::scope_declared_surfaces | sibling head-relative scope pin | sweep lane touched undeclared surface docs/tracku/EXT_IOMMU_DMA_CORRECTNESS.md |
| r_w10_guest_tick::tests::evidence_and_bookkeeping | ambient TRACK-U census | 1004 -> 1005 required END-row append; integrator-owned w10 census/dependent assertion untouched |
| r_w24_http_complete::tests::lane_scope_is_evidence_only | sibling head-relative scope pin | lane authored production bytes: init/src/loader.rs; vmm_smoke/src/iommu.rs; vmm_smoke/src/main.rs |
| r_w25_vcpu_inject::tests::scope_zero_production_bytes | sibling head-relative scope pin | production bytes changed under the frozen surface: init/src/loader.rs |


The current canonical `kernel/logs/ext-iommu-dma/cmd.txt` and identical
solo-integration sidecar lead with this final receipt, commands and verbatim
gate tails, then retain the historical eca5e3054 receipt distinctly. The
current source/compiler manifests, executed-binary hashes and the read-only
native caller premises accompany the complete final logs. Lossless raw
reconstruction is kept separately whenever an ASCII display escapes inherited
Unicode or removes trailing whitespace. Carrier coverage remains not-run.
