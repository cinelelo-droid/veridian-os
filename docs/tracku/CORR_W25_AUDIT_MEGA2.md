# CORR-W25-AUDIT-MEGA2 -- corrective leg for w25-audit-mega2

Lane `corr-w25-audit-mega2`, branch `corr/w25-audit-mega2`,
PR base `wave1/integration`. Forked from `origin/wave1-integration`
tip `a31977f0344d0eab0a687b5c53754b4ee9815fcc` (BASE; the dash chain
and the slash ref resolve to the same tip at this base).

Audit doc: `docs/tracku/AUDIT_MEGA2.md` (merged PR #716), pinned
base `1f5e79d42`. Verdict totals: 0 CONFIRMED / 1 SUSPECT /
1,402 BOOT-ONLY / 4,930 INVARIANT / 1,893 OK / 2,253 TEST-SCOPE;
findings F-MG2-1..5. This lane closes the two OPEN P3 doc-gap
findings, F-MG2-2 and F-MG2-3.

Corr pin module:
`kernel/tests/r01a-host/src/r_corr_w25_audit_mega2.rs` (8 tests).
Sidecar:
`kernel/logs/solo-integration/corr-w25-audit-mega2.cmd.txt`;
gate logs `kernel/logs/corr-w25-audit-mega2/`.

## F-MG2-2 (P3) -- 147 `unsafe` blocks without SAFETY comments

The audit classified all 147 sites INVARIANT-PROTECTED and verified
each one sound (the object-pointer-reborrow pattern dominates);
the gap was documentation only. The doc's per-file classification
table did not enumerate the 147 sites as a machine-readable list,
so the set was re-derived by reverse-engineering the audit's own
classifier: for each line containing `unsafe {`, walk up past blank
lines to the first nonblank line; the block counts as undocumented
when that line is not a `//` comment, or the contiguous `//` comment
block above carries no `SAFETY` needle. That classifier reproduces
the doc's 147 exactly, including the per-file distribution
(vm.rs 50, vmxrun.rs 29, cap/space.rs 24, vm/guest_apic_runtime.rs
15, syscall/mod.rs 12, smp.rs 5, svm.rs 3, arch/x86_64/syscall.rs 3,
vmx.rs 2, iommu/amd_vi.rs 1, main.rs 1, serial.rs 2).

Heal: a terse `// SAFETY:` comment now sits inside the contiguous
comment block (or as the line) immediately above every one of the
147 sites, and each comment states the true invariant for that
site -- which pinned live object the raw pointer names (`vcpu`,
`vm`, `gmem`, the CAP_SPACE-pinned object), which latch is held
while the reborrow lives, which callee contract applies
(VMX-operation + current VMCS for `vmread_field`/`vmwrite_field`
sites with the encoded field number literal), or which boot/
single-writer protocol applies (PRE_IF cells, AP bootstrap
payload). Four sites carried the SAFETY comment inside the block;
those comments were hoisted above the `unsafe {` line so the
classifier (and the next reader) sees them. One site was not
documented but deleted instead: `arch/x86_64/svm.rs`'s
`reset_init_delivery` wrapped two calls to `write_u64`/`read_u64`,
which are safe functions (they bounds-check through `field_ptr`);
the `unsafe {}` wrapper was dead and is removed rather than
annotated with a false invariant. Net `unsafe {` census:
658 -> 657 (disclosed as a verbatim-admit-drift re-aim on the
frozen `r_audit_mega2` recount pin and on the R0_14 census rows).

## F-MG2-3 (P3) -- `alloc_slot().expect` panic-on-exhaustion in raw `create_*_thread`

`create_user_thread` and `create_kernel_thread` both ended in
`alloc_slot().expect("[SCHED] No free thread slots!")` -- a panic on
thread-table exhaustion (the `4..MAX_THREADS` scan,
MAX_THREADS=256). All three raw call sites are boot paths
(`loader::spawn_init_threads`, `component::consumer::spawn_component`
via `consume_collection_and_spawn` from `main.rs`'s boot sequence,
`cap::space::spawn_reclaim_thread` before `sched::scheduler::start`);
the door path already routes through the managed
`create_managed_user_thread` fallible variant.

Heal (dispatch's preferred conversion; blast radius is three
callers): both functions now return `Option<usize>` and propagate
exhaustion as `None` via `alloc_slot()?`. Callers:

- `component/consumer.rs::spawn_component` maps `None` onto the
  spawn-pipeline's existing unwind idiom
  (`unwind_spawn(..); Err(ManifestError::InternalInvariant)`) --
  the panic footgun is gone from that path entirely.
- `loader/mod.rs::spawn_init_threads` and
  `cap/space.rs::spawn_reclaim_thread` keep `.expect(..)` arms that
  now name the bound explicitly
  (`MAX_THREADS=256` thread-table exhaustion at boot) -- honest
  boot-context precondition asserts on paths where exhaustion is a
  boot-time invariant violation.
- `create_user_thread`'s doc comment names the bound and points
  door-side authors at the managed variant.

Frozen-pin audit before authoring: `r_sched_audit1` (the
`alloc_slot` `4..` start literal), `r_tcb_audit1`/`r_comp_audit1`
(the `crate::sched::scheduler::create_user_thread(` call literals),
`r_wave4_r2_rev1`/`r_wave4_r2_corr`/`r_u4` (the
`fn create_user_thread`/`pub fn create_user_thread(` decl literals
plus the `Tcb::new`-before-`.set_cspace(` window),
`r_w1_reclaim_thread`/`r_w16_harness_m2` (`pub fn
create_kernel_thread(` + `create_kernel_thread("reclaim", 128`
literals) -- no frozen pin needles the return type or the removed
`.expect` text. `.expect(` census net-zero at 216 (two removed in
scheduler.rs, two added at the loader/reclaim call sites).

## Corrective addendum marker

`docs/tracku/AUDIT_MEGA2.md` carries a `## Corrective addendum
(corr-w25-audit-mega2)` tail section with one `| CLOSED |` row per
healed finding; the original finding rows stand verbatim
(append-only).

## Census re-derivation (verbatim-admit-drift)

kernel/src bytes changed, so the R0_14 TCB-statement census cells
this lane touches were re-derived as fused-tip recounts at the lane
head, each carrying a `Re-aim (corr-w25-audit-mega2)` comment naming
old -> new: `arch/` 18,363 -> 20,164 / unsafe{ 336 -> 320 / asm 89
-> 91; `syscall/` 11,556 -> 11,860; `iommu/` 8,979 -> 9,227 /
unsafe{ 47 -> 44; `sched/` 8,248 -> 8,466 / unsafe{ 20 -> 19;
`loader/` 920 -> 931; `cap/` 18,593 -> 19,120 / unsafe{ 16 -> 27;
`component/` 18,041 -> 18,050; top-level 6,367 -> 7,709 / files 7 ->
8 / unsafe{ 74 -> 86 / asm 15 -> 16; **total** 166,862 -> 167,131 /
unsafe{ 658 -> 657 / asm 144 / files 250. The SVM/VMX/SMP sub-rows
were re-derived on the same recount (vmx.rs 2,996 / vmxrun.rs 1,562
/ unsafe{ 150 / asm 20; svm.rs 1,932 / unsafe{ 35; smp.rs 2,559 /
cluster 55). The deltas bundle pending unre-aimed legs landed since
each cell's last fused recount -- the comments say so, matching the
established fused-tip convention.

Gates: `cd /tmp && RUST_MIN_STACK=16777216
R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=<isolated> cargo test
--manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib
r_corr_w25_audit_mega2` + `bash tools/check-abi-freeze.sh` +
`rustfmt --edition 2021` own files + US-ASCII authored surfaces.
Verbatim tails in the sidecar.
