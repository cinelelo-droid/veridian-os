# EXT-INTERRUPT-CORRECTNESS

Five local VMM defects are fixed. Seven production-executed composition
products close with zero violations. Full level EOI and physical IOAPIC
recipient isolation remain refuted, with shortest witnesses and explicit
[DECISAO] bounds. This is a draft delivery, not a claim that I2 and I4 are
fully proved.

Requested base: `54880b850df2c0e2a0d6fbcd5ec382e3b3b9b0a4`.
Publication integration view: `487b25b25f6bb10ef67c34bd93362ad68c253657`.
First fused view `901c0cade` is retained as an earlier evidence point.
The source commit freezes the invariant assertions. Evidence is appended after
checks. Final fused gates and hashes are recorded in
`kernel/logs/ext-interrupt-correctness/cmd.txt`.

## Part A: verified production behavior

| Area | Result | Evidence and limit |
| --- | --- | --- |
| LAPIC one-shot, periodic, deadline | F-IRQ-1 and F-IRQ-5 fixed | Count modes already existed; the brief's deadline-only description was inaccurate. Masks now suppress requests while the count keeps advancing; masked/coalesced deadline expirations disarm. A pending fire keeps its original vector. DCR uses bits 3,1,0 and ignores reserved bit2. `tick()` samples the real guest TSC and delegates to production `tick_at(now)`. |
| ICR self/all/all-excluding-self | Already correct in the production guest APIC bus | The new products directly execute `Bus::send`, `Local::take/accepted/failed/eoi` under two guest-actor interleavings. Physical xAPIC/x2APIC targets and all three shorthands are covered. Legacy VMM remote mailboxes and the VM-wide door cannot promise scoped guest delivery. |
| IOAPIC accepted vector and level coalescing | F-IRQ-2 and F-IRQ-4 fixed | RTE rewrites cannot retarget a previously accepted pending vector. Mask/assert/unmask cannot duplicate an outstanding level token before EOI. F-IRQ-6 bounds EOI and deassertion; these are not implemented by this patch. |
| PIT channel0 | Existing periodic edge counts verified; F-IRQ-3 OUT fixed | Modes 0/2/3 plus 6/7 aliases execute through the real PIT, IOAPIC and leg drain. Mode2 OUT begins high and is low for one input clock per period. Fallback Linux clockevent guest coverage is not-run. |

Only `vmm_smoke/src/boot/{consumer,ioapic_guest,pit}.rs` receive implementation
changes. No new persona marks or guest PASS marks are introduced.

## Findings and pre-fix witnesses

Counts are states/transitions/violating edges. The existing BFS prints the
shortest parent path after the failed check. Configuration transitions bundle
real register writes; a shortest witness is relative to these documented
atomic actions, not a shortest x86 instruction trace.

| Finding | Severity | Before | Fixed witness product | Shortest pre-fix path |
| --- | --- | --- | --- | --- |
| F-IRQ-1 masked timer freezes | M | 2/2/1 | 3/2/0 | Arm periodic count3, masked, divide-by-1; service one quantum. Count must retain elapsed residue. |
| F-IRQ-2 accepted IO vector retargets | M | 2/2/1 | 3/2/0 | Accept pin2 vector0x40; rewrite RTE vector0x51 and commit. Before: returns0x51. |
| F-IRQ-3 mode2 OUT starts low | m | 1/1/1 | 3/2/0 | Program channel0 mode2 reload4. Loaded OUT must be high. |
| F-IRQ-4 level duplicate without EOI | M | 2/2/1 | 3/2/0 | Accept and commit level pin4; mask/assert/unmask without EOI. Before: a second pending token appears. |
| F-IRQ-5 DCR selects the wrong bit | M | 2/2/1 | 3/2/0 | Arm count2500003, DCR0xb; debit2500000. Remaining count must be3. |

The complete DCR census enumerates all 16 low-nibble programs, including
reserved-bit2 aliases: baseline **25/32/8**, fixed **33/32/0**. Its shortest
counterexample selects raw DCR0x4, proving the oracle is independent of the
old lookup-table indexing. The final baseline witness log, not an earlier
single-period OUT probe, is the pre-fix record.

The broad timer product also checks that an already pending fire is never
retargeted by periodic expiry after an LVT vector rewrite, that periodic
multi-wrap residue is correct, that a masked deadline expires without a
phantom later delivery, and that the comparator does not fire before `now`
reaches the deadline. No fixture reimplements the production transition.

## Exact production execution and finite bounds

`docs/verification/interrupt_projection.py` directly mounts the complete
production boot modules, `kernel/src/guest_apic.rs`, and the unchanged BFS
engine `pm_tests/virtq_graph_products.rs`. It copies these production slices
byte-for-byte into the compiler input and verifies every copied slice:

- Linux leg NMI/IPI/timer selection and consume-after-commit block.
- Linux leg IOAPIC IF/occupancy gates and drain loop.
- Kernel VM door occupancy/routing epilogue, `VmObject` injection methods,
  and VMX entry injection-ordering body.

The existing deep-interrupt-audit storage/hardware facade is reused. Only its
nested type visibility and a Rust2024 reserved identifier are adjusted.
VMX is explicitly enabled with `--cfg feature="hypervisor-vmx"`. Capability
lookup, host mutex acquisition, physical VMCS instructions and hardware
entry are boundaries. The admitted door epilogue and the real injection
ordering execute; success/refusal is enumerated at the VMM boundary. A live
hardware interrupt or kernel syscall carrier is not claimed.

Own pins compare compile-time production text with current source text.
Exact extraction hashes, source hashes, compiler flags and compiler-input
hashes are recorded in the product input manifests. Every state key retains
the full input prefix, including configuration and clock inputs. No hidden
state is merged by an observational quotient. Each identical prefix is
executed twice, and its injection sequence and semantic observations must
match. Oracle state checks the architected token/count contract and never
supplies the transition function.

| Product | States | Transitions | Violations | Terminal states |
| --- | ---: | ---: | ---: | ---: |
| IRQ IO edge composition | 37450 | 37449 | 0 | 32768 |
| IRQ IO level unmask bound | 37450 | 37449 | 0 | 32768 |
| IRQ timer composition | 55981 | 55980 | 0 | 46656 |
| IRQ PIT composition | 15621 | 15620 | 0 | 12500 |
| IRQ two-vCPU ICR entry composition | 82743 | 82742 | 0 | 76832 |
| IRQ two-vCPU complete retry schedules | 9871 | 9870 | 0 | 2828 |
| IRQ production arbitration | 37450 | 37449 | 0 | 32768 |
| SPEC original mask invariant | 4679 | 4681 | 3 | 4093 |
| F-IRQ-6 missing level EOI bridge | 3 | 3 | 1 | 0 |
| F-IRQ-7 legacy VM door destination | 1527 | 1552 | 26 | 1216 |
| Each of five fixed defect witness products | 3 | 2 | 0 | 1 |
| F-IRQ-5 complete divide decode | 33 | 32 | 0 | 16 |

IO/arbiter prefixes have five input actions; timer/PIT prefixes four.
Timer configurations cover three modes, initial mask on/off, two reloads,
and divisors1/2/128. PIT configurations cover five mode encodings and
reloads2..5 with advances0/1/2/4/7. The broad ICR product explores 14 actions
and four-step prefixes in xAPIC and x2APIC. The complete concurrent product
explores every interleaving of both targeted transactions through successful
entry or one failed entry/retry, acceptance, and EOI, ending with no IRR,
ISR or in-flight tokens. Sources, targets, masks, refusals, and guest IF are
explicit inputs. There are two vCPUs and two relevant IOAPIC pins.

These are finite production products, not unbounded proofs of all Linux
execution. Terminal in the prefix products means input budget exhausted;
zero states unable to reach terminal is horizon reachability, not a fairness
or eventual-delivery theorem. Complete retry terminals are drained states.
The engine's 500000-state bound is unchanged and no product reaches it.
Timer count time remains the existing virtual service quantum; no claim of
wall-clock calibration accuracy is made. PIT modes1/4/5, BCD, gating, large
advances, mode3 counter readback, logical IOAPIC delivery, live hardware
interruptibility and SVM injection are outside these products.
B-SOURCE-COVERAGE: PIC, HPET, device MSI-X producer paths, the legacy cadence
feeder, and alternate idle-park drain sites are not added to this product.
Existing tick/irq-storm/SMP verification is retained; this lane does not
claim a new proof of those omitted paths. LVT delivery retains the existing
consume-time mask gate; retrospective timer-IRR equivalence is also bounded. Existing
LAPIC page polling still cannot distinguish every repeated same-value write.

## Invariant verdicts and specification ruling

| Invariant | Verdict |
| --- | --- |
| I1 edge semantics | Proven within the bounded products: at most one pending source bit/token; coalesced edges are permitted. Broadcast ICR membership is checked per recipient. |
| I2 level semantics | Unmask/coalescing subproduct proven and F-IRQ-4 fixed. Full EOI/retrigger semantics REFUTED by F-IRQ-6; source deassertion has no production model API and is bounded. |
| I3 mask gating | Original statement REFUTED as a specification error. Corrected acceptance-mask and maskable IF gates proven; NMI remains unmaskable. |
| I4 destination isolation | Guest APIC bus products proven. Full IOAPIC-to-guest composition REFUTED by F-IRQ-7 at the legacy VM-wide door. |
| I5 ordering determinism | Proven for identical complete input prefixes, including sampled clock values, configurations and door outcomes. |
| I6 no fabrication | Proven in the bounded source/acceptance/arbitration products; every injected vector consumes an available producer token. Carrier marks are not fabricated. |

**SPEC-I3 ruling.** IOAPIC masking prevents future acceptance; it does not
recall a request already accepted into pending IRR. The preserved shortest
path is configuration, assert pin2, mask pin2, set IF, commit accepted vector
(five graph transitions). Three such violating edges refute the brief's
literal retrospective mask rule. The corrected product preserves the old
accepted vector, blocks new masked edges, latches a masked level source for
unmask, and blocks maskable delivery at IF=0. NMI is checked separately and
can deliver at IF=0. This is a specification correction, not a weakened
defect assertion.

## Unresolved delivery threads: [DECISAO]

**F-IRQ-6 (M): missing level EOI/deassert bridge.** Shortest path: assert
unmasked level pin4 vector0x51; commit; guest writes LAPIC EOI0 with source
still asserted. IOAPIC never retriggers. The model has neither an EOI nor a
deassert API; remote IRR never retires. Legacy xAPIC page polling cannot
observe the guest's usual zero EOI write. In the guest-bus regime,
`kernel/src/vm/guest_apic_runtime.rs` handles offset0xb0 by clearing only
local ISR and returning `VmExit::Unknown { raw }`, discarding the EOI
identity needed by the VMM's IOAPIC. Wiring an observable EOI/deassert
contract across that boundary is not attempted. A pure IOAPIC method that
no production guest path calls would not be a fix.

**F-IRQ-7 (M, architectural bound): legacy door loses the recipient.**
Shortest path: configure physical destination0; assert pin2 vector0x40;
execute the real leg drain and VM door epilogue; CPU1 enters and receives
0x40. The producer's destination is CPU0. The corrected VMX-enabled graph
finds26 violating edges. `cap::space::vm_inject_interrupt` stages >=32
vectors on every live vCPU by documented policy, with no destination
argument. The guest ICR bus already isolates its recipients; changing the
VM-wide door or exporting a scoped contract needs frozen kernel/ABI scope.
No kernel/shared/libveridian edits are made.

The corrected-state `defect_f_irq_6_*` and `defect_f_irq_7_*` assertions remain
zero-violation assertions, explicitly ignored as EXPECTED-RED. They are run
separately to demonstrate both failures. The default own-pin result is
14 passed,0 failed,2 ignored; it is not described as full invariant coverage.

## Gates and paired sweep

Full r01a-host compilation was attempted on the initial requested-base
54880b850 working view, at base and head, from
`/tmp`, with `RUST_MIN_STACK=16777216` and explicit repo root. Both `-j2`
and `-j1` were SIGKILLed on each leg. Full paired red sets are unavailable;
no full-suite zero-healed claim is made. The four SIGKILL logs are pre-fuse
attempts; full compilation is not claimed to have run on the final 487b25b25
view after that environment bound was established. The integrator must rerun
that gate on the final merged tree.

The own-pin fallback compiles the unchanged assertion file and exact
successor-admit function. A separate affected-sibling fallback mounts ten
unchanged interrupt pin modules and their production boot/source helpers.
It is not a substitute full-suite gate. The initial, 901c0cade and final 487b25b25 paired sweeps yield
base102 passed/7 failed, head100 passed/9 failed: zero healed, two newly red.
The final base is487b25b25 and the final head is36ce69506 plus evidence/stage
provenance only. The frozen assertion file is byte-identical to217ef14b2
(sha256 d3de09ba385aaaf783d7aef39a55b66c7a72a76da625a1ecd7e395b7ba16f30b).

| Newly-red sibling pin | Classification |
| --- | --- |
| `r_corr_w10_guest_tick::tests::corr_rev6_tmcct_wrap_is_modular` | Expectation change tied to F-IRQ-5: fixture writes DCR0b111 and assumes divide-by-1; architectural divide-by-1 is0xb. Old production used the wrong bit. |
| `r_w24_guest_tick::tests::consumer_model_faithful_tsc_deadline` | Stale literal: requires inline `&& guest_tsc() >= self.tsc_deadline`; production now samples guest_tsc in `tick()` and compares the explicit sample in `tick_at(now)`. |

Seven ambient sibling reds remain red: four historical END/census pins,
`r_corr_w12_pit_rtc::tests::corr_bookkeeping`, and two historical
`r_corr_w24_guest_tick` scope/authored-diff pins. No old assertion is edited
to heal these. All selected red names and final paired diff are recorded.
The two own ignored corrected-state failures are sanctioned [DECISAO]
findings, not unexplained implementation reds.

Carrier was attempted once. The runner exits1 with
`[ERROR] qemu-system-x86_64 not found`. Independent `/dev/kvm` inspection:
`carrier unavailable: no /dev/kvm`. `guest-mark coverage: not-run`.
The production products are the accepted carrier substitute.

Recorded output SHA256:

- Production products: `0ea2d4a3dc4973e028a094d7ea530be9361a9ec35861284e8577faaad172fed3`.
- Fused baseline witnesses: `ed9722fc5855e66007a65d63c64ffd4f02dfb7d500b3f2a9228b5cf708435de5`.
- Carrier attempt: `6a5a64d0ba7e4e20e035e2a9af94f41e3ebd0aca8efee613bda45558f62e72d5`.

`kernel/logs/ext-interrupt-correctness/SHA256SUMS.txt` covers the sidecar,
gate outputs and extraction manifests. Original/display hashes and lossless
encoding are recorded in `raw-and-display-hashes.txt`.

Nightly is `nightly-2026-09-02`; vmm target check succeeds with existing
warnings. ABI-freeze passes. New files and added lines are US-ASCII;
unchanged historical Unicode source text is retained. Own Rust files and
touched production method ranges pass rustfmt; unrelated baseline rustfmt
differences are not rewritten. Final FEATURED per-segment demand, ELF hashes,
fused input identities and verbatim gate tails are in the sidecar.

## Final FEATURED ELF and stage gate

The fresh publication base and fused head both measure
**140+16+11=167 PT_LOAD pages**, plus16 stack and1 DDENV, for **demand184**.
Lane page delta is0. The inherited armed limit4071 provides only183 slots
and is one short after integration's new fadvise VMM inputs. Under the
explicit stage-span exception, the armed literal is changed to4072 and an
ASCII publication provenance clause is appended to the mega comment. The
earlier interrupt measurement clause and all incoming prior clause bytes
are preserved; no other loader byte changes.
This is inherited union growth, not interrupt-lane PT_LOAD growth.

- Base487b25b25 ELF: `fa505229b1cf3f584087d6eaadaa12464b12245f8b4e2626f81b7658be3aaab1`.
- Fused head ELF: `3e30af986ba13cd548a7d99613c234ffb50233a45c766ef6207bf48e628a9634`.
- Armed span: base3888, limit4072, exact demand184.

The root VMM package was cleaned before each cross-checkout build to avoid
Cargo artifact reuse between checkouts. The earlier 54880b850 view measured
181 and the 901c0cade view183; both are superseded by this184-slot publication
measurement. The publication products, own pins, expected-red pins, selected
sibling pair, ABI and target check were rerun after fusion. Their counts and
verdicts match the earlier products; current extraction manifests include
the new Linux-leg source hash. Gate commands use
nightly-2026-09-02 and the exact lane RUSTFLAGS in the sidecar.

Logs are US-ASCII displays. When original output contains historical Unicode
or display-only trailing whitespace,
its exact original bytes are preserved in the accompanying `.raw.b64.txt`;
decoding that file restores the verbatim raw output, with its own raw SHA256
in the sidecar. This keeps evidence lossless without rewriting production
Unicode or claiming an escaped display is byte-identical raw output.
