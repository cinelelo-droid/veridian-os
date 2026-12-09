//! # Spawn-time admission validation (Lane 3, Wave 7).
//!
//! Hardware-free, allocation-free admission gate for process creation.
//! It validates the three spawn-time inputs — entry point, argument block,
//! and initial capability set — plus process-table capacity, BEFORE any
//! slot is claimed, so every rejection leaves zero partial state.
//!
//! This module is deliberately dependency-light so its boundary checks can
//! be exercised by the host invariant harness (same pattern as
//! [`super::placement`]): it only uses `core` plus the production
//! [`Capability`] type. The runtime scheduler remains the authority for
//! actual TCB and run-queue mutation.
//!
//! ## Validation order (deterministic precedence)
//!
//! 1. Entry-point shape (non-zero, canonical user range).
//! 2. Entry-point mapping (covered by a supplied executable window).
//! 3. Argument block (non-empty, within [`MAX_ARG_BLOCK`]).
//! 4. Initial capability set (non-empty, within [`MAX_INIT_CAPS`],
//!    every entry a non-null, right-bearing capability).
//! 5. Table capacity (a free process slot exists).
//!
//! A request carrying several faults reports the earliest check in this
//! order, so each fault class keeps its distinct [`SpawnError`].
//!
//! ## Error contract
//!
//! [`SpawnError`] is a NEW additive-only error type: it extends no existing
//! ABI enum and renumbers nothing. Each variant carries a `reason()` string
//! in the `spn-…` namespace (mirroring the `ManifestError::reason()` and
//! `HpetPrereqError::reason()` pattern).
//!
//! ## Production wiring (Lane 3 Wave-9) and residual gap
//!
//! Both process-creation doors, plus the `SYS_TCB_CREATE` managed-thread
//! door (cap-only; see the residual-gap note below), now run this
//! admission gate fail-closed BEFORE any thread commit:
//!
//! - `loader::spawn_user_process` (direct init load): the ELF entry and
//!   executable windows are pure-parsed by [`elf_entry_and_exec_windows`]
//!   and checked with [`validate_entry_mapped`] before the PML4 frame is
//!   allocated; the SystemManager root cap is checked with
//!   [`validate_caps`] before any `create_user_thread` call. Rejection
//!   panics (the loader has no error return), committing zero threads.
//! - `component::consumer::spawn_component` (manifest components): the
//!   same entry check runs before any VSpace/CSpace allocation; the
//!   Minimal root cap is checked before stack mapping/ELF load, with
//!   CSpace+VSpace rollback on rejection. The `load_elf` entry must
//!   equal the admission-parsed entry. The specific `SpawnError` folds
//!   into `ManifestError::InternalInvariant` at this boundary (the
//!   consumer module forbids unsafe code, so the serial macro cannot
//!   print the `spn-` reason there).
//!
//! Honest residual gaps:
//!
//! - Checks 3 (argument block): carriage LANDED (Lane 3 proc11) as a
//!   `SYS_TCB_CONFIGURE` extension (architect decision; there is
//!   still no spawn/process-create syscall row, and the boot doors
//!   pass scalars — loader initramfs address/size in rdi/rsi,
//!   consumer 0/0 — so they carry no block and run checks 1, 2 and
//!   4 only; fabricating one there would make check 3 vacuous).
//!   The extension uses the CONFIGURE arm's previously unused
//!   R9/R12 slots (R9 = user arg-block ptr, R12 = arg-block len;
//!   zero pair = no args, the exact pre-extension behavior for all
//!   existing callers, including the boot doors and the
//!   `tcb_configure` wrapper, which passes 0/0). In the CONFIGURE
//!   validate-then-commit discipline the arm: (1) runs
//!   [`validate_arg_block_len`] on the supplied length BEFORE any
//!   copy, refusing empty/oversized with nothing allocated and never
//!   truncate-copying an oversized block; (2) copies exactly that
//!   many bytes from the caller's address space (`mm::usercopy`
//!   copy-in); then (3) runs [`validate_entry_args_and_caps`]
//!   before any allocation/commit; and (4) stores the admitted
//!   block in the target TCB (`arg_block`/`arg_block_len`) at
//!   commit, for START delivery (a zero-pair reconfigure clears
//!   it). Both ABI twins document the register extension (no
//!   renumbering; the abi-freeze gate stays green). Consumption
//!   at START landed (Lane 1 wave-13): the start path
//!   (`sched::scheduler::start_thread_identity`) delivers a
//!   stored block exactly once, on the first START of an
//!   Inactive thread, through the mechanism the start path
//!   already uses for initial user state — the frozen switch
//!   frame's RDI/RSI seed words and user stack top
//!   (`arch::Context::new_user_thread`, written at CONFIGURE
//!   with RDI/RSI = 0/0) — placing the block immediately below
//!   the configured user stack top ([`arg_delivery_layout`]:
//!   new stack top 16-byte aligned at the block base, RDI =
//!   block pointer, RSI = block length), then — only after
//!   that copy succeeds — clearing the stored length. The
//!   user-memory write is the stored-plan
//!   copy (`mm::usercopy::copy_to_user_in_vspace`) held under
//!   the page-table edit lock across validate+execute (wave-11
//!   sec9 discipline: edit before the target THREAD lock,
//!   inside the VSpace thread-admission guard), so a failed
//!   delivery (block not fitting the stack top, or any page of
//!   the window unmapped or remapped) refuses START with the
//!   switch frame and stored block untouched. A zero-length
//!   stored block skips delivery entirely — the exact
//!   pre-extension behavior, including the start path's error
//!   precedence for unconfigured, dying, or already-started
//!   threads; a Suspended (already-started) thread likewise
//!   resumes by the legacy path and never re-delivers.
//! - `SYS_TCB_CREATE` managed threads (Lane 3 Wave-5 of the orch2
//!   series): cap-only admission is wired at the syscall door
//!   (`kernel/src/syscall/mod.rs`, single arm). The door carries two
//!   capabilities — the unbound TCB authority cap (WRITE-checked by
//!   `lookup_typed_cptr`) and the caller's CSpace root that
//!   `create_managed_user_thread` installs on the child (type-checked
//!   by `current_cspace_root`, rights previously unchecked) — and runs
//!   [`validate_caps`] over both before any thread slot is allocated.
//!   Rejection returns `u64::MAX` having allocated nothing. Entry
//!   admission cannot apply at CREATE: a managed thread is created
//!   `Inactive` with a zeroed context and no entry point (the RSI
//!   argument is the user arg0, not an entry). The bringup self-test's
//!   direct `create_managed_user_thread` call bypasses this door with
//!   a kernel-created root; funnel-level hardening remains with the
//!   scheduler owner (see below).
//! - `SYS_TCB_CONFIGURE` (Lane 3 proc5, narrowed proc6/proc7):
//!   entry-window admission is wired at the syscall door, single
//!   arm, before any stack allocation and before
//!   `configure_user_thread_identity` commits the entry. The door
//!   already resolves the target VSpace root (the target's own
//!   root, or a caller-owned explicit root checked by
//!   `decode_vspace_root_for_caller`), and that root is walkable
//!   allocation-free: the CONFIGURE arm holds
//!   `vspace_thread_admission_begin` (which refuses a destroying
//!   VSpace and blocks teardown) while
//!   `PageTableManager::inspect_page` performs the read-only walk,
//!   then derives the entry page's [`ExecWindow`] via
//!   [`exec_window_for_pte_walk`] (every walked level present, user,
//!   and executable) and runs [`validate_entry_mapped`] over it.
//!   Rejection returns `u64::MAX` having allocated nothing and
//!   committed no identity. Consequence: the entry must already be
//!   mapped executable+user in the target VSpace at CONFIGURE time;
//!   mapping it afterwards, before START, no longer admits. That
//!   first walk is separated from the commit by stack provisioning,
//!   so immediately before the commit the arm re-walks
//!   `inspect_page(entry)` under a fresh admission guard and
//!   re-validates (Lane 3 proc6, arm-only): the fresh walked levels
//!   must match the first walk with accessed/dirty bits masked out
//!   (every other bit is mapping identity) and the fresh window
//!   must re-pass [`validate_entry_mapped`]. Any divergence
//!   (unmapped, remapped, supervisor, or NX) refuses fail-closed
//!   with zero identity change, releasing an auto-provisioned
//!   stack exactly as commit failure does. Proc7 closes the
//!   remaining arm-to-funnel window: the arm calls
//!   `configure_user_thread_identity_checked` with the first
//!   walk's levels as the baseline, and the funnel re-walks
//!   `inspect_page(entry)` a third time under its own admission
//!   guard and the target THREAD lock, immediately before the
//!   first commit assignment. The fresh levels must re-validate
//!   and match the baseline ([`walk_levels_unchanged`], accessed/
//!   dirty masked); any divergence or failed validation refuses
//!   before any identity field is touched — zero identity change,
//!   reason reported as the [`SpawnError`] reason
//!   (`spn-entry-unmapped` class), and the arm's existing
//!   commit-failure cleanup releases an auto-provisioned stack.
//!   The plain `configure_user_thread_identity` entry applies the
//!   same fresh-walk validation standalone (no baseline), so
//!   direct funnel callers are admission-checked at commit too.
//!   Guard discipline: the funnel's admission begin/end bookend
//!   the commit exactly as before, and `inspect_page` takes no
//!   lock and allocates nothing while the THREAD lock is held, so
//!   the re-walk introduces no new lock ordering. Lane 3 proc9
//!   closes the funnel inspect-to-commit window by holding the
//!   edit lock across the funnel inspect and commit, taken
//!   BEFORE the target THREAD lock (order: admission, then
//!   edit, then THREAD; sec7 fix (a)). The funnel waits for the
//!   edit lock holding no THREAD lock, so the stale sweep under
//!   a funnel editor's edit guard never waits on the funnel;
//!   inside, the inspect still takes no lock and the commit is
//!   plain field writes, and admission end plus tracing run
//!   only after the edit guard drops. An owner funnel edit
//!   therefore cannot land between the funnel's `inspect_page`
//!   read and its first commit assignment: the window is
//!   closed for the funnel-editor class (bypass editors map
//!   kernel VAs only; destroy stays excluded by admission).
//!   The arm walks remain lock-free: an owner edit between an
//!   arm walk and funnel entry can still diverge the mapping,
//!   but the funnel re-walk then refuses fail-closed with zero
//!   identity change, so no bad commit can result.
//! - Direct `create_user_thread` callers bypass the doors; today the
//!   two doors above are its only callers. Funnel-level hardening is
//!   left to the scheduler owner.

#![forbid(unsafe_code)]
#![allow(dead_code)] // Full model is consumed by the isolated host harness.

use crate::cap::capability::{CapType, Capability};

/// Highest canonical user virtual address (mirrors
/// `crate::mm::user_range::USER_CANONICAL_TOP`; redeclared so this module
/// stays host-compilable without the `mm` subtree).
pub const USER_CANONICAL_TOP: u64 = 0x0000_7FFF_FFFF_FFFF;

/// Start of the kernel direct map (mirrors
/// `crate::mm::address::DIRECT_MAP_OFFSET`; see above).
pub const DIRECT_MAP_OFFSET: u64 = 0xFFFF_8000_0000_0000;

/// Maximum argument-block length in bytes. A block of exactly this size is
/// admitted; one byte more is rejected.
pub const MAX_ARG_BLOCK: usize = 256;

/// Maximum number of capabilities in the initial capability set. A set of
/// exactly this size is admitted; one entry more is rejected.
pub const MAX_INIT_CAPS: usize = 8;

/// Maximum executable windows a single spawn request may describe.
pub const MAX_EXEC_WINDOWS: usize = 4;

/// Typed spawn-admission failure. Every fault class maps to exactly one
/// variant; no variant is shared between classes and none is generic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpawnError {
    /// Entry point is zero, non-canonical, or in the kernel half.
    InvalidEntryPoint,
    /// Entry point is well-formed but lies outside every supplied
    /// executable window.
    EntryPointUnmapped,
    /// Argument block is empty.
    EmptyArgBlock,
    /// Argument block exceeds [`MAX_ARG_BLOCK`] bytes.
    ArgBlockTooLarge,
    /// Initial capability set is empty.
    EmptyCapSet,
    /// Initial capability set exceeds [`MAX_INIT_CAPS`] entries.
    TooManyCaps,
    /// Initial capability set holds a null-typed or rightless capability.
    InvalidCap,
    /// Process table has no free slot.
    TableFull,
}

impl SpawnError {
    /// Short dash-separated diagnostic string in the `spn-…` namespace.
    pub const fn reason(self) -> &'static str {
        match self {
            Self::InvalidEntryPoint => "spn-invalid-entry",
            Self::EntryPointUnmapped => "spn-entry-unmapped",
            Self::EmptyArgBlock => "spn-empty-args",
            Self::ArgBlockTooLarge => "spn-args-too-large",
            Self::EmptyCapSet => "spn-empty-capset",
            Self::TooManyCaps => "spn-too-many-caps",
            Self::InvalidCap => "spn-invalid-cap",
            Self::TableFull => "spn-table-full",
        }
    }
}

/// One executable mapping of the about-to-spawn address space, described as
/// a half-open `[base, base + len)` window. Windows are supplied by the
/// caller (the loader records the executable segments it just mapped); this
/// module never touches page tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExecWindow {
    pub base: u64,
    pub len: u64,
}

impl ExecWindow {
    /// True when `entry` falls inside this window. Zero-length windows
    /// cover nothing; arithmetic overflow can never report a hit.
    pub const fn covers(self, entry: u64) -> bool {
        if self.len == 0 || entry < self.base {
            return false;
        }
        match self.base.checked_add(self.len) {
            Some(end) => entry < end,
            None => false,
        }
    }
}

/// Spawn-time inputs for one process-creation request.
pub struct SpawnRequest<'a> {
    /// Requested instruction pointer for the new process.
    pub entry: u64,
    /// Initial argument block bytes (must be non-empty).
    pub args: &'a [u8],
    /// Initial capability set (must be non-empty).
    pub caps: &'a [Capability],
    /// Executable windows of the new address space. At most
    /// [`MAX_EXEC_WINDOWS`] are consulted; extra windows are ignored so a
    /// caller can never widen admission by supplying more.
    pub exec_windows: &'a [ExecWindow],
}

/// Validate entry-point shape: non-zero and inside the canonical user half.
pub const fn entry_shape_valid(entry: u64) -> bool {
    entry != 0 && entry <= USER_CANONICAL_TOP && entry < DIRECT_MAP_OFFSET
}

/// Validate one initial capability: non-null type and non-empty rights.
pub const fn init_cap_valid(cap: &Capability) -> bool {
    cap.cap_type as u8 != CapType::Null as u8 && !cap.rights.is_empty()
}

/// PTE present bit (mirrors `crate::mm::vmm::PageFlags::PRESENT`).
pub const PTE_PRESENT: u64 = 1 << 0;
/// PTE user/supervisor bit (mirrors `PageFlags::USER`).
pub const PTE_USER: u64 = 1 << 2;
/// PTE no-execute bit (mirrors `PageFlags::NO_EXECUTE`).
pub const PTE_NO_EXECUTE: u64 = 1 << 63;
/// Page size of the single entry-page window a walk derives.
pub const ENTRY_PAGE_SIZE: u64 = 4096;

/// Derive the entry page's executable window from a page-table walk
/// (`SYS_TCB_CONFIGURE` evidence; this module never touches page
/// tables — the caller supplies the raw entries). `levels` are the
/// walked entries from PML4E down to the leaf, in walk order (two
/// entries for a 1 GiB leaf, three for a 2 MiB leaf, four for a
/// 4 KiB leaf; at most four). The window is admitted only when the
/// entry is well-formed and EVERY level is present, user-accessible,
/// and executable — the x86-64 effective-permission rule, so a
/// supervisor or NX intermediate level refuses exactly like a
/// supervisor or NX leaf. The window is the single 4 KiB page holding
/// the entry (for a huge leaf, that page is inside the huge mapping),
/// which is all [`validate_entry_mapped`] needs: it refuses any
/// entry outside every supplied window. `None` is fail-closed: the
/// caller validates against zero windows and reports
/// [`SpawnError::EntryPointUnmapped`]. Allocation-free.
pub fn exec_window_for_pte_walk(entry: u64, levels: &[u64]) -> Option<ExecWindow> {
    if !entry_shape_valid(entry) || levels.is_empty() || levels.len() > 4 {
        return None;
    }
    let mut seen = 0usize;
    while seen < levels.len() {
        let level = levels[seen];
        if level & PTE_PRESENT == 0 || level & PTE_USER == 0 || level & PTE_NO_EXECUTE != 0 {
            return None;
        }
        seen += 1;
    }
    Some(ExecWindow {
        base: entry & !(ENTRY_PAGE_SIZE - 1),
        len: ENTRY_PAGE_SIZE,
    })
}

/// Accessed (bit 5) / dirty (bit 6) mask: the CPU may set these bits in a
/// walked entry with no owner edit, so divergence checks between two
/// walks mask them out (every other bit is mapping identity).
pub const WALK_AD_MASK: u64 = (1 << 5) | (1 << 6);

/// True when two walked level sequences describe the same mapping:
/// same length (and non-empty — an empty walk is no evidence) with
/// every level equal once accessed/dirty bits are masked out (see
/// [`WALK_AD_MASK`]). Used by the `SYS_TCB_CONFIGURE` arm re-walk
/// (proc6) and by the scheduler funnel re-walk (proc7) so both checks
/// share one definition. Allocation-free.
pub fn walk_levels_unchanged(baseline: &[u64], fresh: &[u64]) -> bool {
    if baseline.is_empty() || baseline.len() != fresh.len() || baseline.len() > 4 {
        return false;
    }
    let mut seen = 0usize;
    while seen < baseline.len() {
        if baseline[seen] & !WALK_AD_MASK != fresh[seen] & !WALK_AD_MASK {
            return false;
        }
        seen += 1;
    }
    true
}

/// Checks 1–2: entry-point shape, then executable-window coverage.
/// Shared by [`validate_request`] and the production doors.
pub fn validate_entry_mapped(entry: u64, exec_windows: &[ExecWindow]) -> Result<(), SpawnError> {
    if !entry_shape_valid(entry) {
        return Err(SpawnError::InvalidEntryPoint);
    }
    let mut mapped = false;
    let mut seen = 0usize;
    while seen < exec_windows.len() && seen < MAX_EXEC_WINDOWS {
        if exec_windows[seen].covers(entry) {
            mapped = true;
            break;
        }
        seen += 1;
    }
    if !mapped {
        return Err(SpawnError::EntryPointUnmapped);
    }
    Ok(())
}

/// Check 4: initial capability set non-empty, within [`MAX_INIT_CAPS`],
/// every entry valid. Shared by [`validate_request`] and the doors.
pub fn validate_caps(caps: &[Capability]) -> Result<(), SpawnError> {
    if caps.is_empty() {
        return Err(SpawnError::EmptyCapSet);
    }
    if caps.len() > MAX_INIT_CAPS {
        return Err(SpawnError::TooManyCaps);
    }
    for cap in caps {
        if !init_cap_valid(cap) {
            return Err(SpawnError::InvalidCap);
        }
    }
    Ok(())
}

/// Check 3 (length form): an argument block of `len` bytes is admitted
/// only when non-empty and within [`MAX_ARG_BLOCK`]. This is the form a
/// pointer/length door runs BEFORE copying any user bytes, so an empty
/// or oversized block refuses with nothing allocated and is never
/// truncate-copied into a bounded buffer (see the module residual-gap
/// note for the full door sequence).
pub const fn validate_arg_block_len(len: usize) -> Result<(), SpawnError> {
    if len == 0 {
        return Err(SpawnError::EmptyArgBlock);
    }
    if len > MAX_ARG_BLOCK {
        return Err(SpawnError::ArgBlockTooLarge);
    }
    Ok(())
}

/// Check 3: argument block non-empty, within [`MAX_ARG_BLOCK`]. Shared
/// by [`validate_request`] and any door carrying real argv bytes.
pub fn validate_args(args: &[u8]) -> Result<(), SpawnError> {
    validate_arg_block_len(args.len())
}

/// START-delivery layout for a carried arg block (Lane 1
/// wave-13): where the block lands relative to the configured
/// user stack top, and the new user stack top the start path
/// hands the thread. See [`arg_delivery_layout`].
pub struct ArgDeliveryLayout {
    /// User VA the block is copied to (entry RDI at START).
    pub block_ptr: u64,
    /// User stack top handed to the thread (entry RSP at START).
    pub new_rsp: u64,
}

/// Compute the START-delivery layout for a stored block of
/// `len` bytes under a configured user stack top `stack_top`:
/// the block occupies `[block_ptr, block_ptr + len)`
/// immediately below `stack_top` (the only gap is the
/// under-16-byte alignment padding between `block_ptr + len`
/// and `stack_top`), and `new_rsp == block_ptr` keeps the
/// delivered stack top 16-byte aligned, matching the
/// alignment every configured stack top already carries
/// (`validate_user_stack_top` at the syscall door demands it;
/// auto-provisioned tops are page aligned). This proves
/// geometry only: that the window is mapped writable in the
/// target VSpace is the stored-plan copy's validation at
/// delivery time, never assumed here.
///
/// `None` is fail-closed: a zero or over-limit length (zero
/// means "no carriage" and must take the exact legacy path,
/// never a delivery), a zero, non-canonical, or kernel-half
/// stack top, or a stack top too small to hold the block
/// (`stack_top - len` underflow, or an aligned base of zero).
/// Allocation-free.
pub const fn arg_delivery_layout(stack_top: u64, len: usize) -> Option<ArgDeliveryLayout> {
    if len == 0 || len > MAX_ARG_BLOCK {
        return None;
    }
    if stack_top == 0 || stack_top > USER_CANONICAL_TOP || stack_top >= DIRECT_MAP_OFFSET {
        return None;
    }
    let raw_base = match stack_top.checked_sub(len as u64) {
        Some(base) => base,
        None => return None,
    };
    let block_ptr = raw_base & !15u64;
    if block_ptr == 0 {
        return None;
    }
    Some(ArgDeliveryLayout {
        block_ptr,
        new_rsp: block_ptr,
    })
}

/// Door-form admission: checks 1, 2 and 4 in [`validate_request`]
/// precedence, without the argument-block check (the boot doors,
/// which carry no block; see the module residual-gap note).
pub fn validate_entry_and_caps(
    entry: u64,
    caps: &[Capability],
    exec_windows: &[ExecWindow],
) -> Result<(), SpawnError> {
    validate_entry_mapped(entry, exec_windows)?;
    validate_caps(caps)
}

/// Full door-form admission: checks 1, 2, 3 and 4 in
/// [`validate_request`] precedence (entry, then argument block, then
/// capabilities). A door carrying real argv bytes runs this BEFORE any
/// allocation/commit, so every refusal leaves zero partial state — the
/// same validate-only-then-commit discipline as `SYS_TCB_CONFIGURE`
/// entry admission. The `SYS_TCB_CONFIGURE` arm calls this on the
/// carried case (proc11; see the module residual-gap note).
pub fn validate_entry_args_and_caps(
    entry: u64,
    args: &[u8],
    caps: &[Capability],
    exec_windows: &[ExecWindow],
) -> Result<(), SpawnError> {
    validate_entry_mapped(entry, exec_windows)?;
    validate_args(args)?;
    validate_caps(caps)
}

/// Pure validation: checks every spawn-time input without mutating any
/// table state. Safe to call on a full table — capacity is checked by
/// [`SpawnTable::spawn`], never here.
pub fn validate_request(req: &SpawnRequest<'_>) -> Result<(), SpawnError> {
    validate_entry_args_and_caps(req.entry, req.args, req.caps, req.exec_windows)
}

// ELF64 admission evidence: entry point + executable PT_LOAD windows,
// pure-parsed from raw bytes (no page tables, no allocation) so doors
// can validate BEFORE mapping anything. Bounds rules mirror the
// loader's `load_elf` (magic, header/program-header table in-bounds,
// entry size at least one Elf64Phdr); the loader still owns the
// machine-type, segment-range and W^X checks at map time.

const ELF64_EHDR_SIZE: usize = 64;
const ELF64_PHDR_MIN_SIZE: usize = 56;
const ELF_PT_LOAD: u32 = 1;
const ELF_PF_X: u32 = 1;

fn le_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    match bytes.get(offset..offset + 2) {
        Some(s) => Some((s[0] as u16) | ((s[1] as u16) << 8)),
        None => None,
    }
}

fn le_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    match bytes.get(offset..offset + 4) {
        Some(s) => Some(
            (s[0] as u32) | ((s[1] as u32) << 8) | ((s[2] as u32) << 16) | ((s[3] as u32) << 24),
        ),
        None => None,
    }
}

fn le_u64(bytes: &[u8], offset: usize) -> Option<u64> {
    match bytes.get(offset..offset + 8) {
        Some(s) => Some(
            (s[0] as u64)
                | ((s[1] as u64) << 8)
                | ((s[2] as u64) << 16)
                | ((s[3] as u64) << 24)
                | ((s[4] as u64) << 32)
                | ((s[5] as u64) << 40)
                | ((s[6] as u64) << 48)
                | ((s[7] as u64) << 56),
        ),
        None => None,
    }
}

/// Pure-parse an ELF64 image into `(entry, exec_windows, count)`:
/// the header entry point plus the executable `PT_LOAD` segments as
/// half-open windows. Returns `None` on any malformed input (short
/// header, bad magic, out-of-bounds program-header table) so callers
/// fail closed. At most [`MAX_EXEC_WINDOWS`] windows are returned; if
/// the entry is covered by any executable segment, a covering window
/// is placed first so [`validate_entry_mapped`] consults it within
/// its cap. Non-executable segments never produce windows.
pub fn elf_entry_and_exec_windows(
    elf: &[u8],
) -> Option<(u64, [ExecWindow; MAX_EXEC_WINDOWS], usize)> {
    if elf.len() < ELF64_EHDR_SIZE {
        return None;
    }
    if elf[0] != 0x7F || elf[1] != b'E' || elf[2] != b'L' || elf[3] != b'F' {
        return None;
    }
    let entry = le_u64(elf, 24)?;
    let phoff = le_u64(elf, 32)? as usize;
    let phentsize = le_u16(elf, 54)? as usize;
    let phnum = le_u16(elf, 56)? as usize;
    if phentsize < ELF64_PHDR_MIN_SIZE {
        return None;
    }
    let table_end = phoff.checked_add(phentsize.checked_mul(phnum)?)?;
    if table_end > elf.len() {
        return None;
    }

    let zero = ExecWindow { base: 0, len: 0 };
    let mut first = [zero; MAX_EXEC_WINDOWS];
    let mut first_n = 0usize;
    let mut covering: Option<ExecWindow> = None;
    for i in 0..phnum {
        let base = phoff.checked_add(i.checked_mul(phentsize)?)?;
        let entry_end = base.checked_add(ELF64_PHDR_MIN_SIZE)?;
        if entry_end > elf.len() {
            return None;
        }
        let p_type = le_u32(elf, base)?;
        let p_flags = le_u32(elf, base + 4)?;
        if p_type != ELF_PT_LOAD || (p_flags & ELF_PF_X) == 0 {
            continue;
        }
        let p_vaddr = le_u64(elf, base + 16)?;
        let p_memsz = le_u64(elf, base + 40)?;
        if p_memsz == 0 {
            continue;
        }
        let window = ExecWindow {
            base: p_vaddr,
            len: p_memsz,
        };
        if covering.is_none() && window.covers(entry) {
            covering = Some(window);
        }
        if first_n < MAX_EXEC_WINDOWS {
            first[first_n] = window;
            first_n += 1;
        }
    }

    let mut out = [zero; MAX_EXEC_WINDOWS];
    let mut n = 0usize;
    if let Some(c) = covering {
        out[n] = c;
        n += 1;
    }
    let mut skipped = false;
    for w in first[..first_n].iter() {
        if !skipped && covering == Some(*w) {
            skipped = true;
            continue;
        }
        if n < MAX_EXEC_WINDOWS {
            out[n] = *w;
            n += 1;
        }
    }
    Some((entry, out, n))
}

/// Fixed-capacity process-slot ledger. `spawn` validates the whole request
/// first and only then claims a slot, so a rejected spawn can never leak a
/// slot or leave a half-built process: on `Err` the ledger is bit-identical
/// to before the call.
pub struct SpawnTable<const N: usize> {
    occupied: [bool; N],
    used: usize,
}

impl<const N: usize> SpawnTable<N> {
    /// Empty table with all `N` slots free.
    pub const fn new() -> Self {
        Self {
            occupied: [false; N],
            used: 0,
        }
    }

    /// Number of claimed slots.
    pub const fn used(&self) -> usize {
        self.used
    }

    /// Number of free slots.
    pub const fn free(&self) -> usize {
        N - self.used
    }

    /// True when no slot is free.
    pub const fn is_full(&self) -> bool {
        self.used >= N
    }

    /// Admit one process: validate the full request, then claim the lowest
    /// free slot and return its index. Validation errors take precedence
    /// over [`SpawnError::TableFull`]; a full table only reports `TableFull`
    /// for an otherwise-valid request.
    pub fn spawn(&mut self, req: &SpawnRequest<'_>) -> Result<usize, SpawnError> {
        validate_request(req)?;
        let mut slot = 0usize;
        while slot < N {
            if !self.occupied[slot] {
                self.occupied[slot] = true;
                self.used += 1;
                return Ok(slot);
            }
            slot += 1;
        }
        Err(SpawnError::TableFull)
    }

    /// Return a slot to the free pool. Returns `false` when `slot` is out
    /// of range or already free; never underflows the ledger.
    pub fn release(&mut self, slot: usize) -> bool {
        if slot >= N || !self.occupied[slot] {
            return false;
        }
        self.occupied[slot] = false;
        self.used -= 1;
        true
    }
}
