//! pm-side ELF domain spawn — the claims-free spine of init's
//! `spawn_driver_domain`, moved with the spawn door (Track U Wave C /
//! C-pm, rulings §4.4+§4.8). The staging discipline is verbatim:
//! retype TCB + radix-12 root CNode in pm's own root, mint the
//! self-CNode at child slot 0 (bootstrap Untyped at slot 1 only when
//! the spec declares `grant_untyped`), VSpace + bound TCB before any
//! staging, PT_LOAD pages staged through a scratch mapping and mapped
//! into the child VSpace, a zeroed 4-page stack, and the DDENV v3
//! page authored with the door-staged args block and mapped
//! read-only at `DDENV_MAP_VADDR`.
//!
//! pm holds NO claims authority: a spec carrying `requests`,
//! `claim_span`, `sync`, `service`, `mem_grant`, `platform_claim`, or
//! `aux_tcb` is refused before any object exists — the only claim
//! pm ever mints is the badged WRITE registry copy at child slot 96
//! (`registry_door`), sourced from pm's own
//! `PM_REGISTRY_ENDPOINT_SLOT` cap (init-minted at pm spawn) instead
//! of init's `CPTR_REGISTRY_ENDPOINT`. All spec field types keep the
//! same shape as init's so the door's `spawn_named` literal is
//! byte-identical.

#![allow(dead_code)]

use core::mem::size_of;

use veridian_shared::ddenv::{Ddenv, DdenvArgs, DDENV_MAP_VADDR};
use veridian_shared::pm_pack::PM_REGISTRY_ENDPOINT_SLOT;
use veridian_shared::slot_layout::SlotSpan;

use crate::runtime::*;

#[repr(C, packed)]
struct Elf64_Ehdr {
    e_ident: [u8; 16],
    e_type: u16,
    e_machine: u16,
    e_version: u32,
    e_entry: u64,
    e_phoff: u64,
    e_shoff: u64,
    e_flags: u32,
    e_ehsize: u16,
    e_phentsize: u16,
    e_phnum: u16,
    e_shentsize: u16,
    e_shnum: u16,
    e_shstrndx: u16,
}

#[repr(C, packed)]
struct Elf64_Phdr {
    p_type: u32,
    p_flags: u32,
    p_offset: u64,
    p_vaddr: u64,
    p_paddr: u64,
    p_filesz: u64,
    p_memsz: u64,
    p_align: u64,
}

/// A declarative device request — pm never carries claims authority,
/// so spawned specs always declare `requests: &[]`; the field type is
/// kept identical to init's so the door's spec literal compiles
/// verbatim (C-pm move discipline).
pub struct DomainDeviceRequest {
    pub namespace: u8,
    pub record_id: u64,
    pub class: u8,
    pub class_tag: u16,
    pub access: u8,
    pub base_slot: u16,
}

/// Init↔driver sync channel — never declared by a pm-spawned spec;
/// shape kept verbatim for the door literal.
#[derive(Clone, Copy)]
pub struct DomainSyncNotifs {
    pub init_i2d_slot: u64,
    pub child_i2d_slot: u64,
    pub init_d2i_slot: u64,
    pub child_d2i_slot: u64,
}

/// Domain-service plumbing — never declared by a pm-spawned spec
/// (spawned programs are pure clients; `registry_door` covers their
/// whole service surface). Shape kept verbatim.
pub struct DomainServiceSpec {
    pub name: &'static str,
    pub endpoint_slot: u64,
    pub provider_tcb_slot: u64,
    pub client_endpoint_slot: u64,
    pub req_notif_slot: u64,
    pub rsp_notif_slot: u64,
    pub irq_notif_slot: u64,
}

/// Platform-resource claim — never declared by a pm-spawned spec.
/// Shape kept verbatim.
pub struct DomainPlatformClaim {
    pub ioport_start: u16,
    pub ioport_end: u16,
    pub irq: u16,
}

/// Auxiliary worker TCB — never declared by a pm-spawned spec.
/// Shape kept verbatim.
pub struct DomainAuxTcb {
    pub init_slot: u64,
    pub child_slot: u64,
}

/// Declared memory grant — never declared by a pm-spawned spec
/// (pm holds no grant-pool authority). Shape kept verbatim.
pub struct DomainMemGrant {
    pub base: u64,
    pub bytes: u64,
}

/// The domain spawn spec — identical field shape to init's
/// `DriverDomainSpec` so the door's literal survives the move
/// unchanged. In pm all claim/service/choreography fields are
/// declared-only surfaces: a non-empty `requests` or a `Some` on any
/// `Option` field refuses the spawn (pm's authority bound — the
/// claims chain stays init's).
pub struct DriverDomainSpec {
    /// Program metadata name (spawned programs use the proc row).
    pub elf_name: &'static str,
    /// pm-root slot holding the child root-CNode cap.
    pub cnode_slot: u64,
    /// pm-root slot holding the child TCB cap.
    pub tcb_slot: u64,
    /// First of 8 pm-root slots reserved for claim anchors — unused
    /// in pm (claims are refused); kept for shape parity.
    pub anchor_base: u64,
    /// The domain's declared pm-root staging span (36.2): every
    /// staged child page consumes one slot starting at `base`; the
    /// demand bound refuses at `limit`.
    pub stage_span: SlotSpan,
    /// Mint the lookup-scoped registry copy at child slot 96 — the
    /// spawned program's whole service surface (U.5/R-U-3).
    pub registry_door: bool,
    /// Mint pm's bootstrap Untyped at child slot 1 (never set by the
    /// door — a spawned program retypes nothing, M-U-2b).
    pub grant_untyped: bool,
    /// Declared device requests — pm refuses non-empty.
    pub requests: &'static [DomainDeviceRequest],
    /// Declared claim span — `SlotSpan::EMPTY` for every pm spec.
    pub claim_span: SlotSpan,
    /// Declared non-claim child slot — `None` for every pm spec.
    pub reserved_slot: Option<u64>,
    /// Sync channel — `None` for every pm spec.
    pub sync: Option<DomainSyncNotifs>,
    /// Service plumbing — `None` for every pm spec.
    pub service: Option<DomainServiceSpec>,
    /// Memory grant — `None` for every pm spec.
    pub mem_grant: Option<DomainMemGrant>,
    /// Platform claim — `None` for every pm spec.
    pub platform_claim: Option<DomainPlatformClaim>,
    /// Aux worker — `None` for every pm spec.
    pub aux_tcb: Option<DomainAuxTcb>,
}

const DOMAIN_STACK_PAGES: u64 = 4;

/// in-member extent — `e_phoff + e_phnum * size_of::<Elf64_Phdr>()`
/// must fit the member, checked (the a-class2-corr rule: the
/// checked table-extent verdict ahead of any consume).
fn phdr_table_in_bounds(ehdr: &Elf64_Ehdr, elf_len: usize) -> bool {
    let Some(table_bytes) = (ehdr.e_phnum as usize).checked_mul(size_of::<Elf64_Phdr>()) else {
        return false;
    };
    let Some(table_end) = (ehdr.e_phoff as usize).checked_add(table_bytes) else {
        return false;
    };
    table_end <= elf_len
}

fn elf_load_pages(ehdr: &Elf64_Ehdr, elf_data: &[u8]) -> Option<u64> {
    // a-class2-corr (F-CLASS-2-1): the checked table-extent verdict —
    // `None` on a wrapping/oversized `e_phoff + e_phnum` run.
    if !phdr_table_in_bounds(ehdr, elf_data.len()) {
        return None;
    }
    let phoff = ehdr.e_phoff as usize;
    let phnum = ehdr.e_phnum as usize;
    let mut pages = 0u64;
    for i in 0..phnum {
        let Some(phdr_offset) = phoff
            .checked_add(i.checked_mul(size_of::<Elf64_Phdr>()).unwrap_or(usize::MAX))
        else {
            return None;
        };
        let Some(phdr_end) = phdr_offset.checked_add(size_of::<Elf64_Phdr>()) else {
            return None;
        };
        if phdr_end > elf_data.len() {
            return None;
        }
        let phdr = unsafe { &*(elf_data.as_ptr().add(phdr_offset) as *const Elf64_Phdr) };
        if phdr.p_type != 1 {
            continue;
        }
        // a-i1-corr/A-I1-2: the PT_LOAD validator — `p_offset +
        // p_filesz` inside the member, `p_filesz <= p_memsz`, and
        // `p_vaddr + p_memsz` not wrapping.
        if phdr.p_filesz > phdr.p_memsz {
            return None;
        }
        match phdr.p_offset.checked_add(phdr.p_filesz) {
            Some(copy_end) if copy_end <= elf_data.len() as u64 => {}
            _ => return None,
        }
        let Some(mem_end) = phdr
            .p_vaddr
            .checked_add(phdr.p_memsz)
            .and_then(|v| v.checked_add(0xFFF))
        else {
            return None;
        };
        let start_page = phdr.p_vaddr & !0xFFF;
        let end_page = mem_end & !0xFFF;
        pages += (end_page - start_page) / 4096;
    }
    Some(pages)
}

/// U.5: PT_LOAD page demand for a staged ELF, header parse included —
/// the spawn door's `program-too-large` preflight uses the same demand
/// arithmetic `spawn_driver_domain` enforces against `stage_span`
/// (`demand + DOMAIN_STACK_PAGES + 1` must fit the span).
pub(crate) fn elf_demand_pages(elf_data: &[u8]) -> Option<u64> {
    if elf_data.len() < size_of::<Elf64_Ehdr>() {
        return None;
    }
    let ehdr = unsafe { &*(elf_data.as_ptr() as *const Elf64_Ehdr) };
    let magic_ok = elf_data[0] == 0x7F
        && elf_data[1] == b'E'
        && elf_data[2] == b'L'
        && elf_data[3] == b'F';
    if !magic_ok {
        return None;
    }
    elf_load_pages(ehdr, elf_data)
}

/// P27 bounded spawn rollback — pm's claims-free form: no claim
/// anchors, no sync pair, no service mints, no grant stores can
/// exist (the spec guard refuses those surfaces before the first
/// retype), so the unwind covers the stage span, the bound TCB, and
/// the child root CNode (whose revoke cascades the self cap, any
/// untyped grant, and the registry mint).
fn spawn_unwind(spec: &DriverDomainSpec, stage_hi: u64, tcb_created: bool) {
    for slot in spec.stage_span.base..stage_hi {
        let _ = cnode_revoke(slot);
    }
    if tcb_created {
        let _ = tcb_delete(spec.tcb_slot);
    }
    let _ = cnode_revoke(spec.tcb_slot);
    let _ = cnode_revoke(spec.cnode_slot);
}

/// Spawn a claims-free domain — pm's whole spawn verb. Same name and
/// signature as init's `spawn_driver_domain` so the door's call site
/// survives the move verbatim; the claims/service/choreography legs
/// are refused at preflight (pm carries no such authority).
pub fn spawn_driver_domain(
    elf_data: &[u8],
    spec: &DriverDomainSpec,
    spawn_tid: &mut u64,
    args: Option<&DdenvArgs>,
) -> bool {
    // Orch4 step 2: carve from the band's sub-Untyped when it exists
    // (the kernel rewinds it once the band's objects are all dead);
    // otherwise the bootstrap Untyped, as before.
    let src = match crate::spawn_pool::band_index_of(spec.cnode_slot) {
        Some(i) if band_untyped_ready(i) => spec.anchor_base,
        _ => CPTR_BOOTSTRAP_UNTYPED,
    };
    set_retype_src(src);
    let ok = spawn_driver_domain_inner(elf_data, spec, spawn_tid, args);
    set_retype_src(CPTR_BOOTSTRAP_UNTYPED);
    ok
}

static BAND_UNTYPED_READY: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

fn band_untyped_ready(index: usize) -> bool {
    BAND_UNTYPED_READY.load(core::sync::atomic::Ordering::Relaxed) & (1 << index) != 0
}

/// Carve one sub-Untyped per program band into the band's (otherwise
/// unused, claims-free) anchor slot. Called once at pm start, before any
/// spawn, so the fixed 4 x 128 KiB cost never lands inside a soak window.
/// A failed carve leaves that band on the bootstrap Untyped.
pub fn init_band_untypeds() {
    for i in 0..crate::spawn_pool::MAX_SPAWNED_PROGRAMS {
        let band = crate::spawn_pool::program_band(i as u64);
        if retype_sub_untyped(band.anchor_base, BAND_UNTYPED_BITS) == u64::MAX {
            print("[loader] band sub-Untyped carve failed; band uses bootstrap Untyped\n");
            continue;
        }
        BAND_UNTYPED_READY.fetch_or(1 << i, core::sync::atomic::Ordering::Relaxed);
    }
}

fn spawn_driver_domain_inner(
    elf_data: &[u8],
    spec: &DriverDomainSpec,
    spawn_tid: &mut u64,
    args: Option<&DdenvArgs>,
) -> bool {
    print("[loader] Spawning driver domain '");
    print(spec.elf_name);
    print("'...\n");
    if elf_data.len() < size_of::<Elf64_Ehdr>() {
        print("[loader] ELF too small\n");
        return false;
    }
    // C-pm: the claims/service surfaces are init's authority — pm's
    // spawn path is the claims-free spine only. A spec declaring any
    // of them refuses before any object exists (fail-closed, same
    // shape as init's own preflights).
    if !spec.requests.is_empty()
        || spec.claim_span != SlotSpan::EMPTY
        || spec.reserved_slot.is_some()
        || spec.sync.is_some()
        || spec.service.is_some()
        || spec.mem_grant.is_some()
        || spec.platform_claim.is_some()
        || spec.aux_tcb.is_some()
    {
        print("[loader] pm spawn spec carries init-authority surface; spawn denied\n");
        return false;
    }
    if spec.registry_door && spec.service.is_some() {
        print("[loader] spec declares both registry_door and service; spawn denied\n");
        return false;
    }
    let ehdr = unsafe { &*(elf_data.as_ptr() as *const Elf64_Ehdr) };
    let magic_ok = elf_data[0] == 0x7F
        && elf_data[1] == b'E'
        && elf_data[2] == b'L'
        && elf_data[3] == b'F';
    if !magic_ok {
        print("[loader] not an ELF\n");
        return false;
    }

    // 36.2 (P36-R4): the staging demand bound — `demand + stack + DDENV`
    // must fit `stage_span` BEFORE any object is minted.
    let Some(elf_pages) = elf_load_pages(ehdr, elf_data) else {
        print("[loader] Invalid program header offset\n");
        return false;
    };
    let stage_demand = elf_pages + DOMAIN_STACK_PAGES + 1;
    if spec.stage_span.base + stage_demand > spec.stage_span.limit {
        print("[loader] staging demand exceeds declared span; denied\n");
        return false;
    }

    // 2. Child objects: TCB cap + radix-12 root CNode in pm's root.
    if retype_tcb(spec.tcb_slot) == u64::MAX {
        print("[loader] Failed to allocate TCB\n");
        spawn_unwind(spec, spec.stage_span.base, false);
        return false;
    }
    if retype_cnode_into(spec.cnode_slot, 12) == u64::MAX {
        print("[loader] Failed to allocate CNode\n");
        spawn_unwind(spec, spec.stage_span.base, false);
        return false;
    }

    // 3. Minimal-root shape: self CNode cap at slot 0, bootstrap
    //    Untyped at slot 1 only when the spec declares it (ADR-0005).
    if cnode_mint(
        spec.cnode_slot,
        spec.cnode_slot,
        0,
        // Re-aim (least-privilege): programs use slot 0 only as a
        // mint/copy destination — WRITE gates it.
        libveridian::types::CapRights::WRITE.0,
        0,
    ) == u64::MAX
    {
        print("[loader] Failed to inject self CNode cap\n");
        spawn_unwind(spec, spec.stage_span.base, false);
        return false;
    }
    if spec.grant_untyped
        && cnode_mint(
            CPTR_BOOTSTRAP_UNTYPED,
            spec.cnode_slot,
            1,
            // Re-aim (pm-register-r1): SYS_RETYPE is the only verb
            // on the bootstrap untyped — WRITE gates it — but the
            // untyped's R/W/G bits are also the created_cap_rights
            // inheritance ceiling for every object the program
            // retypes from it: a WRITE-only mint makes retyped
            // endpoints un-receivable (SYS_RECV gates READ) and
            // un-transferable (IPC deposit gates GRANT), and retyped
            // cnodes unusable as mint sources (source gates GRANT).
            // R|W|G is the least-privilege ceiling the delegated
            // retype pattern needs; X|V remain dropped.
            libveridian::types::CapRights::RW.0
                | libveridian::types::CapRights::GRANT.0,
            0,
        ) == u64::MAX
    {
        print("[loader] Failed to inject bootstrap Untyped\n");
        spawn_unwind(spec, spec.stage_span.base, false);
        return false;
    }

    // 4. VSpace + bound thread, BEFORE staging — 28.7/DQ-28-4: the
    //    configure binds the VSpace to the thread the moment both
    //    exist, so every post-bind abort unwinds through
    //    SYS_TCB_DELETE's last-binder teardown.
    let vspace_phys = vspace_create();
    if vspace_phys == u64::MAX {
        print("[loader] Failed to create VSpace\n");
        spawn_unwind(spec, spec.stage_span.base, false);
        return false;
    }
    let stack_pages = DOMAIN_STACK_PAGES;
    let stack_top = 0x7FFF_FFFF_0000;
    let stack_start = stack_top - stack_pages * 4096;
    let domain_tid = tcb_create(spec.tcb_slot, DDENV_MAP_VADDR);
    if domain_tid == u64::MAX {
        print("[loader] failed to create domain TCB thread\n");
        spawn_unwind(spec, spec.stage_span.base, true);
        return false;
    }
    *spawn_tid = domain_tid;
    if tcb_configure_rdi(
        spec.tcb_slot,
        ehdr.e_entry,
        stack_top,
        vspace_phys,
        spec.cnode_slot,
        DDENV_MAP_VADDR,
    ) == u64::MAX
    {
        print("[loader] failed to configure domain TCB\n");
        spawn_unwind(spec, spec.stage_span.base, true);
        return false;
    }

    // 5. Map the ELF + stack through the staging window — one slot per
    //    page, kept live (the cap is the frame object's only handle).
    const SCRATCH: u64 = 0x7000_0000_0000;
    let mut stage = spec.stage_span.base;
    let phnum = ehdr.e_phnum as usize;
    if !phdr_table_in_bounds(ehdr, elf_data.len()) {
        print("[loader] malformed program header table\n");
        spawn_unwind(spec, spec.stage_span.base, true);
        return false;
    }
    for i in 0..phnum {
        let Some(phdr_offset) = (ehdr.e_phoff as usize)
            .checked_add(i.checked_mul(size_of::<Elf64_Phdr>()).unwrap_or(usize::MAX))
        else {
            print("[loader] Invalid program header offset\n");
            spawn_unwind(spec, stage, true);
            return false;
        };
        let Some(phdr_end) = phdr_offset.checked_add(size_of::<Elf64_Phdr>()) else {
            print("[loader] Invalid program header offset\n");
            spawn_unwind(spec, stage, true);
            return false;
        };
        if phdr_end > elf_data.len() {
            print("[loader] Invalid program header offset\n");
            spawn_unwind(spec, stage, true);
            return false;
        }
        let phdr = unsafe { &*(elf_data.as_ptr().add(phdr_offset) as *const Elf64_Phdr) };
        if phdr.p_type != 1 {
            continue;
        }
        if phdr.p_filesz > phdr.p_memsz {
            print("[loader] malformed program header\n");
            spawn_unwind(spec, stage, true);
            return false;
        }
        match phdr.p_offset.checked_add(phdr.p_filesz) {
            Some(copy_end) if copy_end <= elf_data.len() as u64 => {}
            _ => {
                print("[loader] malformed program header\n");
                spawn_unwind(spec, stage, true);
                return false;
            }
        }
        let Some(mem_end) = phdr
            .p_vaddr
            .checked_add(phdr.p_memsz)
            .and_then(|v| v.checked_add(0xFFF))
        else {
            print("[loader] malformed program header\n");
            spawn_unwind(spec, stage, true);
            return false;
        };
        let start_page = phdr.p_vaddr & !0xFFF;
        let end_page = mem_end & !0xFFF;
        for page_vaddr in (start_page..end_page).step_by(4096) {
            if stage >= spec.stage_span.limit {
                print("[loader] staging overran declared span; denied\n");
                spawn_unwind(spec, stage, true);
                return false;
            }
            if retype_frame_4k_into(stage) == u64::MAX
                || frame_map(stage, SCRATCH, veridian_shared::syscall_abi::FRAME_MAP_WRITE)
                    == u64::MAX
            {
                print("[loader] failed scratch frame\n");
                spawn_unwind(spec, stage + 1, true);
                return false;
            }
            unsafe {
                core::ptr::write_bytes(SCRATCH as *mut u8, 0, 4096);
                // corr/pm-internals-r1 (F-PMINT-1): the parent
                // loader's idiom (init/src/loader.rs) — a page can
                // straddle the segment's start, so bytes below
                // p_vaddr are skipped and the file offset is formed
                // with checked_add on the page-relative vaddr, never
                // an unchecked page_vaddr - p_vaddr underflow.
                let Some(copy_file_end) = phdr.p_offset.checked_add(phdr.p_filesz)
                else {
                    print("[loader] malformed segment file range\n");
                    spawn_unwind(spec, stage + 1, true);
                    return false;
                };
                for byte in 0..4096usize {
                    let vaddr_here = page_vaddr + byte as u64;
                    if vaddr_here < phdr.p_vaddr {
                        continue;
                    }
                    let Some(file_pos) = phdr
                        .p_offset
                        .checked_add(vaddr_here - phdr.p_vaddr)
                    else {
                        continue;
                    };
                    if file_pos < copy_file_end && file_pos < elf_data.len() as u64 {
                        core::ptr::copy_nonoverlapping(
                            elf_data.as_ptr().add(file_pos as usize),
                            (SCRATCH + byte as u64) as *mut u8,
                            1,
                        );
                    }
                }
            }
            if frame_unmap(stage) == u64::MAX {
                print("[loader] failed unmap scratch\n");
                spawn_unwind(spec, stage + 1, true);
                return false;
            }
            let mut flags = 0;
            if phdr.p_flags & 1 != 0 {
                flags |= veridian_shared::syscall_abi::FRAME_MAP_EXEC;
            }
            if phdr.p_flags & 2 != 0 {
                flags |= veridian_shared::syscall_abi::FRAME_MAP_WRITE;
            }
            if vspace_map_frame(stage, vspace_phys, page_vaddr, flags) == u64::MAX {
                print("[loader] failed child mapping\n");
                spawn_unwind(spec, stage + 1, true);
                return false;
            }
            stage += 1;
        }
    }
    for p in 0..stack_pages {
        let page_vaddr = stack_start + p * 4096;
        if stage >= spec.stage_span.limit {
            print("[loader] staging overran declared span; denied\n");
            spawn_unwind(spec, stage, true);
            return false;
        }
        // a-i1-corr/A-I1-3: zero the staged frame through the SCRATCH
        // idiom before it becomes a domain stack page.
        if retype_frame_4k_into(stage) == u64::MAX
            || frame_map(stage, SCRATCH, veridian_shared::syscall_abi::FRAME_MAP_WRITE)
                == u64::MAX
        {
            print("[loader] failed stack scratch frame\n");
            spawn_unwind(spec, stage + 1, true);
            return false;
        }
        unsafe {
            core::ptr::write_bytes(SCRATCH as *mut u8, 0, 4096);
        }
        if frame_unmap(stage) == u64::MAX {
            print("[loader] failed unmap stack scratch\n");
            spawn_unwind(spec, stage + 1, true);
            return false;
        }
        if vspace_map_frame(
            stage,
            vspace_phys,
            page_vaddr,
            veridian_shared::syscall_abi::FRAME_MAP_WRITE,
        ) == u64::MAX
        {
            print("[loader] failed stack mapping\n");
            spawn_unwind(spec, stage + 1, true);
            return false;
        }
        stage += 1;
    }

    // 7. DDENV page: author through the scratch mapping, install
    //    read-only at DDENV_MAP_VADDR, drop pm's frame cap.
    if stage >= spec.stage_span.limit {
        print("[loader] staging overran declared span; denied\n");
        spawn_unwind(spec, stage, true);
        return false;
    }
    if retype_frame_4k_into(stage) == u64::MAX
        || frame_map(stage, SCRATCH, veridian_shared::syscall_abi::FRAME_MAP_WRITE) == u64::MAX
    {
        print("[loader] failed DDENV staging frame\n");
        spawn_unwind(spec, stage + 1, true);
        return false;
    }
    let mut env = Ddenv::new();
    env.device_count = spec.requests.len() as u32;
    // Track-U B1: a RUNV commit carries the door-staged argv/envp —
    // stamp it into the args block ahead of the page write.
    if let Some(a) = args {
        env.args = *a;
    }
    unsafe {
        core::ptr::write_bytes(SCRATCH as *mut u8, 0, 4096);
        core::ptr::write(SCRATCH as *mut Ddenv, env);
    }
    if frame_unmap(stage) == u64::MAX
        || vspace_map_frame(stage, vspace_phys, DDENV_MAP_VADDR, 0) == u64::MAX
    {
        print("[loader] failed DDENV child mapping\n");
        spawn_unwind(spec, stage + 1, true);
        return false;
    }

    // 7.65. U.5 (R-U-3): a program-client spec mints the registry
    //      endpoint copy ALONE at DOMAIN_SERVICE_REGISTRY_SLOT (96) —
    //      lookup-scoped by badge, WRITE rights (M-U-2a). C-pm: the
    //      mint source is pm's own delegated registry cap
    //      (PM_REGISTRY_ENDPOINT_SLOT), not init's CPTR.
    if spec.registry_door {
        if cnode_mint(
            PM_REGISTRY_ENDPOINT_SLOT,
            spec.cnode_slot,
            veridian_shared::slot_layout::DOMAIN_SERVICE_REGISTRY_SLOT,
            libveridian::types::CapRights::WRITE.0,
            veridian_shared::slot_layout::DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE,
        ) == u64::MAX
        {
            print("[loader] failed to inject program registry endpoint\n");
            spawn_unwind(spec, stage + 1, true);
            return false;
        }
    }

    // 7.7. orch5-time: the sleep endpoint -- READ only (recv, never
    //      send), so it cannot reach anything: a deadline receive on it
    //      is a pure timed block. Best-effort (absent => no timed wait).
    if spec.registry_door {
        let _ = cnode_mint(
            crate::spawn_pool::PM_TIMER_EP_SLOT,
            spec.cnode_slot,
            veridian_shared::slot_layout::DOMAIN_PROGRAM_TIMER_SLOT,
            libveridian::types::CapRights::READ.0,
            0,
        );
    }

    // 8. Start.
    if tcb_set_priority(spec.tcb_slot, 128) == u64::MAX || tcb_start(spec.tcb_slot) == u64::MAX {
        print("[loader] failed to start domain TCB\n");
        spawn_unwind(spec, stage + 1, true);
        return false;
    }
    print("[loader] driver domain spawned successfully!\n");
    true
}
