# CORR w25-map-shadow-stack (corrective leg)

Corrective leg of `feat/w25-map-shadow-stack` closing the four
findings of the hostile review `rev-w25-map-shadow-stack`
(verdict REVISE -- 1C/1M/1m/1nn; report
`docs/tracku/reviews/w25-map-shadow-stack.md`; review merged
`27221cdce` onto `wave1/integration`). This lane branched off the
`origin/wave1/integration` tip `639cc995c` (the corr-w25-cachestat
re-aim on the rev-w25-fchmodat2 union) -- the review was already
integrated, so no fuse: the defect pins land on this lane's head
verbatim and flip green.

## Per-finding closure

### F-W25HS-REV-1 (critical) -- merge-dropped closing braces

CLOSED integrator-side, verified not re-edited. The
chronological-union merge `cefc5ce29` ("merge feat/w25-fchmodat2
into wave1/integration (chronological union; healed dedup damage
in linux_leg grafts cs/hs)", integrated at `dbf9a2e00`) restored
the four closes verbatim:

- `W25CS_CTRS[41].fetch_add(...)` tail carries
  `}\n        }\n    }` (cnt-if + if-let + fn),
- `W25HS_CTRS[23].fetch_add(...)` tail carries the same three
  closes,

and integrator commit `d1c2f67ca` re-scoped the defect pin's
born-broken needle to exactly those three closes (the original
needle also asserted `}\n    // W19` adjacency that the
chronological fchmodat2 graft legitimately sits between). Live
verification on this lane's head: both tails sit verbatim in
`vmm_smoke/src/linux_leg.rs`, the w25hs_arm..fchmodat2-graft
region is brace-balanced, both uart drain sites call
`w25hs_arm(uart.line(...)`, and `cargo check -p vmm_smoke
--target x86_64-unknown-none` finishes clean -- receipt
`kernel/logs/corr-w25-map-shadow-stack/cargo-check-vmm_smoke.txt`.
The defect pin was already green at this lane's base (the
integrator heal class -- verified, never edited).

### F-W25HS-REV-2 (major) -- falsified merged-tip re-measure record

CLOSED. The w25hs clause inside `init/src/loader.rs`'s stage_span
mega-line comment chain was rewritten in place (the armed
`limit:` field untouched, singular): it now records the true
merged-tip numbers from the review's own four-way re-derivation
(`kernel/logs/rev-w25-map-shadow-stack/elf-remeasure.log`):

- BASELINE = `af1ce624a^1` (`b88e66b1c`, the integration side the
  graft landed on): 191 PT_LOAD pages (162+18+11), demand 210,
  sha256 `1ed43acae26629301e65b779af61e5b978400a71ae330fdd768465a0a1c0598f`;
- GRAFTED = the `af1ce624a` union healed-remeasured: 192 PT_LOAD
  pages (162+18+12), demand 211, LOAD3 `0xafe0 -> 0xb0f0`,
  sha256 `892f947ec284a142d124678e04822680deded104a6683da80f174a222dc1bae8`;
- PT_LOAD DELTA +1; band 3840..4096 = 256 slots covers demand
  211 with headroom 4051..4096 (45 slots);
- the provenance sentence discloses that the earlier-recorded
  baseline sha `9391fc60..` was the merge-base `460aa7232` ELF
  and the grafted sha `78c8243b..` / LOAD3 `0xafb0 -> 0xb0c0`
  was the lane-tip `9a38f3f1b` ELF -- the merge did not compile
  as committed (F-1) so no merged-tree measure existed.

### F-W25HS-REV-3 (minor) -- pack header narrates the wrong persona

CLOSED. `tools/linux-guest/pack-w25-map-shadow-stack-initramfs.sh`'s
header comment now describes the w25hs persona verbatim: the nr
453 door's raw-syscall refusal ladder (bad flags / size 0 ->
-EINVAL, sub-word SET_TOKEN -> -ENOSPC, misaligned -> -EINVAL,
oversize -> -ENOMEM, addr<4G -> -ERANGE, unaligned or occupied
hints -> -EINVAL/-EEXIST), the token arithmetic ((base+size)|1
parked at base+size-8, flags=0 tail zeroed), the store-policy
legs (plain store SIGSEGVs; mprotect PROT_WRITE grants rc=0 yet
the store still faults), the munmap teardown, and the
forked-child token read. Zero restart-persona literals remain
(`nr 219`, `restart_block`, `restart-syscall`, `SA_RESTART`,
`ERESTARTNOHAND`, `nanosleep`, `-EINTR` all absent). The script
body is byte-identical -- it always built the right source.

### F-W25HS-REV-4 (nn) -- unm lacks the sk=eno sentinel

CLOSED. `tools/linux-guest/src/w25-map-shadow-stack-init.c`'s unm
block now carries the sibling sentinel branch (mirroring
wrf/mpw/frk): under the eno family the mark emits ` sk=eno` +
`w25hs_tail(l, 1)` and NO rc field; off eno it keeps the verbatim
` rc=` + `w25hs_i64(l, rc)` + `w25hs_tail(l, rc == 0)`. The
munmap leg (`w25hs_um(w25hs_m0, 4096)` under `!w25hs_eno`) is
untouched. Persona compile receipt (pack script's verbatim gcc
flags): `kernel/logs/corr-w25-map-shadow-stack/persona-gcc.txt`
(rc=0, seven pre-existing unused-function warnings identical to
the base build).

## Discipline kept

- Zero edits to the review pin file's defect assertions --
  `r_rev_w25_map_shadow_stack.rs` is byte-identical to the base.
- Zero edits to the review doc's findings -- the closure is an
  append-only `## Corrective addendum (corr-w25-map-shadow-stack)`
  at END with a `| id | status | closure |` CLOSED table + the
  defect-pin name list.
- Zero edits to the review sidecar + review evidence dir.
- Zero `kernel/src`/`shared`/`libveridian`/`pm`/`vmm_smoke`
  bytes. The init/src delta is exactly `loader.rs` (the
  mega-line's w25hs clause); the tools delta is exactly the two
  w25hs files (header comment + unm block).
- US-ASCII on every authored file and every authored line.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=<isolated> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- paired suite,
  base = detached worktree at `639cc995c`, head = lane tip;
  verbatim tails + comm attribution in
  `kernel/logs/corr-w25-map-shadow-stack/` and the sidecar.
- `bash tools/check-abi-freeze.sh` -- tail in
  `kernel/logs/corr-w25-map-shadow-stack/abi-freeze.log`.
- `cargo check -p vmm_smoke --target x86_64-unknown-none` --
  clean (F-1 receipt).
- gcc persona compile with the pack script's verbatim flags --
  rc=0 (F-3/F-4 receipt).
- `rustfmt --edition 2021 --check
  kernel/tests/r01a-host/src/r_corr_w25_map_shadow_stack.rs` --
  clean (own file only; no cargo fmt).
- US-ASCII verified on all authored surfaces.
