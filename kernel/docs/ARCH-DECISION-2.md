# ARCH-DECISION-2 — VeridianOS target architecture (scaffolding model)

Status: RATIFIED (owner + architect). Supersedes the three-option framing.
Refined by ARCH-DECISION-3 (`ARCH-DECISION-3-LINUX-DRIVER-DOMAIN.md`) — the LDD charter (PROPOSED at Phase 29.1; binds on ratification).

## 1. Thesis
Option 3 as mechanism, Option 2 as destination.
VeridianOS is a capability microkernel that owns hardware (IOMMU, IRQ,
timers, memory, vCPU scheduling) and runs Linux as a driver-domain /
compat guest (mechanism). Native components and apps are the destination.
Linux is scaffolding: it carries load until native walls bear it, then is
dismantled per-device, not by big-bang. Precedent: Genode/Sculpt, ChromeOS/crosvm.

## 2. Provider symmetry (hard invariant INV-SYM)
The kernel does not distinguish a native driver from a driver-domain.
platform/broker delivers MMIO, IRQ, and DmaDomain through the same
capability-mediated interface in both cases; the provider is a swappable
backend behind that interface. Consequence: replacing Linux for a device
is a manifest swap; the rest of the system observes no change. This
symmetry is a design requirement NOW. Any device-facing resource delivered
outside this interface is a violation.

## 3. Decay criterion (CRIT-DECAY)
A Linux-hosted function MUST migrate to native when ANY holds:
 (a) it sits on a security-critical path whose authority the capability
     model cannot mediate while hosted;
 (b) its VM-exit/IPC overhead measurably violates a declared bound for a
     first-class deliverable;
 (c) it is required for boot or recovery without Linux present;
 (d) a native implementation passes the same conformance suite as the
     driver-domain backend (the symmetry test), reducing migration to a
     manifest swap.
Without (d) migration is not authorized; with (d) it is mechanical.
This criterion is written; unwritten migration never happens.

## 4. POSIX rule (INV-POSIX)
POSIX is a user-space library, never the kernel contract. open/fork/dup
presuppose an environment-authoritative model and silently kill the
capability model if they enter the kernel ABI. The compat layer (libc,
sockets, fonts, GPU, audio) lives entirely above the syscall/capability
boundary.

## 5. Component ABI (first-class deliverable)
The native component ABI has three consumers with different requirements:
the VMM, future native drivers, and native apps. It is designed for all
three from Phase 6; designing for the VMM alone mortgages the other two.
The ABI is explicitly UNSTABLE; no stability promise before Phase 8/9.

## 6. F-16 elevation (security boundary)
With third-party manifests, reject-at-declaration / mask-at-delegation is
the boundary between "the system refuses a badly-declared driver" and
"the system accepts and fails strangely at runtime". Therefore:
 - the Phase-6 consumer MUST call validate_rights_subset and reject
   non-subset grants at declaration (fail-closed);
 - Capability::mint retains rights.mask as defense-in-depth at delegation.
F-16 is a hard Phase-6 gate, not cosmetic debt. Competitive advantage: a
driver whose manifest declares exactly which hardware it touches is
auditable in a way no Linux kernel module is. Design for that argument.

## 7. Ecosystem honesty
Third-party ecosystem requires ABI stability, docs, tooling; that is where
amateur OSes die. Do not promise stability before Phase 8/9.
