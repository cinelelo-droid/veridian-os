//! S5 (Phase 6): INV-POSIX + syscall-ABI structural gates.
//!
//! The kernel syscall ABI is the component ABI surface (ARCH-DECISION-2 §4/§5).
//! INV-POSIX: POSIX process/fd-model verbs live only in user-space libraries —
//! they must never appear as kernel syscall numbers. The gate scans the two
//! ABI sources of truth (shared contract + kernel dispatch) and asserts:
//!
//! 1. No POSIX-family `SYS_*` constant exists in either file.
//! 2. The `SYS_*` name-to-number maps of both files are IDENTICAL (no numeric
//!    drift between the user-space contract and the kernel dispatch).
//! 3. Kernel syscall numbering is contiguous from 0 with no gaps (stable,
//!    dense numbering; adding a syscall appends, never inserts).
//!
//! `SYS_WAIT` is NOT POSIX here: it is the seL4-style notification wait
//! (endpoint semantics), unrelated to waitpid.

use std::collections::BTreeMap;
use std::fs;

const SHARED_ABI: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../shared/src/syscall_abi.rs");
const KERNEL_ABI: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../src/syscall/abi.rs");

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

fn sys_constants(path: &str) -> BTreeMap<String, u64> {
    let src = fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("cannot read ABI source {path}: {e}"));
    let mut constants = BTreeMap::new();
    for line in src.lines() {
        let line = line.trim();
        // Only constant declarations, not comments or uses.
        if let Some(rest) = line.strip_prefix("pub const SYS_") {
            let name: String = rest
                .chars()
                .take_while(|c| *c == '_' || c.is_ascii_alphanumeric())
                .collect();
            let eq = rest
                .find('=')
                .unwrap_or_else(|| panic!("SYS_{name} lacks a numeric value in {path}"));
            let expression = rest[eq + 1..]
                .split_once(';')
                .map(|(value, _)| value.trim())
                .unwrap_or_else(|| panic!("SYS_{name} declaration lacks a semicolon in {path}"));
            let number = if let Ok(number) = expression.parse::<u64>() {
                number
            } else if let Some(offset) = expression.strip_prefix("u64::MAX - ") {
                let offset = offset
                    .parse::<u64>()
                    .unwrap_or_else(|_| panic!("SYS_{name} has an invalid error offset in {path}"));
                u64::MAX
                    .checked_sub(offset)
                    .unwrap_or_else(|| panic!("SYS_{name} error offset overflows in {path}"))
            } else {
                panic!("SYS_{name} lacks a supported numeric value in {path}: {expression}");
            };
            if constants.insert(format!("SYS_{name}"), number).is_some() {
                panic!("duplicate SYS_{name} declaration in {path}");
            }
        }
    }
    constants
}

#[test]
fn inv_posix_no_posix_syscall_in_kernel_abi() {
    for path in [KERNEL_ABI, SHARED_ABI] {
        let constants = sys_constants(path);
        for banned in BANNED_POSIX_NAMES {
            let candidate = format!("SYS_{banned}");
            assert!(
                !constants.contains_key(&candidate),
                "INV-POSIX violation: {candidate} exists in {path} — POSIX verbs live only in user-space"
            );
        }
    }
}

#[test]
fn syscall_abi_contract_and_dispatch_do_not_drift() {
    let shared = sys_constants(SHARED_ABI);
    let kernel = sys_constants(KERNEL_ABI);
    assert!(
        !shared.is_empty() && !kernel.is_empty(),
        "ABI sources must declare SYS_* constants"
    );
    assert_eq!(
        shared, kernel,
        "shared/src/syscall_abi.rs and kernel/src/syscall/abi.rs drifted — names and numbers must stay in sync"
    );
}

#[test]
fn kernel_syscall_numbering_is_dense_and_stable() {
    let constants = sys_constants(KERNEL_ABI);
    let mut numbers: Vec<u64> = constants
        .iter()
        .filter(|(name, _)| !name.starts_with("SYS_ERR_"))
        .map(|(_, number)| *number)
        .collect();
    numbers.sort_unstable();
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
