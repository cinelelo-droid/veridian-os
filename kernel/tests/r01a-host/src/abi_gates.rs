//! S5 (Phase 6): INV-POSIX + syscall-ABI structural gates.
//!
//! The kernel syscall ABI is the component ABI surface (ARCH-DECISION-2 Â§4/Â§5).
//! INV-POSIX: POSIX process/fd-model verbs live only in user-space libraries â€”
//! they must never appear as kernel syscall numbers. The gate scans the two
//! ABI sources of truth (shared contract + kernel dispatch) and asserts:
//!
//! 1. No POSIX-family `SYS_*` constant exists in either file.
//! 2. The `SYS_*` name sets of both files are IDENTICAL (no drift between the
//!    user-space contract and the kernel dispatch).
//! 3. Kernel syscall numbering is contiguous from 0 with no gaps (stable,
//!    dense numbering; adding a syscall appends, never inserts).
//!
//! `SYS_WAIT` is NOT POSIX here: it is the seL4-style notification wait
//! (endpoint semantics), unrelated to waitpid.

use crate::source_pins::read_anchor;

// Repo-root-relative anchors â€” resolved by `crate::source_pins` so a
// copied harness can repoint them via R01A_HOST_REPO_ROOT.
const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
const KERNEL_ABI: &str = "kernel/src/syscall/abi.rs";
const KERNEL_DISPATCH: &str = "kernel/src/syscall/mod.rs";
const KERNEL_CAPABILITY: &str = "kernel/src/cap/capability.rs";
const KERNEL_CAP_SPACE: &str = "kernel/src/cap/space.rs";
const KERNEL_VM: &str = "kernel/src/vm.rs";
const KERNEL_SYSCALL_HELPERS: &str = "kernel/src/syscall/helpers.rs";
const KERNEL_OWNERSHIP: &str = "kernel/src/platform/ownership.rs";
const KERNEL_DMA_DOMAIN: &str = "kernel/src/dma_domain.rs";

/// POSIX process/fd-model verbs that must never be kernel syscalls
/// (environment-authoritative model; ARCH-DECISION-2 Â§4).
const BANNED_POSIX_NAMES: &[&str] = &[
    "OPEN", "OPENAT", "CREAT", "FORK", "VFORK", "CLONE", "DUP", "DUP2", "DUP3", "PIPE",
    "PIPE2", "CLOSE", "FCNTL", "IOCTL", "EXEC", "EXECVE", "EXECV", "KILL", "TKILL",
    "GETPID", "GETPPID", "WAITPID", "WAIT4", "MMAP", "MUNMAP", "MMAP2", "BRK", "SBRK",
    "LSEEK", "SEEK", "STAT", "FSTAT", "LSTAT", "READ", "PREAD", "WRITE", "PWRITE",
    "READV", "WRITEV", "CHDIR", "FCHDIR", "GETCWD", "MKDIR", "RMDIR", "UNLINK", "RENAME",
    "LINK", "SYMLINK", "READLINK", "CHMOD", "FCHMOD", "UMASK", "SOCKET", "BIND_SOCK",
    "CONNECT", "ACCEPT", "SENDTO", "RECVFROM", "SETUID", "SETGID", "GETUID", "GETGID",
];

fn sys_names(path: &str) -> Vec<String> {
    let src = read_anchor(path);
    let mut names = Vec::new();
    for line in src.lines() {
        let line = line.trim();
        // Only constant declarations, not comments or uses.
        if let Some(rest) = line.strip_prefix("pub const SYS_") {
            let name: String = rest
                .chars()
                .take_while(|c| *c == '_' || c.is_ascii_alphanumeric())
                .collect();
            if !name.is_empty() {
                names.push(format!("SYS_{name}"));
            }
        }
    }
    names.sort();
    names
}

#[test]
fn inv_posix_no_posix_syscall_in_kernel_abi() {
    for path in [KERNEL_ABI, SHARED_ABI] {
        let names = sys_names(path);
        for banned in BANNED_POSIX_NAMES {
            let candidate = format!("SYS_{banned}");
            assert!(
                !names.contains(&candidate),
                "INV-POSIX violation: {candidate} exists in {path} â€” POSIX verbs live only in user-space"
            );
        }
    }
}

#[test]
fn syscall_abi_contract_and_dispatch_do_not_drift() {
    let shared = sys_names(SHARED_ABI);
    let kernel = sys_names(KERNEL_ABI);
    assert!(
        !shared.is_empty() && !kernel.is_empty(),
        "ABI sources must declare SYS_* constants"
    );
    assert_eq!(
        shared, kernel,
        "shared/src/syscall_abi.rs and kernel/src/syscall/abi.rs drifted â€” the user-space contract and kernel dispatch must stay in sync"
    );
}

/// IPC-FASE2: rows a sibling lane has claimed but not yet merged —
/// numbering stays dense *around* them. Row 88 is parked for
/// `SYS_IRQ_CONTROL` (lane `exp-irq`); the reservation is removed when
/// that row lands (the ipc-fase1 row-85 parking convention).
const PARKED_ROWS: &[u64] = &[88];

#[test]
fn kernel_syscall_numbering_is_dense_and_stable() {
    let src = read_anchor(KERNEL_ABI);
    let mut numbers = Vec::new();
    for line in src.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("pub const SYS_") {
            if let Some(eq) = rest.find('=') {
                let after = rest[eq + 1..].trim_start();
                let value: String = after
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect();
                if let Ok(n) = value.parse::<u64>() {
                    numbers.push(n);
                }
            }
        }
    }
    numbers.sort();
    numbers.dedup();
    let mut expected: u64 = 0;
    for n in numbers.iter() {
        while PARKED_ROWS.contains(&expected) {
            expected += 1;
        }
        assert_eq!(
            *n, expected,
            "kernel syscall numbering must be contiguous from 0 (mod PARKED_ROWS) â€” gap or insertion at {expected}"
        );
        expected += 1;
    }
    assert!(
        !numbers.is_empty(),
        "kernel ABI must declare SYS_* constants"
    );
}

/// Â§8.3-19: typed-error VALUE equality between the ABI twins. The
/// name-set gate proves names match; this proves each `SYS_ERR_*`
/// constant carries the same VALUE in `kernel/src/syscall/abi.rs` and
/// `shared/src/syscall_abi.rs`, and that the values are unique across the
/// typed-error sequence.
/// Mutation criterion: change either twin's `SYS_ERR_RECLAIM_RETAINED`
/// to `-8` or `-10` â€” the equality or uniqueness assertion fails.
#[test]
fn typed_error_values_are_equal_and_unique_in_both_twins() {
    fn sys_err_values(path: &str) -> std::collections::BTreeMap<String, u64> {
        let src = read_anchor(path);
        let mut map = std::collections::BTreeMap::new();
        for line in src.lines() {
            let line = line.trim();
            let Some(rest) = line.strip_prefix("pub const SYS_ERR_") else {
                continue;
            };
            let name: String = rest
                .chars()
                .take_while(|c| *c == '_' || c.is_ascii_alphanumeric())
                .collect();
            let Some(eq) = rest.find('=') else {
                continue;
            };
            let expr = rest[eq + 1..].trim_end_matches(';').trim();
            let value = if let Some(offset) = expr.strip_prefix("u64::MAX -") {
                let offset: u64 = offset.trim().parse().expect("err offset");
                u64::MAX - offset
            } else {
                expr.parse().expect("typed error value")
            };
            map.insert(format!("SYS_ERR_{name}"), value);
        }
        map
    }

    let kernel = sys_err_values(KERNEL_ABI);
    let shared = sys_err_values(SHARED_ABI);
    assert!(
        !kernel.is_empty() && !shared.is_empty(),
        "both twins must declare SYS_ERR_* constants"
    );
    assert_eq!(
        kernel, shared,
        "typed error VALUES drifted between the ABI twins"
    );

    // Uniqueness across the sequence â€” two names sharing a value would
    // alias typed errors at the ABI boundary.
    let mut values: Vec<u64> = kernel.values().copied().collect();
    let count = values.len();
    values.sort_unstable();
    values.dedup();
    assert_eq!(
        values.len(),
        count,
        "typed error values must be unique â€” no aliased codes"
    );

    // A-19-5's slot: RETAINED occupies the -9 slot of the MAX-N sequence.
    assert_eq!(
        kernel["SYS_ERR_RECLAIM_RETAINED"],
        u64::MAX - 9,
        "SYS_ERR_RECLAIM_RETAINED keeps its reserved value"
    );
}

/// F-6 (Phase 19.18a): the `SYS_DMA_MAP` argument order is pinned to the
/// ratified R0.6 Â§2.6 order â€” `map(domain, iova, frame_cptr, len, perms)` â€”
/// RDI=domain_cptr RSI=iova RDX=frame_cptr R10=len R8=perms. The dispatcher
/// arm and BOTH ABI twins must agree. Mutation criterion: transposing RSI
/// and RDX in the dispatcher call (the original F-6 defect) rewrites the
/// normalized call text and fails the first assertion; dropping the register
/// mapping from either twin's doc fails the twin loop.
#[test]
fn sys_dma_map_argument_order_is_pinned() {
    let dispatch = read_anchor(KERNEL_DISPATCH);
    let flat: String = dispatch.chars().filter(|c| !c.is_whitespace()).collect();

    // MAP arm: frame_cptr is read from RDX, iova from RSI â€” the ratified
    // order. `dma_domain_map`'s parameter order is (root, domain, frame,
    // iova, len, perms), so the register sequence appears as rdx then rsi.
    assert!(
        flat.contains(
            "dma_domain_map(caller_root,frame.rdi,frame.rdx,frame.rsi,frame.r10,perms"
        ),
        "SYS_DMA_MAP dispatch order drifted â€” expected RDI=domain RSI=iova \
         RDX=frame_cptr R10=len R8=perms"
    );
    // UNMAP arm: RDI=domain RSI=iova RDX=len.
    assert!(
        flat.contains("dma_domain_unmap(caller_root,frame.rdi,frame.rsi,frame.rdx)"),
        "SYS_DMA_UNMAP dispatch order drifted â€” expected RDI=domain RSI=iova RDX=len"
    );

    // Both ABI twins document the same register mapping.
    for path in [KERNEL_ABI, SHARED_ABI] {
        let src = read_anchor(path);
        let flat: String = src.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            flat.contains("map(domain,iova,frame_cptr,len,perms)"),
            "{path}: SYS_DMA_MAP doc order drifted from the ratified \
             (domain, iova, frame_cptr, len, perms)"
        );
        assert!(
            flat.contains("RSI=iovaRDX=frame_cptr"),
            "{path}: SYS_DMA_MAP register mapping missing or transposed â€” \
             expected RSI=iova RDX=frame_cptr"
        );
    }
}

// â”€â”€â”€ R0.8 / Phase 24.2 pins â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
//
// The device/broker block (70â€“79, Provisional) and the `Authority` cap
// type are contract-ahead-of-code rows ratified in Phase 23.3. These
// gates pin the const surface and the structural rejections so the
// contract rows cannot silently drift before dispatch lands in 24.3.

fn const_value(path: &str, name: &str) -> Option<u64> {
    let src = read_anchor(path);
    for line in src.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("pub const ") else {
            continue;
        };
        let Some(eq) = rest.find('=') else {
            continue;
        };
        let const_name: String = rest[..eq].trim_end().to_string();
        let const_name = const_name
            .strip_suffix(": u64")
            .or_else(|| const_name.strip_suffix(": u8"))
            .or_else(|| const_name.strip_suffix(": u32"))
            .unwrap_or(&const_name)
            .to_string();
        if const_name != name {
            continue;
        }
        let expr = rest[eq + 1..].trim_end_matches(';').trim();
        if let Some(offset) = expr.strip_prefix("u64::MAX -") {
            return Some(u64::MAX - offset.trim().parse::<u64>().expect("err offset"));
        }
        return expr.parse().ok();
    }
    None
}

/// Phase 24.2: `SYS_DEVICE_CLAIM` = 70 opens the device/broker block and
/// 71â€“79 are pinned reserved in BOTH twins â€” the dense-numbering gate
/// then holds the whole 0..79 surface contiguous. Mutation criterion:
/// renumbering the claim op or deleting a reserved const fails value or
/// density.
#[test]
fn device_claim_block_numbering_is_pinned() {
    for path in [KERNEL_ABI, SHARED_ABI] {
        assert_eq!(
            const_value(path, "SYS_DEVICE_CLAIM"),
            Some(70),
            "{path}: SYS_DEVICE_CLAIM must be 70 (R0_E1 Â§3.7)"
        );
        for n in 71..=79u64 {
            assert_eq!(
                const_value(path, &format!("SYS_DEVICE_RESERVED_{n}")),
                Some(n),
                "{path}: device/broker block slot {n} must stay a named \
                 reservation â€” no silent allocation in the Provisional block"
            );
        }
    }
}

/// Phase 24.2: the `SYS_ERR_DEVICE_*` band occupies exactly
/// `u64::MAX-11 ..= u64::MAX-15` in both twins (R0_E1 Â§2). The generic
/// equality/uniqueness gate covers drift; this pins the contract values.
#[test]
fn device_claim_error_band_is_pinned() {
    for (name, offset) in [
        ("SYS_ERR_DEVICE_UNKNOWN", 11u64),
        ("SYS_ERR_DEVICE_CLAIMED", 12),
        ("SYS_ERR_DEVICE_INDETERMINATE", 13),
        ("SYS_ERR_DEVICE_FAILED", 14),
        ("SYS_ERR_CLAIM_INVALID", 15),
    ] {
        for path in [KERNEL_ABI, SHARED_ABI] {
            assert_eq!(
                const_value(path, name),
                Some(u64::MAX - offset),
                "{path}: {name} must be u64::MAX-{offset} (R0_E1 Â§2)"
            );
        }
    }
}

/// Phase 24.2: `CapType::Authority` = 18 â€” kernel discriminant order is
/// authoritative (the F-22-1x lesson): the shared `CAP_TYPE_AUTHORITY`
/// const must equal 18 AND the kernel enum must declare `Authority = 18`.
/// Grant classes pack into `object_ref` as u8 1/2/3 â€” pinned in the
/// shared twin.
#[test]
fn authority_cap_type_and_grant_class_parity() {
    assert_eq!(
        const_value(SHARED_ABI, "CAP_TYPE_AUTHORITY"),
        Some(18),
        "shared twin: CAP_TYPE_AUTHORITY must be 18 (R0_E1 Â§4 row 18)"
    );
    for (name, value) in [
        ("AUTHORITY_GRANT_VM_HOSTING", 1u64),
        ("AUTHORITY_GRANT_DEVICE_DMA", 2),
        ("AUTHORITY_GRANT_BROKER_FACING", 3),
    ] {
        assert_eq!(
            const_value(SHARED_ABI, name),
            Some(value),
            "shared twin: {name} must be {value} (R0.8 Â§6 grant classes)"
        );
    }
    let cap_src = read_anchor(KERNEL_CAPABILITY);
    assert!(
        cap_src.contains("Authority = 18"),
        "kernel twin: CapType::Authority must keep discriminant 18"
    );
}

/// Phase 24.2: the Authority structural properties are pinned at the
/// exact enforcement points â€” unconditionally non-delegable over
/// COPY/MINT (resolve_source_grantable), MOVE (move_cap_between_slots),
/// and IPC deposit (deposit_ipc_caps_transactional); non-retypeable via
/// absence from both `parse_cap_type` and `validate_retype_request`;
/// fixed R|W at the insert funnel. Mutation criterion: deleting any one
/// check fails this pin.
#[test]
fn authority_structural_gates_are_present() {
    let space = read_anchor(KERNEL_CAP_SPACE);
    let flat: String = space.chars().filter(|c| !c.is_whitespace()).collect();

    // The three unconditional rejection sites + the funnel mask. (The
    // flattened source strips whitespace inside string literals too, so
    // the needles are whitespace-free.)
    assert_eq!(
        flat.matches("\"Authoritycapabilitiesarenotdelegable\"").count(),
        2,
        "cap/space.rs: the non-delegable rejection must cover BOTH \
         resolve_source_grantable (COPY/MINT) and move_cap_between_slots"
    );
    assert!(
        flat.contains("\"AuthoritycapabilitiesarenottransferableoverIPC\""),
        "cap/space.rs: deposit_ipc_caps_transactional must reject \
         Authority pre-commit"
    );
    assert!(
        flat.contains("\"AuthoritycapabilityrightsexceedthefixedR|Wmask\""),
        "cap/space.rs: the insert funnel must enforce the fixed R|W mask"
    );

    // Non-retypeable: no Authority arm in either decode point â€” a type
    // that cannot be parsed or validated can never be retyped.
    let helpers = read_anchor(KERNEL_SYSCALL_HELPERS);
    let helpers_flat: String = helpers.chars().filter(|c| !c.is_whitespace()).collect();
    let parse_fn_start = helpers_flat
        .find("fnparse_cap_type")
        .expect("parse_cap_type missing");
    let parse_fn = &helpers_flat[parse_fn_start..];
    assert!(
        !parse_fn.contains("CapType::Authority"),
        "parse_cap_type must NOT decode 18 â€” Authority is non-retypeable"
    );
    let validate_start = flat
        .find("fnvalidate_retype_request")
        .expect("validate_retype_request missing");
    let validate_fn = &flat[validate_start..flat.len().min(validate_start + 3000)];
    assert!(
        !validate_fn.contains("CapType::Authority"),
        "validate_retype_request must NOT have an Authority arm â€” \
         non-retypeable per R0.8 Â§6"
    );

    // mint() itself rejects Authority unconditionally (defense in depth â€”
    // an Authority can never carry GRANT anyway).
    let cap_src = read_anchor(KERNEL_CAPABILITY);
    let cap_flat: String = cap_src.chars().filter(|c| !c.is_whitespace()).collect();
    let mint_start = cap_flat.find("pubfnmint(&self").expect("mint() missing");
    let mint_fn = &cap_flat[mint_start..cap_flat.len().min(mint_start + 1200)];
    assert!(
        mint_fn.contains("CapType::Authority"),
        "Capability::mint must reject Authority before the GRANT check"
    );
}

/// Phase 24.3: `SYS_DEVICE_CLAIM` is wired into kernel dispatch â€” the
/// arm validates the reserved-zero registers, resolves the caller root,
/// calls `CapabilitySpace::device_claim`, writes the claim generation to
/// `frame.rdx` on success, and maps `ClaimError` through the typed band
/// (`as_return_code`). Mutation criterion: removing the arm, the
/// reserved-register gate, or the RDX write-back fails this pin.
#[test]
fn device_claim_dispatch_arm_is_wired() {
    let dispatch = read_anchor(KERNEL_DISPATCH);
    let flat: String = dispatch
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();

    assert!(
        flat.contains("crate::syscall::abi::SYS_DEVICE_CLAIM=>{"),
        "syscall/mod.rs: the SYS_DEVICE_CLAIM match arm must exist"
    );
    assert!(
        flat.contains(
            "frame.r9!=0||frame.r12!=0||frame.r13!=0||frame.r14!=0||frame.r15!=0"
        ),
        "syscall/mod.rs: reserved registers R9/R12-R15 must be checked \
         for zero before the claim runs"
    );
    assert!(
        flat.contains("returncrate::syscall::abi::SYS_ERR_CLAIM_INVALID;"),
        "syscall/mod.rs: nonzero reserved registers must fail closed \
         with SYS_ERR_CLAIM_INVALID"
    );
    assert!(
        flat.contains("space.device_claim("),
        "syscall/mod.rs: the arm must call CapabilitySpace::device_claim"
    );
    assert!(
        flat.contains("frame.rdx=generationasu64;"),
        "syscall/mod.rs: success must write the claim generation into \
         RDX (the row-70 output register)"
    );
    assert!(
        flat.contains("Err(err)=>err.as_return_code()"),
        "syscall/mod.rs: ClaimError must map through as_return_code so \
         the typed band reaches RAX"
    );

    // The op itself lives in cap/space â€” pin the structural gate order:
    // decode -> access -> SystemManager profile -> inventory -> Â§2.6
    // lifecycle -> target resolution -> preflight -> install -> publish.
    let space = read_anchor(KERNEL_CAP_SPACE);
    let space_flat: String = space.chars().filter(|c| !c.is_whitespace()).collect();
    for needle in [
        "lettarget=decode_claim_target(packed_target)?;",
        "ifself.root_profile(caller_root.object_handle())!=Some(RootCspaceProfile::SystemManager)",
        "lettree=claim_inventory_tree();",
        "Some(ClaimRecordState::Live)=>returnErr(ClaimError::Claimed)",
        "Some(ClaimRecordState::Indeterminate)=>returnErr(ClaimError::Indeterminate)",
        "Some(ClaimRecordState::Failed)=>returnErr(ClaimError::Failed)",
        "letclaim_gen=ownership::allocate_claim_generation()",
        "ownership::grant_ownership(",
        "ownership::bind_cap(",
    ] {
        assert!(
            space_flat.contains(needle),
            "cap/space.rs: claim pipeline step missing: {needle}"
        );
    }
}

/// Phase 24.4: the R0.8 ownership gates are wired â€” every delegated
/// device-resource cap is confined to its OwningRoot's CSpace under the
/// live claim generation, the IPC deposit channel applies the identical
/// receiver-root rule, retypeâ†’IoMem over a declared window requires
/// ownership, INTERRUPT_BIND/IRQ_ACK reject multi-line ranges, and
/// VIRTIO_BIND records claim-equivalent ownership. Mutation criterion:
/// removing any gate or the rebind propagation fails this pin.
#[test]
fn ownership_gates_are_wired() {
    let space = read_anchor(KERNEL_CAP_SPACE);
    let flat: String = space.chars().filter(|c| !c.is_whitespace()).collect();

    // Â§1.4 delegation gate exists and is consulted by all three verbs.
    for needle in [
        "fndelegation_binding_gate(",
        "self.delegation_binding_gate(&source_cap,root_cnode_id,&dest_cnode_cap)?;",
        "fndest_cnode_root_packed(",
    ] {
        assert!(
            flat.contains(needle),
            "cap/space.rs: delegation gate missing: {needle}"
        );
    }
    // Legal derivations rebind the child (COPY and MINT paths).
    assert!(
        flat.matches("ownership::rebind_cap(source_cap.cdt_node,source_cap.cdt_gen,cdt_node,cdt_gen)")
            .count()
            >= 2,
        "cap/space.rs: COPY and MINT must both rebind the derived child"
    );
    // IPC deposit: the receiver_root ownership check + rebind of the
    // deposited children (F-23-01's structural half).
    assert!(
        flat.contains("pack_owner_root(receiver_root.id,receiver_root.generation)"),
        "cap/space.rs: IPC deposit must compare the receiver root to the OwningRoot"
    );
    assert!(
        flat.contains("source.cdt_node,source.cdt_gen,derived_nodes[index].0,derived_nodes[index].1"),
        "cap/space.rs: IPC deposit must rebind each deposited child"
    );
    // Â§1.3 row 3: retypeâ†’IoMem consults the declared inventory and
    // requires the caller's root to own the intersected device under a
    // live claim generation; F-24.8a-1: the installed cap is bound to
    // every covered (DeviceId, claim_generation).
    for needle in [
        "ifletSome(tree)=claim_inventory_tree()",
        "MmioWindow::new(target_phys,total_size)",
        "ownership::owner_of(&device.id())",
        "ownership::bind_cap(node,edge_gen,device,claim_gen)",
    ] {
        assert!(
            flat.contains(needle),
            "cap/space.rs: retypeâ†’IoMem declared-range gate missing: {needle}"
        );
    }
    // Â§1.3 row 47: VIRTIO_BIND is claim-equivalent â€” grant + bind +
    // unwind, latch preserved.
    for needle in [
        "ownership::claim_state(&device).is_some()",
        "ownership::grant_ownership(device,claim_gen,dest_root_packed)",
        "ownership::bind_cap(cap.cdt_node,cap.cdt_gen,device,claim_gen)",
        "ownership::release_ownership(&device,claim_gen)",
        "crate::virtio::handoff::mark_handed_off(device_handle)",
    ] {
        assert!(
            flat.contains(needle),
            "cap/space.rs: VIRTIO_BIND ownership gate missing: {needle}"
        );
    }

    // Â§5: both dispatch arms consult the singleton helper before using
    // the range start.
    let dispatch = read_anchor(KERNEL_DISPATCH);
    let dflat: String = dispatch.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(
        dflat.matches("interrupt_cap.interrupt_singleton_line()").count() >= 2,
        "syscall/mod.rs: INTERRUPT_BIND and IRQ_ACK must both reject \
         multi-line ranges via interrupt_singleton_line()"
    );

    // The helper itself lives on Capability next to the range encoding.
    let capability = read_anchor(KERNEL_CAPABILITY);
    let cflat: String = capability.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(
        cflat.contains("pubconstfninterrupt_singleton_line(&self)->Option<u16>"),
        "capability.rs: interrupt_singleton_line must exist for the Â§5 gate"
    );
}

/// Phase 24.5b: rows 50/60 consume the `Authority` cap â€” the retired
/// tagged-`VirtioDevice` overload is gone from `vm.rs`, and the space
/// predicates pin the exact contract shapes. Mutation criterion:
/// reintroducing the tagged path, dropping a type/class check, or
/// removing the Vm route on row 60 fails this pin.
#[test]
fn authority_consumption_repoint_gates_are_present() {
    let space = read_anchor(KERNEL_CAP_SPACE);
    let flat: String = space.chars().filter(|c| !c.is_whitespace()).collect();

    // Row 50: `lookup_vm_authority` requires CapType::Authority +
    // VmHosting class + WRITE + a valid CDT node.
    let vm_start = flat
        .find("fnlookup_vm_authority")
        .expect("lookup_vm_authority missing");
    let vm_fn = &flat[vm_start..flat.len().min(vm_start + 1600)];
    for needle in [
        "CapType::Authority",
        "AuthorityGrantClass::VmHosting",
        "CapRights::WRITE",
        "require_valid_cdt",
    ] {
        assert!(
            vm_fn.contains(needle),
            "cap/space.rs row 50 predicate missing: {needle}"
        );
    }

    // Row 60: `lookup_dma_creation_authority` accepts Vm or Authority
    // with DeviceDma|VmHosting, each +WRITE + valid CDT.
    let dma_start = flat
        .find("fnlookup_dma_creation_authority")
        .expect("lookup_dma_creation_authority missing");
    let dma_fn = &flat[dma_start..flat.len().min(dma_start + 1600)];
    for needle in [
        "CapType::Vm",
        "CapType::Authority",
        "AuthorityGrantClass::DeviceDma",
        "AuthorityGrantClass::VmHosting",
        "CapRights::WRITE",
    ] {
        assert!(
            dma_fn.contains(needle),
            "cap/space.rs row 60 predicate missing: {needle}"
        );
    }

    // The test-only issuance seam exists; the retired tagged bind and
    // tag check must not return anywhere in the space layer.
    assert!(
        flat.contains("fntest_install_authority_cap"),
        "cap/space.rs: test-only Authority issuance seam missing"
    );
    for retired in ["bind_vm_authority_to_cnode_slot", "is_vm_authority_ref"] {
        assert!(
            !flat.contains(retired),
            "cap/space.rs: retired tagged surface must not return: {retired}"
        );
    }

    // The tagged registry/overload is gone from vm.rs entirely.
    let vm = read_anchor(KERNEL_VM);
    let vflat: String = vm.chars().filter(|c| !c.is_whitespace()).collect();
    // Declaration-exact needles: doc comments may still name the
    // retired surface when explaining the re-point.
    for retired in [
        "constVM_AUTHORITY_TAG",
        "fnregister_vm_authority",
        "fnclaim_vm_authority_for_create",
        "fnclaim_vm_authority_for_mint",
        "fnrelease_vm_authority_claim",
        "fnmint_vm_authority_capability",
        "VM_AUTHORITIES:",
        "fnis_vm_authority_ref",
        "fnvm_authority_object_ref",
    ] {
        assert!(
            !vflat.contains(retired),
            "vm.rs: retired tagged authority surface must not return: {retired}"
        );
    }
}


/// Phase 24.5c: the R0.8 Â§4 lifecycle coupling is wired â€” claim
/// install publishes `Bound`, a delivered-cap's first successful use
/// edges `Active`, the revoke/teardown sweeps drop every swept cap's
/// generation-exact binding and report anchor death, the post-sweep
/// resolution releases on confirmed containment or tombstones
/// `Indeterminate` (GCP-6), the claimâ†”domain link feeds both the
/// containment read and the late-confirmation recheck, and `Failed`
/// stays terminal. Mutation criterion: removing any hook, the
/// binding drop, the driver-death enumeration, or either transition
/// fails this pin.
#[test]
fn lifecycle_coupling_is_wired() {
    let ownership = read_anchor(KERNEL_OWNERSHIP);
    let oflat: String = ownership.chars().filter(|c| !c.is_whitespace()).collect();
    for needle in [
        "pubenumClaimPhase",
        "Bound",
        "Active",
        "pubfnmark_claim_active(",
        "pubfnphase_of(",
        "pubfnnote_bound_cap_use(",
        "pubfnbindings_remaining(",
        "pubfnclaim_binding_keys(",
        "pubfnlive_claims_of(",
        "pubfnmark_claim_indeterminate(",
        "pubfncomplete_indeterminate_revoke(",
        "pubfnmark_claim_failed(",
    ] {
        assert!(
            oflat.contains(needle),
            "platform/ownership.rs: lifecycle surface missing: {needle}"
        );
    }

    let space = read_anchor(KERNEL_CAP_SPACE);
    let flat: String = space.chars().filter(|c| !c.is_whitespace()).collect();
    for needle in [
        // Sweep hygiene + anchor-death detection.
        "fnnote_swept_cap(",
        "ownership::unbind_cap(slot_cap.cdt_node,slot_cap.cdt_gen)",
        "AuthorityGrantClass::BrokerFacing",
        // Post-sweep resolution + both transitions.
        "fnresolve_swept_claims(",
        "ownership::release_ownership(&device,claim_gen)",
        "ownership::mark_claim_indeterminate(&device,claim_gen)",
        "fnkill_claim_edges(",
        // Containment evidence + the late-confirmation recheck.
        "fnclaim_containment_confirmed(",
        "domain.claim_binding==Some((*device,claim_gen))",
        "fnrecheck_indeterminate_claim(",
        "ownership::complete_indeterminate_revoke(device,claim_gen)",
        // The claimâ†”domain coupling at create + first-use at map.
        "domain.claim_binding=Some((device,claim_gen));",
        "ownership::mark_claim_active(&device,claim_gen);",
        // Driver-death coupling: the destroyed root's claims lose
        // their surviving bound edges (the caller-root anchor).
        "ownership::live_claims_of(packed_root)",
        "ownership::claim_binding_keys(&device,claim_gen)",
    ] {
        assert!(
            flat.contains(needle),
            "cap/space.rs: lifecycle coupling missing: {needle}"
        );
    }
    // Both sweep sites feed the same bookkeeping.
    assert!(
        flat.matches("Self::note_swept_cap(&").count() >= 3,
        "cap/space.rs: every cap-removal site must note the swept cap"
    );
    // Both triggers resolve at the tail.
    assert!(
        flat.matches("resolve_swept_claims(&released,&anchor_dead)").count() >= 2,
        "cap/space.rs: revoke and destroy must both resolve swept claims"
    );

    // The domain object carries the claim link.
    let domain = read_anchor(KERNEL_DMA_DOMAIN);
    let dflat: String = domain.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(
        dflat.contains("pubclaim_binding:Option<(DeviceId,u32)>"),
        "dma_domain.rs: DmaDomainObject must carry claim_binding"
    );

    // The dispatched first-use verbs consult the hook.
    let dispatch = read_anchor(KERNEL_DISPATCH);
    let dispflat: String = dispatch.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(
        dispflat
            .matches("crate::platform::ownership::note_bound_cap_use(")
            .count()
            >= 2,
        "syscall/mod.rs: VSPACE_MAP_FRAME and INTERRUPT_BIND must both \
         consult note_bound_cap_use on success"
    );
}
