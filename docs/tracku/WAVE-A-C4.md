# WAVE-A-C4 — the domain choreography out of init

Lane `feat/wave-a-c4` · commits `wave-a-c4: ×N` · base
`hoplite/parion-f1e092d0` tip at lane start (`1ae266d1`).

Step 4 of `docs/plans/WAVE-A-INIT-SLIM-MAP.md` §6 (PLAN-TRACKU-NEXT §4
ruling 1 → (c)): the `tcg`/`svc`/`pt` choreography — the three choreo
threads, their staging band (init-root 450..457 + 494..497 + the
variant claim windows), and the `start_domain_choreo` dispatcher —
moves out of `init/src/loader.rs` into `bootcheck/src/choreo.rs`,
marker strings byte-identical.

## Design choice: the doorbell

The map §6 step 4 favors the doorbell shape — `start_domain_choreo` is
the production hook `spawn_driver_domain` calls per spec; the hook
stays, the threads move. The alternative (folding the choreo into
bootcheck's own `DomainServiceSpec`) would have moved the *spec* too,
but the spec table is init's spawn program — `DRIVER_DOMAINS` is what
`_start` iterates — and the choreo is a per-spec *option* on that
table. So: specs stay in init, arm bits are delivered, threads run in
bootcheck.

1. `start_domain_choreo(spec: &DriverDomainSpec)` keeps its signature,
   its call site, and its semantics: the `spec.sync == None`
   early-out is verbatim, and the `blk-conf-profile` svc suppression
   prints the same `[init-svc] svc choreo suppressed (blk-conf
   profile)\n`. Instead of launching threads it folds
   `choreo_arm(spec)` (spec → arm bit: vmm → `PT_BIT` + cfg-folded
   `PTVBLK`/`PTGPU` variant bits, `service.is_some()` → `SVC_BIT`,
   else `TCG_BIT`) into `CHOREO_PENDING: AtomicU64`.
2. `deliver_bootcheck_choreo(spec.cnode_slot)` runs at the end of
   `provision_bootcheck_authority` — pre-READY, so bootcheck's first
   `SYS_WAIT` reads the latched program. It retypes a notification at
   init slot `CHOREO_DOORBELL_SLOT = 499` (moved off the grant-store
   band by slot-498 / M-498-1 — 498 is `GRANT_STORE_CNODE_SLOTS[0]`),
   then per armed spec copies
   the sync pair + the domain's root cnode into bootcheck's child
   root **at the same slot numbers** (one literal, two roots — the
   spec-mirror table names init-relative slots that must resolve
   identically inside bootcheck), `cnode_move`s each anchor
   `anchor_base..+requests.len()` over (MOVE preserves CDT position,
   so bootcheck-side `cnode_revoke(anchor_base + i)` cascades to the
   delivered claim windows exactly as init's sweep did), copies the
   doorbell to `BOOTCHECK_CHOREO_DOORBELL_SLOT = 50`, and
   `sys_signal`s the arm mask once.
3. `bootcheck::choreo::run_domain_choreo()` runs in `rust_entry`
   after `wait_for_provisioning()`: `cap_present(50)` probe (no
   bootcheck-armed profile → no choreo at all), one `sys_wait` for
   the latched mask, then `start_domain_choreo` per bit in spec-table
   order (pt → tcg → svc — the table's own order keeps legacy
   sequencing).

## What moved

`init/src/loader.rs` drops **4,537 → 4,007** lines; `init/src/main.rs`
grows 1,035 → **1,040** (the delivery call site). All serial markers
stay byte-identical — `[init-tcg]`/`[init-svc]`/`[init-pt]` strings
print from `bootcheck.elf` now, in the same order as in-image.

| destination | moved items |
|-------------|-------------|
| `bootcheck/src/choreo.rs` (new, ~957 LoC) | `uart_irq5_pulse`, `choreo_idle`, `tcg_choreo_thread`, `svc_revoke_choreo_thread`, `pt_choreo_thread` (ptvblk/ptgpu arms de-cfg'd — the mirror's request slice carries the rows only when init's profile did, so `find`/iteration self-gates), `start_domain_choreo` dispatcher (blk-conf arm absent — init's hook suppresses before arming), `run_domain_choreo` doorbell drain, alias consts (`SVC_I2D_SLOT` etc. → `BOOTCHECK_*`) so the moved code reads verbatim |
| `bootcheck/src/choreo.rs` — spec mirror | `ChoreoSync`/`ChoreoRequest`/`ChoreoSpec` (only the fields the threads read), `TCG_SPEC`/`SVC_SPEC`/`VMM_SPEC_PT{,VBLK,GPU,VBLK_GPU}` statics + `vmm_spec_for(mask)` — the spec table can't travel (it's init's spawn program), so the mirror is derived and pinned |
| `init/src/loader.rs` (kept) | `tcg_print_u64` (20+ loader callers), `claim_error_name` (claim-fail print), VFS consts, the six sync-slot aliases the spec table still names verbatim, `start_domain_choreo` hook + `CHOREO_PENDING` + `choreo_arm` + `deliver_bootcheck_choreo` |

## Slot band — one literal, two roots

`shared/src/slot_layout.rs` gains the canonical `BOOTCHECK_*` decls
(c3 literal-alias pattern, literal-equal to the `BOOTSTRAP_ROOT_*`
masters): the tcg band 450..453, svc band 454..457, pt band 494..497,
`BOOTCHECK_CHOREO_DOORBELL_SLOT = 50` (bootcheck-root slot — init
keeps its own doorbell scratch at 499), and the arm/variant mask bits
`BOOTCHECK_CHOREO_{TCG,SVC,PT,PTVBLK,PTGPU}_BIT = 1<<0..1<<4`. A §13
amendment row in `docs/ring0/ABI-FREEZE-1.0.md` names all 17; the
manifest is rebaked (`tools/freeze_manifest.py --amend`).

## Bespoke runners

19 bespoke-tar runners stage `bootcheck.elf` ahead of their tar
invocation (build + cp + `tar_entries+=`); `run-r26-b-tcg-rdi.sh`
inlines the member. The `u-*` runner family needs no edit — they grep
only the init-side `[init-svc] svc choreo suppressed` marker, which
init's hook still prints. `release.sh`/`manifest.py` already carry
bootcheck (c3).

## Re-aims

- `lib.rs` `expected_count("init/src/main.rs")` 1,035 → 1,040.
- `r_mm_audit1` loader.rs LoC 4,537 → 4,007.
- `r_class_audit2` in-scope `u64::MAX` census 1,216 → 1,223 (the moved
  threads' sites stay in-scope; +7 net: 6 in `deliver_bootcheck_choreo`
  + 1 in `run_domain_choreo`'s MAX-guard).
- `r_wave_a_c1`/`r_wave_a_c2` bootcheck-mention census 13 → 14
  (`deliver_bootcheck_choreo` call).
- r27_5 (×4), r28_5, r32_2, r33_4, r35_4 (×2), r38_2, r38_rev:
  thread/dispatch needles re-pointed `init/src/loader.rs` →
  `bootcheck/src/choreo.rs`; slot-literal needles re-pointed to
  `slot_layout.rs`'s `BOOTCHECK_*` decls; r35_4's `ptvblk` cfg needle
  re-expressed as the hook's cfg-gated variant bit + the mirror's
  data-gated arm.

All re-aims carry `// Re-aim (wave-a-c4): …` markers — no `||`
disjuncts, no weakened pins.

## Gates

`kernel/logs/solo-integration/wave-a-c4.cmd.txt` — host suite,
`check-abi-freeze.sh`, kernel cargo checks (default/virtio/
bringup-self-tests/iommu-program), touched-crate checks, and the
vfs/microtensor crate tests.
