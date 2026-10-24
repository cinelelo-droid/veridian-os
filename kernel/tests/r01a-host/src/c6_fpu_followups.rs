//! C6 follow-ups (hark/fpu-followups) — lazy-FPU owner identity on slot
//! reuse, init image instead of `fninit`, per-core XSAVE cache.
//!
//! `fpu_policy` is `#[path]`-mounted verbatim (lib.rs). A small model of
//! one core (live register file + recorded owner) and a slot table with
//! generations drives the production `nm_plan` / `owner_save_allowed`
//! exactly the way `device_not_available_handler` does, and reproduces
//! the original leak with the pre-fix decision (`owner == current slot`
//! => skip) to prove the scenario discriminates. Source gates pin the
//! production wiring in files the host crate cannot mount (interrupts.rs,
//! scheduler.rs, context.rs).

use crate::fpu_policy::*;

const REGS: usize = 16; // model: XMM0..15, one byte each

#[derive(Clone)]
struct ModelTcb {
    generation: u64,
    fpu_init: bool,
    saved: [u8; REGS],
}

struct Core {
    live: [u8; REGS],
    owner: Option<FpuOwner>,
}

/// `write_init_image` in model form: architectural init = all zero.
const INIT_REGS: [u8; REGS] = [0; REGS];

/// The fixed #NM handler, as wired in interrupts.rs.
fn nm_fixed(core: &mut Core, slots: &mut [Option<ModelTcb>], cur_idx: usize) {
    let (cur_gen, cur_init) = {
        let t = slots[cur_idx].as_ref().unwrap();
        (t.generation, t.fpu_init)
    };
    let cur = FpuOwner { idx: cur_idx, generation: cur_gen };
    let plan = nm_plan(core.owner, cur, cur_init);
    if let Some(owner) = plan.save_last {
        if let Some(t) = slots[owner.idx].as_mut() {
            if owner_save_allowed(owner, Some(t.generation)) {
                t.saved = core.live;
            }
        }
    }
    match plan.load {
        FpuLoad::Keep => {}
        FpuLoad::Restore | FpuLoad::Reset => {
            let t = slots[cur_idx].as_mut().unwrap();
            if plan.load == FpuLoad::Reset {
                t.saved = INIT_REGS;
                t.fpu_init = true;
            }
            core.live = t.saved;
            core.owner = Some(cur);
        }
    }
}

/// The pre-fix handler: owner keyed by slot only, `fninit` (which keeps
/// XMM) for a fresh thread.
fn nm_legacy(core: &mut Core, slots: &mut [Option<ModelTcb>], cur_idx: usize) {
    if core.owner.map(|o| o.idx) != Some(cur_idx) {
        if let Some(o) = core.owner {
            if let Some(t) = slots[o.idx].as_mut() {
                t.saved = core.live;
            }
        }
        let t = slots[cur_idx].as_mut().unwrap();
        if t.fpu_init {
            core.live = t.saved;
        } else {
            // fninit: XMM untouched
            t.fpu_init = true;
        }
        core.owner = Some(FpuOwner { idx: cur_idx, generation: 0 });
    }
}

fn fresh(generation: u64) -> Option<ModelTcb> {
    Some(ModelTcb { generation, fpu_init: false, saved: [0; REGS] })
}

const SECRET: [u8; REGS] = [0xA5; REGS];

/// Victim in slot 5 uses SIMD, is killed (slot freed, core record left
/// untouched as `delete_thread` does), and slot 5 is recycled for a new
/// thread of another process that then executes SSE on the same core.
fn slot_reuse_scenario(nm: fn(&mut Core, &mut [Option<ModelTcb>], usize)) -> [u8; REGS] {
    let mut slots: Vec<Option<ModelTcb>> = vec![None; 8];
    let mut core = Core { live: [0; REGS], owner: None };
    slots[5] = fresh(10);
    nm(&mut core, &mut slots, 5);
    core.live = SECRET; // victim's vector registers
    slots[5] = None; // delete_thread: `*thread = None`
    slots[5] = fresh(11); // alloc_slot + Tcb::new: new generation
    nm(&mut core, &mut slots, 5);
    core.live
}

#[test]
fn legacy_handler_leaks_on_slot_reuse() {
    // Discrimination check: the pre-fix decision hands the new occupant
    // the dead thread's registers.
    assert_eq!(slot_reuse_scenario(nm_legacy), SECRET);
}

#[test]
fn slot_reuse_new_generation_gets_init_state() {
    assert_eq!(slot_reuse_scenario(nm_fixed), INIT_REGS);
}

#[test]
fn fresh_thread_never_sees_previous_owner_xmm() {
    // No slot reuse at all: thread A (slot 4) leaves SIMD state live, a
    // never-used-FPU thread B (slot 6) traps. `fninit` keeps XMM -> leak.
    for (nm, leaks) in [(nm_legacy as fn(&mut Core, &mut [Option<ModelTcb>], usize), true), (nm_fixed, false)] {
        let mut slots: Vec<Option<ModelTcb>> = vec![None; 8];
        let mut core = Core { live: [0; REGS], owner: None };
        slots[4] = fresh(1);
        slots[6] = fresh(2);
        nm(&mut core, &mut slots, 4);
        core.live = SECRET;
        nm(&mut core, &mut slots, 6);
        assert_eq!(core.live == SECRET, leaks);
        // A's state was saved in both cases.
        assert_eq!(slots[4].as_ref().unwrap().saved, SECRET);
    }
}

#[test]
fn dead_owner_registers_never_saved_into_new_occupant() {
    // Slot 5's victim leaves state live; slot 5 is recycled and its new
    // occupant runs (and saves) elsewhere; then another thread traps here.
    let mut slots: Vec<Option<ModelTcb>> = vec![None; 8];
    let mut core = Core { live: [0; REGS], owner: None };
    slots[5] = fresh(10);
    slots[6] = fresh(20);
    nm_fixed(&mut core, &mut slots, 5);
    core.live = SECRET;
    slots[5] = Some(ModelTcb { generation: 11, fpu_init: true, saved: [0x11; REGS] });
    nm_fixed(&mut core, &mut slots, 6);
    assert_eq!(slots[5].as_ref().unwrap().saved, [0x11; REGS], "new occupant's state corrupted");
    assert_eq!(core.live, INIT_REGS);
}

#[test]
fn reconfigured_tcb_resets_even_when_still_owner() {
    // tcb_warm reuse: same slot + generation, `configure_user_thread`
    // clears fpu_init; the core still records it as owner.
    let mut slots: Vec<Option<ModelTcb>> = vec![None; 8];
    let mut core = Core { live: [0; REGS], owner: None };
    slots[7] = fresh(3);
    nm_fixed(&mut core, &mut slots, 7);
    core.live = SECRET;
    slots[7].as_mut().unwrap().fpu_init = false; // configure_user_thread
    nm_fixed(&mut core, &mut slots, 7);
    assert_eq!(core.live, INIT_REGS);
}

#[test]
fn same_owner_keeps_live_state() {
    let o = FpuOwner { idx: 9, generation: 4 };
    assert_eq!(nm_plan(Some(o), o, true), NmPlan { save_last: None, load: FpuLoad::Keep });
    let other = FpuOwner { idx: 8, generation: 1 };
    assert_eq!(
        nm_plan(Some(other), o, true),
        NmPlan { save_last: Some(other), load: FpuLoad::Restore }
    );
    assert_eq!(nm_plan(None, o, false), NmPlan { save_last: None, load: FpuLoad::Reset });
    assert!(owner_save_allowed(other, Some(1)));
    assert!(!owner_save_allowed(other, Some(2)));
    assert!(!owner_save_allowed(other, None));
}

#[test]
fn eager_save_verdicts() {
    let o = FpuOwner { idx: 5, generation: 10 };
    assert_eq!(eager_save_verdict(Some(o), 5, 10), EagerSave::Owner);
    assert_eq!(eager_save_verdict(Some(o), 5, 11), EagerSave::StaleRecord);
    assert_eq!(eager_save_verdict(Some(o), 6, 10), EagerSave::NotOwner);
    assert_eq!(eager_save_verdict(None, 5, 10), EagerSave::NotOwner);
}

#[test]
fn init_image_layout() {
    let mut buf = vec![0xFFu8; 4096];
    write_init_image(&mut buf);
    assert_eq!(u16::from_le_bytes([buf[0], buf[1]]), 0x037F, "FCW");
    assert_eq!(buf[4], 0, "abridged FTW: all registers empty");
    assert_eq!(u32::from_le_bytes(buf[24..28].try_into().unwrap()), 0x1F80, "MXCSR");
    assert!(buf[32..160].iter().all(|&b| b == 0), "ST0-7 zero");
    assert!(buf[160..416].iter().all(|&b| b == 0), "XMM0-15 zero");
    assert!(buf[512..576].iter().all(|&b| b == 0), "XSTATE_BV/XCOMP_BV/reserved zero");
    assert!(buf[576..].iter().all(|&b| b == 0xFF), "bytes past the header untouched");
}

#[test]
fn xsave_cache_encoding() {
    assert_eq!(xcache_decode(XCACHE_EMPTY), None);
    assert_eq!(xcache_word(XsaveProbe::NoXsave), Some(XCACHE_FXSAVE));
    assert_eq!(xcache_decode(XCACHE_FXSAVE), Some(None));
    // Not enabled yet on this core (before init_fpu): never cached.
    assert_eq!(xcache_word(XsaveProbe::NotEnabledYet), None);
    let w = xcache_word(XsaveProbe::Enabled { mask: 0x7, size: 832 }).unwrap();
    assert_eq!(xcache_decode(w), Some(Some(0x7)));
    // Values that would alias the sentinels are refused.
    assert_eq!(xcache_word(XsaveProbe::Enabled { mask: 0, size: 0 }), None);
    assert_eq!(xcache_word(XsaveProbe::Enabled { mask: u64::MAX, size: 0 }), None);
    assert!(xsave_size_fits(832, 4096));
    assert!(xsave_size_fits(4096, 4096));
    assert!(!xsave_size_fits(4097, 4096));
}

fn kernel_src(rel: &str) -> String {
    std::fs::read_to_string(format!("{}/../../src/{}", env!("CARGO_MANIFEST_DIR"), rel))
        .unwrap_or_else(|e| panic!("read {rel}: {e}"))
}

fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
    let start = src.find(sig).unwrap_or_else(|| panic!("missing {sig}"));
    let rest = &src[start..];
    let end = rest[1..].find("\npub ").or_else(|| rest[1..].find("\nfn ")).map(|e| e + 1).unwrap_or(rest.len());
    &rest[..end]
}

#[test]
fn source_gate_nm_handler_uses_policy() {
    let src = kernel_src("arch/x86_64/interrupts.rs").replace("\r\n", "\n");
    let body = fn_body(&src, "pub extern \"C\" fn device_not_available_handler");
    assert!(body.contains("nm_plan(last_owner, cur, cur_fpu_init)"));
    assert!(body.contains("q.fpu_owner_gen = cur_gen"));
    assert!(body.contains("tcb.fpu_state.reset_to_init()"));
    assert!(body.contains("fpu_save_on(cpu_id") || src.contains("fpu_save_on(cpu_id"));
    assert!(body.contains("fpu_restore_on(cpu_id"));
    assert!(!body.contains("asm!(\"fninit\""), "#NM must not hand out fninit-only state");
    let saver = fn_body(&src, "fn save_recorded_fpu_owner");
    assert!(saver.contains("owner_save_allowed"));
}

#[test]
fn source_gate_scheduler_and_context() {
    let sched = kernel_src("sched/scheduler.rs");
    let eager = fn_body(&sched, "fn ensure_fpu_saved_in_queue");
    assert!(eager.contains("eager_save_verdict(owner, thread_idx, g)"));
    assert!(eager.contains("fpu_save_on(queue_cpu"));
    let cfg = fn_body(&sched, "pub fn configure_user_thread");
    assert!(cfg.contains("entry_slot.tcb.fpu_init = false;"));

    let ctx = kernel_src("arch/x86_64/context.rs");
    let mask_for = fn_body(&ctx, "unsafe fn xsave_mask_for");
    assert!(mask_for.contains("XSAVE_MASK_CACHE"));
    assert!(mask_for.contains("xcache_word(probe)"));
    assert!(fn_body(&ctx, "pub unsafe fn init_fpu").contains("xsave_size_fits"));
}
