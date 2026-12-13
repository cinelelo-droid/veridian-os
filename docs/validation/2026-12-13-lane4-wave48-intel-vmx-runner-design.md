# Intel VMX runner branch — design + fixture plan (wave48 prep2, Lane 4)

Status: **implemented wave48** (`tools/linux_kvm_vendor.sh` +
runner branch + `tools/test_run_qemu_linux_kvm_vendor.sh`, 23 cases /
24 asserts green; runbook SS0 updated). No Intel attempt made, Linux has not booted to `/init` on either backend,
KVM remains BLOCKED on the current host (no `/dev/kvm`). This is the
change the KVM runbook
([2026-12-13-lane4-wave48-kvm-linux-init-runbook.md](2026-12-13-lane4-wave48-kvm-linux-init-runbook.md)
§0) requires to land and be fixture-tested *before* an Intel host
attempts the runbook — no ad-hoc flag hacking during the attempt.

## 0. Why only the runner needs to change

Verified in-tree at `396c1066e`:

- The kernel already dispatches by vendor:
  `kernel/src/arch/x86_64/hypervisor/mod.rs` `probe_auto()` /
  `launch_linux_guest_smoke()` — Intel+VMX → VMX backend,
  AMD+SVM → SVM backend, anything else `Unsupported`.
- `hypervisor-linux-smoke` pulls `hypervisor` = `hypervisor-vmx` +
  `hypervisor-svm` (`kernel/Cargo.toml:101-105`), so both backends
  are compiled into every smoke build; no feature change is needed.
- The VMX Linux path exists and states its requirements up front:
  `vmx::launch_linux_guest_smoke()` refuses with
  `MissingEptCapability` unless EPT **and** unrestricted guest are
  present, and `Ept::new()` additionally requires 4-level EPT walk
  and write-back EPT memory type.

`tools/run-qemu-linux-kvm.sh` (575 lines) is the only AMD-only layer.
Exactly three sites hardcode SVM:

| # | Site | Today |
|---|---|---|
| 1 | KVM preflight (~lines 148-168) | requires host flags `svm npt nrip_save`, greps `kvm_amd` in `/proc/modules`, reads `/sys/module/kvm_amd/parameters/nested` |
| 2 | `make_qemu_args()` (~line 510) | `cpu_model="host,+nx,+xsave,+svm,+npt,+nrip-save"` for every KVM mode |
| 3 | Linux smoke gate (~lines 558-565) | after the probe run, greps the probe log for SVM `np=true` / `nrips=true` (CPUID `0x8000000A`) and dies otherwise; log text says "Linux VMRUN requires nrips=true" |

Consequence: on an Intel host *every* KVM mode of this runner
(`--hypervisor-probe`, `--hypervisor-smoke`, `--linux-guest-smoke`)
dies in preflight with `Missing host CPU flag: svm`, before QEMU is
even constructed. Only `--userland-kv-smoke --accel tcg` runs, and
TCG exposes neither VMX nor SVM to the guest, so it is not a
substitute (runbook §0).

## 1. Design principles

1. **Vendor is detected, never assumed or user-selected.** The
   branch key is the host `vendor_id` from `/proc/cpuinfo`
   (`GenuineIntel` / `AuthenticAMD`), mirroring the kernel's CPUID
   vendor dispatch. No new `--vendor` flag: a flag that can disagree
   with the silicon only creates a new way to produce misleading
   evidence. (Fixture overrides below exist for tests, are
   environment-only, and must be echoed in the log when set.)
2. **Fail closed on ambiguity.** Unknown vendor, vendor/flag
   mismatch (Intel vendor without `vmx`, AMD vendor without `svm`),
   or a missing nested parameter file all die in preflight with a
   named reason — never fall through to the other vendor's branch
   and never silently continue.
3. **AMD path byte-identical.** The AMD branch must produce exactly
   today's preflight checks, QEMU argv, gate greps, and log lines.
   The Intel branch is additive; the fixture plan (§5) pins AMD
   argv/log output as a regression control.
4. **The probe gate stays a gate.** The two-stage shape (probe build
   → capability gate on the probe serial log → Linux build/run) is
   unchanged. Only the capability vocabulary differs per vendor.
   A probe that cannot prove the capabilities the Linux path will
   demand must stop the run before the expensive second build.
5. **Evidence names the branch.** Every run logs vendor, backend,
   nested state, and the exact `-cpu` model, so a serial log can
   never be mistaken for the other vendor's attempt. Log file names
   stay as today (no rename churn for consumers).

## 2. Vendor detection

New preflight step, before the flag checks, KVM modes only (TCG
userland mode keeps skipping all of this, as today):

```bash
vendor_id="$(grep -m1 '^vendor_id' "$cpuinfo_path" | awk '{print $3}')"
case "$vendor_id" in
    GenuineIntel) host_vendor="intel" ;;
    AuthenticAMD) host_vendor="amd" ;;
    *) die "Unsupported host CPU vendor: '${vendor_id:-<none>}' (expected GenuineIntel or AuthenticAMD)" ;;
esac
log "[KVM] host vendor=$vendor_id branch=$host_vendor"
```

Notes:

- `vendor_id` is the branch key; flags are then checked *within*
  the branch. Do not branch on flag presence (`svm|vmx` grep, as
  `tools/boot_backend.sh` does for its coarser backend label): a
  hypervisor host can expose the other vendor's flag names in
  odd configurations, and the kernel dispatches on vendor, so the
  runner must too — otherwise runner and kernel can pick different
  backends and the probe gate greps for a vocabulary the kernel
  will never print.
- Testability overrides, following the `tools/boot_backend.sh`
  precedent (`BOOT_BACKEND_CPUINFO`, `BOOT_BACKEND_KVM_DEV`):
  `VERIDIAN_LINUX_KVM_CPUINFO` (default `/proc/cpuinfo`),
  `VERIDIAN_LINUX_KVM_MODULES` (default `/proc/modules`),
  `VERIDIAN_LINUX_KVM_SYS_MODULE` (default `/sys/module`, so the
  nested-parameter path is `$VERIDIAN_LINUX_KVM_SYS_MODULE/kvm_intel/parameters/nested`
  resp. `kvm_amd/...`). When any override is set, log it:
  `[KVM] fixture override: cpuinfo=<path>` etc. An override must
  never be settable via a CLI flag, and a real attempt log
  containing an override line is not attempt evidence.
- `/dev/kvm` existence check stays first and vendor-independent.

## 3. Preflight branch

### 3.1 AMD (unchanged)

Flags `svm npt nrip_save` required; `kvm`/`kvm_amd` module lines;
`kvm_amd` nested parameter logged. Identical strings to today.

### 3.2 Intel (new)

- Required host flag: `vmx`. Also require `ept` and `vpid` if
  present in the flags line vocabulary — decide at implementation
  time by checking a real Intel `/proc/cpuinfo`: current kernels
  expose `ept`, `vpid`, and `unrestricted_guest` as flags. If
  `unrestricted_guest` is exposed, require it too; it is a hard
  requirement of `vmx::launch_linux_guest_smoke()`, and failing in
  preflight is cheaper and clearer than failing after two builds.
  Whatever set is chosen, each missing flag dies by name:
  `Missing host CPU flag: vmx` (same message shape as AMD).
- Module lines: grep `^kvm|^kvm_intel` in the modules file.
- Nested parameter: read
  `$sys_module/kvm_intel/parameters/nested`, log
  `[KVM] kvm_intel nested=<value>`. Values `1`/`Y` mean nested VMX
  is enabled. `0`/`N` must **die**, not merely log: without nested
  VMX, QEMU `-cpu host,+vmx` cannot expose VMX to the guest and
  the probe would fail later with a less clear serial error.
  (Symmetry question for the AMD branch, which today only logs
  the nested value: tightening AMD to die on nested=0 is a
  behaviour change to the supported path — do it in the same
  change only if the fixture pins both, and call it out in the
  commit; otherwise leave AMD logging-only and record the
  asymmetry here. Recommendation: tighten both; a nested=0 host
  cannot pass the probe gate anyway, and preflight is the honest
  place to say so.)
- Flags echo line: `grep -oE 'vmx|ept|vpid|unrestricted_guest'`
  sorted-unique, mirroring the AMD echo.

## 4. QEMU `-cpu` model branch

In `make_qemu_args()`, select by `host_vendor` (TCG unchanged):

| Branch | `-cpu` model |
|---|---|
| AMD KVM | `host,+nx,+xsave,+svm,+npt,+nrip-save` (unchanged) |
| Intel KVM | `host,+nx,+xsave,+vmx` |
| TCG | `max` (unchanged) |

Notes:

- `+vmx` is the QEMU property that exposes VMX to the guest under
  KVM nested virtualization; EPT/unrestricted-guest exposure then
  follows the host's nested VMX capabilities, which is exactly
  what the probe gate (§5) verifies from inside the guest. Do not
  add `+ept`/`+vpid`-style properties speculatively: if the first
  Intel probe shows `ept=false` despite a capable host, that is a
  finding to diagnose (QEMU version, nested configuration), not a
  flag to guess at in advance.
- `migratable=off` is *not* added: the AMD model does not use it,
  and nested-feature exposure under `-cpu host` does not require
  it. If QEMU on the attempt host warns that `vmx` is not
  migratable / not exposed, record the warning verbatim in the
  attempt report before changing the model.
- Log the chosen model before launch:
  `[KVM] cpu_model=host,+nx,+xsave,+vmx` (both branches), in
  addition to the existing `[QEMU] Command:` line, so the branch
  is greppable without parsing argv.

## 5. Probe gate branch

The probe stage builds `hypervisor` and runs until
`[HYP] probe complete:` (vendor-independent, unchanged). The
capability gate on the probe log then branches:

### 5.1 AMD (unchanged)

```bash
grep -q 'CPUID 0x8000000A decoded: .*np=true'  probe.log
grep -q 'CPUID 0x8000000A decoded: .*nrips=true' probe.log
```

### 5.2 Intel (new)

The VMX probe vocabulary already exists in-tree. `probe_auto()`
prints, in order:

```text
[HYP] CPU vendor=GenuineIntel
[VMX] CPUID VMX: supported
[HYP] CPUID VMX: supported, revision=0x…, true_ctls=…, ept=…, unrestricted_guest=…
[HYP] selected backend=VMX
[HYP] probe complete: HypervisorCapabilities { … }
```

(The `[VMX]` line is from `probe_vmx_backend()`; the `[HYP] CPUID
VMX:` line is from `vmx::init_bsp_probe()`, reached via
`VmxBackend::init()`.)

Gate greps, all anchored at line start (evidence-anchoring rule
from wave47 Lane 9 — substring matches on serial evidence are
forgeable and must not be introduced here):

```bash
grep -q '^\[HYP\] CPU vendor=GenuineIntel$'        probe.log
grep -q '^\[HYP\] selected backend=VMX$'           probe.log
grep -q '^\[HYP\] CPUID VMX: supported, .*ept=true'                probe.log
grep -q '^\[HYP\] CPUID VMX: supported, .*unrestricted_guest=true' probe.log
```

Each failure dies naming the missing capability, e.g.
`probe did not confirm ept=true; LinuxGuestSmoke not attempted`
(mirroring the AMD messages). The gate log line becomes
vendor-shaped: `[GATE] Probe confirmed ept=true and
unrestricted_guest=true; launching LinuxGuestSmoke`, and the
pre-probe line `[GATE] Running KVM HypervisorProbe before
LinuxGuestSmoke; Linux VM-entry requires EPT + unrestricted guest`
(Intel) vs today's `…Linux VMRUN requires nrips=true` (AMD).

Two honest gaps in what this gate can prove, to record in the
implementation commit rather than paper over:

1. **`probe_vmx_backend()` discards the caps** (`let _caps =
   backend.init()?;`), so `[HYP] probe complete:` prints even
   when `ept=false`. The greps above are therefore load-bearing,
   not decorative — exactly as the AMD `np/nrips` greps are.
   Optional kernel-side tightening (separate change, Lane 4):
   make the probe print `ept_4_level` and `ept_write_back` too,
   since `Ept::new()` requires both and the current line cannot
   prove them. Until then, an Intel attempt can pass the gate and
   still fail in `Ept::new()` with `MissingEptCapability("4-level
   EPT walk")` — a named, diagnosable failure, acceptable for a
   first attempt, but the runbook report must not call the gate
   "capabilities proven" beyond EPT + unrestricted guest.
   Recommendation: land the two extra fields in the probe print
   in the same wave as the runner change, extend the gate greps,
   and pin the new line shape in the fixture (§6). It is a
   serial-vocabulary change; check anchored-marker consumers
   (`tools/serial_log_markers.py`, verify scripts) for the old
   line shape first.
2. **VMXON is not exercised by the probe.** `init_bsp_probe()`
   reads CPUID/MSRs only; `init_bsp_vmxon()` first runs in the
   smoke/Linux launch. A host where VMXON fails (firmware lock,
   `IA32_FEATURE_CONTROL`) passes this gate and fails in stage 2.
   Same shape as SVM (probe does not VMRUN), so no runner change;
   the failure taxonomy in the runbook already covers it.

`--hypervisor-probe` and `--hypervisor-smoke` modes need no gate
change: they already stop at probe-complete / run the smoke guest,
and the kernel dispatches by vendor. They inherit the preflight
and `-cpu` branches, which is what unblocks them on Intel.

## 6. Fixture plan

New fixture file `tools/test_run_qemu_linux_kvm_vendor.sh`,
following the house pattern of `tools/test_first_boot_harness.sh`
(stub binaries in a temp dir, `ok`/`bad` counters, no real QEMU,
no boot evidence claimed). The runner is a monolith that executes
on source, so the change must first extract the vendor logic into
sourceable functions without changing behaviour — either a small
`tools/linux_kvm_vendor.sh` library sourced by the runner
(preferred; mirrors `tools/boot_backend.sh`), or a
`--print-plan` dry-run mode. Recommendation: sourced library with
pure functions:

- `linux_kvm_detect_vendor <cpuinfo>` → `intel|amd`, dies on
  unknown.
- `linux_kvm_required_flags <vendor>` → flag list.
- `linux_kvm_cpu_model <vendor> <accel>` → model string.
- `linux_kvm_probe_gate <vendor> <probe_log>` → 0 / die-message.

Fixture cases (each: stub cpuinfo/modules/nested files via the §2
overrides, assert exit code + exact message/argv fragments):

**Vendor detection**
1. `GenuineIntel` + `vmx ept vpid unrestricted_guest` → `intel`.
2. `AuthenticAMD` + `svm npt nrip_save` → `amd`.
3. Unknown vendor (`CentaurHauls`) → die, named vendor in message.
4. Missing `vendor_id` line → die, `<none>` in message.
5. Intel vendor, `svm` flag present, `vmx` absent → die
   `Missing host CPU flag: vmx` (vendor wins over flags; no
   cross-branch fallthrough).
6. AMD vendor, `vmx` present, `svm` absent → die
   `Missing host CPU flag: svm`.

**Preflight**
7. Intel, nested=`1` → pass; log shows `kvm_intel nested=1`.
8. Intel, nested=`0` (and `N`) → die before QEMU construction.
9. Intel, nested file absent → die (fail closed, named path).
10. AMD regression: nested/flags/modules behaviour byte-identical
    to today (or, if AMD is tightened per §3.2, nested=`0` dies
    and the fixture pins the new behaviour explicitly).
11. Override env vars set → override log lines present; unset →
    absent.

**CPU model**
12. Intel KVM → `host,+nx,+xsave,+vmx`, and the string contains
    no `svm`/`npt`/`nrip`.
13. AMD KVM → exactly today's string (regression control).
14. TCG (either vendor) → `max`, and no vendor preflight runs.

**Probe gate** (canned probe logs as fixture files)
15. Intel log with all four anchored lines, `ept=true`,
    `unrestricted_guest=true` → gate passes.
16. Intel log `ept=false` → die naming `ept=true`.
17. Intel log `unrestricted_guest=false` → die naming it.
18. Intel log missing `selected backend=VMX` (e.g. backend
    Unsupported) → die.
19. Forgery control: capability strings present only mid-line
    (e.g. `echo [HYP] CPUID VMX: supported, ept=true …` from a
    guest line, or the strings inside a longer line) → gate
    refuses (anchoring actually anchors).
20. AMD log with `np=true`/`nrips=true` → passes (regression);
    AMD log missing `nrips=true` → dies as today.
21. Cross-vendor log: Intel gate against an SVM probe log (and
    vice versa) → dies. The gate must never accept the other
    vendor's vocabulary.

**Wiring**
22. Runner with stubbed `qemu-system-x86_64`/`cargo` (PATH stubs
    recording argv) in `--hypervisor-probe` mode on stub Intel
    cpuinfo → QEMU argv contains `-accel kvm` and
    `-cpu host,+nx,+xsave,+vmx`, and no `+svm`. (If stubbing the
    full build pipeline proves too heavy, pin this at the
    `make_qemu_args` function level via the sourced library and
    record the limitation in the fixture header — do not fake a
    full-run pass.)
23. `bash -n` clean on runner + library + fixture.

The fixture joins the tools gate set the same way
`test_first_boot_harness.sh` did (Lane 9 check-all ownership);
until then it is run manually and its exact pass count recorded in
the implementation commit.

## 7. Implementation order (lane-sized steps)

1. Extract vendor functions into `tools/linux_kvm_vendor.sh`;
   runner sources it; AMD behaviour unchanged. Fixture cases
   1-6, 12-14 green.
2. Preflight branch (Intel flags/modules/nested, AMD untouched or
   tightened per §3.2 decision). Fixture 7-11 green.
3. Probe-gate branch + gate log lines. Fixture 15-21 green.
4. (Optional, kernel) probe print gains `ept_4_level` /
   `ept_write_back`; gate greps extended; marker consumers
   checked. Separate commit from the runner change.
5. Wiring fixture 22; full fixture run recorded; runbook §0
   updated to remove the AMD-only warning and point Intel hosts
   at the same procedure, with the Intel gate vocabulary named.
6. Only then: Intel attempt per runbook, one variable per run,
   evidence judged by anchored markers exactly as on AMD
   (`InitReached` / progress bit `0x4` is the success criterion
   on both backends; `[VM][LINUX] stopped:` is the Intel line).

## 8. Non-claims

- This design does not make an Intel attempt succeed; it makes it
  *possible to attempt honestly*. VMXON, EPT setup, VM-entry, and
  every Linux exit on the VMX path remain unvalidated until a real
  Intel KVM host runs it.
- Nested VMX availability is a host property (firmware,
  `kvm_intel nested=1`, cloud/hypervisor nesting policy). The
  runner can only detect and report it.
- Nothing here changes guest semantics, exit budgets, or the
  shared PIC/PIT wake decision; vendor parity work stays in the
  kernel lanes.
- AMD remains the supported first-attempt path until an Intel
  attempt produces its own anchored evidence.
