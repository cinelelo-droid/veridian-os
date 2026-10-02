# REVIEW: W15-INIT-RUNS -- hostile independent review

Lane reviewed: `feat/w15-init-runs` (PR #189) -- first REAL
userspace: pid 1 exec'd `/init`, ring-3 confirmed by stack-top
pt_regs (`cs=0x33`), 43 user exits inside the init band, closing
on the guest's first-ever user->kernel exception delivery
misdelivering to a user-VA entry stack. Reviewed at impl head
`06cabe88e` (the `origin/wave1/integration` tip `220ecf982` is
already an ancestor -- the fuse is a no-op). Read-only on
production + lane files; this lane adds review files only.

## Verdict: REVISE -- 0c / 0M / 2m / 3n

The milestone itself re-derives clean: `Run /init as init
process`, `w15 userspace: rip=0x402f02 @exit=30950`, the
user/kernel exit census is honestly built (kernel-hi latch gate,
exact arithmetic closure 39184 - 8192 - 30950 + 1 = 43 =
user_exits = init_exits), `rodata=off` is a real guest-param
route-around evidenced by the guest's own `Kernel memory
protection disabled.` line, no banner output is fabricated, the
census/demand/loader/TRACK-U literals recount live, the tip's
union-merge residue was real base-carried damage (E0428 at
`220ecf982`), and the carrier log is committed + sha-paired +
.gitignore-negated. Two material defects: the crash dump is
quoted verbatim from a PRE-rebase run in four files (the
committed log's real `CR2`/`RSP` are `0x7ffdcebf7ff8` /
`0x7ffdcebf8000`, never the quoted `0x7ffe65d0...` -- the
semantic claim survives but the quote fidelity does not), and
the init band `[0x40_0000, 0x4B_6000)` does NOT cover the
committed ELF's PT_LOAD extent (real extent ends `0x4b7268`,
0x1268 bytes past the limit) despite four claims that it does.

## Re-derivations (zero trust, against committed artifacts)

### Claim 1: user-exit census counts honestly -- SOUND

The work order's hostile hypothesis was "all exits relabeled
user once kernel_hi latches" (or vice versa). The committed
source says otherwise:

- `w15_kernel_hi` latches only on `rip15 >=
  0xFFFF_8000_0000_0000` -- the canonical-hole boundary; early
  decompressor code at low RIPs in ring 0 is explicitly excluded
  by the `else if w15_kernel_hi` guard (low exits count as user
  only AFTER kernel text is seen). Correct construction.
- User exits increment only in the low-RIP arm post-latch;
  kernel exits past first-userspace feed `w15_post_streak` and
  reset it on any new user exit. The 8192 kernel-exit bound
  then stops the run.
- Arithmetic closure from the committed log alone: `w4 run
  done: exits=39184`; `w15 post-userspace bound: 8192 kernel
  exits` starting after the last user exit; first user exit at
  exit 30950. Implied user-exit span = 39184 - 8192 - 30950 + 1
  = 43 -- exactly `user_exits=43` and `init_exits=43` in the
  `w15 done:` tail. The counters reconcile to the exit; no
  bucket can be inflated without breaking the arithmetic.
- All 43 user exits sit at in-band RIPs (`0x402f02`,
  `0x401f85`, `0x401fe6`, ..., last `0x402701`, plus ~43
  `[HYP] VM-exit reason=0xa` CPUID exits at in-band rips in
  lines 160382-160593) -- the init band counted every one, so
  `init_exits == user_exits` is a true reading this run (see
  F-2 for the band's coverage defect anyway).
- ptregs verdict: `w15 pid1 ptregs cs=0x33 ip=0x479020
  usp=0x7ffdcebf8c18` -- a 0x33 cs at the stack-top saved frame
  is the exec'd binary's ring-3 frame; the check reads
  `stack_top - 168 + {128,136,152}` off the BTF-derived task
  geometry and the values are user-plausible (ip in the init
  band, usp a user stack VA).

### Claim 2: `rodata=off` closes the rcu_barrier park honestly -- SOUND

Not a semantic cheat:

- The cmdline change is real: leg `CMDLINE` carries
  `rdinit=/init rodata=off` verbatim and the guest's own
  `Kernel command line:` line (twice in the committed log)
  prints it back.
- The mechanism is evidenced BY THE GUEST, not asserted by the
  lane: `Kernel memory protection disabled.` at log line
  159927 is the kernel's own rodata=off confirmation -- the
  `mark_readonly()` branch (rcu_barrier + mark_rodata_ro +
  rodata_test) is skipped entirely, which is exactly what lets
  kernel_init reach `try_to_run_init_process`.
- The lane does NOT claim the underlying park is fixed: it
  names the zero-IRQ root (`pit_edges=0 ioapic_delivered=0
  hpet_fired=0` all zero for the whole run -- verified in the
  committed log's w11..w14 done lines) and parks the
  IRQ-delivery gap verbatim to the sibling halt-wake lane.
- Residual: the park evidence itself is quoted from a probe run
  whose log is not committed (F-3).

### Claim 3: user-stack demand fault -> double fault, honestly attributed -- SOUND (see F-1)

Re-derived from the committed log (the dump appears twice --
once inline, once in the panic replay):

- `double fault: 0000 [#1] PREEMPT SMP PTI`, `CPU: 0 PID: 1
  Comm: init`, `RIP: 0010:error_entry+0x17/0x140`, `RSP:
  0010:00007ffdcebf8000 EFLAGS: 00010083`, `CR2:
  00007ffdcebf7ff8`, closing `Kernel panic - not syncing:
  Fatal exception in interrupt`.
- Self-consistency holds ON THE COMMITTED NUMBERS: CR2 =
  RSP - 8 (a push at `rsp-8` on a demand-paged user stack is an
  ordinary first-touch fault); RSP is a user VA, so the CPU ran
  the entry path on a stack that wasn't the mapped entry stack
  -- "the entry stack resolved user-side" is the right minimal
  reading.
- The lane parks "guest TSS contents vs VMM-visible entry path"
  to the sibling forensic rather than overclaiming a side -- the
  honest disposition. Context this review adds: the leg boots
  the guest on its own authored GDT/TSS (`gdt::build`,
  `TR_BASE=TSS_GPA` at vcpu init) but LTR/LGDT/LIDT are not
  VM-exit intercepted, so the tables in force at the fault are
  guest-authored; the VMM-side suspects are the EPT/GPA mapping
  behind the cpu_entry_area pages and the leg's own
  exception-injection path (`w4 exception vector=0x8` was
  injected through it). Neither is provable from this log --
  the park stands.
- But the quoted addresses are stale (F-1): the docs say
  `0x7ffe65d09ff8`/`0x7ffe65d0a000`; the committed log says
  `0x7ffdcebf7ff8`/`0x7ffdcebf8000`.

### Claim 4: no fabricated banner output -- SOUND

The init binary's banner string `VeridianOS Linux guest init
reached` exists in the committed cpio member (verified by
re-parsing), and the committed log contains ZERO occurrences of
it (and zero `[guest]`-prefixed lines carrying it). The panic
precedes any userspace write completing; the lane claims no
banner, and no banner appears. Honest silence.

### Claim 5: stage_span / loader arm / TRACK-U recounts -- SOUND

- `init/src/loader.rs` carries `base: 3888, limit: 3978` with
  the `Re-aim (w15-init-runs)` marker; the file is 4,917 lines.
- Demand 90 re-derived, not trusted: the runner RUSTFLAGS
  release build of `vmm_smoke` for `x86_64-unknown-none` maps
  81 PT_LOAD pages (readelf page coverage), plus the w14
  fix's 8 domain-stack pages for `vmm_smoke.elf`, plus DDENV:
  81 + 8 + 1 = 90; 3888 + 90 = 3978. Exact.
- TRACK-U's last row is `| w15-init-runs |`; the lane's own
  pin asserts rows == 602 and that count re-derives at this
  head.

### Claim 6: tip union-merge residue was base-carried -- SOUND

Verified at `220ecf982` (the tip): `pub mod
r_w14_virtio_blk_e2e;` declared twice (16888 and 16930) and
`pub mod r_rev_w14_virtio_blk_e2e;` twice (16908 and 16950) --
a real E0428 union-merge residue IN THE BASE, present before
the impl lane touched anything. The lane's rebase-resolution
commit (`06cabe88e`) deduplicated to each decl once. Real
base-carried damage, honestly healed, not the lane's own
breakage.

### Claim 7: log committed + gitignore negation -- SOUND

`kernel/logs/w15-init-runs/carrier-release.host-smp1-m768.log`
(201,881 lines, sha256
`990fb4839e0fb046f9b3328538d6ca07e9c147dd7c1aa5806100644aebef11f2`)
is committed; `.gitignore` carries `!kernel/logs/w15-init-runs/**`;
the run record `carrier-release.host-smp1-m768.cmd.txt` pairs
`iter1_log_sha256` with the committed bytes,
`iter1_terminal_marker=observed`, `marker_misses=0`,
`exit_status=0`. The identical `timestamp_start`/`timestamp_end`
(19:29:52) is the runner's own shape -- both are written
post-`run_one` (script lines 445/473), so equal stamps are
honest, not a zero-duration claim.

### Claim 8: zero kernel/src + shared bytes -- SOUND

`git diff --name-only` merge-base..impl head touches no
`kernel/src/**` or `shared/**` path -- the lane's production
footprint is `vmm_smoke/src/linux_leg.rs` (+211, census +
probe + cmdline) and `init/src/loader.rs` (stage_span literals
only). Confirmed.

### Claim 9: census-literal drift classified EXPECTED-RED honestly -- SOUND

The lane sidecar's EXPECTED-RED section names the drift classes
(the ~430-pin census drift, the TRACK-U row/last-row stales, the
loader-arm literal) rather than chasing them; the `Re-aim`
comments at the touched sites match. Honest classification.

## Findings

### F-W15IR-REV-1 (m): stale verbatim crash addresses across four files

The docs quote the #DF dump as `CR2=0x7ffe65d09ff8` /
`RSP=0x7ffe65d0a000` -- at `docs/adr/W15_INIT_RUNS.md:112,114,125`,
`docs/tracku/W15_INIT_RUNS.md:149,150,157,160`,
`kernel/logs/solo-integration/w15-init-runs.cmd.txt:34,36`, and
the TRACK-U lane row. The committed canonical log NEVER contains
`7ffe65d` (0 hits); its real dump says `RSP:
0010:00007ffdcebf8000` and `CR2: 00007ffdcebf7ff8` (twice).
The stale values are from a pre-rebase run (same stack region --
`7ffdcebf8` vs the doc's `7ffe65d0a` -- different ASLR draw).
Worse, the same docs quote THIS run's ptregs `usp=0x7ffdcebf8c18`
correctly, so the files are internally inconsistent. The semantic
claim survives on the real numbers (CR2 = RSP - 8; RSP a user VA)
but the lane's verbatim quotes are not re-derivable -- a hostile
reader cannot confirm them from committed evidence. Correct
state: re-quote the committed values (or drop false precision).

### F-W15IR-REV-2 (m): init band does not cover the ELF's PT_LOAD extent

The leg comment, ADR, lane doc, impl pin module doc, and sidecar
all claim `[0x40_0000, 0x4B_6000)` "covers the ELF's PT_LOAD
extent". Re-parsing the committed cpio member says otherwise:
PT_LOAD segments end at `0x4004e0`, `0x485f4d`, `0x4abea0`, and
`0x4b7268` -- the extent's last 0x1268 bytes (the tail of the
`0x4ac108`-based segment) fall OUTSIDE the band. Any init exit at
`rip in [0x4B6000, 0x4b7268)` would count `user_exits` but not
`init_exits` while the census claims full-extent coverage.
This run is unaffected (all 43 user exits sat at `0x40xxxx`) but
the bound AND the claim are wrong. Correct state: band limit
>= `0x4B8000` (the extent rounded up to a page) or the claim
scoped to observed-exit coverage.

### F-W15IR-REV-3 (n): probe-run park evidence is uncommitted

The ADR quotes the pre-`rodata=off` park verbatim -- `pid1:
state=0x2 on_cpu=0x0 sp=0xffffc9000000bd48` plus a seven-frame
chain resolved off the image's `__ksymtab`/`.orc_unwind` -- and
correctly labels it "probe run". But no probe log or record is
committed under `kernel/logs/w15-init-runs/` (only the canonical
pair). The park-site attribution -- the load-bearing claim that
kernel_init slept in `mark_readonly`'s `rcu_barrier` branch, not
somewhere else -- is thus asserted, not re-derivable. The
canonical run's own census corroborates the zero-IRQ substrate
but cannot corroborate the park stack (pid 1 was RUNNING when
the canonical census fired). Correct state: commit the probe
log + record (or an excerpt) beside the canonical pair, or scope
the verbatim numbers as unre-derivable.

### F-W15IR-REV-4 (n): `unwrap_or(0)` on the census RIP read fabricates a user exit

`let rip15 = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP)
.unwrap_or(0);` -- on a failed read, `rip15 = 0` < the kernel-hi
boundary, so post-latch a failed read increments `user_exits`,
resets `w15_post_streak`, and (if it were the first) latches
`first_rip=0`. Latent on this run (no read failed; the 43-count
arithmetic closure proves none did) but the fallback arms a
silent misclassification channel in a census whose whole job is
honest user/kernel attribution. Correct state: skip the census
arms on read error (`let Ok(rip15) = ... else continue`), never
synthesize rip 0.

### F-W15IR-REV-5 (n): running-task frame scan is not flagged stale

`w15_pid1_census` reads `on_cpu`, prints it, then walks
`[thread.sp, stack_top)` for text-band words unconditionally.
For a running (`on_cpu=1`) task `thread.sp` is the last
switch-out frame -- stale -- and any frames the walk prints are
not the live call chain. The canonical run printed zero `w15 p1
stk` lines (harmless outcome: no frames fabricated), but nothing
in code or docs flags that a nonzero result would have been
stale. The probe-run park's frame chain (F-3) is exactly the
kind of output this path produces -- at a dead park it is sound;
on a live task it silently isn't. Correct state: gate the walk
on `on_cpu == 0` (the condition under which `thread.sp` is
current) or print a staleness marker.

## Scope

Review files only: this doc,
`kernel/tests/r01a-host/src/r_rev_w15_init_runs.rs` (+END decl,
sorted MODS/ROWS admits), TRACK-U `| w15-init-runs-rev |` END
row, `kernel/logs/solo-integration/rev-w15-init-runs.cmd.txt`.
Zero bytes outside scope.

## Corrective addendum (corr-w15-init-runs)

The corrective lane `corr/w15-init-runs` (branched off this
review's head `a12049c01`, fused with the `wave1/integration`
tip `6d89fdd6f` OURS-additive) lands the fix each defect pin
names -- all five `defect_*_w15ir_rev*` pins assert the correct
state and flip green with zero edits to this file's findings or
the review pin file.

| id | status | closure |
| --- | --- | --- |
| F-W15IR-REV-1 | CLOSED | every doc-side crash literal now quotes the committed dump `0x7ffdcebf8000`/`0x7ffdcebf7ff8` -- the pre-rebase draw has zero hits in the ADR, lane doc, impl sidecar and TRACK-U; this row's own finding text is scoped (names the `0x7ffe..` family) rather than re-quoted |
| F-W15IR-REV-2 | CLOSED | the init band widened to `[0x40_0000, 0x4B_8000)` -- the ELF's PT_LOAD extent ends `0x4b7268` and the bound is the extent rounded up to a page; leg literal, impl pin arm (tagged re-aim), ADR, lane doc, sidecar and TRACK-U all carry `0x4B_8000`; `r_corr_w15_init_runs` re-parses the committed cpio's phdrs to prove coverage |
| F-W15IR-REV-3 | CLOSED | scoped honestly: no probe log is committed and a rerun cannot re-derive ASLR-drawn addresses, so the ADR drops the verbatim `sp`/callsite literals and flags the stack asserted-not-re-derivable; the lane doc carries the same provenance note; the semantic park claim (state=0x2, on_cpu=0, ptregs cs=0x0, named frames) survives |
| F-W15IR-REV-4 | CLOSED | the census RIP read is `if let Ok(rip15) = vcpu_reg_read(vcpu_cptr, VCPU_REG_RIP)` -- a failed read skips the classification arms (exit still counted, nothing classified); `unwrap_or(0)` is gone, rip=0 is never synthesized |
| F-W15IR-REV-5 | CLOSED | the frame walk is gated `while on_cpu == 0` and the code names the switch-out staleness in the comment; the `unwrap_or(u64::MAX)` on the `on_cpu` read also lands under the gate |

Defect pins: `defect_m_w15ir_rev1_stale_crash_addresses`,
`defect_m_w15ir_rev2_init_band_covers_full_extent`,
`defect_n_w15ir_rev3_probe_park_evidence_committed`,
`defect_n_w15ir_rev4_rip_read_error_skips_census`,
`defect_n_w15ir_rev5_running_sp_scan_gated` -- green on the corr
tree via the artifact fixes above.
