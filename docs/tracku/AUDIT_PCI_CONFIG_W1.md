# AUDIT-PCI-CONFIG-W1 -- lane card

Lane `w25-audit-pci-config`, branch `lane/w25-audit-pci-config`,
record-only exhaustive audit of PCI enumeration + config-space
machinery (capability-chain walkers, BAR sizing, ECAM bounds,
MSI/MSI-X parse, enumeration trust, partial-consume) pinned at
`7a7fc467e2e7a29397aa93afd598ce6d8d0e3abf` -- zero production bytes
authored.

## Artifacts

- Audit doc: `docs/audits/AUDIT-PCI-CONFIG-W1.md`
- Findings: `docs/tracku/reviews/w25-pci-config.md`
- Pins: `kernel/tests/r01a-host/src/r_audit_pci_config.rs`
- TRACK-U: `| w25-pci-config |` (END row)
- Sidecar: `kernel/logs/solo-integration/audit-pci-config.cmd.txt`
- Evidence: `kernel/logs/audit-pci-config/`
  (`walker-table.txt`, `probe-legs.txt`, `consumer-legs.txt`)

## Verdict

**0C/0M/6m/6n + 1 withdrawn.** Thirteen drafted findings across the
six audit legs, one withdrawn on self-audit (F-PCI-13: the R0_14
kernel/src cell is live-true under the merge26 wc_loc convention --
the non-UTF-8 test.rs + unterminated-line bonus lands exactly on
167,338; raw `wc -l`'s 167,337 was the wrong ruler).
P1 legs (recorded m): F-PCI-1 the BAR-probe restore discards all
write errors (`let _ =` x7 at main.rs:1017-1033 -- an EcamTransient
between mask-read and restore leaves a BAR armed at 0xFFFF_FFFF
while COMMAND re-enables decode+BME); F-PCI-2 the arm loop is
header-blind (a type-1 function in a DMAR ENDPOINT scope gets
bus-number/forwarding registers armed and decoded as BARs);
F-PCI-3 authored `MmioWindow`s conflict only against declared
windows -- never the physical map (BAR-over-RAM mints a real
grant). P2 legs (m): F-PCI-4 probe COMMAND+STATUS RMW clears RW1C
status; F-PCI-5 isolation coverage derives from device-programmed
secondary/subordinate + devtype/ACS bytes (emulated-device class);
F-PCI-6 MSI bind bounds table_index to the 0x7FF ABI ceiling, never
the declared vector count. n legs: F-PCI-7 door walk->write TOCTOU
(bounded); F-PCI-8 `config_phys` missing device<32/function<8
defense-in-depth (all callers bound); F-PCI-9 claim namespace
segment-0-only; F-PCI-10 duplicate-BDF registration (latent);
F-PCI-11 virtio vendor-walk link-rule divergence (bounded,
in-dump); F-PCI-12 topology dedup/truncation posture. All six
capability-chain walkers verified bounded; source-ids are pure
BDF encodes; the half-claimed posture is fail-closed at map and
bind doors. Every surviving finding is mechanism-verified at the
pin point.

## Gates

Own-module pins (`--lib r_audit_pci_config`), rustfmt on the pin
file, `tools/check-abi-freeze.sh`, US-ASCII scan -- verbatim tails
in the sidecar.
