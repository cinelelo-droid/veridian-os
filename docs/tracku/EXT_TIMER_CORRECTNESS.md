# EXT-TIMER-CORRECTNESS

Verdict: six witnessed VMM defects fixed; seven positive bounded products
re-derived with zero violations; two kernel defects retained as expected-red
findings. This is a production-executed bounded proof, not a live-guest claim.
Carrier unavailable: no /dev/kvm. Guest-mark coverage: not-run.

## Source and scope

Branch `feat/ext-timer-correctness`; PR base `wave1/integration`.
Baseline `11ce31ceac1a6cb78b05f5a19b6a237e77c067fc`; implementation source
head `43a32475c13a2c72c928c1f5ff10bcdc5b076b50`. The pin uses this literal
window; publication commits and an incoming integration merge do not move it.
Only `vmm_smoke/src/boot/{consumer,rtc}.rs` changed in production.
Kernel, shared, and libveridian implementation bytes remain unchanged.
Kernel APIC runtime and VM-door bodies are read-only proof inputs.

The existing `pm_tests/virtq_graph_products.rs` BFS engine is unchanged.
The interrupt lane's `interrupt_projection.py`, `interrupt_products.rs`
exact-prefix runner, and `run-interrupt-pins.py` fallback are extended with
`--timer`; `timer_products.rs` adds the timer composition. There is no second
BFS implementation. Full boot device modules compile directly from production
paths. The real Linux selector, LAPIC and IOAPIC drain/consume legs, kernel
timer-register writes, VM door, kernel APIC acceptance, and sleeping-entry
eligibility tail execute as byte-identical extracted bodies. Host facades
supply door return codes, a sampled TSC, memory, and VM-entry outcomes.
They do not implement timer expiration or device mutation.

Every pin checks compiled-source identity against the working tree; extraction
checks literal source membership, and manifests hash sources, extracted
bodies, compiler input, and executable. The clock bridge calls production
`write_deadline_at`, which is also called by production WRMSR using
`guest_tsc()`. The baseline bridge calls the original production write body.
Independent expected counts/verdicts are auxiliary oracles, not replacements
for production transitions. Correcting their count-mode readback for deadline
mode was necessary after F-TMR-1; no existing assertion was changed.

## Findings and shortest witnesses

Counts below are states / transitions / violating edges. The common synthetic
configuration edge is counted as the first BFS transition. Unsafe edges are
reported with the shortest parent path and are not expanded. The complete
verbatim witnesses are in `pre-final.log` and `head.log` under
`kernel/logs/ext-timer-correctness/`.

| Finding | Production evidence before fix | Before | After | Verdict and pin |
| --- | --- | --- | --- | --- |
| F-TMR-1 (M) | Configure deadline mode, write TMICT=7, read TMCCT: count registers remained active. Shortest 1 edge. | 1 / 1 / 1 | 3 / 2 / 0 | Ignore initial-count writes in deadline mode; current-count reads and MMIO readback are zero. `defect_m_tmr_1_deadline_count_registers`. |
| F-TMR-2 (M) | Arm an observed MMIO initial count, change the shared register to zero, synchronize: zero did not stop the count timer. Shortest 2 edges. | 2 / 2 / 1 | 3 / 2 / 0 | Observe nonzero-to-zero transition and clear count/reload. `defect_m_tmr_2_mmio_zero_stops_count_timer`. |
| F-TMR-3 (M) | Select RTC RS1 or RS2, PIE on, advance one full period: no periodic expiration. Shortest 2 edges each. | each 2 / 2 / 1 | each 4 / 3 / 0 | Decode 128/256 ticks on the 32.768 kHz divider. `defect_m_tmr_3_rtc_rate_aliases`. |
| F-TMR-4 (M) | RS15, accumulate 127 ticks, change to RS3, advance zero: 31 fabricated periodic expirations. Shortest 2 edges. | 2 / 2 / 1 | 4 / 3 / 0 | Keep a free-running divider phase and select its rate tap; rate changes produce no retroactive burst. `defect_m_tmr_4_rate_change_preserves_divider_phase`. |
| F-TMR-5 (M) | Set RTC DV110, PIE on, advance one second: divider reset was ignored. Shortest 2 edges. | 2 / 2 / 1 | 5 / 4 / 0 | Hold DV110/111 in reset, clear divider phase, restart calendar at the documented half-second first update with UIP preceding it. `defect_m_tmr_5_divider_reset_and_release_uip`. |
| F-TMR-6 (M) | Kernel runtime: deadline mode -> TMICT=7 -> count mode plus tick accepts a phantom count interrupt. Shortest 3 edges. | 3 / 3 / 1 | 3 / 3 / 1 | [DECISAO] Kernel register-write fix required. `defect_m_tmr_6_kernel_deadline_count_write_ignored` asserts zero and is expected-red. |
| F-TMR-7 (M, architectural) | BSP deadline expires -> real LAPIC drain/VM door -> AP entry accepts BSP vector 0xec. Shortest 3 edges. | 3 / 3 / 1 | 3 / 3 / 1 | [DECISAO] Legacy VM-wide door has no recipient contract. Same underlying F-IRQ-7 class. `defect_m_tmr_7_timer_delivers_only_to_its_cpu` asserts zero and is expected-red. |
| F-TMR-8 (M) | Arm past deadline 2 at TSC=UINT64_MAX: it is not eligible at arm; after clock wrap the next sample can miss it. Shortest 1 edge. | 1 / 1 / 1 | 3 / 2 / 0 | Sample the real TSC at WRMSR and apply the production comparator immediately; accepted IRR survives rearm/disarm. `defect_m_tmr_8_past_arm_latches_before_wrap`. |

F-TMR-6/7 stop only their kernel-fix threads. Their default ignored status
does not turn the assertions green. Running `--ignored` must fail both until
kernel correction lanes resolve them. No kernel patch is included.

## Specification rulings, with preserved counterexamples

SPEC-I2 falsifies the original: "every armed deadline that is not disarmed
fires at most once per arm, and always fires before the next re-arm overwrites
it (or the overwrite is itself the witness)". Arm 10 at time 0, then arm 20
at time 0: overwriting a future deadline is architecturally legal. The
corrected invariant treats rearm/disarm as cancellation of the prior arm.
Each eligible uncancelled arm retires once; a request can coalesce into an
already accepted IRR bit. Guest injection remains subject to masks, IF,
interruptibility, door acceptance, and a service sample. This is not a
proof of unbounded scheduling fairness. Product: 2 / 2 / 1, shortest 2.

SPEC-I3 falsifies the proposed future-epoch interpretation of "arm(deadline
past-wrap) resolves against the correct absolute expiry -- no phantom immediate
fire, no infinite deferral". A raw unsigned deadline 2 observed at TSC
UINT64_MAX-1 is already past; it does not encode a post-wrap epoch. The
corrected rule is the architectural unsigned comparator `now >= deadline`,
with zero disabling the timer. The witness arms at time 0 and samples
UINT64_MAX-1. Product: 2 / 2 / 1, shortest 2. The broader product also arms
past values near wrap and advances through wrap. Sampling gaps that skip an
eligible pre-wrap instant are a named clock-observation bound, not an epoch
invented by the oracle.

SPEC-I6 falsifies "same (armed-set, advance) produces the same inject order".
Both machines have a zero deadline after disarm, but one has an accepted
pending timer request; only that machine injects. Product: 2 / 2 / 1,
shortest 2. The corrected premise includes the entire device, accepted-pending,
mask, IF, interruptibility, door-result, vCPU, and sampled-clock state. The
shared exact-prefix double-execution runner compares identical full inputs.

Normative anchors: Intel SDM Vol. 3, TSC-deadline mode and local APIC timer,
unsigned 64-bit comparison, zero disarm, deadline-mode count-register behavior:
<https://cdrdv2-public.intel.com/874240/325462-090-sdm-vol-1-2abcd-3abcd-4.pdf>.
MC146818 Table 4 divider reset and first update after reset release, and Table
5 rate aliases on the 32.768 kHz base:
<https://www.cpcwiki.eu/imgs/b/b5/Mc146818.pdf>.

## Re-derived invariant products

| Product | States | Transitions | Violations | Terminal states | Invariants and verdict |
| --- | ---: | ---: | ---: | ---: | --- |
| TMR deadline windows | 149797 | 149796 | 0 | 131072 | I1, corrected I2/I3: proven within the stated clock/action horizon. |
| TMR PIT debit | 12497 | 12496 | 0 | 10000 | I5 mode2/3 and aliases6/7, reload-zero and periodic residue: proven. |
| TMR RTC divider UIP | 99521 | 99520 | 0 | 82944 | I5 all rates, PIE/SET, rate change, UIP/calendar/RegC order: proven. |
| TMR source door composition | 18725 | 18724 | 0 | 16384 | I1/I2/I5 and corrected I6; real LAPIC+IOAPIC arbitration uses one shared occupancy flag: proven. |
| TMR two-vCPU deadlines HLT | 177157 | 177156 | 0 | 161051 | I4 modern per-CPU bus, IF/shadow/failed entry/EOI/HLT eligibility: proven; legacy F-TMR-7 remains refuted. |
| TMR prior findings corrected DCR | 5 | 4 | 0 | 1 | rev6/9/11 current behavior with architecturally correct divide-one encoding: proven. |
| TMR HZ absolute pacing | 10 | 9 | 0 | 1 | I1/I2 eight consecutive absolute expiries: proven, no accumulator re-anchor. |

Total positive products: 457712 states / 457705 transitions / zero violating
edges. Every positive state has a safe path to its finite terminal horizon;
that reachability fact is not an infinite-liveness claim. Every product is
double-executed from its full prefix. No state quotient, hash-based merge,
partial-order reduction, or weakened zero-violation assertion is used.

Bounds: shared BFS ceiling 500000 states per product. Deadline: 4 clock seeds
(0, 1, MAX-2, MAX), 8 actions, depth 5; zero/past/future/MAX arms, unsigned
advance, rearm, disarm, pending, IPI, mask and consume. PIT: 16 configurations
(modes2/3/6/7 x reload2/5/11933/65536), 5 advances
(0/1/4/11932/65537), depth 4. RTC: 64 configurations (RS0..15 x PIE x SET),
6 actions, depth 4. Composition: 4 configurations (PIT11932/65536 x RTC6/11),
8 actions, depth 4: service, arm, drain, refusal, IF, NMI, IPI, IOAPIC mask.
Two-vCPU: 11 actions, depth 5; both BSP and AP expiry and delivery are reached.
These additional edges cover accepted-EOI blocking, failed-entry retention,
interrupt shadow, NMI coexistence, and independent per-CPU polling.

Verbatim nonzero producer/delivery tallies after checked execution:
deadline 6005 completion edges / 8564 fired edges; PIT 33845164 fired edges;
RTC 32231268 fired edges; composition 12872 source completion edges /
1204 accepted injections / 3476 suppressed drains / 2340 refused drains;
two-vCPU 216 accepted entries / 198 refused entries; HZ 8 producer completions
/ 8 injections. The inherited `fired edges` counter sums actual returned
expirations, so it can exceed graph transition count. These are BFS call
tallies, not guest marks or unique-event census values.

## Part A coverage and honest bounds

| Item | Verdict |
| --- | --- |
| A1 deadline edges | Zero disables; unsigned past arm now requests at arm; rearm/disarm preserve accepted IRR; MAX/raw wrap comparator and eight HZ windows proven. Spec I2/I3 corrections and skipped-clock-interval bound above. |
| A2 PIT | Full channel0 mode2/3 and6/7 aliases and zero=65536 proven; no production PIT change needed. Old rev9 armed-zero and rev10 alias defects no longer reproduce. |
| A3 RTC + ordering | Rates1/2, tap changes and divider reset fixed; all rates/PIE/SET/UIP/RegC proven; real composed order is NMI, IPI, LAPIC deadline, IOAPIC pin scan. This follows current model source arbitration, not a physical priority-equivalence claim. |
| A4 APIC-base | Global-enable gating is already in due(); per-CPU kernel acceptance additionally honors global-enable and SVR. Disabled-global path proven. x2APIC mode-transition fidelity beyond the sampled register path is bounded. |
| A5 two-vCPU | Modern per-CPU deadline files and sleeping eligibility proven; legacy recipient delivery refuted F-TMR-7, no kernel change. |
| A6 additional edges | Deadline count-register contract, observed MMIO zero stop, UIP-before-reset-release calendar update, NMI/IF/shadow, failed entry/EOI, and absolute HZ pacing covered. TSC_ADJUST and physical VM-entry scheduling not-run. |

The old rev6 fixture writes DCR=0b111 while expecting divide1. Production
now decodes that as divide16; divide1 is 0xb. The original expected-red
assertion is retained unchanged; the corrected-DCR product exercises the
real periodic residue and due-after-debit path. Legacy Pit2's per-exit/grain
calibration is 11932/1084 ticks with 11 grains; no real-time calibration or
multi-day precision claim is made.

B-MMIO-SAME-VALUE: the polling shared-page transport cannot distinguish an
unchanged count register from a same-value guest rewrite. F-TMR-2 fixes the
observable nonzero-to-zero transition. MMIO write-observability redesign is
outside this lane. B-RTC-LEVEL-WIRE: RTC `advance` returns periodic divider
expirations, and the current Linux leg routes these as modeled pulses. A
physical RTC IRQ remains asserted by flags until acknowledgement; full IRQ8
level/EOI/deassert semantics remain bounded by F-IRQ-6's kernel bridge.
Unsupported RTC divider base frequencies/test modes, skipped pre-wrap samples,
TSC_ADJUST/offsets, physical timer accuracy, unbounded fairness, SVM entry,
and arbitrary HPET/PIC producer mixes are not proved.

Historical ambient `w25rtc done: idx=47 ird=0 drd=45 dwr=2 uip=5
bcd=35 sts=5 ram=0` is disclosed verbatim from
`kernel/logs/solo-integration/w25-rtc-wallclock.cmd.txt`. This is register/UIP
traffic from an earlier carrier, not evidence of this lane's execution or
of physical periodic IRQ delivery. No new guest census mark was added.

## Gates and publication

Own pin assertions are frozen after their first green run: 15 passed,
0 failed, 2 ignored. Each local `defect_*` asserts the re-derived counts
and zero violations. Kernel `defect_*` asserts the fixed state (zero) and
is exercised explicitly as expected-red. Bookkeeping uses sorted MODS,
pair-adjacent ROWS, END module and tracker row, successor prefix admits,
and two evidence negations.

The paired monolithic suite, selected-neighbor red sets, ABI check, target
check, featured ELF measurement, carrier attempt, hashes, exact commands,
and verbatim gate tails are recorded in `kernel/logs/ext-timer-correctness/cmd.txt`.
Gate outcomes and final merged-tree measurement will be inserted after
execution; no unexecuted gate is declared passing.
