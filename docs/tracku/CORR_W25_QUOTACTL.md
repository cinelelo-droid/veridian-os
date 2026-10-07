# CORR-W25 QUOTACTL -- corrective leg

Lane `corr-w25-quotactl` (corr/w25-quotactl off
`origin/wave1/integration` @a742a967d, the tip carrying
the review merge `64ffe46f6` + the integrator heal
`b42d9948b` + successor re-aims) closing the three
findings of the hostile review `rev-w25-quotactl`
(`docs/tracku/reviews/w25-quotactl.md`, verdict REVISE --
1C/1M/0m/1nit). Zero edits to the review pin file's
`defect_*` assertions and zero edits to the review doc's
findings (append-only corrective addendum).

The dispatch brief path
`/home/ubuntu/brief_corr_w25_quotactl.txt` was absent on
this box (briefs live on the parent's VM; the
corr-w25-bpf sibling recorded the same condition); the
contract was reconstructed from the dispatch text +
the review doc's findings + the defect pins' FIXED
assertions + the sibling corr shape
(`CORR_W25_BPF.md`), and is recorded here.

Scope: record surfaces + the single sanctioned
`tools/linux-guest/src/w25-quotactl-uart.h` struct
flatten -- one real tools production byte (the persona
wire-struct header). ZERO kernel/src/shared/libveridian/
pm/vmm_smoke/init committed bytes; `w25-quotactl-init.c`
needs no edit (the flat decl keeps `ndq.dqb_id` valid and
the pre-zero still spans the whole struct); the guest
persona logic, the wire, and the committed carrier
evidence are untouched.

## Finding -> fix map

**F-W25QC-REV-1 (critical) -- the armed `stage_span`
under-provisioned the merged-tip union and no legal
20-page arming fit the fence.** The review's three-way
FEATURED rebuild measured 188 PT_LOAD pages at the merged
tip: demand 209 (188 + 20 stack + 1 DDENV) vs the armed
band 3888..4094 (206 slots) AND vs the 208-slot ceiling
the `INIT_ROOT_SLOTS = 4096` fence allows at base 3888.
CLOSED integrator-side at the merge + successor re-aims:
`domain_stack_pages("vmm_smoke.elf")` arms 18 pages and
the armed `limit:` is 4096, so the live demand 207
(188 + 18 + 1) fits 3888..4096 inside the fence -- the
defect pin's own arithmetic (`base + (188 + stack + 1)
<= limit && limit <= 4096`) parses green on the committed
loader.rs. This lane authors zero loader bytes; the heal
is verified at tip in
`corr_rev1_stage_span_healed_at_tip`.

**F-W25QC-REV-2 (major) -- `w25qc_nextdqblk` nested
`w25qc_dqblk` so `dqb_id` landed at offset 72, four bytes
past the kernel's 72-byte `if_nextdqblk` write.** The gnx
stage's `v_gnx = (r == 0 && ndq.dqb_id == 0)` and its
`id=` print read pre-zeroed slack -- a vacuous check on a
never-written word.
CLOSED: the struct is now the flat uapi `if_nextdqblk`
shape -- the eight `unsigned long long` dqblk fields
then `unsigned int dqb_valid;` then `unsigned int
dqb_id;` -- so `dqb_valid` sits at offset 64 and `dqb_id`
at offset 68 inside the kernel's write. Re-derived
three ways in `corr_rev2_nextdqblk_flat_uapi_layout`:
the member run is diffed field-for-field against this
box's installed uapi header (`/usr/include/linux/
quota.h`'s `if_nextdqblk`), the layout arithmetic is
re-computed from the decl (8-aligned u64s then two u32s
= 72 bytes), and a compile-time gcc probe asserts the
real `offsetof`/`sizeof` against the real uapi struct
(72 / 64 / 68). The persona's gnx consumer compiles
unchanged and the pre-zero still spans the struct
(`sizeof ndq / 4` = 18 words = 72 bytes), so the next
carrier run's `id=` print observes the kernel's
returned id instead of slack.

**F-W25QC-REV-3 (nit) -- stale "16-page" provision prose
survived the sibling re-aims.** The review flagged
`r_corr_w22_blk_persist.rs`'s `16 * 4096` doc literal and
its "leg lost the 16-page budget" panic.
CLOSED integrator-side: the ext-cfgspace fence re-aim
(the same heal that armed 18 pages) removed both
strings from the frozen pin; the defect pin's two
`!pin.contains(...)` needles verify absent at tip in
`corr_rev3_stale_16page_prose_healed`, with the
`Re-aim (integrator, ext-cfgspace union)` provenance
confirmed surviving.

## The defect pins

All three `defect_F_w25qc_rev{1,2,3}_*` asserts in
`kernel/tests/r01a-host/src/r_rev_w25_quotactl.rs` hold
on the lane head: F-1 and F-3 are integrator-healed
(green at BOTH ends of the paired suite, so they never
enter the comm diff -- only lane-fixed pins show
base-only), F-2 is this lane's own heal (red at base,
green at head). `corr_defect_pins_verbatim` pins the
three defect-pin names, their FIXED asserts, the three
finding ids, and the addendum's CLOSED == 3.

## Discipline kept

- Zero edits to the review pin file and zero edits to
  the review doc's findings -- the closure is the
  append-only `## Corrective addendum
  (corr-w25-quotactl)` section.
- Zero kernel/src/shared/libveridian/pm/vmm_smoke/init
  bytes; the tools delta is exactly the uart.h struct
  flatten and its payload is confined to the
  `struct w25qc_nextdqblk` decl.
- No frozen-pin breakage: the impl pin's uart.h
  needles (`w25qc_dqblk`, `w25qc_nextdqblk`,
  `w25qc_dqinfo`, the Q_* family) all survive; the
  header stays US-ASCII.
- Wire + carrier evidence byte-identical; the
  committed log's historical `id=0` mark stands as
  recorded (the falsified verdict is corrected at
  source for the next run, not rewritten in the log).

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=<isolated>
  cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` --
  paired base-vs-head; verbatim tails + FAILED comm in
  `kernel/logs/corr-w25-quotactl/` and the sidecar.
- `bash tools/check-abi-freeze.sh` -- see sidecar.
- gcc layout probe (offsetof/sizeof vs installed uapi
  `if_nextdqblk`) -- 72 / 64 / 68 parity, pinned in
  `corr_rev2_nextdqblk_flat_uapi_layout`.
- Persona compile: `gcc -static -nostdlib
  -ffreestanding -fno-stack-protector -fno-pie -no-pie
  -Os -Wall -Wextra` on
  `tools/linux-guest/src/w25-quotactl-init.c` --
  compiles; the generated code reads `ndq.dqb_id` at
  offset 0x44 (68).
- `rustfmt --edition 2021` on the authored .rs files;
  US-ASCII on every authored file.
