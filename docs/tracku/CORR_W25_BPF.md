# CORR-W25 BPF -- corrective leg

Lane `corr-w25-bpf` (corr/w25-bpf off
`origin/wave1/integration` @b8a917b97, the tip carrying the
review merge `7101da960` + integrator heal `f08df0d8d`)
closing the five findings of the hostile review
`rev-w25-bpf` (`docs/tracku/reviews/w25-bpf.md`, verdict
REVISE -- 0C/1M/0m/4nn). Zero edits to the review pin
file's `defect_*` assertions and zero edits to the review
doc's findings (append-only corrective addendum).

The dispatch brief path `/home/ubuntu/brief_corr_w25_bpf.txt`
was absent on this box (briefs live on the parent's VM); the
contract was reconstructed from the dispatch text + the
review doc's findings + the defect pins' FIXED assertions +
the sibling corr shape (`CORR_W25_PERF_EVENT.md`,
`corr-w25-epoll`), and is recorded here.

Scope: record surfaces + the single sanctioned
`vmm_smoke/src/linux_leg.rs` statics heal + the single
`init/src/loader.rs` clause heal. ZERO
kernel/src/shared/libveridian/pm/tools committed bytes;
the guest persona, the wire, and the committed carrier
evidence are untouched. The two green pins the F-1 heal
legitimately broke (`r_rev_w25_bpf.rs::census_machinery_intact`,
`r_w25_bpf.rs::machinery_intact_at_tip`) were re-aimed in
place to the static-AtomicU64 form, each tagged
`Re-aim (corr-w25-bpf)` -- needles re-aimed, never
weakened.

## Finding -> fix map

**F-W25BP-REV-1 (major) -- the featured wedge's primary
entrant is a thread-7 stack-floor userfault, and the lane's
census locals rode the faulting chain.** The committed r1
log (`carrier-release.host-smp1-m768.r1.log` :28939-41)
carries `[#PF-EMERG] cr2=0x00007ffffffdffe0
rip=0x406a97 rsp=0x00007ffffffdffe0 err=0x6` then
`[USERFAULT] ring-3 fault, no fault_handler -- parking
thread 7`: rip 0x406a97 symbolizes to
`SplitQueue::pop_avail`'s second probestack probe and
cr2 == rsp sits 0x20 under the 16-page stack's floor --
the same class and site the w25pe statics fix had just
repaired. The `w25 stall` + `IPC_TIMEOUT_LAPSED deadline=1
now=<frozen>` flood that follows is downstream of the
parked run strand starving the per-CPU sched clock; the
doc, sidecar, and TRACK-U all attributed the wedge solely
to the ambient dead-deadline class. The lane's own ~144B
of frame-resident `let mut w25bp_*` census locals rode
run()'s frame on that chain unexamined.
CLOSED: the eighteen counters are fn-scoped `static
W25BP_*` AtomicU64s (decl sites run() :14820ff; the
sixteen arm sites at THR-drain :21048+ and tail-flush
:28216+ now `fetch_add(1, Ordering::Relaxed)`; the `cnt`
ledger's ` bp=`/` cl=` parses feed `W25BP_BP`/`W25BP_CL`;
the done print reads `.load(Ordering::Relaxed)` x18 after
w25pe's census) -- the defect pin's own sanctioned
linux_leg heal; and the wedge attribution is corrected on
all three record surfaces (W25_BPF.md + the impl sidecar +
TRACK-U `| w25-bpf |` name the userfault entrant with the
dead-deadline flood as the downstream signature). The
payload-independence control (featured sibling-cpio froze
identically at 4713) and the marker_misses=0 featureless
evidence stand. Re-derived in
`corr_rev1_statics_port_and_userfault_attribution`.

**F-W25BP-REV-2 (nn) -- the sidecar's PERSONA section
fabricated map params.** `arr` claimed ARRAY "(32 entries,
key u32, value u64) -> fd=3; UPDATE key=7"; `hsh` claimed
"the HASH map (16 entries): UPDATE key=0x11". The committed
persona is `w25bp_map_create(W25BP_MAP_TYPE_ARRAY, 4, 8,
16)` then UPDATE/LOOKUP key=0, and
`w25bp_map_create(W25BP_MAP_TYPE_HASH, 4, 8, 2)` then
UPDATE key=0 v=0xaabbccddeeff0011.
CLOSED: the bullets record the committed parameters.
Re-derived in `corr_rev2_sidecar_map_params_honest`
(banned literals absent + honest params stand + persona
call sites verbatim).

**F-W25BP-REV-3 (nn) -- the sidecar's refusal taxonomy
misdescribed three legs.** `rfc` called the
attr-size->-E2BIG leg "MAP_CREATE with absurd
max_entries"; `rfm` called the fd -1 -> -EBADF leg "map op
on a prog fd"; `prf` called the bad-opcode/bad-jump legs
"wrong-license/bad-attr prog". The persona source shows
the truth: `w25bp_bpf(W25BP_MAP_CREATE, &aa, 99999)` (size
over PAGE_SIZE -> -E2BIG), `w25bp_lookup(-1, &k, &v)`
(-> -EBADF), `w25bp_badop()` + `w25bp_ja(5)` past the
3-insn end (-> -EINVAL x2).
CLOSED: the bullets name the real mechanisms.
Re-derived in `corr_rev3_sidecar_refusal_taxonomy_honest`.

**F-W25BP-REV-4 (nn) -- the TRACK-U `| w25-bpf |` row
claimed "15 `contains("w25bp <stage> ")` arms x2 sites"
in two cells.** The machinery carries 16 arms per site
(the impl pin's own comment says "the thirty-two w25bp
arms" across the two drain sites).
CLOSED: both cells record 16; the `| w25-bpf-rev |` row's
own quote of the banned literal was reworded (the claim
recorded as "a 15-arm ... census in two cells") so the
defect pin's tracker-wide scan sees zero occurrences.
Re-derived in `corr_rev4_tracku_arm_count_honest`
(zero banned occurrences + both cells at 16 + 16 arms at
each drain site re-counted on the healed leg).

**F-W25BP-REV-5 (nn) -- the loader heal clause's "second
LOAD 18 -> 17" was a phantom shrink.** The sha-identical
P1 rebuild (`4ae386ad..`) measures LOAD2 filesz 0x010758 =
17 pages; the graft HELD both LOADs and the phantom delta
inherited the w25pe clause's own off-by-one (186/203
recorded vs 185/202 true on the identical ELF).
CLOSED: the clause reads "both LOADs HELD (157 held, 17
held)" and carries the grafted `/* heal (corr-w25-bpf,
F-5) */` provenance block; armed `limit: 4091` untouched,
never duplicated. Re-derived in
`corr_rev5_loader_clause_honest`.

## The defect pins flip green

All five `defect_*_w25bp_rev*` asserts in
`kernel/tests/r01a-host/src/r_rev_w25_bpf.rs` now hold on
the lane head: the census counters are statics off the
faulting chain with every record surface naming the
userfault (F-1), the fabricated sidecar literals are gone
(F-2/F-3), TRACK-U records the true arm count (F-4), and
the loader clause records the graft honestly (F-5). See
`corr_defect_pins_verbatim` (pin names + FIXED asserts
verbatim + review addendum CLOSED == 5) and the paired
suite FAILED comm in the sidecar.

## Broken-pin re-aims (sanctioned)

The statics heal changes what two green pins asserted.
Both were re-aimed in place, tagged `Re-aim
(corr-w25-bpf)`:

- `r_rev_w25_bpf.rs::census_machinery_intact` -- the 18
  `"let mut w25bp_*"` decl needles now bind the
  `"static W25BP_*: AtomicU64"` form; the arm scan,
  ledger-parse, and done-print needles are untouched.
- `r_w25_bpf.rs::machinery_intact_at_tip` -- decl needles
  to the static form, the sixteen `"w25bp_* += 1"` counter
  needles to `"W25BP_*.fetch_add(1, Ordering::Relaxed)"`
  (still x2 each), and the ledger needles to
  `"W25BP_BP.fetch_add("`/`"W25BP_CL.fetch_add("`.

Zero `defect_*` asserts edited.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=<isolated>
  cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` --
  paired base-vs-head; verbatim tails + FAILED comm in
  `kernel/logs/corr-w25-bpf/` and the sidecar.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --edition 2021` on the authored .rs files;
  US-ASCII on every authored file.
