# VFS-1A Authorization Decision (V0.R2 — REPLACES V0.R1 decision)

## Feasibility result: EXACT EXTRACTION FEASIBLE

The proposed 3-file slice {ipc, types, error} is NOT closed (ipc.rs requires
security.rs). The true dependency closure is the 4-file set
{error, types, security, ipc}, which IS closed and compiles byte-exact.

## Gate evidence (temporary crate /mnt/c/Users/leo1l/veridian-vfs-v1a-feasibility)

```
copied source files byte-identical to c04034e : YES (all 4)
cargo fmt --check                             : exit 0
cargo check                                   : exit 0
cargo test                                    : exit 0 (326 passed, 0 failed)
cargo clippy --all-targets -- -D warnings     : exit 0 (0 warnings)
```

The generated module shell carries `#![allow(dead_code)]` because
HandleDeliveryMode/HandleDeliveryState/HandleDeliveryRecord are
forward-declared in security.rs and consumed by server.rs (a later slice).
No byte-exact source file was edited; no state/server module was added.

## Authorization checklist

```
c04034e bundle delivered and verifies            = PASS (bundle ab8838c3, clone fsck clean)
base + patch tree equals c04034e tree            = PASS (tree 3a350c5b both)
reconstructed package verifies                   = PASS (23/23 bytes, new SHA f7b2d470)
final semantic docs contain no contradictions    = PASS (18 opcodes; base doc labelled historical)
target matrix has exact path/blob evidence       = PASS
proposed extraction dependency closure complete  = PASS (4-file closure)
temporary extracted crate compiles and tests     = PASS (326 tests)
copied source files remain byte-exact            = PASS
no kernel/hardening target path involved         = PASS
```

## Decision

```
VFS-1A = AUTHORIZED
```

VFS-1A = byte-exact import of the 4-file closure
{src/error.rs, src/types.rs, src/security.rs, src/ipc.rs} as a no_std
protocol crate. This is the wire/identity/protocol + rights layer.

Transport and kernel-sensitive phases remain SEPARATELY GATED and are NOT
authorized here. kernel IPC modification = not authorized.
