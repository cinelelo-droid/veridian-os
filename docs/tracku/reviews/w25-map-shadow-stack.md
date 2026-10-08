# REVIEW w25-map-shadow-stack (hostile review lane)

Scope: the merged `w25-map-shadow-stack` chain (userland lane -- the
first `map_shadow_stack(2)` e2e leg: nr 453, the x86 CET user
shadow-stack map door added in kernel 6.6; census `w25hs` after the
`w25ss` dispatch tag collided with w25-sysvshm's live census).
Merge point: `af1ce624a` on `wave1/integration` (P1 `b88e66b1c`
integration side -- the corr-w25-restart-syscall integrator heal;
P2 `9a38f3f1b` lane tip; merge-base `460aa7232`). Review tree:
`af1ce624a` itself. Review-only: no `vmm_smoke`, `kernel/src`,
`init/src`, `tools`, or impl-pin/doc edits were made by this lane.

VERDICT: **REVISE -- 1C/1M/1m/1nn**

One critical (the merge resolution dropped four closing braces at
the w25cs_arm -> w25hs_arm graft boundary and `vmm_smoke` does not
compile at the merged tip), one major (the stage_span clause's
"re-measured on this merged tree" record is falsified -- both
recorded shas are other trees' ELFs byte-exact; the count narrative
is accidentally correct and the armed band still covers, hence M
not C), one minor (the pack script's header comment narrates the
restart-syscall persona), one nit (`unm` lacks the `sk=eno`
sentinel its siblings carry). Every other load-bearing claim
re-derived clean: the 20 `w25hs` marks are verbatim at their own
line numbers with `dck` recording the eno arm, the host taxonomy
is byte-for-byte reproducible from this review's own probe, the
census machinery is honest, the persona and pack rerun are
byte-exact, the merge scope is the declared file set with zero
production bytes, and both disclosures are honest.

## Verified (re-derived, not trusted)

1. **Merge identity.** `af1ce624a` parents `b88e66b1c` (integration)
   + `9a38f3f1b` (lane tip); `git merge-base` = `460aa7232`. The
   lane's own pin file `r_w25_map_shadow_stack.rs` is 8/8 green at
   the merged tip (`--lib w25_map_shadow_stack`).
2. **Carrier identity.** `kernel/logs/w25-map-shadow-stack/
   carrier-release.host-smp1-m768.log`: 98,273 lines, sha256
   `bffb64e76bd2bf1833aee7cc1c89d57612330085a536213794b9103e78855305`
   == its `.cmd.txt` `iter1_log_sha256`; teardown :98273
   `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT`;
   `iter1_terminal_marker=observed`, `marker_misses=0`,
   `exit_status=0`. Zero `w25hs fail` / `ok=0` marks on the wire.
3. **All twenty stage marks, byte-exact at their own line numbers,
   in wire order**: :32903 `ini` -> :33960 `dck` (rc=-38 eno=1 --
   the eno-family arm recorded verbatim) -> :35128 `flg` -> :36164
   `sz0` -> :37090 `sz7` -> :38015 `na8` -> :38941 `alm` -> :39867
   `nt0` -> :40792 `tok` (sk=eno) -> :41718 `hg1` -> :42644 `ar4`
   -> :43569 `ag4` -> :44495 `ahu` -> :45421 `cl4` -> :46346 `wrf`
   (sk=eno) -> :47272 `mpw` (sk=eno) -> :48153 `unm` -> :49079 `frk`
   (sk=eno) -> :50313 `cnt` ss=15 mp=0 mm=0 ch=0 -> :52758 `all`
   -> :98265 `[vmm_smoke] w25hs done:` census (all=1, ledger
   ss=15 mp=0 mm=0 ch=0) strictly after `w25rs done:` :98264.
   Every mark a singleton.
4. **Host taxonomy independently re-probed** (this lane's own C
   probe, `kernel/logs/rev-w25-map-shadow-stack/rev-probe.c` +
   `rev-probe.out`, scratch dir `/tmp/rev-probe453`, raw
   `syscall(453)` with per-call errno capture -- never the lane's
   probe): flags&~0x1 -> -EINVAL (0x2/-1/0xff all -22); flags=0
   sz=0 -> -EINVAL; SET_TOKEN sz 0..7 -> -ENOSPC, sz=8 ok, sz=9 /
   sz=4097 -> -EINVAL (alignment), sz=4104 ok; size=1<<40 ->
   -ENOMEM; addr<4G -> -ERANGE (-34), addr=4G honored verbatim
   (0x100000000); unaligned hint -> -EINVAL; occupied hint ->
   -EEXIST (-17); token = (base+size)|1 at base+size-8 (sz=4104
   parks it mid-map at +4096, word@+8184 = 0); flags=0 leaves the
   tail zeroed; plain store SIGSEGV (st=139); mprotect(PROT_WRITE)
   rc=0 yet the store still SIGSEGVs; forked child reads the
   identical token; munmap rc=0; ARCH_SHSTK_ENABLE -EINVAL. Every
   recorded verdict in `kernel/logs/w25-map-shadow-stack/
   host-probe.log` reproduced.
5. **Strace ledger door-for-door.** `dry-run.strace` carries
   exactly 15 `syscall_0x1c5` hits matching the claimed arg/rc
   taxonomy (dck 0x1->map, flg x3 EINVAL, sz0 t=ENOSPC n=EINVAL,
   sz7 ENOSPC, na8 EINVAL, alm map, nt0 map, hg1 ENOMEM, ar4
   ERANGE, ag4 0x100000000, ahu EINVAL, cl4 EEXIST) + 1 mprotect
   + 1 munmap + 3 cloned children (2xSIGSEGV + 1 clean exit) --
   `ss=15` matches the guest `cnt` ledger's own door count.
6. **Census machinery honest.** `vmm_smoke/src/linux_leg.rs`
   (merged text): `static W25HS_CTRS: [AtomicU64; 24]` :15313 +
   `W25HS_STAGES_B: [u8; 79]` `#[unsafe(link_section = ".data")]`
   :15315 (79 = 20 x 3-char stages + 19 separators; the .data
   placement is narrated in the graft comment) + `w25hs_arm`
   bare-called at BOTH uart sites (:21803 per-line drain after
   `w25cs_arm`, :29205 tail-flush pending mirror) + `w25qc_dec_field`
   reuse for the ss/mp/mm/ch ledger + `w25hs done:` print :33452
   strictly after `w25rs done:` :33415 and `w25cs done:` :33430
   in merged source order (chronological lane append). The
   `w25ss`->`w25hs` tag-collision disclosure is verbatim in the
   graft comment, doc, sidecar, and TRACK-U row.
7. **Guest persona honesty.** `tools/linux-guest/src/
   w25-map-shadow-stack-init.c`: every counted mark emits only
   after its own verdict (`w25hs_head`/`w25hs_tail` + `park()` on
   !ok); the `dck` door-check arms `w25hs_eno` and every later
   stage's expected verdict binds `rc == w25hs_eno` (or takes the
   `sk=eno` sentinel); `cnt` tallies only persona-issued doors.
   Persona + pack rerun byte-exact this review: init sha256
   `37daeb9e81ca469a17e3afa9d691241334cd92886fbd4e46a2aed53006a8d742`,
   cpio sha256
   `d616b6755a5b943f66c71bf60815cbdb6e3314b273b03b7245b8abc355d71f4c`
   (`kernel/logs/rev-w25-map-shadow-stack/pack-rerun.txt`).
8. **Merge scope**: `git diff --name-only af1ce624a^1 af1ce624a`
   carries zero `kernel/src`/`shared`/`libveridian`/`pm` bytes;
   the linux_leg.rs hunks are the census graft + the two arm call
   sites + the done print (plus the dropped braces, F-1).
9. **Bookkeeping**: TRACK-U `| w25-map-shadow-stack |` END row;
   lib.rs sorted MODS insert (`r_w25_map_shadow_stack` after
   `r_w25_madvise`) + sorted ROWS (`| w25-map-shadow-stack |`)
   + END decl appended after `r_corr_w25_restart_syscall` (the
   ordering claim is true); `.gitignore` +2 negations; sidecar
   carries all five disclosures; `docs/tracku/
   W25_MAP_SHADOW_STACK.md` present. Paired-suite record honest:
   BASE 12346p/1018f vs HEAD 12346p/1026f, +8 head-only reds all
   foreign `review_bookkeeping` pins tripped by the lane's
   uncommitted production byte (expected-red, disclosed).

## Findings

### F-W25HS-REV-1 (critical): the merge resolution dropped four closing braces; vmm_smoke does not compile at the merged tip

`af1ce624a`'s `vmm_smoke/src/linux_leg.rs` graft boundary
(committed bytes):

    W25CS_CTRS[41].fetch_add(w25qc_dec_field(line, " ch=") as u8, Ordering::Relaxed);
        }
    }
    // W25 (map-shadow-stack): ... graft comment, W25HS_CTRS /
    // W25HS_STAGES_B decls ...
    fn w25hs_arm(line: &str) {
        if let Some(p) = line.find("w25hs ") {
            ...
                W25HS_CTRS[23].fetch_add(w25qc_dec_field(line, " ch="), Ordering::Relaxed);
    // W19 (reset-trampoline): ...   <-- the very next line

`cargo check -p vmm_smoke --target x86_64-unknown-none` on the
merged tip verbatim (`kernel/logs/rev-w25-map-shadow-stack/
merge-compile-error.txt`):

    error: this file contains an unclosed delimiter
         --> vmm_smoke/src/linux_leg.rs:34208:3    (4 unclosed delimiters)

Four braces were dropped at the union boundary: P1's `w25cs_arm`
tail carries `}\n}\n}` after `W25CS_CTRS[41]` (the `cnt` if, the
`if let`, the fn) -- the merge kept two; the lane's `w25hs_arm`
tail at `9a38f3f1b` carries the same triple close after
`W25HS_CTRS[23]` -- the merge kept none. Unclosed at the W19
comment: w25cs_arm's `cnt` if + w25hs_arm's `cnt` if + its
`if let Some(p)` + `fn w25hs_arm` itself. Consequence: every
vmm_smoke consumer -- the carrier recipe, the stage_span demand
enforcement, later union re-measures -- is dead at the tip, and
the clause's own "re-measured on this merged tree" is impossible
as committed (see F-2). FIXED: restore the four braces verbatim
(`            }` on the cs side; `            }\n        }\n    }`
on the hs side) -- this review's minimal-heal scratch tree builds
clean and yields the true merged-tip ELF.

Independent corroboration (not this lane's evidence): the
paired r01a suite run at this tree flipped three FOREIGN pins
red on the same root cause -- `r_corr_w25_chroot_pivot::
corr_rev5_w25fn_braces_held` ("linux_leg.rs brace delta not
the healthy 1", left 5), `r_corr_w25_posix_timer::
corr_rev6_merge_heal_integrity_verified` ("linux_leg.rs brace
delta 4637-4632 looks folded again"), and `r_rev_w25_posix_
timer::healed_union_complete` (same delta). Four stray opens
= four dropped closes, matching this finding's count exactly
(kernel/logs/rev-w25-map-shadow-stack/suite-comm.txt).

### F-W25HS-REV-2 (major): the stage_span clause's "merged-tip" shas are the merge-base's and the lane-tip's ELFs

The lane's clause (init/src/loader.rs:2837 tail) records:

> "Re-aim (w25-map-shadow-stack, FEATURED re-measure): ... the third
> LOAD one page (0xafb0 -> 0xb0c0, 11 -> 12) -- FEATURED union ELF
> re-measured on this merged tree (agent.ld-linked, ...): BASELINE
> 191 PT_LOAD pages (162+18+11) demand 210 sha256 9391fc60...;
> GRAFTED 192 PT_LOAD pages (162+18+12) demand 211 sha256
> 78c8243b... -- PT_LOAD DELTA +1, band 3840..4096 = 256 slots
> demand 211 inside fence headroom 4051..4096 (45 slots)"

This review rebuilt all four trees with the recorded recipe
(`kernel/logs/rev-w25-map-shadow-stack/elf-remeasure.log`):

- `460aa7232` (merge-base) -> sha `9391fc60..` byte-exact. The
  recorded "BASELINE (ungrafted tip)" sha is the merge-base ELF,
  NOT the merge's first parent: `b88e66b1c` (the post-w25cs
  integration side the graft actually landed on) builds to sha
  `1ed43aca..` -- same 191 pages/demand 210, different bytes.
- `9a38f3f1b` (lane tip) -> sha `78c8243b..`, LOAD3 `0xb0c0`
  byte-exact. The recorded "GRAFTED ... re-measured on this merged
  tree" sha + filesz are the LANE tree's measure, not this merged
  tree's: healed-union re-measure (F-1's 4 braces restored) gives
  sha `892f947e..`, LOAD2 `0x110d0`, LOAD3 `0xafe0 -> 0xb0f0`.
- The count narrative is accidentally correct at the true
  boundary (191 -> 192 PT_LOAD, demand 210 -> 211, delta +1) and
  the armed band 3840..4096 still covers demand 211 with 45 slots
  of headroom -- safe direction, M not C (the rev-pidfd F-M-1
  class: falsified re-measure, no denial).

FIXED: the clause records the true merged-tip numbers (192
PT_LOAD 162+18+12 = demand 211, LOAD3 `0xafe0 -> 0xb0f0`, sha256
`892f947ec284a142d124678e04822680deded104a6683da80f174a222dc1bae8`)
with honest provenance (the w25cs + w25hs union moved LOAD3
`+0x110` past the pre-hs P1 cell `0xafe0`; the recorded baseline/
grafted shas were the merge-base's and lane-tip's).

### F-W25HS-REV-3 (minor): the pack script's header comment narrates the wrong persona

`tools/linux-guest/pack-w25-map-shadow-stack-initramfs.sh` header:
"the lane ships a tiny static init that runs the nr 219 door: the
raw-call refusal family (-EINTR no-block, idempotent, register-junk
insensitive), the staged restart-block legs ... the measured object
is the task's restart_block" -- that is the corr-w25-restart-syscall
persona verbatim, not map_shadow_stack(453). The script builds the
right source and the pack is byte-exact; only the comment lies.
FIXED: the header describes the w25hs persona (nr 453 refusal
ladder / token / store-policy stages).

### F-W25HS-REV-4 (nn): `unm` lacks the `sk=eno` sentinel its siblings carry

`w25-map-shadow-stack-init.c`: under the eno family `wrf`/`mpw`/
`frk` print `sk=eno`; `unm` has no such branch -- `rc` stays the
`0` initializer and the wire reads `unm rc=0 ok=1`, which a reader
cannot distinguish from a real munmap success on a kernel where
the map never existed. Honest verdict (ok=1 bound to `w25hs_eno`),
misleading field. FIXED: `unm` takes the same `sk=eno` sentinel.

## FIXED-state summary for the corr lane

- F-1: linux_leg.rs braces restored (build clean at tip).
- F-2: loader clause records sha `892f947e..`, LOAD3
  `0xafe0 -> 0xb0f0`, honest provenance.
- F-3: pack script header narrates the w25hs persona.
- F-4: `unm` prints `sk=eno` under the eno family.

## Corrective addendum (corr-w25-map-shadow-stack)

The corrective lane `corr/w25-map-shadow-stack` (branched off the
`origin/wave1/integration` tip `639cc995c`) closed every finding;
the defect pins asserting the FIXED states flip green at the corr
head.

| id | status | closure |
| --- | --- | --- |
| F-W25HS-REV-1 | CLOSED | Healed integrator-side: the `feat/w25-fchmodat2` union merge `cefc5ce29` (integrated `dbf9a2e00`) restored the four closing braces verbatim at the w25cs_arm -> w25hs_arm graft boundary, and integrator `d1c2f67ca` re-scoped this pin's born-broken needle to the three closes. Verified live on the corr head: both tails sit verbatim in `vmm_smoke/src/linux_leg.rs`, the w25hs_arm region is brace-balanced, and `cargo check -p vmm_smoke --target x86_64-unknown-none` finishes clean (receipt `kernel/logs/corr-w25-map-shadow-stack/cargo-check-vmm_smoke.txt`). |
| F-W25HS-REV-2 | CLOSED | The w25hs clause inside `init/src/loader.rs`'s stage_span mega-line now records the true merged-tip measure: BASELINE af1ce624a^1 sha256 `1ed43acae26629301e65b779af61e5b978400a71ae330fdd768465a0a1c0598f` (191 PT_LOAD 162+18+11, demand 210); GRAFTED healed-union sha256 `892f947ec284a142d124678e04822680deded104a6683da80f174a222dc1bae8` (192 PT_LOAD 162+18+12, demand 211), LOAD3 `0xafe0 -> 0xb0f0`, band 3840..4096 covering with 45 slots of headroom. The clause's provenance sentence discloses that the earlier-recorded baseline/grafted shas were the merge-base `460aa7232`'s and lane-tip `9a38f3f1b`'s ELFs. |
| F-W25HS-REV-3 | CLOSED | `tools/linux-guest/pack-w25-map-shadow-stack-initramfs.sh`'s header now narrates the w25hs persona -- the nr 453 refusal ladder, the (base+size)|1 token arithmetic, the store-policy legs, the munmap teardown, the forked-child token read. Zero restart-persona literals (`nr 219`, `restart_block`, `SA_RESTART`, `ERESTARTNOHAND`, `nanosleep`, `-EINTR`) remain in the file. |
| F-W25HS-REV-4 | CLOSED | `tools/linux-guest/src/w25-map-shadow-stack-init.c`'s unm block carries the same `sk=eno` sentinel branch its siblings wrf/mpw/frk carry: the eno arm emits ` sk=eno` + `w25hs_tail(l, 1)` with no rc field; the else arm keeps the verbatim ` rc=` + `w25hs_tail(l, rc == 0)`. Persona compile receipt `kernel/logs/corr-w25-map-shadow-stack/persona-gcc.txt` (gcc rc=0). |

Defect pins: `defect_C_w25hs_rev1_merge_dropped_braces`,
`defect_M_w25hs_rev2_stage_span_shas_not_merged_tip`,
`defect_m_w25hs_rev3_pack_script_wrong_persona`,
`defect_n_w25hs_rev4_unm_no_eno_sentinel` -- all four green at
the corr head (F-1 was already green at the corr base via the
integrator heal; the lane verified rather than re-edited it).
