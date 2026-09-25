# Audits index

The external adversarial audit reports in this directory, in cycle
order — one line each: landed date, audited surface, verdict, and the
majors filed. The pipeline that produces and consumes these is
[../GOVERNANCE.md](../GOVERNANCE.md); the severity alphabet is
C/M/m/n (critical / major / minor / nit).

**Verdict tally — machine-checkable: `findings-filed` 26 · `clean` 0**
(re-pinned by `r_contrib4`; recount when a report lands or a verdict
changes).

| # | report | landed | surface | verdict | findings (c/M/m/n) | majors |
|---|--------|--------|---------|---------|--------------------|--------|
| 1 | [AUDIT-REPORT-PHASE39-39.2.md](AUDIT-REPORT-PHASE39-39.2.md) | 2026-09-22 | the first commissioned cycle — post-39.2 surface under adversary R-LDD-4 (compromised guest) | `findings-filed` | 0c/2M/0m — F-39-2-A/B | 2M: boundary defect + fail-closed defect |
| 2 | [AUDIT-REPORT-ASSIST-TRACK-1.md](AUDIT-REPORT-ASSIST-TRACK-1.md) | 2026-09-23 | ASSIST wire + the G.11 client-executed tool-call surface | `findings-filed` | 0c/0M/1m/3n | none — 4 findings |
| 3 | [AUDIT-REPORT-INIT-TRACK-1.md](AUDIT-REPORT-INIT-TRACK-1.md) | 2026-09-23 | init/loader spawn-lifecycle surface | `findings-filed` | 0c/1M/2m/3n | 1M: death-path binding — 6 findings |
| 4 | [AUDIT-REPORT-SHELL-TRACK-1.md](AUDIT-REPORT-SHELL-TRACK-1.md) | 2026-09-23 | shell client-executed verb surface (ls/cat/write/…; provider session machinery) | `findings-filed` | 0c/0M/3m/2n | none — 5 findings |
| 5 | [AUDIT-REPORT-VFS-TRACK-1.md](AUDIT-REPORT-VFS-TRACK-1.md) | 2026-09-23 | file-system providers + shared machinery | `findings-filed` | 0c/1M/4m/3n | 1M — 8 findings (the A-V1 corrective set) |
| 6 | [AUDIT-REPORT-D3-SESSION-1.md](AUDIT-REPORT-D3-SESSION-1.md) | 2026-09-23 | the D3 session/framing backbone — wire alphabet, codecs, pull core, provider sessions | `findings-filed` | 0c/1M/3m/3n — F-D3-A-1..7 | 1M: blk-door ride-along — 7 findings |
| 7 | [AUDIT-REPORT-CAP-1.md](AUDIT-REPORT-CAP-1.md) | 2026-09-23 | the kernel capability heart — cap-space, CARL rights lattice, CDT/revoke | `findings-filed` | 0c/1M/1m/9n + 1 amendment-class marker — F-CAP-1-1..12 | 1M: F-CAP-1-1 gmem authority gate |
| 8 | [AUDIT-REPORT-LLM-1.md](AUDIT-REPORT-LLM-1.md) | 2026-09-23 | the `llm_agent` inference core — GGUF/weights parse, dequant, SMP job protocol | `findings-filed` | 0c/2M/2m/4n — F-LLM-1-1..8 | 2M: header-wrap + KV pos-freeze — 8 findings |
| 9 | [AUDIT-REPORT-SCHED-1.md](AUDIT-REPORT-SCHED-1.md) | 2026-09-23 | the scheduler + rendezvous-IPC heart — run queues, dying/pending-exit, endpoint/notification machinery, syscall gates, SMP/timer edges | `findings-filed` | 0c/2M/2m/3n — F-SCH-1-1..4 + A-SCH-1-1..3 | 2M: reprio stale-head level wedge + lost-purge stale-link corruption — 7 findings |
| 10 | [AUDIT-REPORT-MEM-1.md](AUDIT-REPORT-MEM-1.md) | 2026-09-23 | the physical/virtual memory core — PMM/buddy, vspace ops + C2-N1 registry, direct map, untyped lifecycle, frame-record doors, spawn pressure | `findings-filed` | 1c/3M/3m/7n — F-MEM-1-1..7 | 1c + 3M: stale-record doors, direct-map write, detector fail-open, mid-walk destroy — 7 findings |
| 11 | [AUDIT-REPORT-VIRT-1.md](AUDIT-REPORT-VIRT-1.md) | 2026-09-23 | the VirtIO surface — split+packed ring mechanics, transport/cap parse, SYS_VIRTIO_* doors, handoff/boot-selftest, DMA/SLPT interplay, blk request construction | `findings-filed` | 0c/3M/5m/8n — F-VIRT-1-1..8 | 3M: setup-queue commit-before-check, unbounded cap offsets, packed used-mark wrap — 8 findings |
| 12 | [AUDIT-REPORT-ARCH-1.md](AUDIT-REPORT-ARCH-1.md) | 2026-09-23 | the arch/syscall-entry + CPU bring-up surface — syscall fastpath, interrupt/APIC core, context switch + lazy FPU, SMP/per-CPU bring-up, hypervisor glue, usercopy recovery window | `findings-filed` | 1c/4M/2m/2n — F-ARCH-1-1..9 | 1c + 4M: AP GS_BASE clobber, xsave-under-CQ deadlock, wrong-CPU FPU save, handlerless fault→CPU halt, torn IO-APIC protocol — 9 findings |
| 13 | [AUDIT-REPORT-BOOT-1.md](AUDIT-REPORT-BOOT-1.md) | 2026-09-23 | the bootloader + handoff-contract surface — UEFI loader + memory-map exit, BootInfo ABI, early kernel entry, PMM/direct-map boot order, 0x8000 trampoline, framebuffer contract | `findings-filed` | 1c/2M/6m/3n — F-BOOT-1-1..12 | 1c + 2M: self-unmapping identity teardown, unbounded AnyPages handoff, >4 GiB managed-memory derefs — 12 findings |
| 14 | [AUDIT-REPORT-ULIB-1.md](AUDIT-REPORT-ULIB-1.md) | 2026-09-23 | the userland library + agent-user boundary — libveridian marshal/unmarshal vs the kernel's actual SYS_REPLY_RECV delivery arms, cap-slot encoding, vision_agent pixel handoff, registry caller-side claim path | `findings-filed` | 0c/2M/2m/4n — F-ULIB-1-1..8 | 2M: reply_recv badge provenance dead off-fastpath (M-U-2a gate inert) + rax-only no-copyout arms echo inputs over a stale `out` — 8 findings |
| 15 | [AUDIT-REPORT-COMP-1.md](AUDIT-REPORT-COMP-1.md) | 2026-09-23 | the ported component + platform model machinery — component spawn/lifecycle, broker claim→grant wiring, ownership tables, domain adapters | `findings-filed` | 0c/0M/1m/3n — F-COMP-1-1..4 | none — 4 findings |
| 16 | [AUDIT-REPORT-IPC-1.md](AUDIT-REPORT-IPC-1.md) | 2026-09-23 | the IPC endpoint/queue/deliver machinery — endpoint state machine, CALL/REPLY_RECV legs, pending installs, park/cancel, badge provenance, cap-carrier deposit, the arch fastpath parallel delivery | `findings-filed` | 1c/6M/2m/4n — F-IPC-1-1..13 | 1c + 6M: suspend-in-block-window TCB duplicate, pending_send_error arm/consume mismatch, fastpath chained badge/cap/pairing divergences, reply_thread staleness + missing revalidation, queued fault-forward — 13 findings |
| 17 | [AUDIT-REPORT-SYSCALL-1.md](AUDIT-REPORT-SYSCALL-1.md) | 2026-09-23 | the syscall dispatch surface — door census, per-door argument validation, error-encoding discipline, register hygiene on return, wire-shape vs manifest | `findings-filed` | 0c/0M/3m/2n — F-SYS-1-1..5 | none — 5 findings |
| 18 | [AUDIT-REPORT-VMM-1.md](AUDIT-REPORT-VMM-1.md) | 2026-09-23 | the virtual-machine surface — VM/vCPU object lifecycle, SYS_VM_*/SYS_VCPU_*/SYS_GMEM_* doors, nested paging Npt+Ept, interrupt injection, SVM/VMX backends | `findings-filed` | 1c/1M/2m/4n — F-VMM-1-1..8 | 1c + 1M: unbounded gpa width → aliased walk + PS-leaf descent + unconditional PTE write; unlatched inject door racing the run arm's non-atomic consume — 8 findings |
| 19 | [AUDIT-REPORT-TCB-1.md](AUDIT-REPORT-TCB-1.md) | 2026-09-23 | the TCB object + lifecycle + generation discipline — tcb.rs field census, SYS_TCB_*/PROCESS_EXIT doors, dying/pending_exit post-fix census, migration mailbox, slot-reuse class | `findings-filed` | 0c/3M/4m/0n — F-TCB-1-1..7 | 3M: stale mailbox delivery of a recycled occupant (no slot generation in drain), unconditional Inactive clobber on live states, no dying gate on re-admission — 7 findings |
| 20 | [AUDIT-REPORT-CNODE-1.md](AUDIT-REPORT-CNODE-1.md) | 2026-09-23 | the capability-tree internals — CNode slot pool + radix walk, CDT derivation arena + generation machinery, Capability value type, untyped watermark, space.rs tree-mutation paths | `findings-filed` | 0c/1M/3m/10n — F-CNODE-1-1..14 | 1M: retype products mint as CDT roots — untyped-cap revoke doesn't cascade to carved authority — 14 findings |
| 21 | [AUDIT-REPORT-IOMMU-1.md](AUDIT-REPORT-IOMMU-1.md) | 2026-09-23 | the IOMMU/DMAR boundary — DMAR/IVRS parse, SLPT map/unmap walks, domain/device attach+detach, invalidation/IOTLB, DMA authority + door family, fault drain, table allocation, unsafe/hold census | `findings-filed` | 0c/1M/7m/8n — F-IOMMU-1-1..16 | 1M: mid-range `?` leaves installed-but-unrecorded live leaves — stale translations into retention-released frames — 16 findings |
| 22 | [AUDIT-REPORT-URT-1.md](AUDIT-REPORT-URT-1.md) | 2026-09-24 | userland_rt + the toolcall/shell execution surface — `[[tool:]]` grammar + exec dispatch, armed-length pull-leg census, `assist_mem_*` mutation bounds, U13..U19 shell verbs' tmpfs containment, registry client calls, user/* binaries | `findings-filed` | 0c/0M/1m/3n — F-URT-1-1..4 | none — 4 findings + 9 notes |
| 23 | [AUDIT-REPORT-LEFTOVER-1.md](AUDIT-REPORT-LEFTOVER-1.md) | 2026-09-24 | the leftover sweep — `kernel/src/loader/` whole (ELF64 parser + spawn VA layout + inventory), `kernel/src/object/` whole, `tmpfs/src/` whole internals, `vision_agent/src/` whole, `registry/src/` remainder | `findings-filed` | 0c/1M/3m/6n — F-LO-1-1..10 | 1M: USER_SPACE_LIMIT off by 2^16 (2^63 vs 2^47) — non-canonical-hole p_vaddr writes into kernel-shared upper-half tables — 10 findings + 9 notes |
| 24 | [AUDIT-REPORT-PLAT-1.md](AUDIT-REPORT-PLAT-1.md) | 2026-09-24 | `kernel/src/platform/` whole — the device-model core never covered by a dedicated cycle: core provenance/graph model, broker session mediation, ACPI/DTB adapter twins | `findings-filed` | 0c/0M/2m/3n — F-PLAT-1-1..5 | none — 5 findings + 5 notes |
| 25 | [AUDIT-REPORT-PCI-1.md](AUDIT-REPORT-PCI-1.md) | 2026-09-24 | `kernel/src/acpi/` + `kernel/src/pci/` — the last unaudited kernel clusters: firmware parsers (RSDP/SDT/MADT/HPET/FADT/MCFG/DMAR/IVRS) + ECAM enumeration, BAR probe, cap-chain walks, claim door | `findings-filed` | 1c/0M/2m/2n — F-PCI-1-1..5 | 1c: ext-cap visited-bitmap OOB → boot panic — 5 findings + 5 notes |

| 26 | [AUDIT-REPORT-EVID-1.md](AUDIT-REPORT-EVID-1.md) | 2026-09-25 | the evidence layer itself — conformance/fuzz corpus+expected replay harnesses + model oracles, tools/ verifier census (string-presence vs behavioral), the ABI-freeze amendment gate + manifest enumeration, the r01a-host pin-strength census | `findings-filed` | 0c/2M/5m/5n — F-EVID-1-1..12 | 2M: amendment gate is presence-only (marker fabricable, proven end-to-end) + enumerable escape surface (wire structs/enums/fns unenumerated) — 12 findings |

## Companion records

- **Briefs** — the commissioning engagements: `AUDIT-BRIEF-PHASE39-39.2.md`,
  `AUDIT-BRIEF-PHASE40-40.1.md`, `AUDIT-BRIEF-PHASE40-40.3.md`,
  `AUDIT-BRIEF-PHASE41-41.1.md`.
- **Internal reviews** — the review lane's re-verification reports
  (verdicts SOUND/REVISE/HOLD, findings routed to corrective owners):
  `REVIEW-INTERNAL-I1-2026-09-23.md`,
  `REVIEW-INTERNAL-I2-S1-2026-09-23.md`,
  `REVIEW-INTERNAL-I3-2026-09-23.md`,
  `REVIEW-INTERNAL-PHASE42-2026-09-23.md`,
  `REVIEW-INTERNAL-TRACK-G-4-2026-09-23.md`.
