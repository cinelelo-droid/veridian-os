# EXT-EPT-CORRECTNESS: bounded verification and frozen-scope stop

This is a draft scope-stop deliverable, not a completed EPT correctness lane.
Base: `04632c341d932aa46b4a28d86803e0c69c82a84a`, fetched from
`origin/wave1/integration`. Branch: `feat/ext-ept-correctness`.

STOP (a) applies: the production VMX run path has no INVEPT, and the
kernel-owned GuestMemory teardown explicitly refuses the required EPT flush.
The production software lookup used by that run path also aliases GPAs outside
the implemented aperture. Both corrections require `kernel/src`, which the
brief forbids. No production fix was made. Zero `kernel/src`, `shared`,
`libveridian`, `vmm_smoke`, or loader bytes are changed.

No defect_* fixed-state pins were written: there is no fixed state to assert.
The `bound_f_ept_*` tests retain the unresolved findings and actual nonzero
graph violation counts. Their being green means the evidence is reproduced;
it does not mean either defect is fixed. No assertion has been edited down.

## Production ownership and Part A

The VMM calls the capability-mediated `gmem_map`, `gmem_map_range`, and
`gmem_unmap` doors. `GuestMemoryObject` in `kernel/src/vm.rs` owns the EPT/NPT
root. EPT entry construction and the two software lookup helpers are in
`kernel/src/arch/x86_64/vmx.rs`. The processor performs the actual access walk,
permission/reserved-bit checks, translation caching, and EPT A/D updates.
`w9_walk` and `w19_walk3` in `linux_leg.rs` inspect the guest's first-level
page tables; calling them an EPT walk would verify the wrong layer.

| Part A item | Production evidence and outcome |
| --- | --- |
| 1. Misconfiguration versus violation | Reason 48 decodes to `EptViolation`; reason 49 retains its full reason word as `Unknown { raw: 49 }`, including the entry-failure flag when present. They are not folded into the same path. The frozen ABI has no dedicated MISCONFIG kind. Decoder distinction is verified; generation of the correct hardware reason from malformed entries is not-run (`BOUND-EPT-HARDWARE-WALK`). |
| 2. A/D | `Ept::new` sets EPTP bit 6 iff `caps.ept_ad_bits`. Neither software lookup fabricates an accessed/dirty update. Both EPTP settings are exercised in the lifecycle products. Hardware updates and owner-side clears require processor execution and remain `BOUND-EPT-AD`; no sticky-A claim is made. |
| 3. Mixed page sizes | The production walkers terminate at 1 GiB PDPTE-PS and 2 MiB PD-PS leaves, or traverse to a 4 KiB PTE. Coexistence, offsets, UC/WB encoding and removals are verified. Overlap and a 4 KiB split of a large leaf refuse without changing translation. Replacing an empty retained table with a larger leaf also refuses: `BOUND-EPT-MERGE`, not successful merging. Hardware large-page capability enforcement is outside these software products. |
| 4. Invalidation | F-EPT-1, unresolved. VMX does not issue INVEPT, and `GuestMemoryObject::teardown` returns `Err("VMX EPT flush (INVEPT) is host-gated in A4")`. SVM separately writes `TLB_CONTROL=0x3` before each entry. A fresh software lookup after unmap misses; that does not prove a hardware cached translation was evicted. STOP (a). |
| 5. Two vCPUs | One `VmObject::gmem_id` resolves to the same GuestMemory backend at both run entries. VMX writes that EPTP into each current VMCS; SVM similarly uses the VM's N_CR3. Shared software observations are verified. Per-vCPU private address spaces are not implemented: `BOUND-EPT-SHARED-ROOT`, STOP (b) for this thread. Two vCPUs of one ordinary VM may legally share an EPTP; distinct VMCS EPTP fields do not require distinct tables. |
| 6. MMIO versus RAM | Production zero runs exclude HPET/IOAPIC/LAPIC addresses at RAM 256/512/768 MiB (9 checks). HPET and IOAPIC are unmapped emulated windows. With `ext-smp-ipi`, LAPIC is also fault-serviced. Without it, a mapped RAM LAPIC stub is intentional existing behavior: `BOUND-EPT-LAPIC-STUB`. Dynamic virtio BAR map/unmap and kernel IoMem UC access enforcement were inspected, not certified by these products. BAR relocation, hardware routing, larger RAM plans and cross-vCPU device accesses remain not-run. |

## Findings and shortest witnesses

F-EPT-1 is the already documented VMX invalidation gap, now reproduced by an
unchanged production teardown body. The product checks the **availability of
the required invalidation**, not a made-up CPU translation cache. It produces
four failing edges, one for each host run-history mask 0/1/2/3. The shortest
witness has three transitions:

```text
1: map before software translation
2: unmap; fresh software translation is absent
3: production teardown mask=0x0 -> Err("VMX EPT flush (INVEPT) is host-gated in A4")
```

The mask-zero witness alone says nothing about stale hardware translations.
The same refusal is reached with both host CPU bits recorded through the real
`record_run_cpu` body. Implementing INVEPT and the required run-CPU handling
needs kernel ownership; the VMM has no architected invalidation door to call.
INVVPID alone does not invalidate EPT-derived guest-physical translations.
I4's "after architected invalidation" antecedent is not reached on VMX.

F-EPT-2 is an unchecked **software** GPA-aperture alias. `Ept::translate`
rejects `gpa >= GUEST_PHYS_LIMIT` (2^48), but `Ept::translate_gpa` derives
indices from only the low 48 bits without that guard. `vmxrun.rs` calls the
latter helper to read guest PDPTEs and repair the nested-PAE shadow. The
following two-transition witness executes the real EPT mapping and lookup:

```text
1: map GPA=0x3000 HPA=0x80000000 size=12
2: translate_gpa GPA=0x1000000003000 -> Some(2147483648); translate -> None
```

The same alias occurs at sizes 21 and 30 for GPA `0x1000000000000` after
mapping GPA zero to HPA `0x80000000`. These are three independently derived
violating edges. The finding is a wrong-frame software lookup for an input
outside the GuestMemory aperture. It is not evidence that silicon permits
the high GPA or that the Linux carrier reached it. The minimal correction is
the same pre-index bound already used by `translate`; its location is frozen
`kernel/src/arch/x86_64/vmx.rs`, so it remains unresolved under STOP (a).

## Specification rulings under STOP (d)

I1 is interpreted with distinct GPA and translated-frame namespaces. The composed contract is
guest-linear -> GPA through guest page tables, then GPA -> HPA through EPT.
GPA `0x3000` mapping to HPA `0x10003000` is a permitted production example,
not a violation because the two numbers differ. The corrected requirement
is that each successful walk resolves to the **configured HPA plus offset**,
with an MMIO leaf retaining its MMIO contract. The products below prove only
the second-level software portion, not the full guest-linear composition.

Misconfiguration is VM-exit **reason 49**, versus violation reason 48.
The brief's "MISCONFIG (exit qualification bit-patterns)" is corrected:
qualification does not provide a usable reserved-bit classification for
reason 49. The decoder product preserves the distinction even when supplied
the same qualification and GPA. It does not infer a misconfiguration from
violation qualification bits or fabricate a new frozen ABI variant.

An ordinary Linux guest cannot directly clear kernel-owned EPT A/D bits.
Guest page-table A/D bits and EPT A/D bits are different storage. I3's clear
operation is interpreted as an **EPT owner-side clear**, with guest PTE clears
remaining a separate first-level operation. Hardware update and clear
observation remain not-run; a nonmutating diagnostic walk is not a substitute
for the processor's clock. These are layer/ownership rulings, not weakened
assertions. The original brief and the unresolved aperture witness remain
the record; no full-composition proof is claimed.

## Products, invariants and exact bounds

`docs/verification/run-ept-products.py` extracts the **entire unchanged**
`impl Ept`, `impl EptPerms`, the real exit decoder, run-CPU recording, teardown,
and exit-RIP predicate. It snapshots the actual VMM boot modules. Input and
extracted-body SHA256 manifests are emitted before compilation. Host fixtures
replace only PMM allocation/direct-map I/O and the fields consumed by extracted
methods. No production transition body is patched. The pin independently
checks source hashes and the whole EPT impl's byte identity.

The existing `pm_tests/virtq_graph_products.rs` BFS is reused unchanged. Its
keys retain every EPT field, the production tracker, every allocated table
page and every word (losslessly represented as nonzero index/value pairs),
and every driver/observer phase. Violating edges are terminal and are never
merged into safe-prefix states. BFS parents provide shortest witnesses. The
500,000-state resource limit was not reached.

The lifecycle domain is exactly three installed intervals at GPA 0x3000,
0x200000 and 0x40000000, with offsets zero, seven and each leaf's last byte.
Each interval is installed and removed once; observer actions are interleaved
software reads of one root. This is not an exhaustive 48-bit address domain,
all permission combinations, a guest-page-table product, hardware scheduling,
or an allocation-failure product. The eight directed sequences additionally
exercise large-leaf removal followed by smaller mapping and the refused merge.

The flush graph is a function-domain prerequisite check. Masks 2/3 exercise
the real recording/teardown bodies but are synthetic for the current VMX run
policy: vmxrun refuses host CPU != 0. Only masks 0/1 are reachable through that
BSP-only run policy. Neither the mask-zero witness nor the synthetic rows are
claimed to demonstrate an actually cached hardware translation.

| Product | States | Transitions | Violating edges | Verdict |
| --- | ---: | ---: | ---: | --- |
| Software lifecycle, each of 16 roots | 108 | 432 | 0 | Configured HPA+offset and UC/WB bits hold; every state reaches the software terminal. |
| Software lifecycle aggregate | 1728 | 6912 | 0 | 4 KiB/2 MiB/1 GiB coexistence; perms R/RW/RX/RWX, UC/WB, EPTP A/D off/on; two observers share one root. |
| F-EPT-2 aperture, each of sizes 12/21/30 | 2 | 2 | 1 | Refuted software aperture safety; shortest witness 2 transitions, unfixed. |
| F-EPT-2 aperture aggregate | 6 | 6 | 3 | Unfixed frozen-kernel finding. |
| F-EPT-1 VMX invalidation prerequisite | 12 | 24 | 4 | Required flush unavailable at all four run-history masks; shortest witness 3 transitions, unfixed. |
| Exit taxonomy and decode determinism | 9217 | 9216 | 0 | Reasons 48/49/0x80000031 x 512 qualifications x 3 GPAs x 2 GVA-presence forms. Each record is decoded twice; neither EPT exit advances RIP. |

There are also **8 production split/overlap/merge-refusal sequences** and
**9 production zero-run/window checks**. These are directed sequences/checks,
not extra BFS state counts. All marks are printed after their checks.

| Invariant | Verdict and product coverage |
| --- | --- |
| I1 | Finite software configured-frame portion proven for the recorded intervals/offsets by 1728/6912/0; software aperture refuted by 6/6/3. Full guest-linear/hardware/MMIO composition not-run. |
| I2 | Decode distinction proven by 9217/9216/0. "Iff leaf denies" and reserved-entry hardware generation are not proved; `BOUND-EPT-HARDWARE-WALK`. The introspection helper intentionally does not enforce access permissions. |
| I3 | EPTP enable choice and nonmutating software lookup checked by 1728/6912/0. Hardware A/D set/clear semantics not-run; `BOUND-EPT-AD`. |
| I4 | Fresh software removal visibility checked by 1728/6912/0. Prerequisite refuted by 12/24/4. No completed VMX architected invalidation, no hardware cache proof. |
| I5 | Shared-root software observers checked by 1728/6912/0 plus production run wiring. Private-view isolation is not implemented; `BOUND-EPT-SHARED-ROOT`, STOP (b) thread. No parallel host execution is claimed. |
| I6 | Decoder determinism proven by 9217/9216/0; repeated software lookup checked by 1728/6912/0. Same-state hardware exit generation is not-run. |

No BFS engine redesign was necessary; STOP (c) was not invoked. The inability
to execute a hardware EPT access on this host is a carrier/ownership bound,
not permission to replace it with an oracle implementation.

## Carrier and gates

The real carrier script was attempted once with `--cpu host --smp 1 --memory
768`. It returned `[ERROR] qemu-system-x86_64 not found`; an independent
filesystem check also established that `/dev/kvm` does not exist:

```text
carrier unavailable: no /dev/kvm
guest-mark coverage: not-run
```

The host product log is explicitly software evidence. It is not a Linux boot
log, device mark, hardware A/D observation, or cached-translation experiment.
`kernel/logs/ext-ept-correctness/cmd.txt` holds commands, hashes, and verbatim
gate tails. Paired pin/suite results and the FEATURED measurement are recorded
there as they complete and summarized below before publication.

The toolchain is the requested `nightly-2026-09-02`:
`rustc 1.100.0-nightly (5db7f4be8 2026-09-01)`.
The target check exits successfully with three existing VMM warnings and an
existing core future-incompatibility note; no production bytes are changed to
silence them. The PR-base ABI gate passes with
`ABI_FREEZE_REPLAY_BASE=04632c341`; the unscoped default provenance replay
separately fails on five historical commits, which is recorded, not hidden.

Paired own-pin results: **10 passed / 0 failed on base and head**. The same
candidate module and verification/report/bookkeeping files were overlaid into
the detached base only after the original full baseline sweep completed; its
production inputs remain byte-identical to 04632c341. These are ten evidence
pins and zero defect_* fixed-state pins. Assertions are unchanged from first
commit f97cbf42a (pin SHA256
b22da584357d0902f01db8861634a349b62e0fb416f89362d97b0aa4154cae44).

Full paired lib sweeps completed without SIGKILL, so no -j1 fallback was needed:

| View | Passed | Failed | Ignored | Own failed |
| --- | ---: | ---: | ---: | ---: |
| Base 04632c341, before candidate overlay | 11182 | 875 | 19 | Module not present |
| Head source/assertion commit f97cbf42a | 11180 | 887 | 19 | 0 |

The red-set diff is **12 newly red, 0 healed, 0 own newly red, 0 unexplained**.
Both full-suite commands return 101 because of the recorded failures. All
875 baseline reds persist. The decrease of two passes is 12 newly failing
older tests plus ten added passing own tests. No sibling assertion is healed
or edited. The final publication changes report/evidence contents only;
production code and the committed pin assertions remain identical.

| Newly-red pin | Sanctioned class | Exact trigger |
| --- | --- | --- |
| `r_corr_ext_smp_pins::tests::corr_scope_declared_surfaces` | sibling scope pin | undeclared file in the lane delta: docs/tracku/EXT_EPT_CORRECTNESS.md |
| `r_corr_w25_dns_resolve::tests::corr_scope_records_and_declared_surfaces_only` | sibling scope pin | undeclared surface in the delta: docs/tracku/EXT_EPT_CORRECTNESS.md |
| `r_corr_w25_eventfd::tests::corr_scope_record_surfaces_only` | sibling scope pin | undeclared file in the lane delta: docs/tracku/EXT_EPT_CORRECTNESS.md |
| `r_corr_w25_fifo_pipe::tests::corr_scope_record_surfaces_only` | sibling scope pin | undeclared kernel/tests byte in the lane delta: kernel/tests/r01a-host/src/r_ext_ept_correctness.rs |
| `r_corr_w25_fileio_persist::tests::corr_scope_record_surfaces_only` | sibling scope pin | undeclared kernel/tests byte in the lane delta: kernel/tests/r01a-host/src/r_ext_ept_correctness.rs |
| `r_corr_w25_ipv6::tests::corr_scope_declared_surfaces` | sibling scope pin | undeclared file in the lane delta: docs/tracku/EXT_EPT_CORRECTNESS.md |
| `r_corr_w25_signalfd::tests::corr_scope_record_surfaces_only` | sibling scope pin | undeclared file in the lane delta: docs/tracku/EXT_EPT_CORRECTNESS.md |
| `r_corr_w25_splice::tests::corr_scope_record_surfaces_only` | sibling scope pin | undeclared file in the lane delta: docs/tracku/EXT_EPT_CORRECTNESS.md |
| `r_corr_w25_sysv_msq::tests::corr_scope_record_surfaces_only` | sibling scope pin | undeclared file in the lane delta: docs/tracku/EXT_EPT_CORRECTNESS.md |
| `r_corr_w25_sysv_shm::tests::corr_scope_record_surfaces_only` | sibling scope pin | undeclared file in the lane delta: docs/tracku/EXT_EPT_CORRECTNESS.md |
| `r_ext_virtq_correctness::tests::census_module_rows_stage_and_scope` | stale literal | Declaration census 896 -> 897; no production change. |
| `r_rev_w16_unsafe_docs::tests::bookkeeping` | sibling scope pin | reviewed-lane byte touched: docs/tracku/EXT_EPT_CORRECTNESS.md |

FEATURED union ELF was re-measured on the branch's merged-tip source view with
the requested toolchain, `agent.ld`, and `w22-virtio-console`. PT_LOAD page
spans are **131 + 15 + 11 = 157**; plus 16 stack and one DDENV page gives
**demand 174**. Live band **3888..4062**, capacity 174. ELF SHA256:
`b69f4d034531a69deae02903853d301f9a57f2b82c59ecbce798b4f863f1eb13`.
That matches the integration base's recorded ELF exactly. No ELF input
changed and no loader clause was appended, as required for unchanged demand.
The readelf output and exact RUSTFLAGS are in the sidecar.

All authored source, report, added bookkeeping bytes and published evidence
are US-ASCII. Generated compiler/provenance output originally containing
Unicode is published with **reversible ASCII escapes**, not lossy edits.
`input-hashes.txt` records raw and published SHA256 plus replacement offsets
and code points; reversing only those replacements recovers the exact raw
bytes. ASCII gate tails and every product/witness key line remain verbatim.

[DECISAO] Completing the lane requires a separately authorized kernel change
for INVEPT/translation invalidation and the translate_gpa aperture guard.
Private per-vCPU views additionally require an architectural decision. This
PR preserves the evidence and stops before any forbidden production edit.

Publication-time integration advanced to 63ef2a1cf035a16155652b8f589534329105670f.
The PR merge-base remains the requested 04632c341. Upstream changed records,
pins and guest-persona sources; none of the VMM/frozen/loader/ELF build inputs
changed. The current integration source view is therefore also the production
ELF union (this lane adds zero ELF inputs). A fresh FEATURED build on that
63ef2a1cf view reproduces the same ELF SHA256 and identical readelf output:
131+15+11+16+1=174. The first full temporary checkout hit ENOSPC and was
rolled back by git; a sparse checkout excluding kernel/logs succeeded.
This is a recovered checkout resource bound, not an unperformed ELF gate.
Paired tests remain correctly anchored to the actual PR merge-base04632c341.

The PR's base moved once more during creation, to
`0c969804f70bcc0231e7bba9578c06c0f441f6ad` (upstream w25-xattr).
This upstream change adds VMM census code and raises the existing loader
capacity to 175. A fresh FEATURED build on that final observed base verifies
**132+15+11=158 PT_LOAD pages, +16 stack +1 DDENV = demand 175**,
with band **3888..4063** and ELF SHA256
`97f0477c1c8099c74e3a56f8b12f84ea27466957a5868b62e9f8302e2b3aabcc`.
Because this lane changes zero ELF inputs, that view is also its production
union with the final observed PR base. The 174-page measurements above remain
historical results for the requested task tip and the 63ef2a1cf view. The
one-page growth belongs to upstream w25-xattr; this lane adds no demand and
needs no additional loader clause.

PR #543 remains a draft on the requested 04632c341 fork. GitHub reports
mergeable=false after the upstream advance; integration bookkeeping conflicts
are an explicit publication bound. The actual merge-base is still 04632c341,
so the paired source/assertion gates retain that correct baseline. Resolving
upstream integration records is separate from authorizing the frozen-kernel
fixes, and neither is claimed complete by this scope-stop report.
