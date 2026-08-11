# R0.2B-I.3A-R2 evidence seal

This directory contains the raw command transcripts and manifests added by the
R0.2B-I.3A-R2 evidence seal. The seal is evidence-only: it does not alter kernel
logic, timeout constants, Cargo.lock, `.cargo/`, `smp.rs`, `bootstrap_slot.rs`,
or any other forbidden surface.

Raw transcript files use the `.raw.log` suffix. The final `HASH_MANIFEST.txt`
lists SHA-256 values for every `*.log` under `kernel/logs/r02bi3ar2`, including
these new transcripts and the previously committed QEMU/libFuzzer logs.
