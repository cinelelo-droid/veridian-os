# LEDGER-PHASE2 — Phase 2 running ledger (the sealed Phase 1 ledger at
# kernel/logs/ws4/closure/LEDGER.md is NOT edited — LEDGER-HYGIENE-1 remains
# an architect decision).

| ID | Date | Type | Entry |
|---|---|---|---|
| BUNDLE-DEV-1 | 2026-08-16 | deviation-record | The initial defensive PMM stack-reservation hunk landed inside S7 WIP commit 4810d92 (halt-state preservation during the C-1 red-run investigation). Completed and superseded by S7a (commits acb61ac, c6fa795, 9222d5a, S7a-5) which completes the whole reservation class. No history surgery performed (per operator guardrail). |
| EVIDENCE-LOSS-1 | 2026-08-16 | evidence | Session-local bisect logs (/tmp/p2-rr/**) lost to a WSL tmpfs recycle before S7a start. Canonical record: S7-BLOCKER.md bisect ledger + committed investigation/RED-lapic-storm.log. No fabricated replacements. |
| PHASE1-MEM-1 | 2026-08-16 | inherited-defect | Latent Phase 1 memory-management defects (PMM trusting contradictory Usable labels; 256 KiB boot stack under-provisioning) — full analysis and fix: ADDENDUM-PHASE1-MEM.md. |
| HOOK-INFRA-1 | 2026-08-14 | closed-false-alarm | (carried from intake record) require-plan.sh / require-approved.sh present and wired at user-level ~/.claude (Windows) / settings.local.json; the Phase 2 verification "absent" finding was a WSL $HOME path-scoping miss. |
| HOOK-INFRA-2 | 2026-08-16 | follow-up | Stop-hook is keyed to .claude/APPROVED presence in session cwd, not phase content; must be made phase-aware before any campaign relies on it (operator follow-up; not relied upon by this campaign). |
| LEDGER-HYGIENE-1 | 2026-08-16 | architect-item | Sealed Phase 1 ledger lacks a HOOK-INFRA-1 row; sealed ledger must not be edited — architect decision (carried). |
| DANGLING-13 | 2026-08-16 | hygiene | 13 dangling commits in the kernel MAIN repo, all pre-closure; do NOT prune without architect approval (carried; untouched). |
| C-7 | 2026-08-16 | condition-record | Reserved-ranges fail-closed (verified at S9 / 98b48b4). Four host tests in `kernel/tests/r01a-host/src/phase2_tests/pmm_reservation.rs`: (1) `c7_fully_reserved_region_yields_no_frames`; (2) `c7_multiple_adjacent_and_overlapping_reservations_all_excluded` (union excluded); (3) `c7_unaligned_reservation_clamps_to_whole_pages`; (4) `c7_many_nonusable_labels_beyond_any_fixed_cap_are_all_applied`. Bootloader additionally refuses on reservation capacity-exceed (bootloader/src/main.rs:186,219). Fail-closed semantics: no reserved frame is ever handed out. |
| C-8 | 2026-08-16 | condition-record | IOMMU-unit ownership vacuous at Phase 2 (hardware unit set EMPTY — no DMAR/IVRS parsing; DMA authority expressed type-level only via fail-closed `platform/broker/authority.rs`) + `PHASE2_STATE` `spin::Once` one-shot install race-free (single-threaded BSP boot hook, get()-only post-init). Full record: `s8/OWNERSHIP-AUDIT.md` C-8 ADDENDUM. Phase 3 MUST re-prove 5.1 with real units before any realization. |
| FMT-REGRESSION-1 | 2026-08-17 | deviation-record | `cargo fmt --check` was rc=1 at S7a despite `s7a/GATES.md` G2 asserting rc=0 — one site at `bootloader/src/main.rs:188` (single-line `log::info!`), introduced at acb61ac0003831e2b60f8241963b0544f8aa4728 (S7a-2), still present at b37de8030e914b20523d455ddacf2478eecdee93 (S7a-5, "ALL GATES GREEN"). Found by S14 reviewer (F-1, blocking). Repaired at f78183b11d6439326e8058f077625cdad3161bf2 (single-site `cargo fmt`); re-asserted `cargo fmt --check` rc=0 + both kernel builds + bootloader `x86_64-unknown-uefi` rc=0. Original G2 text preserved; correction note added in `s7a/GATES.md`. |

## Commit map (full hashes — S1–S12 snapshot, 22 commits)

```
d79b3b2e165c3979f9da1d2dd29d5eff73b824aa  docs(phase2): S1 PLAN-PHASE2-IMPL ultrathink planner record
5d4d00047fa9d52860ea2764cc20c7f0711045c3  docs(phase2): S1a operator conditions C-1..C-6 + enforcement
3f64e060c92f3db8d4b70c41891886a289ef27c6  docs(phase2): S2 sandbox provenance + frozen merge map (MERGE-MAP.md)
0c3e855bb798c1ec0330e16dd039984ec22f8692  chore(phase2): S3 fmt hygiene baseline + C-1 gate GREEN
876ac108413cb432ef876e9ed3c00fd1390e0d31  feat(phase2): S4 port Platform Model into kernel/src/platform
a4fe0b81648511d99a7eeae17111077c55181d79  test(phase2): S5 PlatformManifest post-construction immutability proof
02703f56badbf3844d4b9b808ec89b5205711d01  feat(phase2): S6 port Device Broker + C-2 gate GREEN
449be90b4e9ebc79673a9c47564da4986f7df697  docs(phase2): S6a MERGE-MAP section 7 (broker as-executed adaptation record)
4810d9231b717fb2129e474c31f9a200667aea34  feat(phase2): S7 WIP — MADT wiring + golden/negative GREEN; BOOT GATE RED (blocker reported)
91fd8ff4de5270f55386d942d100041ee782d41c  docs(phase2): S7a planner section — bootloader-reservation correction scope
acb61ac0003831e2b60f8241963b0544f8aa4728  feat(phase2): S7a-2 bootloader records explicit physical reservation ranges
c6fa79561dd4860ed6dd0adecc99281b4f1ad7eb  feat(phase2): S7a-3/4 kernel PMM defense-in-depth + double-alloc audit + host synthetic test
9222d5ab340a31cce4a160e0fbd17c39d085eca7  style(phase2): S7a-3b rustfmt pass on pmm.rs
b37de8030e914b20523d455ddacf2478eecdee93  fix(phase2): S7a-5 complete reservation class + stack provisioning — ALL GATES GREEN
c67002702b76d7e55081c21b35f4a5a06e2f41ed  feat(phase2): S8 broker ownership before user-space — proofs 5.1-5.4 GREEN
98b48b463ad57ade335add944165b422b4feea8c  feat(phase2): S9 accounting + C-7 reserved-ranges fail-closed + C-8 records
7f0da1d924bf2c926a796e4531883f84980a0b1a  style(phase2): S9a fmt pass on pmm.rs iterator chain
d7ab8ead37ba5e2f069e528f505e611b3593312d  chore(phase2): S9 remove patch script post-use
a6bef17983b1374fddfe372565479e4e49fa3f2c  test(phase2): S10 WS4-CANON-1 boot matrix 23/23 GREEN
f6a8dc0dc4d289b76871491f147ddd6067554c3e  fuzz(phase2): S11 retargeted libfuzzer-sys harnesses — C-4 GREEN, 0 crashes
e93ec3bcfe40b60454d2bef1596cab75269fd20b  feat(phase2): S12 cross-platform validators (tools/validate_phase2.{sh,ps1})
5158b4aa4a5811e691da3570178f11f2f2ee29bf  test(phase2): S12 validator evidence — bash + PowerShell 5.1, 16/16 PASS
```

Later commits (after this S1–S12 snapshot):
```
84af395c7e7d35a870cc7addb7e447f9cdfa5315  feat(phase2): S13 evidence hygiene — MANIFEST.sha256 + ledger C-7/C-8
e9f6d82d89f84f0206314f45eaa0e4b96c0e602e  chore(phase2): S14 C-5 — snapshot Phase 1 APPROVED before refresh
f78183b11d6439326e8058f077625cdad3161bf2  fix(phase2): S14 CA-1 — repair S7a G2 fmt gate (FMT-REGRESSION-1)
```

## C-6 Cargo.lock drift (re-verified at S13)

- Root `Cargo.lock` is **unchanged** from 8fcb32f (`git diff 8fcb32f..HEAD -- Cargo.lock` = empty).
- The only lockfile delta in the Phase 2 tree is `kernel/tests/phase2-fuzz/fuzz/Cargo.lock` — a **new** lockfile for the self-contained S11 fuzz workspace (declared in S11/S13). No `iommu-program` token anywhere in any lockfile/Cargo.toml (validator CHECK-12b).
