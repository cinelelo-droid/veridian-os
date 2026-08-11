# WS2 — Boot failure triage at sealed baseline (552c5e7)

Date: 2026-08-11. Worktree: `veridian-os-i3ar2-wt` (exactly `552c5e7`).
Profile under test: `r02b-i3af-hpet-tsc-calibration` (the pre-R2 "diagnostic" admission
profile). Runs using the untracked font are labeled **unsealed-asset context**.
No code changes; no timeout tuning; evidence only.

## 1. Build causality (hard-build-dependency proof)

| Condition | Exit | Evidence |
| --- | ---: | --- |
| `kernel/src/font8x16.raw` quarantined | **101** | `error: couldn't read \`kernel/src/font8x16.raw\`: No such file or directory (os error 2)` (log `build-no-font.log`) |
| font restored (untracked, sha256 `cef40873…`, unsealed-asset context) | **0** | `build-with-font.log` |

→ The ignored font asset is a **hard build dependency** (`include_bytes!` at
`kernel/src/framebuffer.rs:35`). This is the WS1 supply-chain blocker; it does **not**
affect boot-time behavior.

## 2. Boot matrix (full serial logs; exit 124 = expected timeout kill)

Wrapper: `tools/run-r02bi3af-kvm.sh` (same runner as the committed evidence), flags
`-accel kvm -cpu host,migratable=off -machine q35 -m 256M -smp N -serial stdio -no-reboot
-no-shutdown <fat ESP> <OVMF_CODE_4M> <OVMF_VARS> -display none`, `timeout --foreground 90s`.
QEMU 10.2.1, host WSL2 kernel 6.18.33.2-microsoft-standard-WSL2, AMD Ryzen 5 7500F, KVM/svm.

| Cell | Result | `bootstrap timeout` | panic | full boot (llm) |
| --- | --- | ---: | ---: | ---: |
| smp1-run1 | clean boot | 0 | 0 | yes |
| smp1-run2 | clean boot | 0 | 0 | yes |
| smp1-run3 | clean boot | 0 | 0 | yes |
| smp2-run1 | **full boot (flake pass)** | 0 | 0 | yes |
| smp2-run2 | FAIL `PerCpuInitialized` | 1 | 1 | no |
| smp2-run3 | FAIL `PerCpuInitialized` | 1 | 1 | no |
| smp2-run4 | FAIL `PerCpuInitialized` | 1 | 1 | no |
| smp2-run5 | FAIL `PerCpuInitialized` | 1 | 1 | no |
| smp4-run1..5 | FAIL `PerCpuInitialized` (5/5) | 1 | 1 | no |

smp=2 fails **4/5**, smp=4 fails **5/5**, smp=1 clean **3/3**. Controlled reproduction
triple (exact committed-diagnostic flags: same runner, features, `-smp 2`, `--timeout 90`,
same QEMU args): smp2-run2/3/4 → **3/3 reproduced** the failure.

Representative failing lines (smp2-run2):
```
[R02A1] stage sequence=12 logical_cpu_id=1 apic_id=1 stage=PerCpuInitialized online_mask=0x1 started_mask=0x3 ready_mask=0x1
[R02BI3A] bootstrap timeout classified clock=invariant-tsc logical_id=1 apic_id=1 attempt_epoch=1 stage=PerCpuInitialized elapsed_us=250000 deadline_us=250000
[SMP] ERROR: Timeout booting AP Core 1! Diagnostic flag: 5
Message: [R02BI3A] post-INIT deadline timeout is terminal; slot quarantined
Message: per-CPU AP must publish scheduler readiness once: WrongState
```
The AP reaches `PerCpuInitialized` at exactly `elapsed_us=250000 == deadline_us=250000`;
the BSP's **unconditional terminal store** (`fail_terminal`) then capsizes the slot the AP is
still advancing through (AP `advance_ap` fails `WrongState`). Identical to the committed
`diag/CLASSIFICATION.md` finding at the sealed baseline.

## 3. Environment factor sweep (one variable at a time, smp=2)

| Variant | Delta vs control | Result |
| --- | --- | --- |
| control | — (exact committed flags) | FAIL `PerCpuInitialized` |
| tcg | `-accel tcg -cpu max,migratable=off` | **full boot** (no timeout) |
| pc | `-machine pc` (i440fx) | FAIL `PerCpuInitialized` |
| qemu64 | `-cpu qemu64` | **full boot** (no timeout) |
| hostplain | `-cpu host` (no `migratable=off`) | **full boot** (no timeout) |
| shortto | 30 s wrapper timeout | FAIL `PerCpuInitialized` (kernel panic reached; then 124) |

Interpretation: the failure fires only when the kernel uses the invariant-TSC timing path
(`migratable=off` unmasks invtsc; qemu64/TCG/plain-host lack it). Under timing variants the
AP clears the 250 ms boundary and the boot succeeds. → the trigger is **timing/deadline
exposure inside the kernel**, not a backend scheduling failure (the AP demonstrably runs in
every failing run — `[R02A1]` stage lines advance to `OnlinePublished`, diag byte 5).

`exit 124` semantics: `timeout --foreground` sends SIGTERM after N s; for a monolithic
kernel that idles after boot, 124 is the expected terminal status (identical to the
committed R2 `cmd.txt` sidecars: `iter*_exit_status=124, timeout_status=timed_out`).

## 4. Cross-comparison vs committed successful R2 logs

Same wrapper, same QEMU flags, same host, same sealed baseline — the **only** difference is
the admission feature (`r02b-i3af-hpet-tsc-calibration` here vs `r02b-i3ar2-linearizable`).

| Source | Profile | smp=2 | smp=4 |
| --- | --- | --- | --- |
| WS2 this session | I.3A-F (pre-R2) | 1/5 pass (flake), 4/5 FAIL | 0/5, 5/5 FAIL |
| Sealed R2 matrix (committed) | R2 linearizable | **3/3 PASS** | **3/3 PASS** |

Committed R2 log hashes (verified intact): smp2 `14874882…` `b08d6dfc…` `bade02f6…`;
smp4 `47a57150…` `c9833381…` `5fd6fbb9…`. Their `cmd.txt` sidecars show identical QEMU
arguments to WS2's runs.

## 5. Classification (mandated output)

| Question | Answer |
| --- | --- |
| Root-cause class | **deadline exposure — kernel-side post-INIT admission race in the pre-R2 I.3A-F profile** (BSP's unconditional `fail_terminal` store races AP progress at the exact 250 ms boundary). Not asset/build (build OK with font present; font is build-only). Not a generic environment/QEMU fault (reproduces 4/5 and 5/5 under exact committed flags; disappears under non-invariant-TSC timing variants → timing-dependent kernel bug). Not firmware/MADT mismatch (consistent discovery in all variants; i440fx also fails). Not missing-I.3B topology (single-AP identity `logical_id=1 apic_id=1` is correct; topology identity is not the trigger). |
| Must R2 be reopened? | **No.** R2 (`r02b-i3ar2-linearizable`, sealed at `552c5e7`) resolves the failure via CAS-arbitrated admission (6/6 committed PASS, identical environment). |
| Is I.3B required to fix the boot failure? | **No.** I.3B (logical-topology identity) is an orthogonal I.1-debt item; it does not gate this boot outcome. |
| Is the font blocker causal? | **No** — hard *build* dependency only (WS1 resolves it); zero boot-time causality. |
| Full diagnostic log hashes | `ws2/LOG_HASHES.sha256` (21 logs: 2 build, 13 matrix, 6 sweep) + committed R2 reference hashes. |
