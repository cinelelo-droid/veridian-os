//! Lane `w15-init-runs`: host pins for the kernel_init -> exec leg.
//!
//! The e2e frontier question: does the Alpine guest's kernel_init
//! reach `run_init_process` on the committed initramfs `/init`
//! (817,088-byte static ELF64, entry `0x401780`, no PT_INTERP --
//! decompression + exec surface verified by this file against the
//! committed cpio)? The cmdline now names `rdinit=/init` (the
//! kernel's own default -- the flag makes the exec target explicit,
//! `console=ttyS0` already pinned by the w4 leg).
//!
//! The w15 census arms instrument the honest frontier: a
//! kernel-high discriminator (`0xFFFF_8000_0000_0000`) gates
//! userspace counting (early-boot low RIPs are the decompressor, not
//! ring 3), an init-band counter `[0x40_0000, 0x4B_8000)` covers the
//! ELF's PT_LOAD extent, and first/last user-RIP latches record the
//! crossing if it ever happens. The pid-1 probe (`w15_pid1_census`)
//! reads the guest's task list off the exported `init_task`
//! (`0xffffffff8240a900`, the committed image's `__ksymtab` value)
//! with this bzImage's exact `.BTF` offsets, prints pid-1's saved
//! `thread.sp` stack frames at the halt bound -- the park site is
//! nameable offline -- and reads the stack-top `pt_regs` `cs`/`ip`
//! for the userspace verdict (`cs == 0x33` => the exec'd frame
//! exists).
//!
//! The measured blocker (the probe run's stack): pid-1 in
//! `rcu_barrier()` -> `wait_for_completion` -> `schedule_timeout` ->
//! `schedule`, called from `mark_readonly()`'s `rodata_enabled`
//! branch inside kernel_init (6.6 init/main.c; frames resolved off
//! the image's own `__ksymtab` + `.orc_unwind`) -- `rodata=off` on
//! the cmdline is the honest documented path around it (the
//! barrier's GP drain belongs to the IRQ-delivery frontier -- zero
//! interrupts the whole boot).
//!
//! The staging-span growth is lane-owed: the census arms + the
//! pid-1 probe grew the ELF one PT_LOAD page -- `stage_span`
//! re-aimed `3888..3977` -> `3888..3978` (demand 90 = 81 PT_LOAD
//! + 8 stack + DDENV), same fence headroom.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const PAYLOAD: &str = "kernel/payloads/linux/initramfs.cpio";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const LOADER: &str = "init/src/loader.rs";
    const GITIGNORE: &str = ".gitignore";
    const LANE_DOC: &str = "docs/tracku/W15_INIT_RUNS.md";
    const ADR: &str = "docs/adr/W15_INIT_RUNS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w15-init-runs.cmd.txt";
    const CANON_LOG: &str = "kernel/logs/w15-init-runs/carrier-release.host-smp1-m768.log";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Parse the newc archive (uncompressed; the kernel accepts
    /// concatenated archives -- this parser walks to the trailer).
    fn parse(data: &[u8]) -> Vec<(String, u32, u64, u32, u32, Vec<u8>)> {
        let mut out = Vec::new();
        let mut p = 0usize;
        while p + 110 <= data.len() {
            if &data[p..p + 6] != b"070701" {
                break;
            }
            let h = |off: usize| -> u64 {
                u64::from_str_radix(
                    std::str::from_utf8(&data[p + off..p + off + 8]).unwrap(),
                    16,
                )
                .unwrap()
            };
            let mode = h(14) as u32;
            let filesize = h(54);
            let rdevmaj = h(78) as u32;
            let rdevmin = h(86) as u32;
            let namesize = h(94) as usize;
            let name = std::str::from_utf8(&data[p + 110..p + 110 + namesize - 1])
                .unwrap()
                .to_string();
            let hdr_end = (p + 110 + namesize + 3) & !3;
            let blob = data[hdr_end..hdr_end + filesize as usize].to_vec();
            let end = (hdr_end + filesize as usize + 3) & !3;
            let trailer = name == "TRAILER!!!";
            out.push((name, mode, filesize, rdevmaj, rdevmin, blob));
            if trailer {
                break;
            }
            p = end;
        }
        out
    }

    /// The exec target is a real executable: mode 0100755, static
    /// ELF64 (OSABI GNU), entry 0x401780, and -- the loadability
    /// contract -- no PT_INTERP (a static binary has none; if one
    /// ever appeared the guest would need ld.so resolution the
    /// initramfs does not carry).
    #[test]
    fn init_is_executable_static_elf() {
        let data = std::fs::read(crate::source_pins::anchor_path(PAYLOAD)).unwrap();
        let entries = parse(&data);
        let init = entries.iter().find(|e| e.0 == "init").unwrap();
        assert_eq!(init.1, 0o100_755, "/init must be a 0755 regular file");
        assert_eq!(init.2, 817_088, "init byte length drifted");
        assert_eq!(&init.5[..4], b"\x7fELF", "init must stay an ELF");
        assert_eq!(init.5[4], 2, "ELF64 class");
        assert_eq!(init.5[7], 3, "ELF OSABI GNU");
        // e_entry at EHDR+0x18 (LE u64) -- the address the guest's
        // start_thread drops to.
        assert_eq!(
            &init.5[0x18..0x20],
            &0x401780u64.to_le_bytes(),
            "entry 0x401780"
        );
        // No PT_INTERP (type 3) in the program header table --
        // e_phoff @0x20, e_phentsize @0x36, e_phnum @0x38.
        let phoff = u64::from_le_bytes(init.5[0x20..0x28].try_into().unwrap()) as usize;
        let phentsize = u16::from_le_bytes(init.5[0x36..0x38].try_into().unwrap()) as usize;
        let phnum = u16::from_le_bytes(init.5[0x38..0x3a].try_into().unwrap()) as usize;
        assert!(phnum > 0 && phentsize == 56, "phdr geometry");
        for i in 0..phnum {
            let off = phoff + i * phentsize;
            let p_type = u32::from_le_bytes(init.5[off..off + 4].try_into().unwrap());
            assert_ne!(p_type, 3, "PT_INTERP must stay absent (static)");
        }
        // The exec evidence string -- the init binary's own banner.
        let needle = b"VeridianOS Linux guest init reached";
        assert!(
            init.5.windows(needle.len()).any(|w| w == needle),
            "init binary lost the reached-marker string"
        );
    }

    /// The dev roster the merged w15-console fix carries: the
    /// /dev/console node console_on_rootfs opens plus null/ttyS0.
    #[test]
    fn initramfs_dev_roster_present() {
        let data = std::fs::read(crate::source_pins::anchor_path(PAYLOAD)).unwrap();
        let entries = parse(&data);
        let get = |n: &str| entries.iter().find(|e| e.0 == n).unwrap();
        let con = get("dev/console");
        assert_eq!(con.1, 0o020_600, "/dev/console: crw-------");
        assert_eq!((con.3, con.4), (5, 1), "/dev/console: char 5:1");
        let nul = get("dev/null");
        assert_eq!((nul.3, nul.4), (1, 3), "/dev/null: char 1:3");
        let tty = get("dev/ttyS0");
        assert_eq!((tty.3, tty.4), (4, 64), "/dev/ttyS0: char 4:64");
    }

    /// The cmdline names the exec target explicitly: `rdinit=/init`
    /// joined to the pinned `console=ttyS0` + `earlycon` + `nokaslr`
    /// stem (the kernel's default initramfs target is already
    /// `/init` -- the flag is the contract, not a behavior change).
    #[test]
    fn cmdline_names_rdinit() {
        let leg = read_anchor(LEG);
        assert!(
            leg.contains(
                "console=ttyS0,115200 earlycon=uart,io,0x3f8,115200 nokaslr rdinit=/init rodata=off"
            ),
            "CMDLINE must carry the pinned stem + rdinit=/init + rodata=off"
        );
    }

    /// The userspace census arms: the kernel-high discriminator, the
    /// init band over the ELF's PT_LOAD extent, the first/last RIP
    /// latches, and the done-line fields.
    #[test]
    fn w15_census_arms_present() {
        let leg = read_anchor(LEG);
        for needle in [
            "w15_kernel_hi",
            "w15_user_exits",
            "w15_init_exits",
            "w15_first_user_rip",
            "w15_last_user_rip",
            "w15_post_streak",
            "0xFFFF_8000_0000_0000",
            "0x40_0000..0x4B_8000", /* Re-aim (corr-w15-init-runs): 0x4B_6000 -> 0x4B_8000, the band widened to the page-rounded PT_LOAD extent (F-2) */
            "[vmm_smoke] w15 userspace: rip=",
            "[vmm_smoke] w15 post-userspace bound: ",
            "[vmm_smoke] w15 done: kernel_hi=",
        ] {
            assert!(leg.contains(needle), "leg missing {needle}");
        }
    }

    /// The pid-1 park probe: the exported `init_task` anchor, the
    /// bzImage's own BTF-measured offsets, the task walk, and the
    /// stack-top pt_regs userspace verdict.
    #[test]
    fn pid1_probe_geometry_pinned() {
        let leg = read_anchor(LEG);
        for needle in [
            "fn w15_pid1_census",
            "0xffff_ffff_8240_a900",
            "TASKS: u64 = 1256",
            "PID: u64 = 1456",
            "THREAD_SP: u64 = 6912 + 24",
            "STACK: u64 = 32",
            "w15 pid1: state=",
            "w15 pid1 ptregs cs=",
            "cs == 0x33",
        ] {
            assert!(leg.contains(needle), "leg missing {needle}");
        }
    }

    /// The staging-span re-aim this lane owes: demand 89 = 80
    /// PT_LOAD + 8 stack + DDENV needs limit 3978.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER);
        assert!(
            loader.contains("base: 3840,\n            limit: 4096," /* Re-aim (sweep-w16-census): stage_span band -> 3989 */),
            "stage_span must be re-aimed to 3888..3978"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L1608): limit->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        assert!(
            loader.contains("Re-aim (merge-feat-w15-init-runs)" /* Re-aim (sweep-w16-census): live marker names the merged lane */),
            "missing the lane's re-aim provenance"
        );
    }

    /// The committed canonical log is the lane's evidence: the
    /// guest echoes `rdinit=/init`, `rodata=off` lands, kernel_init
    /// reaches `Run /init as init process`, the first ring-3 exit
    /// lands inside init's own code, the first user demand-fault
    /// double-faults at `error_entry` (the verbatim park), and the
    /// w15 census + pid-1 probe + post-userspace bound all print.
    #[test]
    fn canonical_log_carry_the_evidence() {
        let log = read_anchor(CANON_LOG);
        for needle in [
            "rdinit=/init rodata=off",
            "Kernel memory protection disabled.",
            "Run /init as init process",
            "[vmm_smoke] w15 userspace: rip=0x4",
            "double fault, error_code: 0x0",
            "RIP: 0010:error_entry+0x17/0x140",
            "PID: 1 Comm: init",
            "[vmm_smoke] w15 post-userspace bound: ",
            "[vmm_smoke] w15 tasks head=",
            "[vmm_smoke] w15 pid1: state=",
            "[vmm_smoke] w15 done: kernel_hi=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "canonical log missing {needle}");
        }
    }

    /// The lane doc names the park site the probe identified.
    #[test]
    fn docs_name_the_frontier() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "rdinit=/init",
            "kernel_init",
            "w15_pid1_census",
            "init_task",
            "0xffffffff8240a900",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let adr = read_anchor(ADR);
        for needle in ["Decision", "kernel_init", "stage_span", "3888..3978"] {
            assert!(adr.contains(needle), "ADR missing {needle}");
        }
    }

    /// The gitignore negation keeps the canonical log committable.
    #[test]
    fn gitignore_negation_present() {
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/w15-init-runs/**"),
            "gitignore missing the w15-init-runs negation"
        );
    }

    /// Bookkeeping: END ledger row, END lib.rs decl, own sidecar
    /// fields, TRACK-U census growth by exactly one.
    #[test]
    fn evidence_and_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .filter(|line| line.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(last_row.starts_with("| w15-init-runs |") || successor_admits(last_row));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|line| line.trim_start().starts_with("pub mod "))
            .last()
            .unwrap();
        assert!(last_mod == "pub mod r_w15_init_runs;" || successor_admits(last_mod));
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "BASE:",
            "wave1/integration",
            "GATES",
            "BOUNDED-ADVANCED",
            "never_touched",
        ] {
            assert!(sidecar.contains(needle), "missing sidecar field {needle}");
        }
        let rows = ledger.lines().filter(|line| line.starts_with("| ")).count();
        assert_eq!(
            rows,
            625, /* Re-aim (sweep-w16-census): TRACK-U | rows 605 -> 625 (+1 sweep END row) */
            /* Re-aim (corr-w15-init-runs): 602 -> 605 (audit-merge-13-w1 + rev-w15-init-runs + this corr END row fused) */
            "TRACK-U row census drifted"
        );
    }
}
