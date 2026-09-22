# REVIEW-INTERNAL-PHASE39 — internal adversarial + fidelity review (the phase exit gate)

Lane `p39/rev` off `hoplite/parion-f1e092d0` (head `7f82d184` at review
open — all of 39.1–39.8 + 39.6-corr merged; Phase-40/41/G/U lanes
interleaved in range). Review is read+pin only: report + pins + sidecar
+ the ledger row, nothing else. Pins in
`kernel/tests/r01a-host/src/r39_rev.rs` (×6), registered
`kernel/tests/r01a-host/src/lib.rs`.

**Verdict: SOUND — 0 critical / 0 major / 2 minor / 4 notes.**

Every claimed marker in the phase's ledger reproduces verbatim from the
committed raw artifacts. The Removal's boundary verdicts are true at
the removal commits and at head: `guest_control/` is gone with zero
references outside historical docs, svm.rs/vmx.rs measure exactly the
ledgered 1604/1610, the kept-mechanism list is present and referenced,
the five dropped features are absent from `kernel/Cargo.toml` and from
every `--features` invocation in tools/CI/docs, and nothing surviving
secretly depends on the removed surface. The delta table is complete —
the only test-function deletions between `fc2da910` and head are the
named six `r05_vmexit_decode` bodies, and all three re-anchored pins
resolve at their new sites. The post-removal TCG grid is byte-real
(`kernel/logs/r39-4-tcg/` six cells ×3, `marker_chains=present_in_order`
everywhere), the 39.6 findings' fixes are real and minimal on both
arms of the attach door, the claimed flips appear in the raw logs
(ir1 `attach=Ok`→`refused f8`, ir0 `f9`→`f8`), the Navi33 policy moved
whole to `tools/navi33_candidates.py` with the r38-hw consumer still
resolving, the 39.8 dispositions are verbatim (attributed ARMED lines
in the r28-svc log; every carries row sweep-marked; the stale-
expectation chain break recorded, not hidden), and the fuzz harness
re-ran green on this box — 104/104 corpus cases, 0 mismatches. The
audit HOLD stands unclaimed; all doc additions under the phase's
commits are self-labeled status tails; zero normative rewrites.

## Findings

### Minor

**m-39-1 — the fuzz sweep-input count is overstated by 20,000 against
the lane's own arithmetic.** `PLAN-PHASE39.md` 39.3's ledger row claims
"104 corpus + 105 000 sweep inputs (20k×4 + 5k vsock)". The parenthetical
computes to 85,000 — and a live re-run of the committed runner this
session measured exactly that: `[FUZZ-d3-wire] sweep cases=20000`,
`[FUZZ-n1-vb-wire] sweep cases=20000`, `[FUZZ-vsock-frames] sweep
cases=5000`, `[FUZZ-virtq-desc] sweep cases=20000`,
`[FUZZ-pci-cfg-write] sweep cases=20000` — 85,000 total. The substance
is true (the sweeps exist, are seeded `0x123456789abcdef0`, run green);
only the headline figure is wrong — likely a transcription slip against
the row's own formula. Disposition: prose-only ledger correction on a
future doc touch; review-lane rules — report, never fix.

**m-39-2 — the 39.6-corr non-regression sentence attributes
`pt vblk attach=Ok` to a fixture that cannot emit it.** The row's
non-regression clause reads "`pt-ir1` + `ptgpu-ir1` legs — `pt vblk
attach=Ok`, `pt gpu`/`kbd`/`tab attach=Ok`, `gen2 live`". `pt vblk
attach=Ok` lives only in the ptvblk fixture's log —
`kernel/logs/r39-6-corr/ptvblk-ir1/r39-6-pttcg.cmd.txt`:26 — while
`kernel/logs/r39-6-corr/pt-ir1/r39-6-pttcg.cmd.txt` carries no vblk
lines at all (its own note states "Under pt/ptgpu no vblk claim
exists"). The marker is real and the claim is otherwise verbatim; only
the leg naming conflates `ptvblk-ir1` with `pt-ir1`. Disposition:
prose-only naming correction on a future doc touch.

### Notes

**n-39-1 — `tools/gen_corpus.py` is a path shorthand.** The 39.3 row
says "`tools/gen_corpus.py` committed"; the file actually lives at
`conformance/fuzz/tools/gen_corpus.py` (committed, present, the
deterministic regeneration claim true).

**n-39-2 — two dead MTRR-MSR address constants survive the removal.**
`kernel/src/arch/x86_64/svm.rs`:41-42 and `kernel/src/arch/x86_64/vmx.rs`
:27-28 keep `IA32_MTRR_CAP = 0x0000_00fe` / `IA32_MTRR_DEF_TYPE =
0x0000_02ff` — residue of the removed MTRR-emulation model, referenced
nowhere (the surviving `iommu/intel_encoding.rs` `VT_D_MTRR*` consts
are an unrelated register map). The ledger's named removed-const list
("all SMOKE_/LINUX_/UART/PIC/PIT/CMOS/PS2/PC_SPEAKER/PCI_CONFIG/ACPI_PM
consts") did not name these; the file-level verdicts still hold.

**n-39-3 — `kernel/logs/r38-hw/NOTES.md`:52 cites the Navi33 surface at
its pre-relocation path.** The record names
`kernel/src/pci/topology.rs`'s `NAVI33_DEVICE_IDS`; post-39.7 the policy
lives in `tools/navi33_candidates.py`. The consumer still resolves (the
record's discovery flow keys on the kernel's kept `[PCI] device` print —
verified live this session), and `docs/ring0/HARDWARE_SUPPORT_POLICY.md`
:167 carries the new home — a stale citation inside a run-ready record,
not a broken claim. Historical-log convention keeps committed NOTES
verbatim; record-only.

**n-39-4 — `hypervisor/mod.rs`'s removal-arithmetic is off by one.**
The 39.4 row's TCB table claims `152→97`; measured at the removal
commit `b0379add` the file is 96 lines (and 96 at head). The other four
rows (svm.rs 4160→1604, vmx.rs 4096→1610, main.rs 1773→1716,
Cargo.toml 143→136) re-measure exactly.

## Row-by-row verdicts

1. **Removal boundary honesty (39.4) — verified, pinned.** Boundary
   verdicts: `guest_control/` absent (`ls kernel/src/` — no such dir;
   `grep -rn guest_control kernel/ shared/ init/ vmm_smoke/` → only
   historical-doc and retirement-comment hits); svm.rs = 1604 and
   vmx.rs = 1610 measured at head and identical at `b0379add`; the
   kept-mechanism list compiles-and-is-referenced — VMCB control-area
   offsets at svm.rs:62+, VMCS encodings at vmx.rs:122+, `SvmIntercept`
   bitmaps/MSRPM consts, NPT/EPT leaf machinery, `probe_auto` +
   `select_backend` in `hypervisor/mod.rs` (96 lines, pure mechanism —
   no launch arms remain), and `main.rs` keeps only the `hypervisor`
   feature's `probe_auto` dispatch (:1367). Kept-test-infra runs:
   `vmm_smoke` is the TCG fixture the 39.4/39.6 cells actually ran;
   `tools/linux-guest/` survives with the README's "retired by Phase
   39.4 … kept" record (:24-25). Dropped features swept: zero hits for
   `guest-control|linux-guest-debug|linux-guest-embedded|
   hypervisor-linux-smoke|hypervisor-smoke` across Cargo.toml and every
   `--features` site in tools/, CI, docs. Residual-dependency hunt:
   zero — every `linux_guest` hit in the tree is the component-manifest
   `ExecutionBackend::LinuxGuest` enum (a different surface; e.g.
   `kernel/tests/phase5-component-manifest/…`), never the removed
   machinery. Survivors of the record: two dead MTRR consts (n-39-2);
   `hypervisor/mod.rs`'s TCB arithmetic off by one (n-39-4).
2. **Delta-table integrity — verified, pinned.** Between `fc2da910`
   (pre-removal tip) and head, exactly one test file was deleted
   (`r05_vmexit_decode.rs`, at `b0379add`) and exactly twelve deleted
   `fn` lines exist suite-wide — the six named retired tests plus six
   helper fns inside the same file. Zero other test-function loss; the
   "−6 named, 0 silent" claim holds verbatim. The three re-anchors
   resolve live: `r29_3`'s `MissingCapability("nrips")` needle counts
   in `vm.rs` (the door gate at :2100 verified in-tree), `r39_3`'s
   mining record pins `conformance/fuzz/src/prng.rs`'s SplitMix64, and
   `r38_6`'s needle resolves to the retirement record. The remaining
   svm.rs/vmx.rs pins are `read_anchor`+`contains(needle)` style — all
   needles still resolve (the suite is green at head). Recount at head:
   **2687 passed / 0 failed / 19 ignored + 19 doctests** — the ≥2687
   gate met exactly.
3. **Non-regression — verified.** `kernel/logs/r39-4-tcg/` carries all
   six cells (pt/ptvblk/ptgpu × ir0/ir1), each `r38-2-pttcg.cmd.txt` +
   `r{1,2,3}.log`, `iter*_marker_chains=present_in_order` on every
   iteration; the ledger's named residuals (ptvblk-ir0 iter3 preattach
   8→7, ptvblk-ir1 recorded-none + journal deltas) are the documented
   settle-poll class, honestly recorded.
4. **39.6 + 39.6-corr — verified, minimal.** FINDING-39-6-1's gate is
   real on **both** arms: the production arm reads
   `domain.lifecycle` and refuses non-`Created`/`Active` with
   `InvalidState("DmaDomain not in an active lifecycle")`
   (space.rs:4826-4843), the `#[cfg(test)]` arm carries the identical
   gate (:5250-5270), and the middle no-feature arm is byte-identical
   `UnsupportedBackend` (:5235-5247). FINDING-39-6-2's seed is
   monotonic — `post_containment_confirmed: containment_confirmed`
   (space.rs:4229), commit guarded by `lifecycle == pre_lifecycle`
   (:4279-4281), fault-side `|=` at :4673-4676. Third-hole hunt clean:
   the detach path (:5466+) gates on its own lifecycle lattice and the
   re-attach edge is exactly the gated door; `assign_device`'s
   transitions ride the same claim/commit guard — no same-class hole
   left open. TCG flips verbatim in raw logs: ir1 `pt fault2 attach
   refused rc=0xfffffffffffffff8` (was `attach=Ok` pre-corr — the
   resurrection cell flipped), ir0 `f9`→`f8`, `reattach refused …f9`
   unchanged on the Created domain; ptgpu's `iter1_marker_chains=
   broken` → `iter1r_…=present_in_order` retry is recorded openly.
   One leg-naming slip (m-39-2).
5. **Navi33 relocation (39.7) — verified.** `tools/navi33_candidates.py`
   carries the whole policy (the 8-id set, `AMD_VENDOR_ID = 0x1002`,
   the four `GpuConfidence` classes, `MAX_GPU_CANDIDATES`, dedup-by-BDF)
   — byte-compared against `b0379add~1`'s `kernel/src/pci/topology.rs`
   surface; the kernel retains BDF enumeration + claim only, with zero
   Navi33 constants under `kernel/src/`. The r38-hw consumer resolves
   live (the tool ran against a real committed log this session and
   reproduced the verdict); one stale citation survives in
   r38-hw/NOTES.md:52 (n-39-3).
6. **39.8 dispositions — verified.** `IPC_TIMEOUT_ARMED` emits
   verbatim with `idx=`/`deadline=`/`door=`/`ep=`/`domain=` fields on
   COM1 in `kernel/logs/r39-8/logs/r28-5-svc-tcg.log` (:378/:461/:584 —
   three distinct (domain, door, ep) triples, each printed once — the
   `(vspace.as_u64(), door_name)` dedup at scheduler.rs:2479-2530
   holding; `IPC_TIMEOUT_REFUSED` stays per-event). The DQ-39-9(a)
   tables were appended verbatim at the END of r37-k/r38-k NOTES (the
   29-leg dispositions each name a carrier or a closed-as-moot reason);
   the carries table is 38 rows all bearing a 39.7/39.8 sweep mark; and
   the flagged r28-svc stale-expectation break is recorded in the open
   (`iter1_chainA=broken`, `iter1_chainAr=present_in_order`, every
   missing marker named) — not hidden.
7. **Fuzz corpus (39.3) — verified.** `conformance/fuzz/` is real: the
   `r39-fuzz` crate, five harnesses, committed corpora totaling 104
   cases, `prng.rs` SplitMix64 verbatim, `gen_corpus.py` present (at
   `conformance/fuzz/tools/` — n-39-1). Re-derived live this session:
   `cargo run --manifest-path conformance/fuzz/Cargo.toml --bin
   fuzz-run` — all 104 corpus cases `[ok]`, zero mismatches/unexpected,
   five sweeps green at seed `0x123456789abcdef0`. The sweep-input
   count overstates (m-39-1); the runs themselves are real.
8. **Ledger/doc honesty — verified.** Ledger rows 39-plan + 39.1–39.8
   + 39.6-corr all `done` with commits; every doc change under 39.x
   commits is an END-appended status tail self-labeled "status text
   only" / "sem nova norma" / "apenas texto de status" (39.7:
   IOMMU_STATE :419+, HYPERVISOR_STATE :463+, RING0_ROADMAP :961+,
   RING0_SCOPE :35+, HARDWARE_SUPPORT_POLICY :156+; 39.8: :552+/:497+/
   :1038+); zero conflict markers tree-wide; the audit brief's HOLD
   stands unclaimed ("not a verdict"); the r39_7 END pin's tail
   whitelist is `{39.6-corr, 39.8, 39-rev}` — this row conforms.

## Gates (re-run on this lane's tree)

```
(cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path \
    ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml)
    → 2687 passed / 0 failed / 19 ignored + 19 doctests  (≥2687 ✓)
cargo check -p veridian-kernel --target x86_64-unknown-none   → clean
bash tools/check-abi-freeze.sh                              → PASS (exit 0)
(cd /tmp && cargo run --manifest-path \
    ~/repos/veridian-os/conformance/fuzz/Cargo.toml --bin fuzz-run)
    → 104 corpus cases ok, 0 mismatches; sweeps 85000 inputs, exit 0
```

## What this verdict gates

SOUND closes Phase 39 — the phase's exit criteria are discharged and
`PLAN-PHASE39.md`'s ledger is complete with this row as the last. The
two minors and four notes are record corrections for future doc touch;
none reverses a landed mechanism, and the audit brief's HOLD remains
the external cycle's verbatim state.
