# AUDIT-REPORT-EVID-1 — the twenty-ninth external adversarial audit cycle

**Lane:** `audit/evid-1` (audit-evid-1). Audited tree `bdfb8ecc` on
`hoplite/parion-f1e092d0`. Read-only on `kernel/src`, `user/`,
`conformance/`, `tools/`, `kernel/tests/` — this lane adds this
report, the host pins `kernel/tests/r01a-host/src/r_evid1.rs` (+
`pub mod r_evid1;` at lib.rs END), the `| audit-evid-1 |` U-ledger
row, and the lane sidecar. Conventions replicated verbatim from the
IOMMU/VIRT/MEM/CNODE/.../VFS cycles — the twenty-ninth cycle, and the
first whose audited surface is the evidence machinery itself.

**Verdict:** `findings-filed` — **0c/2M/5m/5n** — F-EVID-1-1..12 plus
notes A-EVID-1-1..4. Host suite gate
`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml`;
`tools/check-abi-freeze.sh` **PASS** at bdfb8ecc. TCG legs not run
(the evidence layer's proofs are host-side); TCG-only caveats carry
verbatim from prior lanes.

**The audit's question:** if the evidence layer lies, every proof
above it is vacuous. The honest answer this lane lands: the layer is
*mostly* honest where its verdicts gate, but it is thinner and more
self-attesting than the ledger implies — two major escapes proven
end-to-end on the ABI freeze (the one gate with a CI claim), five
minor evidence-integrity weaknesses, five notes.

## A. Surfaces table

| surface | files | verdict |
|---|---|---|
| Fuzz/conformance harnesses — corpus replay + seeded sweeps + model-layer mutation legs | `conformance/fuzz/src/harness/` (d3_wire 460, n1_vb_wire 271, vsock_frames 305, virtq_desc 310, pci_cfg_write 303), `conformance/fuzz/src/{corpus,host}.rs`, `conformance/assist/` (model 424, cases, tests 92), `conformance/blk/` (cases 1121, tests 401), `conformance/blk-tcg-client/` (d1_pins 186) — 8,051 LoC total | `findings-filed` — F-EVID-1-4 (corpus.rs has no expected→cases census — orphan expected rows pass silently; latent, closed today 27/16/15/33/23 both ways — pinned shut by this lane), F-EVID-1-9 (d3_wire `msgs` counts `:` chars — junk metric; sweep gates are errs>0/pkts>0 presence-class), F-EVID-1-3 (README/FINDINGS stale counts and a false "both bind" claim); mutation legs per-clause-selected verified honest, `NA_*` wire-na bits honestly mark the unobservable, harnesses drive REAL production code (`#[path]` mounts + veridian-shared), verdict strings coarse-but-honest (021-conn-full's own note admits indistinguishability) |
| tools/ verify+run scripts — 100 scripts, 56,369 lines | `tools/verify-*.sh` (7), `tools/test-verify-*.sh` (3), `tools/run-*-tcg*.sh` (58), `tools/validate_*`/phase+matrix (24), misc (11) | `findings-filed` — F-EVID-1-5 (ilc mask check is a substring match — `mask=0xf` admits `mask=0xff`), F-EVID-1-6 (bi3af0e/f0w success = unordered marker presence; 4 of 7 verifiers carry NO self-test), F-EVID-1-8 (u17 records fail_pattern/detail_missing rows but `overall_status` gates on chains+qemu status only), F-EVID-1-11 (the TCG census: ~42 marker-attestation verifiers vs ~16 behavioral effect-re-derivation drivers); verify-r02bi3ar2-log.sh (awk ordered validators + anchored whole-token + forbidden + 14-fixture self-test) is the strongest class member |
| ABI freeze — amendment-gated manifest diff | `tools/check-abi-freeze.sh` (73), `tools/freeze_manifest.py` (381), `conformance/abi-freeze-1.0.manifest.txt` (1,022 rows), `docs/ring0/ABI-FREEZE-1.0.md` | `findings-filed` — **F-EVID-1-1 major** (marker gate is presence-only: any new §13 row OR any new `docs/ring0/decisions/` file legitimizes ALL same-commit drift — PROVEN end-to-end: `D3_OP_HELLO 0x30→0x31` + empty `ARCH-DECISION-9999-fabricated.md` reproduces `PASS (amendment-backed drift)` exit 0), **F-EVID-1-2 major** (enumerable escape surface: wire sources are consts-only — 18 pub structs / 4 pub enums / 16 reprs / 21 pub fns unenumerated, incl. BootInfo `#[repr(C)]` layouts and ComponentRole `#[repr(u8)]`; the kernel twin's 4 fns + 1 static; the 6 watched structs' repr attrs; dispatch handler bodies — PROVEN: `pub escape_field: u64` on D3Session yields a byte-identical manifest); identical→PASS, lost-marker→FAIL, silent-diff→FAIL paths verified honest |
| kernel/tests/r01a-host — pin-strength census | `kernel/tests/r01a-host/src/` (~182k LoC, 4,534 tests / 19 ignored at base; ~280 files use `read_anchor`, ~182 use `flat()`, ~59 use `fn_body`) | `findings-filed` — F-EVID-1-7 (ledger follower-whitelists are vacuous-class: 344 single-char `starts_with("\| X")` admits + 287 broad 2-3-char admits across 97 files — "lands at END" is unenforced; the pin reduces to row presence), F-EVID-1-10 (fn_body's `\n    fn ` terminator over-slices on `pub fn` successors — 38 files carry the pattern, 12 slice with `.find()`); repaired pins verified still-live (re-aim chains preserved, successor admits present — but the admits' breadth makes the follower constraint near-empty) |

## B. Findings and dispositions

### F-EVID-1-1 (major) — amendment gate is a presence tripwire, fabricable

`check-abi-freeze.sh` diffs the derived vs committed manifest; on drift it
computes new/lost rows **only** in `[amendments]` (§13 table rows) and
`[decisions]` (`docs/ring0/decisions/` filenames). Any new marker →
`PASS (amendment-backed drift)`; any lost → FAIL; drift+no-marker → FAIL.

The escape is proven, not inferred — this lane ran the gate end-to-end on a
shadow repo root (`--repo-root` + a copied `tools/`+`conformance/`):
`D3_OP_HELLO 0x30 → 0x31` (a real wire-opcode renumber) plus
`touch docs/ring0/decisions/ARCH-DECISION-9999-fabricated.md` (empty file)
→ **exit 0, "Amendment path honored"**. The gate cannot distinguish a
ratified amendment naming the drifted rows from a zero-byte file; it admits
unrelated drift riding any marker; and `decisions` are collected by
`p.name` — a *filename* set — so editing a decision file's content is
unobservable. §8 documents the presence design ("requires a §13 record row
or a new decisions file"), and human review is the real gate — but the
claim "the `r40_4` pins assert it stays armed" overstates what armed means.

**Disposition:** findings-filed. The fix is out of lane scope; the honest
minimum is a marker↔drift scope check (the amendment row's named rows must
cover the drifted sections) or a manifest hash of decision contents. This
lane's pin `freeze_amendment_gate_is_presence_only` censuses the mechanism
verbatim so a strengthening re-derives it.

### F-EVID-1-2 (major) — the frozen surface's enumerable escape set

`freeze_manifest.py` extracts `pub const` everywhere but `pub struct` field
lists ONLY in the two ABI twins — and never enum variants/discriminants,
`#[repr]` attrs, `pub fn` signatures, or `pub static` anywhere. The
enumerated escape surface at bdfb8ecc (pinned verbatim by this lane):

| file | unenumerated ABI surface |
|---|---|
| `shared/src/boot_info.rs` | MemoryRegion/MemoryMap/FramebufferInfo/BootInfo `#[repr(C)]` + MemoryRegionKind/PixelFormat `#[repr(u32)]` — the bootloader→kernel handoff contract |
| `shared/src/ddenv.rs` | DdenvMmio/DdenvIrq/DdenvDevice/Ddenv `#[repr(C)]` ×4 |
| `shared/src/inventory.rs` | InvMmio/InvDevice/InvAuthority/InventoryPage `#[repr(C)]` ×4 + ResolvedClaim enum |
| `shared/src/component_abi.rs` | ComponentAbiVersion/ComponentAbi + ComponentRole `#[repr(u8)]` |
| `shared/src/d3_session.rs` | D3Session/D3SessionTable (proven: `pub escape_field` → identical manifest) |
| `shared/src/vbridge_contract.rs` | VbHeader + encode_header/decode_header fn signatures |
| `shared/src/slot_layout.rs` | 1 pub struct |
| `shared/src/assist_contract.rs`, `console_contract.rs` | 1 `pub fn` each (`*_op_known` — the op-set predicates) |
| `kernel/src/syscall/abi.rs` | 4 `pub fn` + `pub static BOUND_INTERRUPTS` |
| 6 watched structs | `#[repr]` attrs invisible to `collect_structs` — a `repr(C)→repr(packed)` change escapes |
| `kernel/src/syscall/mod.rs` | arm patterns/cfg/sentinels pinned; **handler bodies unenumerated** — a SYS_X↔SYS_Y handler rebind keeps the manifest identical (partial mitigation: `abi_gates` pins ~4 arms' semantics; CI runs it) |

Also unenumerated: non-indent-8 dispatch arms, a second `match` site,
`pub(crate)`/`pub static`/`type` decls in ABI twins, doc sections beyond
§3/§4/§5/§7/§13, and (by §8's own "contract-internal" convention — the
scoping carve-out this finding names) every §7 wire's non-const surface.

**Disposition:** findings-filed. The escape is enumerable and now pinned
(`freeze_escape_surface_is_enumerated_verbatim`): the surface can shrink
toward zero or grow — either trips the pin consciously. Honest scoping
note: §8's own text scopes the freeze to the served set + §7 *values*;
the finding is that the files the manifest quotes carry ABI-relevant
layout it cannot see — `BootInfo`/`InventoryPage`/`Ddenv` layout drift
is syscall/loader-visible but gate-invisible.

### F-EVID-1-3 (minor) — conformance/fuzz docs drifted from the corpus

`conformance/fuzz/README.md` claims "d3-wire | 17 cases" and "D3_OP_HELLO
(0x30)/D3_VFS_HELLO(0x40) both bind" — actual corpus is **27** cases and
0x30 does NOT bind (`expected.txt` pins `unknown:0x30:true:rep:err:5`).
`FINDINGS.md` claims "104 committed cases" — actual 114. Doc drift inside
the evidence layer itself. **Disposition:** findings-filed (doc-only).

### F-EVID-1-4 (note) — corpus.rs has no reverse census

`load_expected` + `replay` fail on a case with no expected row
(`unexpected` set) and on verdict drift — but an expected row naming a
nonexistent case is never cross-checked: the `keys` set is never diffed
against the `cases` set. Today the census is closed (27/16/15/33/23 both
ways — comment headers aside), so the gap is latent, not live.
**Disposition:** findings-filed; this lane's
`corpus_cases_and_expected_rows_are_in_census` pin adds the missing
set-equality census (pinned shut without touching corpus.rs).

### F-EVID-1-5 (minor) — verify-r02b-ilc-log.sh mask check is a substring match

Lines ~101-104: `contains "mask=${expected_mask}" || contains "mask=$expected_mask"`
— substring match: an emitted `mask=0xff` satisfies `expected_mask=0xf`
(prefix extension), and `mask=0xdeadf` satisfies `0xdead` too. Compare
verify-r02bi3ar2-log.sh's anchored whole-token regex
`mask=0x[0-9a-fA-F]+([[:space:]]|$)` — the strong pattern exists in-tree
but isn't uniform. Dead duplicate boots/attempts checks at :86-89.
**Disposition:** findings-filed.

### F-EVID-1-6 (minor) — verifier self-test coverage is 3-of-7; two verifiers are presence-only

Self-test fixtures exist only for {r02b-ilc-log, r02bi3af-log,
r02bi3ar2-log}. The remaining four — `verify-r02bi3a-log.sh`,
`verify-r02bi3af0e-log.sh`, `verify-r02bi3af0w-log.sh`,
`verify-r02bi3ar2-production.sh` — have no fixture suite; f0e/f0w's
success mode is ~10 unordered markers + a forbidden list (no ordering,
no counts, no whole-token anchoring). A verifier that is itself
unverified is the weakest evidence class. **Disposition:** findings-filed.

### F-EVID-1-7 (minor) — ledger follower-whitelists are vacuous-class

The repaired-pin convention (`| audit-X |` row + "only whitelisted lanes
may follow") admits: 88 pin files carry `starts_with("| i")`, 56 `"| u"`,
113 `"| U"`, 87 `"| g"` — 344 single-char admits plus 233 broad admits
(`| sys`/`sch`/`corr`/`contrib`/`lo-`). The union admits nearly every
plausible lane name — and no pin asserts its own row is LAST, only that
followers match the whitelist, which they always do. The "lands at END"
claim is unenforced; the row-presence part is the real constraint. The
repair (admit successors without re-aim churn) is sound engineering;
the whitelist's breadth makes its *detection* value near-zero — it would
only trip on a row named, e.g., `| zzz-…`. **Disposition:**
findings-filed — the honest pin asserts row existence + fields (this
lane's own pin does exactly that and says so); the follower scan is
kept for the day a foreign row appears.

### F-EVID-1-8 (minor) — u17 corroboration rows are recorded but ungated

`run-u17-tcg.sh` writes `iterN_fail_pattern=` and `iterN_detail_missing=`
rows to the sidecar (with the typed-ERR exception semantics documented),
but `overall_status` derives from marker-chain verdicts + qemu exit
status only — an unexcused fail-pattern hit or a missing corroboration
detail leaves `exit_status=0`. The sidecar retains the rows for audit,
so nothing is hidden — the finding is that nothing *gates* on them.
**Disposition:** findings-filed.

### F-EVID-1-9 (note) — d3_wire `msgs` metric counts colons

`msgs += v.matches(':').count()` — the metric counts `:` inside the
verdict string; sweep gates are `errs>0`/`pkts>0`/`cases==iters`
presence-class (the hostile classes DO get emitted — verified
`bounded(0,3)` inclusive covers the else→TX leg — so the sweeps are
honest but thin). **Disposition:** findings-filed.

### F-EVID-1-10 (note) — fn_body over-slice class persists in 38 files

`fn_body(src, sig)` terminates on `\n    fn ` only — a `    pub fn` (or
`    async fn`/`    unsafe fn`) successor is not a terminator and the
slice runs into subsequent functions; a needle asserted on the slice
then matches a *later* function's body → false-green class. Not
exploited live today (the sampled pins' next-fns are `fn ` non-pub in
the common case). Census: 38 files carry the `\n    fn ` terminator
pattern; 12 of them slice via `.find("\n    fn ")` — the live
over-slice class.
**Disposition:** findings-filed.

### F-EVID-1-11 (note) — the TCG marker class is self-attestation

~42 of 58 run-*-tcg scripts derive verdicts from serial-marker strings
emitted by the code under test (presence + byte-order + counts +
forbidden patterns + sha256'd sidecars — the honesty mitigations are
real: ordered chains and `files identical`-style content). The ~16
`send`-driven u-family scripts are the stronger class: they re-derive
guest-visible effects (diff/cmp/stat/file byte counts) rather than
trusting a marker printed by the mechanism. Marker-only verdicts can
in principle print without the mechanism running; ordering+counts make
that loud but not impossible. **Disposition:** findings-filed — the
class split is now censused; no fabricated evidence found.

### F-EVID-1-12 (note) — remaining verifier/repo nits

`verify-r02bi3a-log.sh` reads the whole log into a shell var and runs
unordered `contains` checks; `kernel/tests/r01a-host/src/lib.rs.orig`
(9,750 lines) is a tracked dead file; `conformance/assist`'s
`VecWriter::push` silently truncates on a full buffer (the model's own
writer — bounded-but-silent). **Disposition:** findings-filed.

## C. Censuses (the report's load-bearing numbers)

**Verifier-class census (tools/, 100 scripts / 56,369 lines):**

| class | count | members | strength |
|---|---|---|---|
| Behavioral effect-re-derivation | ~16 | run-u13..u28-tcg family | `send N 'cmd'` serial injection + in-guest diff/cmp/stat/file byte re-derivation + ordered chains + count pins |
| Fixture+marker verifiers | ~42 | run-r*/run-g*/run-ai-*/run-userland-tcg | QEMU fixture runs; verdicts = serial-marker presence/order(byte-offset)/counts + forbidden patterns; sidecar tallies |
| Standalone log verifiers | 7 | verify-* | mixed: 1 structural (ar2 awk validators), 2 partial (ilc substring hole; af unordered), rest presence-class |
| Verifier self-tests | 3 | test-verify-{ilc,bi3af,bi3ar2} | fixture-driven negative/positive coverage — 4 of 7 verifiers untested |
| Checklist validators | ~24 | validate_phase*, phase matrix legs | real cargo/qemu command pass/fail |
| Misc | ~8 | release.sh, fuzz drivers, check-abi-freeze, audit_iommu_cfg_split, build_d1_disk | — |

String-presence vs behavioral: **~16 behavioral / ~42 marker-attestation /
7 standalone / ~35 other** — marker-attestation is the dominant class.

**Freeze escape surface:** enumerable (F-EVID-1-2's table) — **18 pub
structs, 4 pub enums, 16 repr attrs, 21 pub fns across the 12 wire
sources + kernel twin's 4 fns + 1 static + 5 watched-struct reprs +
all dispatch handler bodies** — proven byte-identical-manifest escape
(D3Session pub field) and proven marker-fabricated drift PASS
(D3_OP_HELLO renumber). Not provable-closed — the enumerable set is
pinned by `r_evid1` so it is now *observed*, not closed.

**Pin-strength census (r01a-host, 4,534 tests):** ~11,277 `assert!` +
~6,607 `assert_eq!`; the dominant methodology is needle-presence on
`flat()`-normalized source (~5,166 contains-asserts — whitespace-robust,
strength scales with needle semantic load) vs census/count asserts
(~909 `matches().count`-class ≈ 15%) vs set/order/structural checks
(minority but present: name-set diff, dense numbering, ordered
validators). The suite is overwhelmingly a source-text pin suite —
honest where needles pin load-bearing facts; F-EVID-1-7/1-10 name the
vacuous and over-slice classes.

**Suite count:** host suite **4,534 passed / 0 failed / 19 ignored** at
base bdfb8ecc (+12 r_evid1 pins → 4,546); conformance fuzz suite
**13 passed**; conformance LoC 8,051; tools LoC 56,369.

**ABI freeze status:** `check-abi-freeze.sh` **PASS** at bdfb8ecc
(frozen surface identical); gate CI-wired (abi-freeze.yml +
abi_gates host pins).

## D. Blockers and divergences

None. TCG legs were not run this lane (the commissioned surfaces are
host-side evidence machinery; the pins re-derive their censuses on the
tree). No fabricated gates were hidden: every finding above is stated
with its reproduction, and the two proven escapes ran the production
gate script end-to-end against a shadow tree (audited tree untouched).
