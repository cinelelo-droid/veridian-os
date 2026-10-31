# REVIEW-INTERNAL-PHASE37 — internal adversarial + fidelity review (P37-R8)

Lane `p37/rev` off `hoplite/parion-f1e092d0` (merge-base `045053a~1`, head `7cd9539` at review open — all of 37.1–37.6 merged). Review is read+pin only: report + pins, nothing else. Pins in `kernel/tests/r01a-host/src/p37_rev.rs` (×10), registered `lib.rs` :7512.

**Verdict: SOUND — 0 critical / 0 major / 1 minor / 3 notes.**

Every TCG evidence claim in the 37.2 ledger row reproduces verbatim from the committed raw logs under `kernel/logs/r37-2/`. Every pinned source site was re-read at this head. The milestone is honest: QEMU's virtio device actually DMA'd at the armed bogus IOVA, the FRCD fired, the drain delivered, the domain quarantined confirmed, the teardown gate held.

## Findings

### Minor

**m-37-1 — "the drain's unresolved arm never touches the CE" overstates one clause of the drain.** PLAN-PHASE37.md:428 (37.2 row), `kernel/logs/solo-integration/r37-2-tcg.cmd.txt` claim text, and `docs/ring0/IOMMU_STATE.md`:340 all carry the clause "(the drain's unresolved arm never touches the CE)" / "capless unresolved, no CE touch". The code truth at `kernel/src/iommu/intel_vtd.rs:1644` `quarantine_device_context`: for EVERY drained record the drain first reads the requester's root→context pair (`context_domain_did`, `fault.rs:107`) and — when the CE is present — zeroes it lo-then-hi under SeqCst. That re-point is how `did=Some(1)` was extracted from the :605 record (the gen-1 dead-domain leg): the device-quarantine leg DID touch (sever) the live held-binding CE, then the delivery arm resolved `None` and journaled `unresolved`. So: the *delivery* arm touches no CE (pinned — `unresolved_arm_never_reaches_process_fault`), and the journal-level claim "zero sever markers" holds verbatim (no `sever` string in any r37-2 log) — but the *pass* touches the CE on every present-CE record, unresolved or not. The clause is literally true only for the `did=None` shape (CE already blocked — `context_domain_did` returns `None`, the `did.is_some()` guard skips the writes entirely), which is exactly the case IOMMU_STATE.md:340 attaches it to. Disposition: prose-only clarification on a later doc touch — the device-quarantine step is designed §4.5 containment and is *stronger* than the clause suggests; zero code change, zero gate change.

### Notes

**n-37-1 — the TCG refault never re-enters `dma_domain_process_fault`.** The first fault's CE re-point kills the CE, so the refault record decodes `did=None` and drains `unresolved` (`r37-2-pttcg.log`:660,662). The `|=` flag-preservation fix (`space.rs` `domain.containment_confirmed |= containment_confirmed`, gated on `next_lifecycle == Quarantined`) is therefore proven by the r37_2 lattice pin `refault_preserves_the_committed_flag`, not by TCG. The 37.2 ledger row already says exactly this ("the second fault's drain records `unresolved did=None` on the dead CE and `containment_confirmed` holds") — honest; record-only.

**n-37-2 — the confirmed-Quarantined *free* is never TCG-observed.** `SYS_PROCESS_EXIT` cspace destroy at :680 aborts at `dma_domain_teardown_preflight` (`space.rs:9653`) on an ineligible domain — zero mutation, nothing freed. The aborting object is *not* the fault domain (domain 2 ended Quarantined+confirmed — eligible per the same match arm; domain 1 ended Quiesced — also eligible). Only three `SYS_DMA_DOMAIN_CREATE` prints exist (:519, :591, :626 — the :591 `id=1` reprint proves the gen-1 slot freed and recycled, `alloc_dma_domain` first-`is_none`-slot at :1330); the aborting cap was minted by non-door orchestration, its identity not serial-decodable from the log. The identical line exists in the Phase-35 non-regression control `r35-nonreg/r35-3-pttcg.log:681` — pre-existing, not a P37 landing. ir0 destroys cleanly because its refused-attach fault domain ended Quiesced (`pt fault settle quiesce=Ok` :598). Net: A-16-5's *refusal* leg is TCG-exercised verbatim (:665–666, :671–672, :680); the *eligible free* is r37_3-lattice-pinned only. Record-only — worth naming because it bounds what the TCG evidence shows.

**n-37-3 — ledger suite labels stale by +4.** 37.5 records 2382, 37.6 records 2387, HEAD measures 2391 — the interleaved track-u corrective merge (`bad0d8e`) added four `u_rev` pins between the 37.5 and 37.6 gate runs. The r37-6 sidecar itself records the re-based arithmetic ("suite base is now 2386, not the 2382 the 37.5 ledger recorded"), so the totals are honest; only the labels lag. Same class as 36-rev's n-36-3. Record-only.

## Row-by-row verdicts

1. **Forced-fault honesty — verified.** `pt fault armed bogus=0x8400000` (:650) → QEMU's device DMA-reads the programmed queue at the bogus IOVA → FRCD → `[P37-FAULT] delivered unit=0 frcd=0 sid=0x0018 did=Some(3) domain=2 class=Translation reason=0x0106 iova=0x8400000` (:653) → `pt fault recorded reason=262 iova=0x8400000 id=25` (:659). The FRCD is real: `sid=0x0018` is requester 00:03.0 (the vblk device), `reason=0x0106` is a translation fault (the IOVA is outside both mapped windows 0x8000000/0x8001000 — not a hole-in-window), and `id=25` is the deterministic attachment id — `DeviceAttachmentId::from_device_id` packs (seg,bus,dev,fn)+1 (`broker/authority.rs:119`), so 00:03.0 → 24+1 = 25. The first GETFAULT poll honestly prints `pt fault recorded none` (:651) — QEMU 6.2 services the doorbell from the virtio bottom-half, the record lands asynchronously, the leg polls ≤8× with `yield_now`. Nothing fabricated.
2. **Delivery provenance — verified, pinned.** Capless/blocked CE → `unresolved did=None` verbatim (:632 post-detach preattach, :662 dead-CE refault). DID→domain is stamp-keyed: `dma_domain_by_iommu_did` (`space.rs:4558`) `find_map`s `iommu_domain == Some(did)`; `bind_iommu_did` (`dma_domain.rs:181`) refuses a second DID with a typed `InvalidState`, never clears, same-DID re-stamp is idempotent. The :605 record proves dead-domain isolation: `did=Some(1)` resolved through the map, the gen-1 object was freed, `unresolved` journaled — a record with no claimant delivers nowhere. `dma_domain_process_fault` has exactly one call site in `intel_vtd.rs` — unreachable from `unresolved`/`marked`. Pins: `did_lookup_is_stamp_keyed_and_one_per_domain` (live), `unresolved_arm_never_reaches_process_fault` (source).
3. **Verdict idempotence — verified.** `|=` monotonic write gated on `next_lifecycle == Quarantined` at `space.rs:4577+`; `Quarantined → (Quarantined,false)`; `Quiescing → (Quarantined,false)` per R-16-3; budget arm `Some(object) if budget.admit(object)` with `DEFAULT_FAULT_BUDGET=1`. TCG covers the first-write (:655 `containment_confirmed=true`); refault-preservation is lattice-only per n-37-1 — ledger honest.
4. **Teardown proof — verified, pinned at the real sites.** All four sites match the one eligibility table {`Quiesced`, `Quarantined` + `containment_confirmed`}: `claim_drain_entry` (:4266 — Retain for non-eligible non-Created/Active), `reclaim_pins` (:8784 — `DomainNotEligible`), `free_dma_domain` (:9569 — quarantine-in-place + `return false`), `dma_domain_teardown_preflight` (:9653 — `Err("DmaDomain not quiesced: quiesce before revocation")`, zero mutation). `four_sites_one_eligibility_table` pins all four verbatim. An unconfirmed Quarantined cannot reclaim — the confirmed flag is a real precondition, not a test double.
5. **Notification-absent arm — verified honest.** `notification: None` at construction (`dma_domain.rs:156`), `pub notification: Option<u64>` read once (`space.rs:4605`) into an Option-gated arm (:4666 `if let Some(notif_id)`), and zero `Some` writes anywhere. Unreachable-by-construction; no doc or log claims it signals. Pin: `notification_field_has_no_writer`.
6. **DQ dispositions — all honored verbatim.** 37-1(a): committed shape — armed queue at unmapped IOVA, real doorbell, no (b)/(c) fallback used. 37-2(a): GETFAULT-only — `SYS_DMA_RESERVED_67/68/69` still answer `SYS_ERR_DMA_UNSUPPORTED` (`syscall/mod.rs:5319`), `SYS_DEVICE_RESERVED_78/79` named-not-consumed (`abi.rs`); zero ABI rows consumed (pin `reserved_rows_never_gained_a_door`). 37-3(a): the unconfirmed wedge is the designed fail-closed terminal — no force-reclaim door exists. 37-4(a): amd_vi backend not built — `amd_vi::discover_units` is IVRS discovery only; run-ready records parked in `kernel/logs/r37-hw/NOTES.md`. 37-5(a): full chain delivered. 37-6: nothing gates on K/HW — `-smp` storm legs recorded unreachable on TCG (MissingInvariantTsc).
7. **Diff hygiene — clean.** Post-`045053a` landings are inside lane ownership (iommu/mod.rs, virtio/handoff.rs, dma_domain.rs, fault.rs, r37_* pins, docs/ring0 tails, kernel/logs, plan) plus flagged out-of-set landings the lanes declared verbatim: `syscall/mod.rs` rsi→epilogue plumbing (flagged by 37.6, merge-accepted), `r35_1.rs`/`r35_4.rs` pin refreshes, `init/src/loader.rs` `stage_span` 833→832 (ruled at `045053a`). The interleaved track-u merge `bad0d8e` is a separate lane's files, dispositioned in its own ledger. No `cargo fmt --all` damage: no mass-whitespace hunks in the phase range.
8. **Evidence reproduction — verbatim.** Every claim re-derived from `kernel/logs/r37-2/ptvblk-ir1/r37-2-pttcg.log` and the `ptvblk-ir0`/`pt-ir*` cells; see the evidence appendix. Suite: **2400 passed / 0 failed / 19 ignored + 19 doctests** before the ledger row (2391 base + 9 p37_rev; the 10th pin gates on this ledger row landing — see below), then **2401 / 0 / 19 + 19** at gate. Count never decreased.
9. **37.6 n-35-1 fidelity — verified, pinned.** `armed_notify_for_bdf` (`handoff.rs:383`) returns `(bar_phys, queue_notify_offset, armed_queue_idx)` — the FIRST ACTIVE armed entry. Both probe legs doorbell the returned index: `iommu/mod.rs:1354` `notify_queue(bar, notify_off, queue_idx)` and `handoff.rs:466` `notify_queue(bar_phys, notify_off, queue_idx)?`; zero literal-0 probes survive. `mark_queue_armed` delegates to `mark_queue_armed_indexed(handle, notify_off, 0)` (:334). The rsi plumbing threads the index through `setup_queue_epilogue` (:4496) — a data read-back, no authority widening. Pin: `probe_legs_doorbell_the_returned_index`.

## Suite honesty

`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml`
→ `test result: ok. 2401 passed; 0 failed; 19 ignored; 0 measured; 0 filtered out` (+19 doctests).
2391 base + 10 p37_rev. `cargo check -p veridian-kernel --target x86_64-unknown-none` clean; milestone-triple `--features "r02b-i1-logical-topology,pci-program,iommu-program-confirm"` + `-p veridian-shared -p init -p libveridian -p vmm_smoke` clean (warnings only).

## Diff hygiene

`git log 045053a~1..7cd9539 --stat` — reviewed whole; per-row ownership honored; the three flagged out-of-set landings are declared in their own rows verbatim. Review branch adds only: this report, `p37_rev.rs`, the `pub mod p37_rev;` line, the sidecar, the ledger row.

## Evidence reproduction (the greps, verbatim)

```
$ grep -nE "P37-FAULT|pt fault|drain unresolved|context (programmed|cleared)|DMA_DOMAIN_CREATE|DmaDomain not quiesced" \
    kernel/logs/r37-2/ptvblk-ir1/r37-2-pttcg.log
605:[IOMMU][VT-d] drain unresolved unit=0 frcd=0 did=Some(1) reason=0x0106 iova=0x40020000 sid=0x0018
611:[IOMMU][VT-d] context cleared bdf=0000:00:03.0 sid=0x18 did=None unit=0
612:[P35-DRAIN] bdf=0000:00:03.0 old_did=1 new_did=0 disarmed=true revoked=1 probe=true
615:[IOMMU][VT-d] context programmed bdf=0000:00:03.0 did=2 aw=1 slpt=0x2ad9000 ce@0xbf7c180
626:[DMA] SYS_DMA_DOMAIN_CREATE: id=2
630:[vmm_smoke] pt fault preattach armed bogus=0x8400000
632:[IOMMU][VT-d] drain unresolved unit=0 frcd=0 did=None reason=0x0102 iova=0x8400000 sid=0x0018
635-642:[vmm_smoke] pt fault preattach none    (×8)
647:[IOMMU][VT-d] context programmed bdf=0000:00:03.0 did=3 aw=1 slpt=0x2ae3000 ce@0xbf7c180
649:[vmm_smoke] pt fault attach=Ok
650:[vmm_smoke] pt fault armed bogus=0x8400000
651:[vmm_smoke] pt fault recorded none
653:[P37-FAULT] delivered unit=0 frcd=0 sid=0x0018 did=Some(3) domain=2 class=Translation reason=0x0106 iova=0x8400000
655:[P37-FAULT] quarantine domain=2 did=Some(3) containment_confirmed=true
656:[P37-FAULT] domain=2 lifecycle Active -> Quarantined fault_count=1 containment_confirmed=true
657:[P37-FAULT] drain unit=0 delivered=1 marked=0 unresolved=0
659:[vmm_smoke] pt fault recorded reason=262 iova=0x8400000 id=25
660:[vmm_smoke] pt fault refault reason=262 iova=0x8400000 id=25
662:[IOMMU][VT-d] drain unresolved unit=0 frcd=0 did=None reason=0x0102 iova=0x8400000 sid=0x0018
665:[DMA] SYS_DMA_DOMAIN_QUIESCE: DmaDomain not quiesceable
666:[vmm_smoke] pt fault quiesce refused rc=0xfffffffffffffff8
669-672: context cleared + detach=Ok + settle quiesce refused rc=…f8
680:[SYSCALL] SYS_PROCESS_EXIT: cspace destroy: DmaDomain not quiesced: quiesce before revocation

$ grep -c "SYS_DMA_DOMAIN_CREATE" kernel/logs/r37-2/ptvblk-ir1/r37-2-pttcg.log   → 3
$ grep -rn "sever" kernel/logs/r37-2/                                          → 0 hits
$ grep -rn "DmaDomain not quiesced" kernel/logs/r37-2/
    r35-nonreg/r35-3-pttcg.log:681   (pre-existing control — identical line)
    ptvblk-ir1/r37-2-pttcg.log:680
$ grep -rn "notify_queue(bar, notify_off, 0)\|notify_queue(bar_phys, notify_off, 0)" kernel/src/   → 0 hits
```

ir0 cell (`ptvblk-ir0`): preattach unresolved + `attach refused rc=…f9` (intremap=0 §5.1 gate) + `settle quiesce=Ok` + clean TEARDOWN (:601–604, no "not quiesced"). `pt` cells carry zero `pt fault` markers — the arc is `vblk()`-gated, pinned.

## Exit recommendation

Phase 37's claim stands: the TCG containment-verdict milestone is honest, delivered end-to-end, and the A-16-5 teardown gate holds at all four real sites. The lone correction worth a future doc touch is m-37-1's CE-touch clause — and the accurate wording makes the design *stronger*, not weaker. The three notes bound what TCG proves vs what the lattice proves; the ledger already speaks both honestly. **SOUND.**
