# Lane 4 (Linux Driver Domain Boot) — wave48 KVM runbook: first Linux `/init` attempt

Branch `orch47/lane4`, frozen wave47 tip `d4a0cb498`. Status at
writing: **TESTED only**. The Linux guest has **never booted to
`/init`**; no Linux compatibility is claimed. This runbook is the exact
procedure for the first real attempt on a KVM host with nested VMX/SVM.
It changes no code. Companion: `docs/linux-boot-blockers-wave47.md`
(blocker inventory) and
`docs/validation/2026-12-13-lane4-wave47-linux-boot-summary.md`.

## 0. Runner vendor branch (landed wave48, fixture-tested)

The kernel dispatches by CPU vendor (`hypervisor/mod.rs`:
Intel+VMX → VMX backend, AMD+SVM → SVM backend, and
`hypervisor-linux-smoke` pulls in `hypervisor` = VMX+SVM, so both
backends are compiled). The runner now branches the same way, on the
host `vendor_id` (never a CLI flag): `tools/linux_kvm_vendor.sh`,
sourced by `tools/run-qemu-linux-kvm.sh`, fixture
`tools/test_run_qemu_linux_kvm_vendor.sh` (23 design cases, 24/24
asserts green at landing; design:
`2026-12-13-lane4-wave48-intel-vmx-runner-design.md`).

- **AMD host with nested SVM:** unchanged path — flags
  `svm npt nrip_save`, `-cpu host,+nx,+xsave,+svm,+npt,+nrip-save`,
  probe gate `np=true` + `nrips=true`, `kvm_amd` nested logged
  (log-only, as before).
- **Intel host with nested VMX:** flags
  `vmx ept vpid unrestricted_guest`, `-cpu host,+nx,+xsave,+vmx`,
  `kvm_intel` nested must read `1`/`Y` (0/N or a missing parameter
  file dies in preflight), probe gate on anchored lines
  `[HYP] CPU vendor=GenuineIntel`, `[HYP] selected backend=VMX`,
  `[HYP] CPUID VMX: supported, ... ept=true`,
  `... unrestricted_guest=true`. The gate does not prove 4-level EPT
  walk / write-back EPT type (`Ept::new()` can still refuse by name)
  and the probe does not exercise VMXON — see design SS5.2.
- Unknown vendor or vendor/flag mismatch dies in preflight; the gate
  never accepts the other vendor's vocabulary. Every run logs
  `host vendor=... branch=...` and `[KVM] cpu_model=...`; boot
  evidence must name the exact runner SHA used. Fixture override env
  vars (`VERIDIAN_LINUX_KVM_CPUINFO` etc.) are logged when set — a
  log containing an override line is not attempt evidence.

AMD remains the supported first-attempt path until an Intel attempt
produces its own anchored evidence; no Intel attempt has been made.

TCG is not a substitute at any point: it does not expose VMX/SVM to
the guest, so the hypervisor smoke cannot run under it. `--accel tcg`
is rejected by the script for this mode, correctly.

## 1. Host requirements

- Linux x86-64 host, bare metal or a VM with nested virtualization
  exposed. For the as-is path: AMD CPU with SVM, NPT, NRIP-save.
- `/dev/kvm` present and writable by the invoking user
  (`ls -l /dev/kvm`; typically group `kvm`).
- Nested virtualization enabled:
  - AMD: `cat /sys/module/kvm_amd/parameters/nested` → `1` (or `Y`).
    If `0`, reload with `nested=1` (modprobe option / kernel cmdline
    `kvm_amd.nested=1`) and reboot/reload before continuing.
  - Intel:
    `cat /sys/module/kvm_intel/parameters/nested` → `1`/`Y`.
- `qemu-system-x86_64` and OVMF installed. The script points at
  `.hoplite/setup.sh` for the pinned Ubuntu Noble QEMU/OVMF versions;
  use it, or record exact versions if substituting
  (`qemu-system-x86_64 --version`).
- Rust toolchain: repo-pinned `nightly-2026-09-02`
  (`rust-toolchain.toml`, with `rust-src`, `llvm-tools-preview`,
  target `x86_64-unknown-none`). Let rustup honour the pin; do not
  override with a different nightly for evidence runs.
- Disk/RAM: full workspace build + ESP staging; QEMU RAM default
  256 MiB (`--memory`), `-smp 4` for the outer VeridianOS guest
  (the Linux guest itself is 1 vCPU / 128 MiB / `nosmp` by design).

## 2. Preflight (record all output)

Run from a clean checkout of the exact commit under test. Record the
SHA and dirty state; evidence from a dirty tree must say so.

```bash
git rev-parse HEAD
git status --porcelain
ls -l /dev/kvm
grep -m1 '^flags' /proc/cpuinfo | tr ' ' '\n' | grep -E '^(svm|npt|nrip_save|vmx|ept|vpid|unrestricted_guest)$'
cat /sys/module/kvm_amd/parameters/nested   # AMD path
cat /sys/module/kvm_intel/parameters/nested # Intel path
qemu-system-x86_64 --version
rustc --version && cargo --version
sha256sum kernel/payloads/linux/bzImage kernel/payloads/linux/initramfs.cpio
ls -l kernel/payloads/linux/
```

Expected payload at the frozen tip (any deviation = different payload,
name it in the report, do not silently proceed):

| File | Bytes | sha256 |
|---|---|---|
| `kernel/payloads/linux/bzImage` | 10,342,208 | `255b9bcfd69050aa86f780c64349bfb8b95749c5d869cc67f41809241286f001` |
| `kernel/payloads/linux/initramfs.cpio` | 817,664 | `b72fd291f1066979f6ee1eef0162138623bd29c2c5a1d89452d8d00503fe49d2` |

bzImage protocol `0x020f`, initramfs is a newc archive whose single
`init` entry is a static x86-64 ELF (no PT_INTERP) that echoes the
guest marker. The script re-validates the payload header before
building; a validation failure is a stop, not a warning.

## 3. Host gates before the attempt

Do not spend a KVM run on a tree that fails host gates. Minimum:

```bash
tools/run-r01a-host.sh -- lane4_wave47
cargo check --manifest-path kernel/Cargo.toml \
  --target x86_64-unknown-none \
  --features hypervisor-linux-smoke,linux-guest-embedded-payload
```

Expected at the frozen tip: `lane4_wave47` **6 passed / 0 failed**;
kernel check rc=0 (447 pre-existing warnings; embedded payload sizes
in the log: bzImage 10342208, initramfs 817664). On the integrated
tree, run the full gate matrix the integrator prescribes instead and
record it; filtered lane gates are not a substitute there.

Environment traps already known (do not rediscover them): shared
`CARGO_TARGET_DIR` can be contaminated by build-std artifacts
(E0152 duplicate lang item) — use a dedicated target dir for host
suites; `/tmp` may be a small tmpfs — keep logs/targets on real disk.

## 4. The attempt (exact command)

One command builds everything, runs the SVM probe gate, then the
Linux guest smoke:

```bash
tools/run-qemu-linux-kvm.sh --linux-guest-smoke --run-timeout 300
```

What it does, in order:

1. Preflight: `/dev/kvm`, host flags `svm npt nrip_save`, nested
   state logged.
2. Payload validation (bzImage header/protocol, initramfs present).
3. **Probe gate:** builds the disk with `hypervisor` features, boots
   VeridianOS under QEMU/KVM (`-cpu host,+nx,+xsave,+svm,+npt,
   +nrip-save`, `-smp 4`, serial stdio, OVMF pflash, ESP FAT drive),
   waits up to `--probe-timeout` (default 75 s) for
   `[HYP] probe complete:`, then requires `np=true` **and**
   `nrips=true` in the probe log. If either is missing the Linux run
   is **not attempted** — that is a host/nested-config failure, not a
   guest failure. Fix nesting; do not bypass the gate.
4. **Linux run:** rebuilds with
   `hypervisor-linux-smoke,linux-guest-embedded-payload` (payload
   paths exported as `VERIDIAN_LINUX_BZIMAGE` /
   `VERIDIAN_LINUX_INITRAMFS`), boots again, serial to terminal and
   log. `--run-timeout 300` bounds the final run; without it the
   script waits indefinitely (the guest stops itself on result, but
   QEMU has `-no-shutdown`, so an idle guest holds the session).
   300 s is generous for KVM; the point is a bounded, recorded run,
   not speed. Timeout exit 124 from `timeout(1)` is treated by the
   script as a normal end of capture — judge by serial content,
   never by that code alone.
5. Optional `--linux-guest-debug` adds the `linux-guest-debug`
   feature for a second, diagnostic run only. The first attempt is
   the plain profile above; debug output is not the success profile.
6. Optional `--release` only after a debug-profile result exists;
   changing profile and host in the same step destroys attribution.

Do not change `--memory`, payload paths, or timeouts on the first
attempt. One variable per run thereafter, recorded.

## 5. Evidence capture

The script writes, under `target/`:

- `phase11_7i-linux-kvm-probe.log` (+ `.qemu` debug log) — probe run.
- `phase11_7i-linux-guest-smoke-linux-kvm.log` (+ `.qemu`) — Linux run.

Immediately after the run, before any rebuild overwrites them:

```bash
mkdir -p ~/veridian-linux-evidence/<date>-<short-sha>-runNN
cp target/phase11_7i-linux-kvm-probe.log* \
   target/phase11_7i-linux-guest-smoke-linux-kvm.log* \
   ~/veridian-linux-evidence/<date>-<short-sha>-runNN/
sha256sum ~/veridian-linux-evidence/<date>-<short-sha>-runNN/*
```

Also save: the exact command line, `git rev-parse HEAD`, dirty
state, host CPU model, nested parameter, QEMU version, payload
hashes (section 2), and the full terminal transcript including build
output. Serial evidence is judged anchored: markers count at line
start / as whole flushed UART lines, not as substrings inside other
text. Never edit a log to make it pass; a red log is the result.

## 6. Success criteria

**Success = `/init` reached, serial-observed.** All of:

1. Probe gate passed (`np=true`, `nrips=true`, `[HYP] probe
   complete:`) — on the AMD path.
2. Linux UART output present, including the version banner
   (progress bit VERSION).
3. At least one `InitReached` marker on a flushed UART line, exact
   vocabulary from `linux_boot.rs` (`LINUX_INIT_MARKERS`):
   - `Run /init as init process` (kernel-emitted, immediately before
     exec'ing `/init` as PID 1), and/or
   - `VeridianOS Linux guest init reached` (guest-emitted by the
     initramfs `/init`).
   Both is the strong form; the guest marker alone proves `/init`
   executed, the kernel marker alone proves it was about to.
4. The backend `stopped:` line reports `result=InitReached` with
   progress bit `0x4` (INIT) set — `[SVM][LINUX] stopped: ...` on
   AMD, `[VM][LINUX] stopped: ...` on Intel — plus exit/UART counts
   recorded verbatim.

Anything less is not success, however close: version banner without
init marker is `LinuxVersionSeen`; UART bytes only is
`FirstUartByte`; HLT with no init is `Halted`. Exit counts are
diagnostics, never the criterion. A successful run claims exactly
"Linux guest reached `/init` under nested SVM (or VMX) on this host,
this SHA" — not Linux compatibility, not applications, not a usable
session (no periodic timer, 1 vCPU, 128 MiB, no virtio in guest).

## 7. Failure taxonomy (read the `stopped:` line first)

`result=` plus `progress=` bits (UART `0x1`, VERSION `0x2`, INIT
`0x4`, PANIC `0x8`, HLT `0x10`), `first_port` / `first_msr` /
`first_exit`, `failure=`, `last_exit=`, exit-type counts and UART
volume distinguish the cases:

| Result | Meaning | Next action |
|---|---|---|
| (probe gate dies) | Host/nested misconfig, guest never attempted | Fix nesting/flags; not a code iteration |
| `PayloadMissing` | Embedded payload absent/not validated | Check feature flags + payload paths/hashes |
| `VmEntryFailure` | VM-entry itself refused | Record entry failure fields; backend bring-up bug |
| `Stopped` / `FirstUartByte` | Guest barely started | Earliest exit/UART lines; layout/boot-params suspect |
| `LinuxVersionSeen` | Kernel decompressing/booting, died before init | First-unsupported fields; see section 8 |
| `GuestPanic` | Linux panicked (progress PANIC bit) | Panic line in UART log is the lead; `panic=1` cmdline |
| `Halted` | HLT stop without wake/init | Timer-wake path: IF/mask/PIT state at HLT; wave47 wake is exactly what this validates |
| `UnsupportedPort` / `UnsupportedMsr` / `UnknownExit` | Fatal unhandled exit | Section 8 iteration loop |
| `EptViolation` | Guest access outside RAM (EPT/NPT) | GPA in log vs 128 MiB layout; layout or guest probe |
| `ExitLimitReached` | 100,000-exit budget exhausted | Section 9 decision points; do not just raise |

## 8. Iteration loop for fatal unknown exits

Expected on first contact: real Linux probes ports/MSRs the stub set
may not cover. Per iteration:

1. Extract from the log: first-unsupported port/MSR/exit, rip,
   reason/exitcode, qualification/exitinfo, direction+size for IO,
   RD/WR for MSR. Both backends log these (wave47 reporting parity);
   string/rep IO included.
2. Decide emulation semantics from the device/MSR spec, not from
   "return zero and see": a wrong-but-accepted value can send Linux
   down a path that fails later and weirder. Where a safe stub is
   genuinely correct (e.g. absent device reads all-ones), say why in
   the commit.
3. Implement on **both** backends or in shared code; backend-only
   emulation re-creates the VMX/SVM asymmetry wave47 removed. Add a
   host pin (behavioural where possible, wiring census at minimum).
4. Re-run host gates (section 3), then the identical KVM command.
   One unsupported item per iteration; keep every log.
5. Stop iterating blind if progress bits regress or the same
   first-unsupported repeats — that is a semantics bug, not a missing
   stub.

## 9. Exit-budget tuning decision points

Budget: `LINUX_MAX_EXITS = 100_000` on both backends, with
unconditional IO exiting and serial console output, so UART-heavy
boot phases burn exits fast. Counting asymmetry (documented, do not
"fix" silently): VMX stops before dispatching exit 100,001; SVM
dispatches exit 100,000 then stops.

On `ExitLimitReached`, decide from evidence, in this order:

1. **Was it progressing?** Progress bits + UART bytes/lines +
   last-exit/rip on the budget line. VERSION set and UART volume
   growing across runs = slow-but-alive; identical rip/exit mix with
   no new UART = stuck loop, budget is not the problem.
2. **Exit mix:** io/msr/cpuid/hlt counts. IO-dominated with steady
   UART output suggests console cost; HLT-dominated suggests wake
   churn; MSR/CPUID-dominated suggests probing loops.
3. **Raise only with a recorded reason:** step to a named value
   (e.g. 250k, then 1M), same value both backends, commit stating
   measured exits-to-init-marker or exits-to-stall. Never raise to
   make a red run green without progress evidence.
4. **Structural alternative before big raises:** reduce exit cost
   (e.g. UART TX batching / fewer unconditional IO exits) is a
   design change with its own review; do not smuggle it into a
   tuning commit.
5. **Timeout interplay:** `--run-timeout` is wall-clock capture
   bound, budget is guest-exit bound; report both. A run killed by
   wall clock with budget unspent is host slowness, not guest stall.

Success with a raised budget must report the budget used; the
canonical budget only changes by commit with measurements attached.

## 10. Report template (fill verbatim, attach logs)

```text
Linux /init attempt — runNN
Date/host:            <date, CPU model, nested param, QEMU version>
Tree:                 <SHA, clean/dirty, runner SHA if changed>
Payload:              bzImage <bytes/sha256>, initramfs <bytes/sha256>
Command:              tools/run-qemu-linux-kvm.sh --linux-guest-smoke --run-timeout 300
Probe gate:           PASS/FAIL (np=, nrips=)   [AMD path]
Result:               <LinuxGuestResult>  progress=<hex>  exits=<n>
Exit mix:             cpuid= io= msr= ept/npf= hlt= unknown=
UART:                 bytes= lines=  version_seen= init_marker=<which/none>
First unsupported:    port= msr= exit=  (or none)
Budget:               100000 (or raised value + reason)
Logs:                 <paths + sha256>
Claim:                exactly what was observed; nothing more
Next blocker:         <single next item>
```

## 11. Non-claims

Until a run satisfies section 6: Linux has not booted to `/init`, the
wave47 VMX/SVM wake is unvalidated, and no Linux compatibility,
application execution, SMP, virtio, or session usability is claimed.
Native-line boot evidence (Lane 6) is separate and does not transfer
to the Linux guest, and vice versa.
