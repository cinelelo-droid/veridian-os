# CORR-W25 PKEYS -- corrective leg

Lane `corr-w25-pkeys` (corr/w25-pkeys off
`origin/wave1/integration` @481acf838 -- this review's
own merge commit, so the lane's merge-base IS the
reviewed tip and no fuse was needed) closing the six
findings of the hostile review `rev-w25-pkeys`
(`docs/tracku/reviews/w25-pkeys.md`, verdict REVISE --
1C/0M/2m/3nn). Zero edits to the review pin file's
`defect_*` assertions, zero edits to the impl pin, and
zero edits to the review doc's findings (append-only
corrective addendum).

Scope: record surfaces + the two sanctioned heal
surfaces -- `vmm_smoke/src/linux_leg.rs` census
machinery (the F-1 demand-side reclaim, per the
integrator's scope directive that freezes the armed
span) and `tools/linux-guest/src/w25-pkeys-init.c` +
`w25-pkeys-uart.h` (the F-3/F-4 wording fixes), plus
the `init/src/loader.rs` mega-line comment graft
(comment text only -- the `base:`/`limit:` literals
stay byte-identical). ZERO kernel/src/shared/
libveridian/pm committed bytes.

## Finding -> fix map

**F-W25PK-REV-1 (critical) -- the merged-tip union ELF
demands 209 slots vs the armed 208-slot band, and the
grafted clause recorded lane-tip numbers on a sha that
reproduces on no committed tree.** The review's
three-way FEATURED rebuild measured 190 PT_LOAD
(161+17+12) = demand 209 vs armed 3888..4096;
`claim_span::stage_demand_fits` refuses the vmm_smoke
domain spawn on the committed tree.
CLOSED demand-side. The integrator froze the span
(base 3888, limit 4096, INIT_ROOT_SLOTS -- re-arming
the radix-12 window is reserved to Lelo's radix call),
so the heal is honest reclaim strictly inside
linux_leg.rs census machinery: the `GpaMap`
committed-GPA census table re-aims 256 -> 240 recs.
The table is a fixed `[GpaRec; N]` array inside the
union ELF's merged LOAD3 (.data/.bss/.got); GpaRec is
4 x u64 = 32 bytes, so the re-aim frees exactly 512
bytes. Coverage is provably preserved: the committed
carrier log's own census line `w4 gmem recs=133
dropped=0` measures 133 live records on this image,
240 keeps ~80% headroom, and the `dropped` overflow
accounting is retained -- no census coverage dropped,
no functional change (the map was already a bounded
ring; only its bound moves). Merged LOAD3 shrank
0xb128 -> 0xaf28 (12 -> 11 pages), so the healed tree
re-measures **189 PT_LOAD (161+17+11) = demand 208 <=
208** -- the armed band parks fence-exact. Byte-exact
deterministic sha256
`7bc1571e1bb52aa7a57999baa4df119e055d4b17800bd8a160e5fbfa92436f02`
across two builds; receipt
`kernel/logs/corr-w25-pkeys/elf-remeasure.txt`
re-derives per-segment ceil page-span + 18 stack + 1
DDENV from the verbatim dispatch RUSTFLAGS.
The mega-line clause now records the merged-tip truth
verbatim (190 PT_LOAD 161+17+12, demand 209, sha256
`adca03b4..` -- the breach the review measured) plus a
`Re-aim (corr-w25-pkeys, fence-heal)` clause carrying
the healed sha/demand/delta; the three falsified
literals (`7b87fee3`, `held PT_LOAD at 188`,
`160+17+11)`) are purged file-wide. The impl row,
lane doc, and lane sidecar fence paragraphs record
the same truth. The frozen defect pin's
`base + 209 <= limit` assert encodes the re-arm
arithmetic the integrator explicitly reserved -- it
stays red as a born-contradictory frozen pin, and the
sanctioned heal is asserted live in
`corr_rev1_fence_demand_healed` (3888 + 208 = 4096).

**F-W25PK-REV-2 (minor) -- `.gitignore` carried
committed diff3 marker lines.** CLOSED integrator-side
at the review merge: zero `<<<<<<<`/`|||||||`/`=======`
marker lines at tip; both pkeys negation blocks intact
(`corr_rev2_gitignore_clean` re-derives).

**F-W25PK-REV-3 (minor) -- the ein `inh` expectation
was falsified by v6.6 `arch_dup_pkeys`.** The kernel
early-returns without OSPKE, so the child mm's
`pkey_allocation_map` stays zeroed -- the child's own
first valid alloc burns key0 and -EINVALs, not
-ENOSPC.
CLOSED: init.c's ein arm now expects
`cp[1] == -(long)W25PK_EINVAL`; the header table
(:93-97) and both code comments (:687-694, :727-730)
narrate the non-inheritance -- the map is NOT
inherited, the child's first alloc -EINVALs on its
own. No -ENOSPC expectation remains anywhere in the
persona.

**F-W25PK-REV-4 (nit) -- uart.h/init.c "buildroot"
provenance + "nrs exist in kallsyms" labels.** The
guest is the committed Alpine 6.6.14-0-virt bzImage,
whose !CONFIG_X86_INTEL_MEMORY_PROTECTION_KEYS
compiles the pkey SYSCALL_DEFINEs out entirely --
absence is structural (the eno family), not a
kallsyms-looking live kernel.
CLOSED: uart.h :44-52 now frames the -EINVAL family
as "a kernel that carries the syscalls but sees no
OSPKE -- NOT this guest" with the Alpine bzImage and
the !MPK config named; init.c :25-29 names the same
committed Alpine image with compiled-out
SYSCALL_DEFINEs (every 329/330/331 slot resolves to
sys_ni_syscall). Zero "buildroot"/"exist in its
kallsyms" strings remain on either surface.

**F-W25PK-REV-5 (nit) -- seven stage-narrative slips.**
CLOSED: the doc's stage table (W25_PKEYS.md :46-70)
and the impl TRACK-U row both re-narrate to the
init.c header-table truth: `afx` all-ones (-1) flags
refusal; `af1` alloc(0,0)+free round-trip; `mpa`
real-key alloc+mprotect; `mpu` unaligned-start edge
(buf+123); `mpv` pkey -1 passthrough;
`mpo`/`mpw`/`mpi` wrap -1 / wrap key7 / pkey 16;
`mpq` pkey -2. The falsified phrasings (0x10-flag
edge, unaligned addr/len, valid-pkey-on-bad-addr,
never-allocated pkey index, owner/write/read,
reserved pkey) are gone from both surfaces.

**F-W25PK-REV-6 (nit) -- "gpd's uncounted detector
pair" mislabel on four surfaces.** gpd's alloc+free
ARE counted inside the al/fr tallies; the off-ledger
pair is the `inh` child's two raw door calls at
init.c :708-709 (`w25pk_pkey_free(1)` +
`w25pk_pkey_alloc(0,0)` bypass the `w25pk_*` tallies)
-- exactly the strace 30/29/15 vs ledger 29/28/15
delta.
CLOSED on all four surfaces: W25_PKEYS.md :172-173,
the lane sidecar :89-93, host-probe.log :83-86, and
the impl TRACK-U row all attribute the pair to the
inh child's raw door calls.

## The defect pins

Six `defect_F_w25pk_rev{1..6}_*` asserts live in
`kernel/tests/r01a-host/src/r_rev_w25_pkeys.rs`. Five
hold green on this lane's head: F-2 integrator-healed
(green at both ends), F-3/F-4/F-5/F-6 this lane's own
heals (red at base, green at head). The F-1 pin's
falsified-literal asserts hold verbatim, but its
`base + 209 <= limit` arithmetic hard-codes the
re-arm the integrator explicitly reserved to Lelo's
radix call -- under the sanctioned demand-side heal
that assert stays red as a born-contradictory frozen
pin (the armed span is the constant; the demand moved
under it). The live healed arithmetic is pinned in
`corr_rev1_fence_demand_healed`, and the frozen pin's
classification is recorded in the sidecar +
elf-remeasure receipt.
`corr_defect_pins_verbatim` pins the six defect-pin
names, their FIXED asserts verbatim, the six finding
ids, and the addendum's CLOSED == 6.

## Discipline kept

- Zero edits to the review pin file, the impl pin
  file, and the review doc's findings -- the closure
  is the append-only `## Corrective addendum
  (corr-w25-pkeys)` section.
- Zero kernel/src/shared/libveridian/pm bytes;
  `init/src/loader.rs` delta is comment text only
  (the `base: 3888` / `limit: 4096` literals are
  byte-identical; the diff scope guard asserts every
  changed loader line is a `///` line or the
  mega-line `limit: 4096, //` whose code prefix is
  unchanged).
- The `vmm_smoke` delta is exactly linux_leg.rs and
  its payload is exactly the GpaMap 256->240 re-aim
  (removed lines all carry `256` or are comments;
  added lines carry `240` or are comments) -- scope-
  guarded in `corr_scope_declared_surfaces`.
- Frozen-literal rows of other lanes in TRACK-U stay
  untouched (the integrator-batched re-aim class);
  this lane's TRACKER delta is confined to the
  w25-pkeys impl row + the new corr END row.
- The union ELF heal is deterministic: two verbatim-
  RUSTFLAGS rebuilds hash byte-exact
  `7bc1571e..`; the receipt records the per-segment
  arithmetic.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=<isolated>
  cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib
  pkeys` -- impl 8 + rev 17 + corr 9; verbatim tails
  + paired comm in `kernel/logs/corr-w25-pkeys/` and
  the sidecar. Expected-red: the F-1 defect pin
  (born-contradictory under the frozen span).
- FEATURED union rebuild (verbatim RUSTFLAGS,
  `--features w22-virtio-console`) -- demand 208
  recorded in `elf-remeasure.txt`.
- `bash tools/check-abi-freeze.sh` -- see sidecar.
- Persona compile: `gcc -static -nostdlib` on
  w25-pkeys-init.c -- compiles clean.
- `rustfmt --edition 2021` on the authored .rs file;
  US-ASCII on every authored file + authored line.
