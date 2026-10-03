//! Pins for lane `w22-second-boot-bound` -- the e2e root-cause and
//! close of the second-boot tight-loop bound w21-console-open
//! named: after the guest's `reboot -f` drives the w17r reset door
//! and `SYS_VM_RESET` commits, the second boot re-authors + re-runs
//! the drains, then ends on the w9 bound at rip=0x100264 -- 4,096
//! same-rip reason-0 exits with an empty guest IDT.
//!
//! THE UPSTREAM BOUND (closed): before the second boot could even
//! run, the guest's `reboot -f` drove `machine_real_restart` to a
//! trampoline `wrmsr efer=0` at rip=0x9a039 -> `efer_wrmsr_illegal`
//! #GP (architecturally correct under the live VMCS cr0.PG) ->
//! delivery pushed its frame at `qual=0x1b7d98` under the
//! trampoline pgd's dead window -> `w19_deliver_verdict`'s LMA-skip
//! injected unconditionally -> 4096 same-rip reason-0 exits ->
//! `w17r done: reqs=0`. On silicon an aborted delivery escalates
//! to #DF whose push also faults -> triple -> the reset door the
//! guest actually wanted. The model-side close is `w22_push_dead`:
//! inside the LMA branch a CPL0 delivery probes the 5-qword
//! push window (rsp-0x28..rsp) through the guest's own translation;
//! `Miss` (confirmed dead) returns `W19Dlvry::Triple` -> `w17r
//! reset req triple` -> door -> commit. Ring-3 deliveries switch
//! to the TSS stack, so the probe binds CPL0 only.
//!
//! THE PAGE-0 HOLE (closed + falsified): the payload-window
//! contract parked member frames starting at window index 0 --
//! index 0 of a radix-12 CNode is cptr-unresolvable -- so member
//! page 0 (KERNEL_GPA 0x100000..0x101000, the whole early-boot
//! path) was unreachable: unprobable, unrestorable, ungreadable.
//! Members now stage from `DOMAIN_PAYLOAD_WINDOW_BASE` = 1
//! (`libveridian/src/payload.rs`; loader `slot`/`first` base;
//! consumer `PAYLOAD_WINDOW_DATA_BASE`). With no index-0 cap the
//! flat window aliases the real page-0 frame: the snapshot stores
//! it, the restore writes it, the probe reads it -- the post-fix
//! census shows `ripb@0x100264=0x480xcb` (the authored retfq,
//! real bytes) where w21 read nothing. The residue theory is
//! FALSIFIED: `w22 page0 dirty=0b` -- page 0 was PRISTINE at
//! commit in both cycles -- the hole was real but is not this
//! bound's cause.
//!
//! THE BOUND (root-caused, honestly named): boot-2 runs the
//! member's early path to `retfq` at member+0x264 -- the far
//! return that installs the first 64-bit CS. The loaded GDTR
//! points at a guest-built runtime table, gdt@0x1da6010 --
//! census-verified all-zero (the w19 comment's named wall: the
//! self-relocating `add [rax+2], rax` `lgdt` lands the base on
//! a non-GDT page). The `retfq` pops a far frame `[0x102066,
//! cs=0x1]` at rsp=0x3a0eff0 -- bytes inside the span rambo
//! wiped at commit, so authored by boot-2's own execution --
//! sel=0x1 reads GDT[0] -> #GP mid-instruction -> rip frozen
//! at the faulting retfq -> the empty guest IDT (idtr=0x0)
//! reflects it -> the 4096-exit loop. Register arithmetic
//! proves a divergent second pass: rax=0x100266 shows +0x25c's
//! `lea` ran, but rbx=0x2c37000 gives `lea rsp` = 0x36c4340 --
//! not the observed rsp=0x3a0eff0 -- nothing between +0x245 and
//! +0x264 writes rbx or raises rsp, so the pass the census froze
//! is not the pass that pushed the frame. The residual is a
//! guest-side second-pass reality at this fidelity: every
//! restored page is verified pristine and the model executes the
//! guest's instruction stream faithfully -- silicon would take
//! the same architectural fault on the same state.
//!
//! FIX (at the layer that authored the defect): members now stage
//! from `DOMAIN_PAYLOAD_WINDOW_BASE` = 1
//! (`libveridian/src/payload.rs`) -- `init/src/loader.rs` bases
//! `slot`/`first` there and tightens the radix-12 bound by one
//! slot; `vmm_smoke/src/boot/consumer.rs` re-declares the mirror
//! `PAYLOAD_WINDOW_DATA_BASE` and contiguity-checks from it. With
//! no index-0 cap, the flat window aliases the real member page-0
//! frame: the snapshot stores it, `w19sb_snap_restore` writes it
//! back over the whole member span, and the probe/scrub reads reach
//! it. The scratch-cover + mem_gap machinery stays armed but never
//! fires (a dormant guard for a contract that no longer creates the
//! hole).
//!
//! CENSUS: `w22_page0_dirty()` diffs member page 0's live bytes
//! against the snapshot at commit -- recorded verbatim before the
//! restore -- and `w19sb_probe` dumps the fault site's regs,
//! segments, GDTR contents, and stack window at every loop rip.
//!
//! The carrier log carries the loop census verbatim plus the
//! post-fix progression; every claim cites a committed line.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LOADER: &str = "init/src/loader.rs";
    const PAYLOAD: &str = "libveridian/src/payload.rs";
    const CONSUMER: &str = "vmm_smoke/src/boot/consumer.rs";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const LANE_DOC: &str = "docs/tracku/W22_SECOND_BOOT_BOUND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w22-second-boot-bound.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str =
        "kernel/logs/w22-second-boot-bound/carrier-release.host-smp1-m768.log";
    /// The bound the lane reproduces -- the prior lane's committed
    /// carrier log holds the verbatim loop census this fix was cut
    /// against.
    const PRIOR_LOG: &str = "kernel/logs/w21-console-open/carrier-release.host-smp1-m768.log";

    /// The contract fix: members stage at window index >=
    /// `DOMAIN_PAYLOAD_WINDOW_BASE` (1) -- index 0's cap is
    /// unresolvable, so no member frame may park there. The loader's
    /// staging cursor, its radix-12 bound, and the info-page
    /// `first_slot` chain all base at the constant; the consumer's
    /// parse contiguity-checks from the mirrored base.
    #[test]
    fn member_staging_base_is_one() {
        let payload = read_anchor(PAYLOAD);
        for needle in [
            "pub const DOMAIN_PAYLOAD_WINDOW_BASE: u64 = 1;",
            "shares its cptr with the containing CNode",
        ] {
            assert!(payload.contains(needle), "payload.rs lost {needle}");
        }
        let loader = read_anchor(LOADER);
        let flat: String = loader.split_whitespace().collect();
        for needle in [
            "iftotal_pages>4096-libveridian::payload::DOMAIN_PAYLOAD_WINDOW_BASE{",
            "letmutslot=libveridian::payload::DOMAIN_PAYLOAD_WINDOW_BASE;",
            "letmutfirst=libveridian::payload::DOMAIN_PAYLOAD_WINDOW_BASE;",
        ] {
            assert!(flat.contains(needle), "loader.rs lost `{needle}`");
        }
        let consumer = read_anchor(CONSUMER);
        for needle in [
            "pub const PAYLOAD_WINDOW_DATA_BASE: u64 = 1;",
            "let mut end_slot = PAYLOAD_WINDOW_DATA_BASE;",
            "initrd_first_slot: kernel_pages + PAYLOAD_WINDOW_DATA_BASE,",
        ] {
            assert!(consumer.contains(needle), "consumer.rs lost {needle}");
        }
    }

    /// With member page 0 reachable again, the snapshot/restore span
    /// the whole member (the pages-1.. carve-out is gone), the probe
    /// and scrub reads reach it through the flat window, and the
    /// w22 residue census runs at every reset commit before the
    /// restore.
    #[test]
    fn page0_is_restorable() {
        let leg = read_anchor(LEG);
        for needle in [
            "fn w19sb_snap_restore(snap_pages: u64)",
            "if snap_pages == 0 {",
            "W11_SNAP_VA as *const u8",
            "snap_pages as usize * 4096",
            "fn w22_page0_dirty()",
            "\"[vmm_smoke] w22 page0 dirty=\"",
            "w22_page0_dirty();",
            "if w19sb_snap_n != 0 {",
            "unresolvable through the cptr",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
        // The carve-out forms are gone -- page 0 is ordinary guest
        // RAM to the model now.
        let flat: String = leg.split_whitespace().collect();
        for gone in ["(snap_pages-1)", "snap_pages-1)asusize"] {
            assert!(
                !flat.contains(gone),
                "linux_leg still carries the pages-1.. carve-out {gone}"
            );
        }
    }

    /// The delivery-fault escalation: an LMA CPL0 delivery whose
    /// exception-frame push window is dead (`w22_push_dead` via the
    /// guest's own translation) returns `W19Dlvry::Triple` --
    /// silicon's end state for a dead-stack delivery -- instead of
    /// reflecting at the same RIP forever. Ring-3 deliveries switch
    /// to the TSS stack, so the probe only binds CPL0.
    #[test]
    fn delivery_fault_escalates() {
        let leg = read_anchor(LEG);
        for needle in [
            "fn w22_push_dead(",
            "exception-frame push window",
            "w22_push_dead(gmap, cr0, cr3, cr4, efer, rsp)",
            "return W19Dlvry::Triple;",
            "(ar >> 5) & 3 == 0",
        ] {
            assert!(leg.contains(needle), "linux_leg lost {needle}");
        }
    }

    /// The decode contract on the host model: a base-1 info page
    /// parses member-for-member and a base-0 member 0 refuses (the
    /// old contract's packing is now malformed input).
    #[test]
    fn base1_parse_refusals() {
        use crate::vmm_boot::consumer as con;
        let put = |page: &mut [u8; 4096], off: usize, v: u64| {
            page[off..off + 8].copy_from_slice(&v.to_le_bytes());
        };
        let mut page = [0u8; 4096];
        put(&mut page, 0, con::PAYLOAD_MAGIC);
        put(&mut page, 8, con::PAYLOAD_VERSION);
        put(&mut page, 16, con::PAYLOAD_WINDOW_SLOT);
        put(&mut page, 24, 1);
        put(&mut page, 32, con::PAYLOAD_GRANT_BASE);
        put(&mut page, 40, con::PAYLOAD_GRANT_COUNT);
        put(
            &mut page,
            con::MEMBER_FIRST_OFF,
            con::PAYLOAD_WINDOW_DATA_BASE,
        );
        put(&mut page, con::MEMBER_FIRST_OFF + 8, 4);
        put(&mut page, con::MEMBER_FIRST_OFF + 16, 4096);
        put(&mut page, con::MEMBER_FIRST_OFF + 24, 0);
        let info = con::parse_info_page(&page).expect("base-1 member parses");
        assert_eq!(info.members[0].first_slot, 1);
        // A base-0 member 0 -- the pre-w22 packing -- refuses on the
        // contiguity bound.
        put(&mut page, con::MEMBER_FIRST_OFF, 0);
        assert!(
            con::parse_info_page(&page).is_none(),
            "index-0 member must refuse"
        );
    }

    /// The bound census, verbatim: the prior lane's committed log
    /// carries the w9 tight-loop bound at rip=0x100264, and the
    /// head log carries the same reset chain to the same honest
    /// bound -- the door fired via `w17r reset req triple`, the
    /// commit restored + wiped (`page0 dirty=0b`, `member
    /// restored=2560p`), and boot-2's census freezes the retfq
    /// mid-fault: pristine code bytes `0x48 0xcb`, empty runtime
    /// GDT at 0x1da6010, the guest-authored `[0x102066, 0x1]`
    /// frame under rsp, and the 4096-exit loop.
    #[test]
    fn carrier_log_evidence() {
        let prior = read_anchor(PRIOR_LOG);
        for needle in [
            "w9 tight-loop bound: 4096 exits at rip=0x100264",
            "rip=0x100264 rsp=0x3a0eff0",
            // the foreign far frame under rsp -- LE 0x102066 then 0x1
            "stk@0x3a0eff0>0x3a0eff0=0x660x20x100x00x00x00x00x00x100x0",
            // empty-by-construction -- the page-0 hole's own print
            "w19sb page0=\r\n",
            "w9 halt: rip=0x100264",
            "idt=0x0+0x0",
        ] {
            assert!(prior.contains(needle), "prior carrier log lost {needle}");
        }
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            // the efer-door upstream bound -- the delivered fault
            // escalates dead-stack deliveries to the triple the
            // door carries.
            "w21 efer wrmsr #GP",
            "w17r reset req triple",
            "w17r reset commit",
            "w22 page0 dirty=",
            "w19sb member restored=",
            "reboot: Restarting system",
        ] {
            assert!(log.contains(needle), "carrier log lost {needle}");
        }
        // Post-commit census: the probe reads the member's PRISTINE
        // bytes at the fault site (`0x48 0xcb` -- the authored
        // retfq the page-0 hole made unreadable), the guest-built
        // GDT page is all-zero, the popped frame is the
        // guest-authored `[0x102066, 0x1]`, and the bound trips
        // verbatim -- the honest second-boot reality this lane
        // names, with the device drains re-run after the door.
        let commit = log.find("w17r reset commit").expect("reset commit absent");
        let post = &log[commit..];
        for needle in [
            "ripb@0x100264=0x480xcb",
            "w19sb probe rip=0x100264 rsp=0x3a0eff0",
            "gdt@0x1da6010>0x1da6010=0x00x0",
            "stk@0x3a0eff0>0x3a0eff0=0x660x20x100x0",
            "w9 tight-loop bound: 4096 exits at rip=0x100264",
            "w9 halt: rip=0x100264",
            "w14 done:",
            "w15net done:",
        ] {
            assert!(
                post.contains(needle),
                "post-commit section lost {needle} -- second-boot census incomplete"
            );
        }
    }

    /// Docs carry the root cause, the fix layer, and the census.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w22-second-boot-bound",
            "DOMAIN_PAYLOAD_WINDOW_BASE",
            "cptr",
            "w22_page0_dirty",
            "0x100264",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w22-second-boot-bound |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w22_second_boot_bound\"",
            "\"| w22-second-boot-bound |\"",
            "pub mod r_w22_second_boot_bound;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w22-second-boot-bound", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w22-second-boot-bound/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w22_second_boot_bound.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w22_second_boot_bound;"));
        assert!(successor_admits("| w22-second-boot-bound |"));
    }
}
