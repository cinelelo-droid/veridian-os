# P2 synthetic firmware corpus

All fixtures are **constructed for the sandbox**. They do not contain private
hardware identifiers or dumps from real systems.

## Layout

```text
acpi/       multi-table ACPI bundles (RSDP @0, RSDT @0x40, tables from 0x100;
            physical address = 0x1000 + file offset)
dtb/        Device Tree blobs
pci/        PCI configuration space pages / extended pages
malformed/  inputs expected to reject without panic
```

## Policy

- Valid fixtures must parse under the documented architecture/mode.
- Malformed fixtures must return structured `AdapterError` (never panic).
- Hashes live in repository-root `P2_CORPUS.sha256` and are verified by
  `crates/platform-adapters/tools/p2-corpus.{ps1,sh} verify`.
