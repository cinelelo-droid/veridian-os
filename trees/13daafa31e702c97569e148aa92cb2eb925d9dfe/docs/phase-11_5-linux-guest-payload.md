# Phase 11.5 Linux Guest Payload Contract

Phase 11.5E-F does not build Buildroot or Alpine inside the kernel. The VMX
path expects a prebuilt, minimal x86_64 Linux payload to be linked explicitly:

- `bzImage`: monolithic or otherwise self-contained enough for early boot.
- `initramfs`: small archive with `/init`.
- `/init` should print `VeridianOS Linux guest init reached` on `ttyS0`.

The guest command line is owned by the kernel VMX path and currently includes
`console=ttyS0,115200`, early serial logging, `init=/init`, `panic=1`, and
`nosmp`.

Safety constraints for a real payload:

- Guest RAM remains 128 MiB for this phase.
- EPT must map only `GuestMemory`; all GPA outside that range remains denied.
- No PCI, GPU, IOMMU, disk, network, BAR mapping, or bus mastering is enabled.
- Unknown VM-exits, MSRs, and PIO ports stop the Linux guest with a summary.

Current repository state: `LinuxPayload::real()` returns `None`, so
`hypervisor-linux-smoke` reports `PayloadMissing` before VM-entry. To test a
real Linux boot, wire the prebuilt payload through `LinuxPayload::embedded(...)`
or an equivalent explicit link step, then rerun `-LinuxGuestSmoke` and, for the
first unsupported exit, `-LinuxGuestSmoke -LinuxGuestDebug`.
