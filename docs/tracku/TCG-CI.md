# TCG-CI — wiring the boot-smoke gate into CI (feat/tcg-ci)

Decision record for running `tools/check-boot-smoke.sh` in CI.

## The decision

`.github/workflows/tcg-smoke.yml` runs the TCG boot-smoke gate on
**every push** (`branches: ['**']`) and every `pull_request`. The gate
script itself is untouched — its marker lists, mode detection, and
exit-code contract stay pinned by `r_tcg_gate*`.

The OPTIONAL status the tcg-gate lane pinned was always scoped to "not
wired without an orchestrator decision" — this lane is that decision.
`tools/check-abi-freeze.sh` still never invokes the gate (re-pinned by
`r_tcg_ci`), and TCG-GATE.md's local-OPTIONAL semantics are unchanged.

## Why a dedicated workflow, not a host.yml job

* **Trigger policy.** host.yml gates `push` on `main`/`master`/
  `hoplite/**` only — matching the merge tip. Lanes push lane branches
  (`feat/*`, `corr/*`, `rev/*`, ...) and the orchestrator merges; a
  hoplite-scoped TCG job would only fire *after* the runtime defect
  lands. The every-push trigger gives the lane itself CI evidence.
  Widening host.yml's `on.push.branches` would widen all four host
  jobs, not just the new one — the TCG job gets its own file instead.
* **Blast radius.** A TCG-harness flake (QEMU/OVMF image drift on
  `ubuntu-latest`) must not block the host suite. Separate workflow,
  separate failure domain, separate re-run.

## Job shape

| Knob | Value | Why |
|---|---|---|
| Runner | `ubuntu-latest` | Same as every existing job. TCG-only — the script pins `-accel tcg`, so no KVM dependency either way and CI output is byte-comparable to lane evidence runs. |
| Deps | `apt-get install qemu-system-x86 ovmf binutils` | The script's HARNESS-FAIL preflight requires `qemu-system-x86_64`, the OVMF 4M pflash pair (`/usr/share/OVMF/OVMF_{CODE,VARS}_4M.fd`), and an objcopy (`llvm-objcopy` resolves first; `binutils` is the fallback). python3 is preinstalled. |
| Toolchain | `nightly-2026-09-02` + `x86_64-unknown-none`, `x86_64-unknown-uefi` | Same pinned nightly; the **uefi** target is new — the gate builds `veridian-bootloader`, not just kernel/userland. Missing it is a HARNESS-FAIL, not a boot fail. |
| Boot budget | `--timeout 1200` | The 900s default was measured on lane hardware; a shared-hosted runner gets 20 min of TCG slack. Build time is outside this bound — the job-level `timeout-minutes: 60` covers cold builds. |
| Evidence | `actions/upload-artifact` on `if: failure()` | Ships `target/runs/boot-smoke-*/` — `serial.log` (the wire), `build.log`, and the `boot-smoke.cmd.txt` sidecar (`stop_reason`, `marker_missing=`). Success uploads nothing; the green job *is* the evidence. |
| Cache | cargo registry/git + `target` | The release build of bootloader + kernel + init + every manifest member dominates wall-clock; a warm `target` cuts it to seconds. |

## What this does and does not prove

A green run proves the merged tree boots to a serving prompt under TCG
— the runtime-only defect class (slot collisions, rights ceilings,
starvation) now has a gate. It does not prove the script is correct —
that is pinned by the `r_tcg_gate*` host suite the script's markers are
bound to. And it is a smoke gate, not a soak: one boot, one profile,
default manifest members only.
