# sweep-w16-census — serial-suite merge-sweep

Lane `sweep/w16-census` branched off `origin/wave1/integration` tip
`0cafcf566`. Baseline serial suite: 8313 passed / 451 failed /
19 ignored — 76 of the 451 were `PoisonError` cascades, leaving
373 real failure sites in ~190 pin files. Every red was classified
per the lane taxonomy and closed:

- **census drift → re-aim to merged truth.** Bookkeeping/census
  pins whose frozen literals predate the merged tip were re-aimed in
  place, each tagged `/* Re-aim (sweep-w16-census): <cause> */`.
- **`defect_*` pins — never touched.** Pending defect pins were
  verified: the ones whose findings healed at merged truth flip
  green on their own; the rest stay expected-red by design.
- **doctrine pins — left expected-red.** `kernel_src_loc()` and
  "carries no <wave> bytes" asserts that now trip because the swept
  waves ARE merged are classified in the sidecar, not chased.
- **PoisonError — real vs cascade.** Poison sites collapse to their
  real root sites once those heal; the remaining genuine asserts are
  the ones listed below.

## Live merged-truth census re-derived at this tip

| cell | live value |
| --- | --- |
| kernel/src `.rs` files | 248 |
| kernel/src LoC (byte `\n` census) | 161,421 |
| lexical `unsafe` cells | 645 |
| `asm!` sites | 141 |
| TRACK-U `\| ` rows | 625 (this lane's END row is the +1) |
| `init/src/loader.rs` | 4_949 (stage_span 3888..3989; demand 93 = 84 PT_LOAD + 8 stack + DDENV) |
| `init/src/pm_delegation.rs` | 784 |
| `pm/src/spawn_door.rs` | 1_307 |
| `userland_rt/src/lib.rs` | 1_319 |
| `libveridian/src/syscalls.rs` | 2_261 |
| `cap/space.rs` | 16,663 |
| central-table users | 116 |
| `try_lock` sites | 44 in 8 files (endpoint.rs 13) |
| init/src total | 6_869 |
| kernel/src/syscall cluster | 11,556 |
| kernel/src/cap cluster | 18,593 |
| w13-pci carrier log | 182,386 lines (census at :182361) |
| w14 `_cen` ledger refs | 3 |

## Notable heals

- `recount:kernel_loc` central arm `161_249 -> 161_421` (markers on
  every hand edit in `lib.rs`: MODS/ROWS inserts, END decl, three
  census arms — 6 `Re-aim (sweep-w16-census)` markers total).
- `stage_span` flat needles widened to `base:3888,limit:3989,` —
  a `//` provenance comment sits between the comma and the brace in
  the flattened source, so union needles end at the comma.
- `stage_demand` flat needle re-aimed to
  `elf_pages+domain_stack_pages(spec)+1`.
- MADT entry-0 width pins re-aimed `X2APIC_ENTRY_LEN` →
  `MADT_LAPIC_ENTRY_LEN` (id 0 emits the 8-byte LAPIC record via
  `madt_entry_len`).
- VMX surface pins: `const VMCS_CTRL_` count `21 -> 22`
  (`VMCS_CTRL_MSR_BITMAP` exists at merged truth), the VmExit
  absence census re-derived to `VmExit::` producers == 3, and
  `MSR_BITMAP` dropped from absence lists.
- `pci_slot==pcihost::HOST_SLOT` needles re-aimed to the fused
  decode's flat arm `PciFunc::HostBridge,off)=>(2,off)`.
- `virtio_dma_unmap` cited-line pin re-aimed :664 → :684.
- w13-carrier-log line censuses re-derived to 182_386 (one earlier
  sweep heal had pasted the kernel-LoC cell into the log-length
  assert — corrected here).
- The audit-merge-8..14 meta-pins' `users` text-parse healed by
  moving the lane marker after the value's comma in
  `r_audit_merge4`'s assert (the split(',').next() boundary).
- `kernel/src/test.rs` is UTF-16 at this tip; the pin's census
  reader is byte-level (`fs::read` + `\n` count + byte needles),
  matching the canonical `kernel_src_loc()` convention.

## Expected-red (classified, not chased)

- `defect_*` pins whose findings are not yet healed at this tip —
  `defect_m_w15ir_rev1` (the 0x7ffe..-family literal survives in
  ADR/lane doc/sidecar), `defect_m_am14_1_spliced_row`,
  `defect_m_am14_4_stale_rows_kept`, F-IPC5-REV-1 §13 manifest.
- Doctrine pins asserting zero <wave>-byte presence that now fail
  because those waves are merged (`r_rev_w15_halt_wake` w15-byte
  census, `r_rev_w14_virtio_blk_e2e` W14-byte census).
- Sibling census-literal drift is integrator-owned expected-red —
  recorded in the sidecar.
