# Step 9 — R2 KVM runner with evidence metadata

Date: 2026-08-07

## Scope

New runner `tools/run-r02bi3ar2-kvm.sh`, modeled on `tools/run-r02bi3af-kvm.sh`.
Same WSL-friendly build/ESP/OVMF/QEMU mechanics, defaulting to
`--features r02b-i3ar2-linearizable` and `--smp 1`. Adds a `--repeat N` option
for multi-iteration evidence and extends the `cmd.txt` sidecar with
`backend`/`host`/`cpu_model`/`load_avg`/`repeat` on top of the existing
timestamp/features/smp/timeout/command/exit/log_sha256 fields.

The runner does not modify permanent `target/`, `esp/`, `disk.img`, or OVMF vars
in-place; `CARGO_TARGET_DIR` defaults under `RUN_ROOT` when `--run-root` is set.

## Acceptance

- `bash -n tools/run-r02bi3ar2-kvm.sh` => SYNTAX_OK
- `tools/run-r02bi3ar2-kvm.sh --help` exits 0 and prints full option list
- Smoke run `--run-root kernel/logs/r02bi3ar2/smoke --smp 1`:
  - Builds via dedicated `CARGO_TARGET_DIR=$RUN_ROOT/target` (ESP staged, EXIT 0)
  - Boots with `-accel kvm -cpu host,migratable=off -machine q35`
  - Reaches userland: `[llm_agent] SMP workers online: 3`
  - R2 path initialized: `[R02BI3AR2] bootstrap clock selected clock=invariant-tsc frequency_hz=3713635966`
  - Produces log + complete cmd sidecar (all evidence fields present)
  - Expects exit 124 (idle boot timeouts after markers) — propagated correctly

## Smoke evidence

- `kernel/logs/r02bi3ar2/smoke/logs/r02bi3ar2-smp1.log` (serial log, 107336 bytes)
- `kernel/logs/r02bi3ar2/smoke/logs/r02bi3ar2-smp1.cmd.txt` (sidecar)
- `shasum` of log: `c152dda38795fca707bc24d9e9a2713c47f22441bd027d25e2876ae8d01c7905`
- `exit_status=124` / `timeout_status=timed_out` (expected idle-boot timeout)

## cmd.txt sidecar fields (new in R2 runner)

```
timestamp_start / timestamp_end / exit_status / timeout_status   (existing)
features / smp / timeout_s / command / iterN_exit_status /
iterN_timeout_status / iterN_log_sha256                           (existing)
repeat=<N>                                                        (new)
backend=WSL2-KVM                                                   (new)
host=<uname -a>                                                    (new)
cpu_model=<lscpu Model name>                                       (new)
load_avg=<uptime>                                                  (new)
```

## Notes

- `--repeat N` writes `iterN_*` block per iteration; each iteration logs to
  `base.rN.log` when N>1, else the base log path.
- LSCPU model captured: `AMD Ryzen 5 7500F 6-Core Processor`.
- Host: `Linux Computador 6.18.33.2-microsoft-standard-WSL2` (backend WSL2-KVM).