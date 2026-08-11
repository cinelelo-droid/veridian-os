# WS4 canonical gate environment — WS4-CANON-1 (FROZEN)

Status: **FROZEN** — matches the production validation profile used by prior
production evidence (sealed sidecar
`kernel/logs/r02bi3ar2/production/r01e-base-boot/logs/r02bi3ar2-smp4.cmd.txt`).
Any drift from this record invalidates the gate claim. **Environment shopping is
forbidden**: running the gate on TCG, `qemu64`, any `-cpu` other than
`host,migratable=off`, any other machine type, or altered timeout/features merely
to pass is a shortcut and will be rejected.

```
ENV_ID            WS4-CANON-1
qemu_version      QEMU emulator version 10.2.1 (Debian 1:10.2.1+ds-1ubuntu3.1)
accelerator       KVM: -accel kvm; /dev/kvm present; svm flag present
machine           q35 (-machine q35)
cpu_model_qemu    -cpu host,migratable=off   (migratable=off unmasks invariant TSC — REQUIRED; dropping it changes the timing profile and is forbidden)
cpu_model_host    AMD Ryzen 5 7500F 6-Core Processor (12 threads)
memory            -m 256M
smp               per cell: 1 / 2 / 4
serial            -serial stdio
boot_flags        -no-reboot -no-shutdown -display none
disk              -drive format=raw,file=fat:rw:<runroot esp dir>
firmware          OVMF 4M pflash:
                    -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd
                    -drive if=pflash,format=raw,file=<fresh per-run copy of /usr/share/OVMF/OVMF_VARS_4M.fd>
                  OVMF_CODE_4M.fd sha256 a5708766c49ee39db0f4e7e53d73376e2dbc0d45bf12501c0977c48412bf8902
                  OVMF_VARS_4M.fd sha256 5d2ac383371b408398accee7ec27c8c09ea5b74a0de0ceea6513388b15be5d1e
timeout           90 s via `timeout --foreground 90s`; exit 124 = EXPECTED idle-boot terminal of a booted monolithic kernel (NOT a failure)
feature_profile   r02b-i3ar2-linearizable  (modern: R2 + I.3B enabled — I.3B lives in the R2 code path, no separate feature flag)
runner            tools/run-r02bi3ar2-kvm.sh (defaults; --run-root for dedicated CARGO_TARGET_DIR/esp/ovmf)
backend           WSL2-KVM
host_kernel       Linux Computador 6.18.33.2-microsoft-standard-WSL2 #1 SMP PREEMPT_DYNAMIC Thu Jun 18 21:54:43 UTC 2026 x86_64 GNU/Linux
forbidden         -accel tcg; -cpu qemu64/max/any non-host; dropping migratable=off; other machine types; timeout tuning; feature-profile substitution; any change made to obtain a pass
```

Rationale: every field equals the production evidence profile from the sealed R2
bundle (552c5e7). The runner `tools/run-r02bi3ar2-kvm.sh` hard-codes
`-accel kvm -cpu host,migratable=off -machine q35` and the OVMF 4M pflash layout;
the live probe below must match every frozen value before the gate may run.