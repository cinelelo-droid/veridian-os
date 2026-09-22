#!/usr/bin/env python3
"""tools/navi33_candidates.py — the relocated Navi33 candidate-discovery
policy (Phase 39.7, DQ-39-5(a) ratified — RING0_SCOPE compliance).

`kernel/src/pci/topology.rs` carried machine-specific *policy* — which
AMD card is the display candidate — inside Ring 0. RING0_SCOPE's
migration candidates list names it verbatim ("Política Navi33 ...
`discover_gpu_candidates`"), and DQ-38-7(a) named Phase 39 its
relocation phase. This tool is the policy's post-relocation home: it
reproduces `discover_gpu_candidates` verbatim over the kernel's own
BDF-enumeration print (`[PCI] device bdf=... vendor=... device=...
class=... subclass=...` — the mechanism surface that stays in the
kernel) and emits the same `[GPU]` verdict lines the kernel emitted.

The consumer is the bench campaign: `kernel/logs/r38-hw/NOTES.md`
(38-HW-1..4 — the sacrificial-dGPU / GPU-claim legs) consumes the
verdict to name which AMD function is the display candidate on the
bench box. Feed it the serial log of a `pci`-featured boot (the
`[PCI] device` lines are printed unconditionally by enumeration); it
never runs a guest, claims no tier, and invents no silicon facts —
a candidate name is recorded by its verbatim device-id, never claimed
as Navi 33.

Usage:
    navi33_candidates.py <serial-or-qemu.log>   # or stdin
"""

import re
import sys
from dataclasses import dataclass
from enum import Enum

# ── the relocated policy, verbatim from kernel/src/pci/topology.rs ────

MAX_PCI_DEVICES = 64
MAX_GPU_CANDIDATES = 16

AMD_VENDOR_ID = 0x1002
DISPLAY_CLASS = 0x03

NAVI33_DEVICE_IDS = frozenset(
    {0x7480, 0x7481, 0x7483, 0x7487, 0x7489, 0x7490, 0x7491, 0x7493}
)


class GpuConfidence(Enum):
    ExactNavi33 = "ExactNavi33"
    AmdDisplayController = "AmdDisplayController"
    AssociatedFunction = "AssociatedFunction"
    UnknownAmdDevice = "UnknownAmdDevice"


@dataclass(frozen=True)
class Bdf:
    segment: int
    bus: int
    device: int
    function: int

    def __str__(self) -> str:
        return (
            f"{self.segment:04x}:{self.bus:02x}:"
            f"{self.device:02x}.{self.function}"
        )


@dataclass(frozen=True)
class PciDeviceRecord:
    """The mechanism's enumeration print, parsed — BDF + vendor/device/
    class/subclass are all the kernel ever owed the policy."""

    bdf: Bdf
    vendor_id: int
    device_id: int
    class_code: int
    subclass: int


@dataclass
class GpuCandidate:
    bdf: Bdf
    vendor_id: int
    device_id: int
    class_code: int
    subclass: int
    confidence: GpuConfidence


_DEVICE_LINE = re.compile(
    r"\[PCI\] device bdf=([0-9a-fA-F]{4}):([0-9a-fA-F]{2}):([0-9a-fA-F]{2})"
    r"\.([0-9]) vendor=([0-9a-fA-F]{4}) device=([0-9a-fA-F]{4})"
    r" class=([0-9a-fA-F]{2}) subclass=([0-9a-fA-F]{2})"
)


def parse_devices(lines) -> list[PciDeviceRecord]:
    devices: list[PciDeviceRecord] = []
    for line in lines:
        m = _DEVICE_LINE.search(line)
        if m is None:
            continue
        seg, bus, dev, fn, vendor, devid, cls, sub = m.groups()
        devices.append(
            PciDeviceRecord(
                bdf=Bdf(int(seg, 16), int(bus, 16), int(dev, 16), int(fn)),
                vendor_id=int(vendor, 16),
                device_id=int(devid, 16),
                class_code=int(cls, 16),
                subclass=int(sub, 16),
            )
        )
    return devices


def _emit(candidate: GpuCandidate) -> None:
    if candidate.confidence in (
        GpuConfidence.ExactNavi33,
        GpuConfidence.AmdDisplayController,
    ):
        print(
            f"[GPU] AMD display candidate bdf={candidate.bdf} "
            f"vendor={candidate.vendor_id:04x} "
            f"device={candidate.device_id:04x} "
            f"class={candidate.class_code:02x} "
            f"confidence={candidate.confidence.value}"
        )
    elif candidate.confidence is GpuConfidence.AssociatedFunction:
        print(
            f"[GPU] associated function bdf={candidate.bdf} "
            f"vendor={candidate.vendor_id:04x} "
            f"device={candidate.device_id:04x} "
            f"class={candidate.class_code:02x} "
            f"subclass={candidate.subclass:02x}"
        )
    # UnknownAmdDevice: the kernel printed nothing for it — verbatim.


def discover_gpu_candidates(devices: list[PciDeviceRecord]) -> list[GpuCandidate]:
    """Verbatim port of the removed kernel method: first the AMD pass
    (ExactNavi33/AmdDisplayController/UnknownAmdDevice), then the
    associated-function sweep on the same segment/bus/device."""

    candidates: list[GpuCandidate] = []
    truncated = False

    def push(candidate: GpuCandidate) -> None:
        nonlocal truncated
        if any(c.bdf == candidate.bdf for c in candidates):
            return
        if len(candidates) >= MAX_GPU_CANDIDATES:
            if not truncated:
                truncated = True
                print("[GPU] candidate storage full; candidates truncated")
            return
        candidates.append(candidate)
        _emit(candidate)

    for device in devices:
        if device.vendor_id != AMD_VENDOR_ID:
            continue
        if device.device_id in NAVI33_DEVICE_IDS and device.class_code == DISPLAY_CLASS:
            confidence = GpuConfidence.ExactNavi33
        elif device.class_code == DISPLAY_CLASS:
            confidence = GpuConfidence.AmdDisplayController
        else:
            confidence = GpuConfidence.UnknownAmdDevice
        push(
            GpuCandidate(
                bdf=device.bdf,
                vendor_id=device.vendor_id,
                device_id=device.device_id,
                class_code=device.class_code,
                subclass=device.subclass,
                confidence=confidence,
            )
        )

    for candidate in list(candidates):
        if candidate.confidence not in (
            GpuConfidence.ExactNavi33,
            GpuConfidence.AmdDisplayController,
        ):
            continue
        for device in devices:
            if (
                device.bdf.segment == candidate.bdf.segment
                and device.bdf.bus == candidate.bdf.bus
                and device.bdf.device == candidate.bdf.device
                and device.bdf.function != candidate.bdf.function
            ):
                push(
                    GpuCandidate(
                        bdf=device.bdf,
                        vendor_id=device.vendor_id,
                        device_id=device.device_id,
                        class_code=device.class_code,
                        subclass=device.subclass,
                        confidence=GpuConfidence.AssociatedFunction,
                    )
                )

    return candidates


def main(argv: list[str]) -> int:
    if len(argv) > 1 and argv[1] != "-":
        with open(argv[1], "r", encoding="utf-8", errors="replace") as fh:
            lines = fh.readlines()
    else:
        lines = sys.stdin.readlines()
    devices = parse_devices(lines)
    if not devices:
        print(
            "navi33_candidates: no `[PCI] device` enumeration lines in input",
            file=sys.stderr,
        )
        return 2
    discover_gpu_candidates(devices)
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
