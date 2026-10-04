# REVIEW: w24-init-progress (rev-w24-init-progress)

Hostile independent review of `feat/w24-init-progress` (impl tip
`f53e1a7f4d339c5de00f09dd667e1710b1947a80`, merged into
`wave1/integration` at `1459e025aafe42ab90241f2e0c363ef6825c971c`;
merge parents `208610375` + `f53e1a7f4`; impl's own base
`8be51e6b5`). Lane doc `docs/tracku/W24_INIT_PROGRESS.md`; impl
sidecar `kernel/logs/solo-integration/w24-init-progress.cmd.txt`;
canonical evidence
`kernel/logs/w24-init-progress/carrier-release.host-smp1-m768.log`
(sha256 `57a9c52a19deda0725600b2cbf87caf7c4225e3588295946cae840afa7a0ee65`,
340,188 lines -- both match the committed `.cmd.txt`
`iter1_log_sha256` + `iter1_terminal_marker=observed`, and the
impl sidecar's `lines=340188` / `exit_status=0`).

Basis: this lane re-derives every claim from committed bytes and
the canonical log only -- never from the lane doc's own say-so.
Evidence slices in `kernel/logs/rev-w24-init-progress/`; host pins
`kernel/tests/r01a-host/src/r_rev_w24_init_progress.rs`. Read-only
vs production: zero kernel/src/shared/init/vmm_smoke/tools bytes
authored by this lane; zero edits to impl pins/doc/sidecar/row.

## VERDICT: REVISE -- 0 critical / 1 major / 1 minor / 1 note

Every substantive claim re-derives SOUND from the committed
carrier, and the stage_span re-aim ledger is exact against the
rebuilt ELF -- but the merge itself is broken: `vmm_smoke` does
not compile on the tip, and the lane's scope claim is falsified
by its own file list. The defects are pinned expected-red for a
corr lane.

### Claim 1 -- "init completes e2e" -- VERIFIED, stronger than claimed

* The staged serial feed drains end to end: last `w20 done`
  carries `script=52/52` (:340149, was frozen at 28/52 before),
  `w17r done` carries `script=90/90` (:340174, was reqs=0),
  `w13 done` `rx_delivered=583` `oe=0` (:340147). The feed gate's
  own terms at the bound say the wire is empty: `w15 park uart:
  ier=0x0x7 hold=56003 wire=0 dr=0 over=0 edges=1 claimed=1`
  (:340050) -- every staged byte landed and the receiver was
  claimed.
* The init persona completes: under the impl pin's own
  `com1_stream` + ordered-subsequence semantics (the shared UART
  interleaves guest writers mid-line -- literal greps for
  `/init reached` or `jiffies=advancing` return nothing, which
  is the interleave, not absence), every needle verifies True:
  `[tickprobe] begin`/`j0=`/`nsleep rc=0`/`poll rc=0`/`verdict
  jiffies=advancing sleeps=waking`/`done`, `w19 rngprobe begin`,
  `[rngprobe] pci 00:04.0`, `[rngprobe] dd rc=`, `w19 rngprobe
  end`, `w16 pfprobe`, `w21 conprobe begin`/`done`,
  `/init reached`, `bytes=64` (the real 64-byte hwrng read).
* `exec /bin/sh` pid 1: `w16 task pid=1 comm=0x6873` (:340053)
  -- 0x6873 is `"sh"` little-endian; the shell is pid 1 and
  alive (`st=0x1`) at teardown. The staged commands spawn as
  real tasks: dd `pid=60 comm=0x6464` (:340141), od `pid=61
  comm=0x646f` (:340142), and the census even names `kthreadd`
  verbatim at pid 2 -- this is real task state, not a
  fabricated census.
* Tick machinery stayed real throughout: `w23 done` reports
  `due=25315 fires=25315 vec30=0 wake=0` (:340165) -- the bound
  is not a no-jiffies wedge dressed as progress.

### Claim 2 -- the NEW honest bound is guest-side -- VERIFIED

The bound is honest and correctly attributed guest-side:

* Model side complete: dd's 16 KiB sector-0 bio was serviced
  `w11 svc type=0 sector=0x0 bytes=16384 status=0` (:339816),
  its completion published guest-visible -- `w21 blk ring`
  reads `um=2` back out of guest memory at the ring's real
  used base `ub=0x465c940` (:340051) -- and the MSI committed:
  `w10 inject vec=0x25 exits=60025 ok=1` (:339817) targeting
  the entry `md=0x25 mc=0x0 ma=0xfee00000` (unmasked, address
  and data word matching). Not a model publish gap: the used
  ring readback is from guest memory, and the MSI reached the
  LAPIC door with `ok=1`.
* Guest side residual: dd stays `st=0x102` (D-state, :340141),
  COM1 is silent after `w21 conprobe done` (post-exec stream =
  1 byte, under the pinned 64-byte bound; zero banned markers),
  the LAPIC holds nothing (`w23 rte: pend=0x0x0 irr=0x0x0`,
  :340166), and the park bound fires on polls (`w15 park
  bound: 2048 polls`, :340049; `w15 done:
  wake_deliveries=0 park_polls=2313`, :340160). The completion
  never retires inside the guest -- the model's obligations
  (svc'd + published + committed + LAPIC drained) are all
  discharged.
* Provenance nuance: the committed carrier predates the union
  merge -- `w24 park:` (third-reset-bound's bound dump) has
  zero occurrences in this log. The log is honest evidence for
  the feat-tip run; the merged tip's bound block never got to
  print anything because it does not compile (F-W24IP-REV-1).

### Claim 3 -- bound-side diagnostics only -- VERIFIED, with the
###   scope-claim exception in F-W24IP-REV-2

* `w15 park uart:` dump prints only inside `if park_bound` --
  post-bound forensics.
* `w21_blk_ring_dump` is factored out of w11_service's
  `cen.empty % 4096 == 0` site and re-asked at the bound; both
  call sites are read-only dumps.
* uart16550 getters `ier()`/`rdai_hold()`/`rbr_full()` are field
  reads; no state change.
* `w22_bar3_pin_slot` is compile-required plumbing (the w22
  call site was missing the arg vs `w12_cfg_write`'s existing
  `pin_slot: &mut u64` signature).
* loader `stage_span` 4014->4017->4018 re-aim ledger is exact:
  independently rebuilt, the feat ELF is 112 PT_LOAD pages ->
  demand 129 == capacity of `limit: 4017` on the feat tip; the
  patched-union ELF is 113 pages -> demand 130 == capacity of
  `limit: 4018` on the merged tip. Band 3888..4018 sits inside
  fence headroom 4018..4096.
* Zero kernel/src/shared/tools bytes in the impl delta --
  but `init/src/loader.rs` IS touched, so the "zero ... init
  ... bytes" scope headers are false (F-W24IP-REV-2).

## Findings

* **F-W24IP-REV-1 (M)** -- the merged tip does not compile
  `vmm_smoke`. `cargo check -p vmm_smoke --target
  x86_64-unknown-none` at `1459e025a` fails with 7 borrow errors
  (E0502 `uart_rx` + E0503 x6 `w13/w14/w15/w20/w21/17r_script_off`),
  all inside `linux_leg.rs`'s `if park_bound` block:
  third-reset-bound's dump reads `uart_rx.w24_park_state()` and
  the six `w1x_script_off` locals bare, while init-progress's
  dump reads them through `park.uart_rx.*` -- and `park` (built
  at ~:12811, before the block) holds `&mut` on all seven locals,
  live through `park.uart_rx.rx_claimed()` at ~:13324. A semantic
  merge conflict: git merged textually clean; each parent
  compiles (feat `f53e1a7f4` `cargo build` PASS, integration
  `208610375` `cargo check` PASS); the union does not. Fix shape
  verified on a scratch copy: prefixing the seven bare reads
  with `park.` compiles clean (not committed -- corr lane's
  call). FIXED: no bare use of the seven park-borrowed locals
  before the last `park.` use inside the bound block.
* **F-W24IP-REV-2 (m)** -- the scope claim is falsified by the
  lane's own bytes. The impl sidecar's header reads `LANE
  ADDITIONS (vmm_smoke only; zero kernel/src/shared/init/tools
  bytes)` and three bullets later lists `init/src/loader.rs
  stage_span limit 4014 -> 4017`; the TRACK-U row's claims cell
  says "zero kernel/src/shared/init/tools bytes outside
  vmm_smoke" while its re-aim cell names the same loader edit;
  the lane doc's scope section omits the loader delta entirely
  (no `loader`/`stage_span` anywhere). The mechanism is honest
  -- the zero-init-bytes wording is not. FIXED: the claims
  surfaces name the loader delta in the scope line itself.
* **F-W24IP-REV-3 (n)** -- the re-aim comment cites "the
  loader's own denial line on the merged tip names the
  re-measured demand: 129", but no committed log carries a
  `[loader] staging demand` line for this lane (zero hits under
  `kernel/logs/w24-init-progress/`; the phrase lives only in
  loader.rs source and older lanes' sidecars). The number is
  exact -- the evidence trail is not. FIXED: a committed record
  names the measurement (`staging demand` + the counted pages)
  or commits the denial line itself.

## Checked and waived

* The `rx_lines=0`/`prompt=0` fields on `w20 done` are feed-
  bookkeeping, not progress claims; the drain is proven by
  `script=52/52` + `rx_delivered=583` + `wire=0`.
* `w17r done reqs=0` reads oddly next to `script=90/90`; the
  reboot-script feed is the counter that matters -- reqs
  counts submitted reboot doors, none were asked.
* `exits` census 60068 vs sidecar's `~60074`: the sidecar
  already marks it approximate.
* Sibling census/literal drift across earlier lanes (the ~500
  base reds) is integrator-owned and not this lane's.

## Defect pins

Expected-red until corr; each asserts the FIXED state:

* `defect_m_w24ip_rev1_bound_block_borrow_conflict` -- in the
  `if park_bound` region, no bare `uart_rx`/`w1x_script_off`
  use before the last `park.` use (fix-agnostic: park-prefix,
  reorder past the borrow, or drop either dump all satisfy).
* `defect_m_w24ip_rev2_scope_claim_names_loader` -- the impl
  sidecar OR doc OR TRACK-U claims cell names `loader`/
  `stage_span` inside the scope/zero-bytes claim itself.
* `defect_n_w24ip_rev3_demand_provenance_committed` -- the impl
  sidecar or doc carries `staging demand` (the measured
  provenance), or a committed w24-init-progress log contains
  `[loader] staging demand`.

## This lane's pins

Green re-derivation: carrier identity (sha256 + line count vs
`.cmd.txt`/sidecar); feed-drain census verbatim (52/52, 90/90,
rx_delivered=583, wire=0 dr=0 claimed=1); init persona (all 15
COM1 subsequences + pid-1 comm=0x6873); staged-execute chain
(dd/od census + svc status=0 + `ok=1` + chains=2 ok=2
ioerr=0); named bound verbatim (2048 polls, `um=2` vs
`st=0x102`, `pend=0x0x0 irr=0x0x0`, wake_deliveries=0, tick
fires>=1 vec30=0 wake=0, <64B post-conprobe tail with banned
literals absent); regression legs (blk/rng/net dok=1, w22con
present=1, teardown marker); diagnostics-wiring source pins
(park-uart needles, ring-dump ordering, uart getters, canonical
cmdline intact); stage_span ledger vs the loader comment chain;
impl scope + this lane's zero-production scope; rev
bookkeeping (doc, evidence dir, TRACK-U row, lib.rs x3,
.gitignore, US-ASCII).

## Corrective addendum (corr-w24-init-progress)

| id | status | closure |
| --- | --- | --- |
| F-W24IP-REV-1 | CLOSED | inside `linux_leg.rs`'s `if park_bound` block every dump read now goes through `park.` verbatim -- `park.uart_rx.w24_park_state()` and the six `*park.w1x_script_off`/`park.uart_rx.*` getters -- so zero bare uses of the seven `&mut`-borrowed locals precede the last `park.` use (`park.uart_rx.rx_claimed()`); the union compiles (`cargo check -p vmm_smoke --target x86_64-unknown-none`, both feature variants PASS on this tree). The reborrow itself landed with corr-w24-cpuhp-online's merge fusion (`5d2b29a73`, carried by `8d8fa8db1`); this lane re-derived and pinned it. |
| F-W24IP-REV-2 | CLOSED | every claims surface names the `init/src/loader.rs` `stage_span` delta in the scope line itself -- the impl sidecar header now reads `(vmm_smoke + init/src/loader.rs stage_span re-aim; zero kernel/src/shared/tools bytes)`, the lane doc's diagnostics section names `loader.rs`/`stage_span` with the re-aim bullet, and the TRACK-U impl row's claims cell names the re-aim; the falsified `zero kernel/src/shared/init` phrase is gone from all three. |
| F-W24IP-REV-3 | CLOSED | the impl sidecar and lane doc carry the committed `staging demand` provenance: re-measured ELF page-span counts (112 PT_LOAD pages + 16 domain-stack + 1 DDENV = demand 129 feat-union; 113 + 16 + 1 = 130 patched union), and corr-w24-init-progress re-measured the committed tree live with the runner's exact rustflags -- 113 PT_LOAD pages -> staging demand 130 == capacity of `limit: 4018`, EXACT. |

Defect pins: `defect_m_w24ip_rev1_bound_block_borrow_conflict`,
`defect_m_w24ip_rev2_scope_claim_names_loader`, and
`defect_n_w24ip_rev3_demand_provenance_committed` flip green on
the real fixes above. The review pin file and this doc's
findings sections are byte-identical -- this addendum is
append-only.
