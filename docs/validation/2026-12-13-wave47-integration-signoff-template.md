# Wave 47 integration sign-off — template

Status: TEMPLATE, prepared by Lane 8 (Verification) before integration.
Nothing in this document is a sign-off until the integrator fills every
`MEASURED:` field on the integrated tip and each role signs the table in
§7. Lane-tip evidence does not transfer to the integrated line.

- Base: `solo-integration` at `b7e0cbf0c` (wave 46 tip; r01a 2342,
  vfs-core 1430, shared 155; TESTED only, never booted on that line).
- Merge order (Lane 8 rehearsal, `git merge-tree` simulation):
  **2 → 5 → 8 → 7 → 4 → 3 → 1 → 9 → 6**. Seven clean merges, exactly
  two conflict points (see §3). Re-verify every lane tip immediately
  before merging; prep/doc commits were still landing when this template
  was written.
- No push and no merge into the default branch without Leo's explicit
  authorization. Integration target is the designated integration
  branch only.

## 1. Lane tip snapshot (re-verify before merging)

Snapshot at template preparation (2026-12-13, counts vs `b7e0cbf0c`):

| Lane | Branch | Tip | Commits | Frozen? |
|---|---|---|---|---|
| 1 Shell/UX | `orch47/lane1` | `d5310667d` | 11 | wave47 frozen + wave48 prep docs |
| 2 VFS | `orch47/lane2` | `926319c63` | 17 | wave47 frozen + wave48 prep docs |
| 3 Proc/IPC | `orch47/lane3` | `73e45147b` | 5 | frozen + stack-reuse fix + prep |
| 4 Linux boot | `orch47/lane4` | `d4a0cb498` | 5 | frozen |
| 5 Bridge | `orch47/lane5` | `9e99a0dfb` | 22 | frozen + wave48 prep/decisions |
| 6 Boot/QEMU | `orch47/lane6` | `42074e310` | 4 | first-boot delivered; SYS_RETYPE fix in flight — tip WILL move |
| 7 Security | `orch47/lane7` | `c46acb7b1` | 8 | frozen + wave48 prep docs |
| 8 Verification | `orch47/lane8` | `4411eb74c` | 2 | this template adds one doc commit |
| 9 CI/E2E | `orch47/lane9` | `f4574b44f` | 15 | check-all 9/9; pre-push tier0+1 in flight — tip may move |

MEASURED (integrator, at merge time): final tip per lane ______;
total commits merged ______; merge commits created ______.

## 2. Per-lane verdicts (Lane 8 independent verification)

Verdicts below are Lane 8's pre-integration verification of lane diffs
against base `b7e0cbf0c`. They confirm lane-tip claims only; §5 gates
and §6 boot must re-prove the integrated tree.

| Lane | Verdict | Evidence summary | Ressalvas |
|---|---|---|---|
| 1 Shell | CONFIRMED | `CAT_MAX_READS=2048`, `LS_MAX_ENTRIES=2048` bounds host+guest; leading/trailing space strip with `echo` payload preserved; help lists exactly the 7 dispatchable verbs; `ps`/`cap` honestly labelled static/init-known; telemetry VA single source + layout const-asserts; control-byte paths refuse `InvalidPath`. No authority increase. | Pin flips owed (§4). Honest file/dir at exactly 2048 reads/entries + EOF errors `Io` (irrelevant vs real caps). Guest typed server errors still collapse to conditional notice (wave48 plan). |
| 2 VFS | CONFIRMED test-only + harness bound | Serve-queue coverage: write/seek/stat refusals, stale handle no-alias, directory lifecycle, path traversal clamped at root, rename edges, unlink/rmdir while open, capacity caps atomic, malformed wire frames fail-closed. Only non-test change: pump `frame_count` bound mirroring guest `VFS_SERVER_MAX_FRAMES=130`. Full suite 1439/1439 on lane tip. | Census flip vfs 1430→1439 (§4). Runtime guest-unobserved. |
| 3 Proc/IPC | CONFIRMED | Retype watermark rollback on refusal; `create_root_cspace`, frame-map (both doors), copy/mint/move/deposit, `MAP_ANON`, TCB_CONFIGURE stack-reconfigure leak classes closed with structural rollback; F1 spawn headroom worst case 4223 B (~0.1% of 4 MiB untyped). Stack-reuse PTE check (`translate(stack_va)==Some(old_phys)`, fail-closed, zero mutation) landed after Lane 8 ressalva. | Stale `UntypedMemory::watermark` doc to update. `free_retyped_object` silent no-op is defensive. Kernel ELF changes; wave46 pins do not transfer. |
| 4 Linux boot | CONFIRMED, KVM BLOCKED | VMX timer-wake parity with SVM; shared `LinuxPicPitState`, real ICW1–ICW4 sequence, SVM value heuristic deleted; first-unsupported + exit-budget reporting parity; Lane 8 ressalvas closed (ICW1 `0xff` fail-closed divergence documented, VMX PIT latch parity, stale-injection clear). | No `/dev/kvm`; TCG exposes no VMX/SVM. Linux has NOT booted to `/init`; no compatibility claim. Wake runtime-unvalidated. |
| 5 Bridge | CONFIRMED, preparation not runtime | Pure additive validators: `check_tail_fit`, `check_op_frame_lengths` (precedence §5 op-space → §2 oversize → tail cap → cross-field fit), exhaustive §6 mappings without wildcard arms (`vb_op_error_code`, `vb_bound_err_code`, `vb_frame_len_err_code`, `vb_version_error_code`, `vb_route_error_code`), `TailExceedsPayload`. Dispatch unchanged; no call site yet (codec ADR-0016 deferred). | Census flips (§4). Record in dashboard as preparation, not wired functionality. |
| 6 Boot/QEMU | BOOTED on lane tip; integrated line NOT YET | First real TCG boot: bootloader → kernel (BootInfo, PMM/VMM self-tests, ACPI, scheduler, userland transition) → init spawned/scheduled, `[init-rx] receiver online`. Blockers fixed: KVM-hardcoded runner, missing exec bits, ELF `MAX_LOADED_PAGES` 512→2048. Serial log 197 lines, sha256 `705d51ef…`, sidecar `backend=LINUX-TCG accel=tcg cpu=max`. NOT interactively validated. | Next blocker: init IPC bootstrap `SYS_RETYPE` usable-RAM predicate (fix in flight; Lane 7 review checklist applies — provenance-on-mint preferred, no predicate removal/special-casing/AcpiReclaimable widening, `SYS_VSPACE_MAP_FRAME` consistency, negative tests). Tools conflict with Lane 9 (§3). TCG needs ~300 s timeout. |
| 7 Security | CONFIRMED | Dedicated cspace roots: AI daemon slot 87, KB driver slot 94, LLM workers 3650–3652 (locals 1/2); grant excess reduced (scratch `0xFFFF_FFFF`→`RW\|GRANT\|REVOKE`, echo registry WRITE-only, VirtioDevice RW); registry per-client badges + owner-check before capacity in both registries (`NOT_OWNER`); llm receive-theft closed (slot 3 RW no GRANT, slot 4 send-only). Slots collision-free, fail-closed chains, no rights increase anywhere in diff. | Runtime legs code-proven only. Residuals: send-access proliferation until attenuated mint; vspace 0 sharing (cap isolation ≠ memory isolation); second VFS client needs distinct badge + reply endpoint. |
| 8 Verification | — | Wave46 F1 claims independently confirmed (root 2103, locals 1/2, serve renumbered, grant shape, censuses); stale pre-F1 pin headers corrected; cross-verification of Lanes 1–5, 7, 9; merge rehearsal. Pins executed 4/4 once load dropped (earlier OOM was resource, not code). | r01a total 2342 never re-confirmed by full execution pre-integration — integrator gate must measure, not assume. |
| 9 CI/E2E | CONFIRMED | `--accel auto\|kvm\|tcg` runner/harness (explicit kvm fail-closed, tcg `-cpu max`, truthful sidecar); `check-inv-sym-parity` toolchain discovery; `MISSING-NEGATIVE-CONTROL` rc=2 honesty (assist crate absent — do not fabricate tables); `tools/check-all.sh` 9 gates PASS/FAIL/INCOMPLETE semantics, full matrix 9/9 on lane tip; D1 `--check-pin`; evidence-anchoring sweep (serial parser LF-only, verify/matrix markers line-anchored, forged single-line logs refused, real logs still pass). | Census flips (§4). Stricter gates may fail old logs with unanchored markers — that is the point. ESP pin drift expected (§5). |

## 3. Conflict resolution record

Expected exactly two conflict points in the recommended order:

1. `kernel/tests/r01a-host/src/lib.rs` (at Lane 4): append-append —
   **keep both** module registrations (`lane8_wave47_verify_pins` and
   Lane 4 linux pins). Order irrelevant.
   MEASURED: resolution ______; both modules present: yes / no.
2. Tools L6×L9 (at Lane 6): keep **Lane 9's interface**
   (`--accel auto|kvm|tcg` validated flag forwarded harness→phase2→
   runner). Per file: `run-r02bi3ar2-kvm.sh` take L9 wholesale (L6 env
   vars only as fallback defaults if wanted; never two selection code
   paths); `first_boot_harness.sh` take L9; `test_first_boot_harness.sh`
   take L9 (drop/rewrite L6 env-var grep section);
   `phase2_boot_run.sh` auto-merge, keep L6 exec bits on both scripts.
   Lane 6 non-tools remainder (ELF cap, boot evidence doc) merges clean.
   MEASURED: resolution ______; exec bits preserved: yes / no.

Auto-merged but verify by gate, not eyeball: `init/src/main.rs`
(L1 shell + L7 roots/badges), `kernel/src/syscall/mod.rs`
(L3 rollbacks + L7 VirtioDevice rights), `spawn_validation_tests.rs`,
`lane8_wave46_sec_pins.rs`.

MEASURED: unexpected conflicts ______; resolutions ______.

## 4. Census flips (integrator commits, after merges)

- [ ] vb_decide pins 155→**168**: `lane8_wave35_pins.rs:704`,
      `lane8_wave38_pins.rs:149`, `lane8_wave39_pins.rs:136`
      (message wave47 +13).
- [ ] Derivations `155 - 31 == 124` → **`168 - 44 == 124`**:
      `lane8_wave35_pins.rs:712`, `lane8_wave39_pins.rs:137`.
      (vb_frame_bounds 6→17 and shared 155→224 have no census pins;
      Lane 5 r01a delta +24 via `#[path]` includes.)
- [ ] vfs-core 1430→**1439**.
- [ ] Serial markers 69→**76**; anchored-evidence fixture **48/48**
      (not 49 — arithmetic corrected by Lane 9).
- [ ] First-boot fixtures 62→**66**.
- [ ] Cat-arm break census 4→**5**
      (`lane8_wave44_sec_strand_paths_cat_breaks_pin`).
- [ ] Wave30 shown-token pin: tab lines now refuse `InvalidPath`
      (`lane8_wave30_shown_token_vs_split_args_pin`).
- [ ] Zero-root census: cspace-zero 10→8, both-roots-zero 8→6,
      distinct zero TCBs 7→5 (validation-only remainder).
- [ ] Dashboard wave47 entry: vb_decide 168, vb_frame_bounds 17,
      shared 224, vfs 1439, serial 76, fixtures 66/29/76/76/48,
      r01a total MEASURED (not assumed), boot status per §6.
- [ ] Stale docs: `UntypedMemory::watermark` monotonicity comment.

MEASURED: flips applied in commits ______; any pin that disagreed
with its flip value ______.

## 5. Gates on the integrated tip (all must be measured)

Run cheapest-first; record command, result, and log path for each.
INCOMPLETE is never PASS. A fixture flake under load gets exactly one
re-run; a second failure is a failure.

| # | Gate | Expected | MEASURED result / log |
|---|---|---|---|
| 1 | `tools/check-all.sh` (9 gates) | 9 PASS / 0 FAIL / 0 INCOMPLETE, rc=0 (first-boot 66, s10 29, phase4-esp 76, serial 76, anchored 48, abi-freeze, cspace-slots, inv-sym-parity, image-pin `pin=match`) | ______ |
| 2 | `tools/check-all.sh --with-self-test` | rc=2 `MISSING-NEGATIVE-CONTROL` expected until assist crate lands; discrimination legs PASS | ______ |
| 3 | shared suite | 224 passed / 0 failed | ______ |
| 4 | `veridian-vfs-proto --lib` | 1439 passed / 0 failed | ______ |
| 5 | r01a host suite full (wrapper, lane-local/serial target; shared target is E0152-contaminated) | total MEASURED ______ passed / 0 failed; delta vs 2342 accounted per lane | ______ |
| 6 | Bare-metal builds: init, kernel, kernel `--features hypervisor-linux-smoke,linux-guest-embedded-payload`, llm_agent, registry, libveridian | all rc=0; kernel/init sizes + sha256 recorded (wave46 pins do NOT transfer) | ______ |
| 7 | D1 image pin | `build-image.sh --check-pin` `pin=match`, sha256 `e4af856c…`, 8388608 B | ______ |
| 8 | ESP pin | drift EXPECTED (init/llm_agent changed); re-pin only from canonical staged build, digests recorded deliberately | ______ |
| 9 | Serial fixtures after rebuilds | green, or every delta explained | ______ |

Known environment traps (do not rediscover): host suites must run
outside workspace `.cargo/config.toml` build-std scope (E0152);
`/tmp` is a 512 MiB tmpfs; shared `CARGO_TARGET_DIR` lock contention
and build-std contamination — use dedicated targets; rustup component
conflicts from concurrent installs (clippy may be absent; restore when
lanes idle); `CARGO_BUILD_JOBS=2` on this 4-CPU host.

## 6. Boot evidence (integrated line)

Lane 6's boot proves its lane tip, not the integrated tree. The
integrated line is BOOTED only when this section is filled from a
post-merge run judged by anchored serial markers — a forged or
substring-matched log is not evidence, and timeout exit 124 alone is
not a pass.

- [ ] Command: `tools/first_boot_harness.sh --accel tcg --run-id ______ --out ______`
      (or documented equivalent; TCG timeout ~300 s).
- [ ] Sidecar truthful: `backend=LINUX-TCG accel=tcg cpu=max` ______.
- [ ] Serial log path + sha256 + line count: ______.
- [ ] Furthest anchored markers reached (verbatim): ______.
- [ ] Init bootstrap past `setup_bootstrap_ipc_endpoint`: yes / no.
      If no, exact refusal line: ______.
- [ ] Shell prompt / interactive input observed: yes / no.
      (INTERACTIVELY VALIDATED only if real input was driven and
      answered; otherwise claim BOOTED at most.)
- [ ] Panics / first unsupported exit-port-MSR: ______.
- [ ] Claim granted by this evidence (circle exactly one):
      TESTED / BOOTED / INTERACTIVELY VALIDATED.
- Linux guest: NOT BOOTED to `/init` (KVM BLOCKED) unless a KVM host
  run with UART `/init` marker is attached here: ______.

## 7. Sign-off

| Role | Name/agent | Verdict (APPROVE / REQUEST CHANGES / REJECT) | Date | Notes |
|---|---|---|---|---|
| Integrator / Chief Architect | ______ | ______ | ______ | ______ |
| Lane 7 Security (retype fix + roots/badges) | ______ | ______ | ______ | ______ |
| Lane 8 Verification | ______ | ______ | ______ | ______ |
| Lane 6 Boot (serial evidence) | ______ | ______ | ______ | ______ |
| Leo (push / default-branch authorization) | ______ | ______ | ______ | push authorized: yes / no |

## 8. Ressalvas carried into wave 48 (not integration blockers)

- R1 SYS_RETYPE usable-RAM predicate: fix must satisfy Lane 7
  checklist (provenance preferred; negative tests N1–N20).
- Runtime legs code-proven, guest-unobserved: AI/KB/LLM roots, badge
  delivery + owner replace, send-only lookup, echo/virtio probes,
  F1 headroom at boot instant.
- Send-access proliferation until registry attenuated mint
  (design `0813fd9d3`); badge = identification, not authentication.
- vspace 0 sharing for AI/KB (F1 precedent): cap isolation is not
  memory isolation.
- F-GC-2 remote OPEN; SMP/KVM unvalidated; Linux `/init` unreached.
- Persistence boundary arrives wave48 (Option B sector RPC decided;
  D2 after first slice; two-boot proof required before any claim).
- Bridge codec ADR-0016 deferred; validators have no call site.
  Architect decisions D4/D6–D10/D12 recorded; stage 1 unblocked
  subject to ADR precondition.
- Shell: write door + typed guest errors planned; live `ps` via
  curated READ grants (`SYS_TCB_QUERY=51` design), telemetry table
  rejected.
- Evidence debt: `MISSING-NEGATIVE-CONTROL` until assist crate lands;
  ESP re-pin; pre-push gate tiers 2–3.
