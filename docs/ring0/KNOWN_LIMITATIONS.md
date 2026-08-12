# Known limitations

> Escopo: R0.0 baseline document. This file records accepted limitations that
> are cosmetic or otherwise do not affect the security posture, together with
> any environment-specific capability gaps. Update whenever a limitation is
> closed or a new one is accepted.

## V-005 (accepted): serial output may interleave under concurrent NMI

The kernel's serial console writes are not serialized across the NMI entry
path. When an NMI fires on one CPU while another CPU is mid-write through the
serial port, the characters of the two writes can interleave on the line.

- **Impact**: cosmetic only; log lines may be garbled. No security impact.
- **Why accepted**: the NMI handler must not take the serial lock (an NMI can
  interrupt the lock holder and deadlock). Interleaved diagnostics under
  concurrent NMI are a standard trade-off in bare-metal kernels.
- **Resolution status**: accepted as-is. A per-CPU buffered, lock-free serial
  queue with NMI-safe drain remains a possible future improvement and is not
  required by any current finding.

## Environment limitation (R0.2B-I.3A): isolated CPUID-only TSC profile on WSL/KVM

On this WSL/KVM backend, Hyper-V exposes invariant TSC with
`-cpu host,migratable=off` but omits CPUID leaves 0x15/0x16, so the isolated
CPUID-only bootstrap-clock profile is not exercisable here. This is a backend
capability gap, not a kernel defect. See `R0_2B_I3A_KVM_EXTERNAL_VALIDATION.md`
and the R0.2B-I.3A entry in `RING0_ROADMAP.md`.
