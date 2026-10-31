# REV-SYS-1 — audit-syscall-1 corrective review

- lane: **sys-rev-1** (review/sys-1)
- corrective under review: `a-sys-corr` (corrective `652b3163`,
  ledger-pin fixup `43582a78`, merge `879c5639`) — claims all 5
  findings + 5 notes of `docs/audits/AUDIT-REPORT-SYSCALL-1.md`
  dispositioned.
- reviewed at: `879c5639` on `hoplite/parion-f1e092d0` (the merge
  boundary is HEAD; anchors re-derived at this cut by shape, not by
  line).
- convention: review lane — findings are reported, never fixed; pins +
  docs only. Source untouched.

Verdict: **REVISE** — 0 critical / 0 major / 0 minor / 2 notes
(compact 0c/0M/0m/2n).

Every fix the corrective claims landed and landed at or above claimed
strength; no evasion class survives. F-SYS-1-1's
DUPLICATE-OF-LANDED disposition is honest — all six reply_recv
consume legs propagate `SYS_ERR_IPC_COPYOUT` (six
`let rx_out_ptr = frame.r14;` legs
:4146/:4236/:4399/:4462/:4625/:4687 feeding six typed returns
:4160/:4253/:4412/:4479/:4638/:4704, 8 file-wide with the two
SYS_RECV sites :633/:728). F-SYS-1-2: all three delivery legs write
`0` to peer r14 beside the F-22-2 `r13 = 0` line (:3536/:3948/:4004),
each *after* the leg's own out-ptr bind (:3468/:3894/:3961) —
read-then-zero ordering — and zero `peer_frame.r14 =` writes survive
anywhere in `kernel/src`. F-SYS-1-3: the seven doors plus the RETYPE
joiner all decode through `try_from`/`gmap_perms_from_bits` into each
arm's own refusal vocabulary — `u64::MAX` on RETYPE/SETUP_QUEUE/
NOTIFY/SET_STATUS (:777, :5143/:5147, :5343, :5530), `VmmError`
InvalidVector/InvalidMsr/InvalidPort on the VM doors
(:5961, :5983/:5987, :6009/:6013), `err.as_return_code()` on
MAP_RANGE perms (:6135); no `.unwrap_or`/`map_err` divergence from
the sibling arms. F-SYS-1-4: `isr_cfg = None` returns `u64::MAX`
(:5398). F-SYS-1-5: `allowed_io_ranges` is `[Option<(u16,u16)>; 4]`
occupied end-to-end — record loop, switch-time rebuild, revoke-time
recompute, cap-space reader, and every host mirror all key
`Some`/`None`; a port-0-only `(0,0)` grant records as `Some((0,0))`
and survives the rebuild; no `(0,0)`-sentinel survives. The 5
re-aimed `r_sys_audit1` pins + 9 marked collateral files + 2
unmarked count-field updates all assert post-fix truth at
equal-or-greater strength — nothing weakened, nothing deleted.
Recount reproduces **248 / 144,330 / 558 / 133** exactly; gates run
verbatim at this tree (3679/0/19 + abi-freeze PASS). What survives
is report-shape, not code — two narrative cells are wrong:
**F-SYS-REV-1-1** — the "+7 `r_sys_corr1`" pin count (eight tests)
with its unreconcilable "up from 3674" base (3671); and
**F-SYS-REV-1-2** — the CapRights survivor's census anchor
`~:2112` / `:2160` (actual :2174).

## Claim-fidelity census — axis 1 at `879c5639`

| claim | verdict | evidence |
| --- | --- | --- |
| (a) three delivery legs write `0` to peer r14; no 4th write | **VERIFIED** | `rx_frame.r14 = 0;` :3536 (CALL→reply_recv leg), `tx_frame.r14 = 0;` :3948 (dead non-CALL arm) + :4004 (CALL leg) — each inside the `!copyout_failed` path after the leg's `let *_out_ptr = *_frame.r14;` bind; `grep 'frame.r14 = ' kernel/src` shows only those three writes |
| (b) seven doors decode per arm vocabulary | **VERIFIED** | RETYPE :777 `u8::try_from(frame.r10)`→`u64::MAX`; SETUP_QUEUE :5143/:5147 `u16::try_from`×2→`u64::MAX` + `u64::from(queue_size)` :5206; NOTIFY :5343 `u16::try_from`→`u64::MAX`; SET_STATUS :5530 `u8::try_from`→`u64::MAX`; VM_INJECT :5961 `u8::try_from`→`VmmError::InvalidVector.as_return_code()`; MSR :5983/:5987 `u32`/`u8::try_from`→`InvalidMsr`; IO :6009/:6013 `u16`/`u8::try_from`→`InvalidPort`; MAP_RANGE :6135 `gmap_perms_from_bits(frame.r10)`→`err.as_return_code()` — every refusal word matches the arm's own error space |
| (c) isr_cfg arm returns MAX not 0 | **VERIFIED** | :5398 `_ => return u64::MAX,` beside the `a-sys-corr (F-SYS-1-4)` marker; no `_ => return 0` left in the arm |
| (d) `allowed_io_ranges` occupancy can't collide | **VERIFIED** | record loop :2964-2985 keys `Some`/`is_none` (a `Some((0,0))` records and dedups); switch rebuild scheduler.rs:2057 iterates `.flatten()` with `start <= end` only (no `end > 0`); revoke recompute :6457-6527 rewrites from `ioport_ranges_for_root` (space.rs:6584 → `[Option;4]`) — port-0-only grant survives both rebuild paths |
| (e) F-SYS-1-1 all six legs propagate | **VERIFIED** | six `let rx_out_ptr = frame.r14;` legs :4146/:4236/:4399/:4462/:4625/:4687 → six `return SYS_ERR_IPC_COPYOUT;` :4160/:4253/:4412/:4479/:4638/:4704; file census 8 (2 SYS_RECV :633/:728) + the 3 `.rax` writes on delivery legs :3511/:3923/:3987 |

## F-SYS-1-3 cast census re-run — axis 2 at `879c5639`

`grep -n 'frame\.r[0-9]* as u\|frame\.r1[0-5] as u'
kernel/src/syscall/mod.rs` diffed against the corrective's
disposition table:

| site | corrective disposition | review verdict |
| --- | --- | --- |
| :195 `ipc_test::arm(frame.rsi as u8)` | noted-covered, test-cfg | consistent — `#[cfg(feature = "r01b-runtime-ipc")]` arm; sole surviving `rsi as u8` |
| :2174 `CapRights::from_bits(frame.r10 as u32)` | noted-covered mask decoder — anchored `~:2112` (report) / `:2160` (ledger) | disposition right, anchor wrong — **F-SYS-REV-1-2** |
| :220, :247, :760, :2112, :3244, :3270, :3723, :3734, :4883 `as usize` | width-preserving | consistent — u64→usize can't truncate on x86_64; :2112 itself is `let len = frame.rsi as usize` |
| the seven doors + RETYPE | fixed | consistent — anchors above |

No door-arg cast is left undispositioned. Mirror hunt: every
`try_from`'s `Err(_)` leg returns its own arm's vocabulary
(`u64::MAX` virtio arms, `VmmError::*` VM doors); the only
`unwrap_or`-shaped divergence class is absent — all decode legs use
the uniform `match { Ok(v) => v, Err(_) => return <vocab> }` shape.

## Option-churn census — axis 3, every `allowed_io_ranges` touchpoint

| touchpoint | site | role |
| --- | --- | --- |
| `tcb.rs` :333 | `pub allowed_io_ranges: [Option<(u16, u16)>; 4]` | storage field |
| `tcb.rs` :515 | `allowed_io_ranges: [None; 4]` | sole init site |
| `mod.rs` :2971-2985 | record loop `slot == Some(..)` / `slot.is_none()` / `= Some((start,end))` | IOPORT-grant writer |
| `scheduler.rs` :2053-2063 | `reset_io_ports`: `.iter().flatten()` + `start <= end` | switch-time rebuild |
| `mod.rs` :6457-6527 | `recompute_ioport_ranges` → `ioport_ranges_for_root` → `tcb.allowed_io_ranges = ranges` | revoke-time recompute |
| `mod.rs` :2249, :6704, :6719 | `recompute_ioport_ranges()` callers | revoke door + T8b test paths |
| `space.rs` :6584 | `ioport_ranges_for_root` → `[Option<(u16,u16)>; 4]` | cap-space reader |
| `console/src/main.rs` :198 | comment mention only | non-reader |
| host mirrors | `r_sys_corr1` functional `Some((0,0))` (:197-207); `r_sys_audit1` re-aimed Option asserts; `r19_identity_a2` functional `Some((0,0xFFFF))`; `r_cap_audit1` recompute presence | test-side |

No `Vec<(u16,u16)>` mirror and no `(0,0)`-as-empty assumption
survives in source — the only `end > 0` hit is a comment at
scheduler.rs:2056 documenting the dropped guard; the only
`Some((0, *))` comparisons are positive assertions in the host pins.

## Findings

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|--------------------------------------------|------------------|
| F-SYS-REV-1-1 | note | `652b3163` subject line; `kernel/logs/solo-integration/a-sys-corr.cmd.txt` :88 (`PINS: +7 r_sys_corr1`) and :112 (`up from 3674`); `TRACK-U-NATIVE-USERLAND.md` `| a-sys-corr |` row (`+7 at lib.rs END`) | **The pin-count and base-count cells are wrong — `r_sys_corr1.rs` carries 8 `#[test]` fns, and the true base is 3671.** "+7" is claimed in the commit subject, the sidecar PINS field, and the ledger row; the file holds `f_sys_1_1`..`f_sys_1_5` + `stale_audit_pins_re_aimed` + `corrective_report_present` + `ledger_row_at_end_and_sidecar_fields` = 8 tests. The companion "up from 3674" doesn't reconcile either way: the merge's live count is 3679 = 3671 + 8 (static `#[test]` 3427→3435 on the merge; zero test-count deltas in any re-aimed file), and even at face value the arithmetic is internally inconsistent — 3674+7=3681≠3679. The gate verbatim itself (3679/0/19) is exactly right; the narrative cells feeding it are wrong. | corrective owner — fix the three "+7" cells and the "3674" base figure (+8 pins / up from 3671). |
| F-SYS-REV-1-2 | note | `docs/corr/A-SYS-1-CORRECTIVE.md` :36 (`~:2112`) + `TRACK-U-NATIVE-USERLAND.md` `| a-sys-corr |` row (`:2160`) vs actual `kernel/src/syscall/mod.rs` :2174 | **The CapRights survivor's census anchor is wrong in both corrective documents and self-collides inside the report's own table.** Report row :36 anchors `CapRights::from_bits(frame.r10 as u32)` at `~:2112` while row :37 lists `:2112` among the `as usize` width-preserving sites — the same line is claimed for two different census classes (at :2112 actually sits `let len = frame.rsi as usize`); the ledger row repeats a different wrong anchor, `:2160`. Actual site: `mod.rs` :2174 in the SYS_CNODE_MINT arm. The disposition itself (noted-covered `bits & ALL` mask decoder) is verified correct — the anchor is the defect: a reader looking up the cited line lands on a different class row of the same table. | corrective owner — fix the report census anchor and the ledger row anchor (:2174). |

## Per-fix verdicts

| audit fix | verdict | evidence |
|-----------|---------|----------|
| F-SYS-1-1 (six reply_recv legs propagate `SYS_ERR_IPC_COPYOUT`) | **VERIFIED** (DUPLICATE-OF-LANDED honest) | six `let rx_out_ptr = frame.r14;` legs :4146/:4236/:4399/:4462/:4625/:4687 each feed a typed `return SYS_ERR_IPC_COPYOUT;` :4160/:4253/:4412/:4479/:4638/:4704 — no leg falls through to `words[0]`; file census 8 returns + 3 `.rax =` delivery-leg writes |
| F-SYS-1-2 (r14=0 in the 3 delivery legs) | **VERIFIED** | :3536/:3948/:4004, each after its out-ptr bind; `frame.r14 = frame.r14` count file-wide = 0; no 4th `*_frame.r14 =` write anywhere in `kernel/src` |
| F-SYS-1-3 (seven-door sweep + RETYPE join) | **VERIFIED** | census table above — every decoder landed at its claimed anchor with arm-correct vocabulary; survivors exactly the two noted-covered sites + width-preserving `as usize` reads |
| F-SYS-1-4 (isr_cfg → MAX) | **VERIFIED** | :5398 `_ => return u64::MAX,`; `a-sys-corr (F-SYS-1-4)` marker present; zero `=> return 0` left in the arm |
| F-SYS-1-5 (`allowed_io_ranges` → Option) | **VERIFIED** | Option-churn census above — all 8 kernel touchpoints + host mirrors enumerated; `Some((0,0))` functional proof exists in `r_sys_corr1` :197-207 |
| A-SYS-1-1 (dead non-CALL arm marked unreachable) | **VERIFIED** | :3887-3892 `// a-sys-corr (A-SYS-1-1): unreachable —` bound comment present; arm already CALL-twin-aligned by ulib-r1-corr |
| A-SYS-1-2..-1-5 (report-only notes) | **VERIFIED dispositions** | A-SYS-1-2 contract-honest (r14 entry-validation absent on reply paths — sibling `validate_optional_user_output` is SYS_RECV-only, :459-470); A-SYS-1-3 posture documented; A-SYS-1-4 freeze-bound claim verified — `check-abi-freeze.sh` PASS means `shared/src/syscall_abi.rs` is byte-identical, so no comment could be added without breaking the freeze; A-SYS-1-5 design note stands |
| re-aimed `r_sys_audit1` ×5 + collateral ×9 (+2 count updates) | **VERIFIED ≥ strength** | every defect needle inverted to post-fix asserts; `Re-aim (a-sys-corr)` markers on all 5 finding tests + r37_6/r_virt_audit1/r_virt_corr/r_virt_r1_corr/r_virt_rev1/r19_identity_a2/r42_2/r42_6/r_boot_rev1; `r_mem_rev1`/`r_comp_rev1` count-field-only updates unmarked — acceptable (pure field updates, no assertion weakened) |
| recount | **VERIFIED** | re-run byte-exact at my tree: 248 files / 144,330 LoC / 558 lexical unsafe / 133 `asm!`; deltas +108 (mod.rs) + +3/+2 (sched) + +2 (cap) = +115 reconcile |
| gates | **VERIFIED** | verbatim at `879c5639`: `3679 passed; 0 failed; 19 ignored` + `PASS: frozen surface identical to committed manifest` — matches the sidecar verbatim; zero ancestry-pin failures |
| report-shape cells (axis 5) | **FINDINGS FILED** | "+7"/"3674" count cells → F-SYS-REV-1-1; CapRights survivor anchor `~:2112`/`:2160` → F-SYS-REV-1-2; every other cell verified — dispositions table vs code, census vs fresh grep, deltas, gates, ledger row shape |

## Residuals carried forward

- **slowpath-zero vs fastpath-preserve on peer r14**: the slowpath
  legs now write `0`; the fastpath delivery never touches the
  target's r14 (its target write-set is rax/rsi/rdi/rdx only), so a
  fastpath receiver keeps *its own* r14 (its out-ptr VA). Checked
  and discharged: r14 is input-only on receive, the defect was the
  *caller's* r14 echoing into the peer, and neither path can carry
  that now — `0` vs preserved-own are both benign and non-leaking;
  the audit explicitly blessed "clear the copy channel to 0" and the
  fix documents the divergence in-line (:3531-3535). Not a finding.
- The two noted-covered census survivors stand per disposition:
  `ipc_test` is `#[cfg(feature = "r01b-runtime-ipc")]`-gated;
  `CapRights::from_bits` is the `bits & ALL` mask decoder.
- The corrective's own flagged pre-existing feature-gate gap
  (`pci-program` + `iommu-program-confirm` missing
  `platform::wiring`, report :78-85) is outside this lane's scope —
  noted, not re-verified here.
- TCG not re-run on this lane (read-only review; equivalence
  re-verified from the corrective's sidecar).

## Evidence record

- reviewed at `879c5639` on `hoplite/parion-f1e092d0` — the merge
  boundary; `652b3163` is the corrective commit, `43582a78` the
  same-lane ledger-pin fixup.
- my-tree mechanical recount (identical to the corrective's claim):
  `find kernel/src user init bootloader shared -name '*.rs' | wc -l`
  → 248; `... -exec cat {} + | wc -l` → 144,330;
  `grep -rho 'unsafe fn\|unsafe {\|unsafe impl' kernel/src | wc -l`
  → 558; `grep -rhc 'asm!' kernel/src --include='*.rs' | paste -sd+
  | bc` → 133.
- gates at `879c5639` before this lane's own pins:
  `cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path
  kernel/tests/r01a-host/Cargo.toml --lib` → `test result: ok. 3679
  passed; 0 failed; 19 ignored` — matching the sidecar's verbatim;
  `tools/check-abi-freeze.sh` → `PASS: frozen surface identical to
  committed manifest`. This lane's +8 `r_sys_rev1` pins take the
  suite to 3706 total (3658 pass after the 29-pin ancestry
  fallout) — see `sys-rev-1.cmd.txt` for the post-pin tail.
- ancestry-pin fallout: the new `| sys-rev-1 |` ledger row breaks
  the 29 predecessor `ledger_row_at_end*` whitelist pins whose
  successor families don't admit `| sys` — standard review-lane
  fallout, named not fixed (full list in
  `kernel/logs/solo-integration/sys-rev-1.cmd.txt`): r_arch_audit1,
  r_arch_corr, r_arch_r1_corr, r_arch_rev1, r_boot_audit1,
  r_boot_corr, r_boot_r1_corr, r_boot_rev1, r_cap_r1_corr,
  r_cap_rev1, r_comp_audit1, r_comp_corr, r_comp_r1_corr,
  r_comp_rev1, r_ipc_audit1, r_mem_corr, r_mem_r1_corr, r_mem_rev1,
  r_sch_corr, r_sch_r1_corr, r_sch_rev1, r_ulib_audit1, r_ulib_corr,
  r_ulib_r1_corr, r_ulib_rev1, r_virt_audit1, r_virt_corr,
  r_virt_r1_corr, r_virt_rev1. At the merge boundary *before* this
  lane's files the full ancestry suite recorded 3679/0/19 —
  matching the corrective's sidecar verbatim.
- scope: `docs/reviews/REV-SYS-1.md`,
  `kernel/tests/r01a-host/src/r_sys_rev1.rs` ×8 pins (+ `pub mod
  r_sys_rev1;` at lib.rs END), one `| sys-rev-1 |` row at END of
  `## U-ledger`, `kernel/logs/solo-integration/sys-rev-1.cmd.txt`.
  Review lane: source untouched — findings reported, never fixed.
