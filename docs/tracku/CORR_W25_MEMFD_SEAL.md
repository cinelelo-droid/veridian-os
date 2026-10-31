# CORR-W25 MEMFD-SEAL -- corrective leg

Lane `corr-w25-memfd-seal` (corr/w25-memfd-seal off
origin/wave1/integration tip `744e8ff14` -- the review's
own merge commit) closing the five findings of the hostile
review `rev-w25-memfd-seal`
(`docs/reviews/REVIEW-W25-MEMFD-SEAL.md`, verdict REVISE --
0c/0M/2m/3n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_memfd_seal.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum). The lane delta is record surfaces
plus the two persona files the review prescribed:
`tools/linux-guest/src/w25-memfd-init.c` (the F-1 emit
reorder + F-2 comment sites) and
`tools/linux-guest/src/w25-memfd-uart.h` (the F-2 header
comment).

No corrective carrier re-run is owed: the F-1 reorder runs
the `pid != 1` bound before the counted emit and derives
`ok=` from `ini_ok = pid == 1`, so the happy-path wire
bytes `w25md ini pid=1 ppid=0 ok=1` are byte-identical --
pid really was 1 and `ini_ok` derives to 1 on the honest
run. Every other mark is untouched. The committed carrier
(`kernel/logs/w25-memfd-seal/carrier-release.host-smp1-m768.log`,
sha256 `71d7bbf80fb8c98edc4ad477b03bb560af53ee99d2885edbfe6e8f54fbd4eefd`,
123,914 lines) stays the runtime evidence under the frozen
pins, and each fix's obligation is re-derived host-side by
`r_corr_w25_memfd_seal.rs`.

## Finding -> fix map

**F-W25MD-REV-1 (m) -- `w25md ini` emitted unconditionally
with a literal ` ok=1` BEFORE `if (pid != 1) park()`.** The
review prescribed the real fix: emit ini only after the
pid==1 check, ok derived not literal. CLOSED in
`tools/linux-guest/src/w25-memfd-init.c`: the
`if (pid != 1) park()` bound now runs FIRST inside the ini
block, `int ini_ok` is declared, `ini_ok = pid == 1`
derives the verdict, and the emit prints ` ok=` +
`w25_ln_u32(&ln, (unsigned long)ini_ok)`. The emit-after-
check claims surfaces (init.c emit-discipline comment,
lane doc, lane sidecar, impl pin header, TRACK-U row) are
TRUE of ini too and kept verbatim. The rev file's green
pin `emit_after_check_contract` pins the defect shape
(`ini_emit < ini_gate`) and goes stale-red on the real fix
-- an integrator-owned re-aim, classified below, never
edited. Re-derived in `corr_rev1_ini_emits_after_check`
(the check<emit order, the derived-ok emit shape, `park()`
retained, the claim needles verbatim, and the frozen
carrier's ini line re-anchored byte-for-byte).

**F-W25MD-REV-2 (m) -- seal scope misdescribed on six
surfaces as memfd-only.** The kernel's seals pointer
(`memfd_file_seals_ptr`) covers ANY shmem inode -- every
tmpfs regular file included -- plus hugetlbfs, and returns
NULL elsewhere; no `FMODE_MEMFD` flag exists. A '/'-
created tmpfs file is born seals=0 and a writable fd on it
ACCEPTS F_ADD_SEALS (rc=0), so the '/'-file bound is
unreachable because sealing SUCCEEDS there, not because it
refuses; run-1's `w25md fail reg rc=-1` was the
`!(f_mode & FMODE_WRITE)` door (a read-only fd, checked
first), not a self-sealing file. CLOSED on all six
surfaces: `w25-memfd-uart.h` (the fcntl-commands comment),
`w25-memfd-init.c` (the header reg entry + the reg-leg
comment), `docs/tracku/W25_MEMFD_SEAL.md` (the `w25md reg`
bullet), `kernel/logs/solo-integration/w25-memfd-seal.cmd.txt`
(the reg decode, the run-1 attribution parenthetical, and
DEVIATIONS-3), `kernel/tests/r01a-host/src/r_w25_memfd_seal.rs`
(the header's scope literal), and the `| w25-memfd-seal |`
TRACK-U row. Re-derived in `corr_rev2_seal_scope_corrected`
(the three banned literals absent on every surface,
hugetlbfs named, the ACCEPTS/F-MODE-WRITE mechanism
present, all re-anchors kept, the frozen log's `w25md reg
rc=-22` re-anchored).

**F-W25MD-REV-3 (n) -- sidecar recorded init at 11624
bytes; real is 11608.** The co-cited sha256
`ecdf2672..` disproved the figure. CLOSED: the sidecar's
pack-verification line records `11608 bytes` and keeps the
sha. Re-derived by gcc rebuild of the merge-base persona
(`-static -nostdlib -ffreestanding -fno-stack-protector
-fno-pie -no-pie -Os -Wall -Wextra`): 11608 B, sha256
`ecdf26727f439bd0d24f7152c1fa63330b3ab36701075163dc53ad01b6a9823a`
byte-identical -- the recorded sha was right, the byte
count was not. The post-fix persona rebuilds to the same
11608 B under sha `8357dc5a2cc599bb6a5bb325a1e9324f2cb759ea01e41c6fcc0b977892ad545e`
-- the recorded sha+size describe the PRE-corr persona, a
disclosed divergence class (see Discipline kept).
Re-derived in `corr_rev3_sidecar_init_size_corrected`.

**F-W25MD-REV-4 (n) -- "every foreign w25 census printed
all-zero fields" was over-broad.** `w25mf done:` (:123886
of the frozen log) prints -1 sentinel fills
(18446744073709551615, u64::MAX unsigned) and the
always-on w25rtc/w25fp/w25fm lines print platform counters
(hardware reads/config echoes). CLOSED: both census claims
in the lane sidecar are re-scoped to the persona-mark
census list (w25sp/w25sf/w25ef/w25km/w25se/w25sm/w25pt/
w25ac/w25tm all =0, :123899-:123907) with the exceptions
named; the frozen log is untouched. Re-derived in
`corr_rev4_foreign_census_scoped` (the over-broad literal
absent, the scoped wording + exceptions present, the
:123886 sentinel re-anchored on the frozen wire).

**F-W25MD-REV-5 (n) -- the unexercised seal surface was
named nowhere.** CLOSED in `docs/tracku/W25_MEMFD_SEAL.md`:
an "Unexercised surface (negative space, named not
claimed)" section enumerates MFD_HUGETLB (the other
sealable backing), the born-sealed negative bound itself
(the flags=0x3 deviation's own justification), F_SEAL_
FUTURE_WRITE (0x10), F_SEAL_EXEC (0x20), the writable-
map-then-seal -EBUSY bound, MAP_SHARED semantics, and
dup()/fork seal sharing -- named, not claimed. Re-derived
in `corr_rev5_unexercised_surface_named`.

## Defect-pin status (honest account)

Every finding's FIXED condition holds on this branch.
All five defect pins flip green by real fix:
`defect_m_w25md_rev1_ini_emits_before_check` (the pid==1
check now precedes the ini emit, `park()` retained),
`defect_m_w25md_rev2_seal_scope_misdescribed` (the six
surfaces carry none of the three banned literals and
hugetlb is named), `defect_n_w25md_rev3_sidecar_init_size_wrong`
(`11624` gone, `11608` + `ecdf2672` kept),
`defect_n_w25md_rev4_foreign_census_claim_overbroad` (the
over-broad literal gone, `foreign` + the :123886 log
re-anchor kept), and
`defect_n_w25md_rev5_unexercised_surface_unnamed` (the
section names every listed op).

Two red classes are classified, not chased: the rev file's
GREEN pin `emit_after_check_contract` pinned the defect
shape (`ini_emit < ini_gate`) and goes stale-red on the
real fix -- an integrator-owned re-aim; and the sibling
expected-red scope pins whose needles describe exact tool
deltas land red on their OWN stale scopes when real
production bytes change (the w25-tools delta class). Both
are enumerated in the sidecar's EXPECTED-RED. The frozen
review file was never touched.

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w25_memfd_seal.rs` and zero edits to the review
  doc's findings -- the corrective addendum is
  append-only (the pre-addendum text is byte-identical to
  the merge-base's, pinned in `corr_defect_pins_verbatim`).
- Zero `kernel/src`/`shared`/`libveridian`/`init`/
  `vmm_smoke` bytes; `tools` is exactly
  `tools/linux-guest/src/w25-memfd-init.c` +
  `tools/linux-guest/src/w25-memfd-uart.h` (the F-1/F-2
  sites). Every other touched path is a declared record
  surface: `docs/tracku/W25_MEMFD_SEAL.md`,
  `kernel/logs/solo-integration/w25-memfd-seal.cmd.txt`,
  `TRACK-U-NATIVE-USERLAND.md`,
  `kernel/tests/r01a-host/src/r_w25_memfd_seal.rs` (the
  impl pin header literal the review documented as wrong),
  `lib.rs`, the review doc's addendum, `.gitignore`, and
  this lane's own files.
- The linux-guest persona source changed, so the persona
  sha recorded in the lane sidecar (`ecdf2672..`) now
  describes the PRE-corr source -- a disclosed divergence
  class: the recorded sha + the corrected 11608 B figure
  stay verbatim as the frozen carrier's own provenance
  (the recorded run's bytes are what the carrier consumed),
  the post-fix persona rebuilds to the same 11608 B under
  sha `8357dc5a..`, and this paragraph + the corr sidecar
  disclose the divergence.
- No corrective carrier re-run owed -- happy-path wire
  bytes are byte-identical under the emit reorder and the
  derived ok (`ini_ok` derives to 1 on the honest run).
  The frozen carrier
  `71d7bbf80fb8c98edc4ad477b03bb560af53ee99d2885edbfe6e8f54fbd4eefd`
  remains the evidence; every carrier line cite in the
  lane sidecar is kept verbatim.
- Production-byte class disclosed: the tools delta carries
  real production bytes (the emit reorder), so sibling
  expected-red scope pins that needle exact tool deltas
  land red on their OWN stale scopes -- the
  integrator-owned class, enumerated in the sidecar's
  EXPECTED-RED, not chased.
- US-ASCII on every authored/corrected file.
- `.gitignore` +2 negations keep this lane's verbatim
  gate logs committable:
  `!kernel/logs/corr-w25-memfd-seal/**/*.{log,txt}`.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own
  pins green; the paired base-vs-head FAILED-name
  comparison is recorded verbatim in the sidecar (the
  five defect-pin flips plus the classified integrator-
  owned reds). Verbatim suite logs + sorted FAILED lists
  in `kernel/logs/corr-w25-memfd-seal/`.
- FEATURED union ELF re-measure: NOT owed -- the lane
  delta touches zero `vmm_smoke`/`init`/`kernel` bytes, so
  the union ELF is byte-identical to the live tip's
  (demand 159 = 142 PT_LOAD, band 3888..4047 stands).
- `bash tools/check-abi-freeze.sh` -- PASS.
- gcc persona rebuild under the pack script's real flags
  (`-static -nostdlib -ffreestanding -fno-stack-protector
  -fno-pie -no-pie -Os -Wall -Wextra`): the post-fix init
  compiles clean (warnings only on unused
  w25-proc-uart.h helpers, as at base) at 11608 B /
  `8357dc5a..`.
- `rustfmt --edition 2021` on the authored pin file;
  lib.rs is NOT rustfmt-normalized (the crate tree is
  not rustfmt-clean at tip; authored hunks follow file
  house style).
- US-ASCII verified on all authored + corrected files.
