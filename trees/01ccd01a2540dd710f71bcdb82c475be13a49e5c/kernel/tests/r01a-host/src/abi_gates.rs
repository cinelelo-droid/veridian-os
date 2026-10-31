//! S5 (Phase 6): INV-POSIX + syscall-ABI structural gates.
//!
//! The kernel syscall ABI is the component ABI surface (ARCH-DECISION-2 §4/§5).
//! INV-POSIX: POSIX process/fd-model verbs live only in user-space libraries —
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

use std::fs;

const SHARED_ABI: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../shared/src/syscall_abi.rs");
const KERNEL_ABI: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/syscall/abi.rs");
const KERNEL_DISPATCH: &str =
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/syscall/mod.rs");
const LIBVERIDIAN_SYSCALLS: &str =
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../../libveridian/src/syscalls.rs");

/// POSIX process/fd-model verbs that must never be kernel syscalls
/// (environment-authoritative model; ARCH-DECISION-2 §4).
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
    let src = fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("cannot read ABI source {path}: {e}"));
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
                "INV-POSIX violation: {candidate} exists in {path} — POSIX verbs live only in user-space"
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
        "shared/src/syscall_abi.rs and kernel/src/syscall/abi.rs drifted — the user-space contract and kernel dispatch must stay in sync"
    );
}

#[test]
fn kernel_syscall_numbering_is_dense_and_stable() {
    let src = fs::read_to_string(KERNEL_ABI)
        .unwrap_or_else(|e| panic!("cannot read kernel ABI source: {e}"));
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
    for (idx, n) in numbers.iter().enumerate() {
        assert_eq!(
            *n, idx as u64,
            "kernel syscall numbering must be contiguous from 0 — gap or insertion at {idx}"
        );
    }
    assert!(
        !numbers.is_empty(),
        "kernel ABI must declare SYS_* constants"
    );
}

/// §8.3-19: typed-error VALUE equality between the ABI twins. The
/// name-set gate proves names match; this proves each `SYS_ERR_*`
/// constant carries the same VALUE in `kernel/src/syscall/abi.rs` and
/// `shared/src/syscall_abi.rs`, and that the values are unique across the
/// typed-error sequence.
/// Mutation criterion: change either twin's `SYS_ERR_RECLAIM_RETAINED`
/// to `-8` or `-10` — the equality or uniqueness assertion fails.
#[test]
fn typed_error_values_are_equal_and_unique_in_both_twins() {
    fn sys_err_values(path: &str) -> std::collections::BTreeMap<String, u64> {
        let src = fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("cannot read ABI source {path}: {e}"));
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

    // Uniqueness across the sequence — two names sharing a value would
    // alias typed errors at the ABI boundary.
    let mut values: Vec<u64> = kernel.values().copied().collect();
    let count = values.len();
    values.sort_unstable();
    values.dedup();
    assert_eq!(
        values.len(),
        count,
        "typed error values must be unique — no aliased codes"
    );

    // A-19-5's slot: RETAINED occupies the -9 slot of the MAX-N sequence.
    assert_eq!(
        kernel["SYS_ERR_RECLAIM_RETAINED"],
        u64::MAX - 9,
        "SYS_ERR_RECLAIM_RETAINED keeps its reserved value"
    );
}

/// F-6 (Phase 19.18a): the `SYS_DMA_MAP` argument order is pinned to the
/// ratified R0.6 §2.6 order — `map(domain, iova, frame_cptr, len, perms)` —
/// RDI=domain_cptr RSI=iova RDX=frame_cptr R10=len R8=perms. The dispatcher
/// arm and BOTH ABI twins must agree. Mutation criterion: transposing RSI
/// and RDX in the dispatcher call (the original F-6 defect) rewrites the
/// normalized call text and fails the first assertion; dropping the register
/// mapping from either twin's doc fails the twin loop.
#[test]
fn sys_dma_map_argument_order_is_pinned() {
    let dispatch = fs::read_to_string(KERNEL_DISPATCH)
        .unwrap_or_else(|e| panic!("cannot read dispatcher: {e}"));
    let flat: String = dispatch.chars().filter(|c| !c.is_whitespace()).collect();

    // MAP arm: frame_cptr is read from RDX, iova from RSI — the ratified
    // order. `dma_domain_map`'s parameter order is (root, domain, frame,
    // iova, len, perms), so the register sequence appears as rdx then rsi.
    assert!(
        flat.contains(
            "dma_domain_map(caller_root,frame.rdi,frame.rdx,frame.rsi,frame.r10,perms"
        ),
        "SYS_DMA_MAP dispatch order drifted — expected RDI=domain RSI=iova \
         RDX=frame_cptr R10=len R8=perms"
    );
    // UNMAP arm: RDI=domain RSI=iova RDX=len.
    assert!(
        flat.contains("dma_domain_unmap(caller_root,frame.rdi,frame.rsi,frame.rdx)"),
        "SYS_DMA_UNMAP dispatch order drifted — expected RDI=domain RSI=iova RDX=len"
    );

    // Both ABI twins document the same register mapping.
    for path in [KERNEL_ABI, SHARED_ABI] {
        let src = fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("cannot read ABI source {path}: {e}"));
        let flat: String = src.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            flat.contains("map(domain,iova,frame_cptr,len,perms)"),
            "{path}: SYS_DMA_MAP doc order drifted from the ratified \
             (domain, iova, frame_cptr, len, perms)"
        );
        assert!(
            flat.contains("RSI=iovaRDX=frame_cptr"),
            "{path}: SYS_DMA_MAP register mapping missing or transposed — \
             expected RSI=iova RDX=frame_cptr"
        );
    }
}

/// Lane-12 (syscall-e2e): the `SYS_RECV` receive-out pointer rides in
/// **R14**, never RSI — RSI is unused by the SYS_RECV arm (RDX carries the
/// optional zero-copy receive window). This pins all three sides of the
/// contract: the dispatcher's `out_ptr` read, the shared contract twin's
/// register map, and the libveridian receive wrappers (the historical
/// defect: `ipc_receive_zero_copy` passed `out` in RSI, so the kernel
/// silently dropped the copyout — or wrote it to a stale R14).
/// Mutation criterion: moving the dispatcher read or either wrapper's `out`
/// operand back to RSI fails the matching assertion; deleting the shared
/// doc's R14 note fails the twin assertion.
#[test]
fn sys_recv_out_ptr_register_is_r14_on_all_sides() {
    // 1. Kernel dispatcher: SYS_RECV resolves out_ptr from frame.r14.
    let dispatch = fs::read_to_string(KERNEL_DISPATCH)
        .unwrap_or_else(|e| panic!("cannot read dispatcher: {e}"));
    let flat: String = dispatch.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(
        flat.contains("letout_ptr=frame.r14;"),
        "SYS_RECV dispatch arm must take the out pointer from frame.r14"
    );

    // 2. Shared contract twin: the SYS_RECV note names R14 as the
    // out-pointer register and marks RSI unused.
    let shared = fs::read_to_string(SHARED_ABI)
        .unwrap_or_else(|e| panic!("cannot read shared ABI: {e}"));
    let flat_shared: String = shared.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(
        flat_shared.contains("SYS_RECV`:RSIisunused"),
        "shared contract must document RSI as unused for SYS_RECV"
    );
    assert!(
        flat_shared.contains("out-pointerridesin**R14**"),
        "shared contract must pin the SYS_RECV out pointer to R14"
    );

    // 3. libveridian wrappers: both SYS_RECV entry points must pass `out`
    // in R14 and never in RSI.
    let libv = fs::read_to_string(LIBVERIDIAN_SYSCALLS)
        .unwrap_or_else(|e| panic!("cannot read libveridian syscalls: {e}"));
    let flat_libv: String = libv.chars().filter(|c| !c.is_whitespace()).collect();
    for wrapper in ["pubfnipc_receive(", "pubfnipc_receive_zero_copy("] {
        let start = flat_libv
            .find(wrapper)
            .unwrap_or_else(|| panic!("libveridian: {wrapper} not found"));
        // Slice from this wrapper's signature to the next `pub fn`.
        let body_end = flat_libv[start + wrapper.len()..]
            .find("pubfn")
            .map(|off| start + wrapper.len() + off)
            .unwrap_or(flat_libv.len());
        let body = &flat_libv[start..body_end];
        assert!(
            body.contains("inout(\"r14\")outas*mutRecvOutputasu64"),
            "{wrapper} must pass the RecvOutput out pointer in r14"
        );
        assert!(
            !body.contains("inout(\"rsi\")outas*mutRecvOutputasu64"),
            "{wrapper} must NOT pass the RecvOutput out pointer in rsi — \
             the kernel never reads it there"
        );
    }
}
