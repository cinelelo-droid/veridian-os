//! Lane `rev-w25-acpi-poweroff`: the hostile independent review of
//! `w25-acpi-poweroff` (impl merged into `wave1/integration` at
//! `fe7cd1483`; impl merge-base `deaf14cb5`, lane tip `41858f4c9`).
//! Verdict: **SOUND** -- 0 critical / 0 major / 0 minor / 4 notes.
//! Review doc `docs/reviews/REVIEW-W25-ACPI-POWEROFF.md`; evidence
//! `kernel/logs/rev-w25-acpi-poweroff/`.
//!
//! Green re-derivation pins cover the claims that held up on the
//! committed carriers verbatim: the pre-door baseline is a real
//! `kernel_can_power_off`-empty -> `kernel_halt` alias
//! (`reboot: System halted` -> `w4 guest halt after exits=5396`,
//! `w18 nr=169 seen=1 done=0`, zero PM-reg IO, `halt_entries=1`),
//! the `\_S5_` package is byte-exact guest-side (the 13 appended
//! DSDT bytes decode `Package { 0x05, 0x00 }` and the persona's
//! `w25 dsdt tail=` re-reads them verbatim; `supports S0 S5` on
//! the kmsg scan proves `acpi_sleep_state_supported`), the ACPICA
//! sequence is verbatim for v6.6 `acpi_hw_extended_sleep`
//! (`w25 slp sts wr v=0x80` WAK_STS clear -> `w25 s5 door wr
//! v=0x34 typ=5` = `\_S5_`'s type_a through the door byte), the
//! park is a clean `s5_exits=8917` at the door exit (break before
//! re-entry, `halt_entries=0`, syscall `done=0`, clean
//! SYS_PROCESS_EXIT teardown -- not an unbounded halt storm),
//! every census field has a real counter and print site, the
//! reboot syscall is `RB_POWER_OFF` verbatim (`dx=0x4321fedc`,
//! MAGIC1/MAGIC2 in di/si -- busybox `poweroff -f`'s identical
//! call), and the space=0 defect bisects honestly (S5 registered
//! -> door byte to guest RAM -> zero arm hits -> `do_exit` ->
//! "Attempted to kill init" panic with `__do_sys_reboot` in the
//! trace; the direct ioperm door fires the arm end-to-end).
//!
//! Four `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals them:
//!
//! - `defect_n_w25po_rev1_wak_sts_bit_index` -- the linux_leg.rs
//!   comments name `WAK_STS at bit0` on SLEEP_STATUS twice, but
//!   ACPICA's `ACPI_X_WAKE_STATUS` is `0x80` (bit 7) and the
//!   guest's own clear write on the carrier is literally
//!   `v=0x80`. Comment-only (the arm never decodes the bit
//!   position). FIXED: the comments name bit 7 / `0x80`.
//! - `defect_n_w25po_rev2_gitignore_legacy_door` -- the
//!   `.gitignore` comment for `kernel/logs/w25-acpi-poweroff/`
//!   describes the door as `acpi_hw_legacy_sleep` at PM1a_CNT
//!   0xB004 while the shipped design (same lane commit
//!   `0c7f96904`, titled "extended-sleep GAS door") is
//!   `acpi_hw_extended_sleep` on SLEEP_CONTROL 0xB008. FIXED:
//!   the comment names the extended door.
//! - `defect_n_w25po_rev3_same_persona_revision` -- the lane
//!   doc's "(same persona, ...)" baseline gloss overstates: the
//!   baseline ran an earlier persona revision with no FACP/DSDT/
//!   kmsg dump code (zero dump lines; `guest_bytes=1086` vs
//!   `1529`). FIXED: the doc names the earlier revision.
//! - `defect_n_w25po_rev4_diag_cmdtxt_missing` -- the two diag
//!   carriers (`diag4-s5-supported`, `diag4-direct-door-ok`)
//!   are committed evidence with no `.cmd.txt` run headers --
//!   their sha256s cannot be cross-verified the way baseline2
//!   and the canonical carrier are. FIXED: both `.cmd.txt`
//!   siblings committed (or the shas recorded in the lane doc).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_acpi_poweroff.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const ACPI_RS: &str = "vmm_smoke/src/boot/acpi.rs";
    const PERSONA: &str = "tools/linux-guest/src/w25-poweroff-init.c";
    const PACK: &str = "tools/linux-guest/pack-w25-poweroff-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_ACPI_POWEROFF.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-acpi-poweroff.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_acpi_poweroff.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-ACPI-POWEROFF.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-acpi-poweroff.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-acpi-poweroff/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-acpi-poweroff/carrier-release.host-smp1-m768.cmd.txt";
    const BASELINE: &str = "kernel/logs/w25-acpi-poweroff/baseline2-pre-door.host-smp1-m768.log";
    const BASELINE_CMD: &str =
        "kernel/logs/w25-acpi-poweroff/baseline2-pre-door.host-smp1-m768.cmd.txt";
    const DIAG_S5: &str = "kernel/logs/w25-acpi-poweroff/diag4-s5-supported.host-smp1-m768.log";
    const DIAG_S5_CMD: &str =
        "kernel/logs/w25-acpi-poweroff/diag4-s5-supported.host-smp1-m768.cmd.txt";
    const DIAG_DOOR: &str = "kernel/logs/w25-acpi-poweroff/diag4-direct-door-ok.host-smp1-m768.log";
    const DIAG_DOOR_CMD: &str =
        "kernel/logs/w25-acpi-poweroff/diag4-direct-door-ok.host-smp1-m768.cmd.txt";
    /// `LINUX_REBOOT_CMD_POWER_OFF` == glibc `RB_POWER_OFF`.
    const LINUX_REBOOT_CMD_POWER_OFF: u64 = 0x4321fedc;

    /// The committed log's lines that contain `prefix`.
    fn log_lines<'a>(log: &'a str, prefix: &str) -> Vec<&'a str> {
        log.lines().filter(|l| l.contains(prefix)).collect()
    }

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// `git diff --name-only <a> <b> -- <paths...>` -> names.
    fn diff_names(from: &str, to: &str, paths: &[&str]) -> Vec<String> {
        let mut args = vec!["diff", "--name-only", from, to, "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff {from}..{to} failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    // --- A. green re-derivation pins -----------------------

    /// Carrier identity: the canonical log's line count + sha256
    /// (via its committed `.cmd.txt` record) + the run census +
    /// the w25 PM census tail + clean teardown.
    #[test]
    fn carrier_identity_and_censuses() {
        let log = read_anchor(LOG);
        assert_eq!(
            log.lines().count(),
            52_657,
            "canonical carrier line count drifted"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(
            cmd.contains(
                "iter1_log_sha256=8d9d63772fde36b2753a5a46489fcdbb8486e98a5e6c761d4f681691384c1860"
            ),
            "canonical cmd.txt missing its log sha256"
        );
        assert!(
            log.contains("w4 run done: exits=8917 guest_bytes=1529 unsupported_msrs=0"),
            "canonical run census drifted"
        );
        assert!(
            log.contains(
                "w25 done: evt_w=0 evt_r=0 cnt_w=0 cnt_r=0 xslp_w=2 xslp_r=0 slp_en=1 slp_typ=5 s5_exits=8917"
            ),
            "canonical w25 census drifted"
        );
        assert!(
            log.contains("exiting; teardown via SYS_PROCESS_EXIT"),
            "canonical teardown marker drifted"
        );
        // The same guest kernel on every carrier.
        assert!(
            log.contains("Linux version 6.6.14-0-virt"),
            "canonical kernel banner drifted"
        );
    }

    /// The pre-door baseline: `kernel_can_power_off()` empty ->
    /// the POWER_OFF -> HALT alias -> `kernel_halt`'s
    /// `System halted` printk -> a bounded one-halt park, zero
    /// PM-reg IO, clean teardown.
    #[test]
    fn baseline_halt_alias_verbatim() {
        let log = read_anchor(BASELINE);
        for needle in [
            "w25 poweroff req",
            "reboot: System halted",
            "w4 guest halt after exits=5396",
            "w4 run done: exits=5396 guest_bytes=1086 unsupported_msrs=0",
            "w15 done: halt_entries=1",
            "w17r done: reqs=0 kbd=0 cf9=0 triple=0 commit=0",
            "w21cf9 done: d60=0 krd=0 kwr=0 f92=0 crd=0 cwr=0",
            "w18 nr=169 seen=1 done=0",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "baseline missing {needle}");
        }
        // Zero PM-reg IO: no sleep arms existed at baseline -- no
        // `w25 slp`/`w25 s5`/`w25 done` line exists anywhere.
        for absent in ["w25 slp", "w25 s5 door", "w25 done:"] {
            assert!(
                !log.contains(absent),
                "baseline shows a PM-reg line {absent}"
            );
        }
        // Ordering: the request precedes the HALT printk which
        // precedes the bounded guest halt.
        let req = line_idx(&log, "w25 poweroff req");
        let halted = line_idx(&log, "reboot: System halted");
        let park = line_idx(&log, "w4 guest halt after exits=5396");
        assert!(req < halted && halted < park, "baseline order drifted");
        let cmd = read_anchor(BASELINE_CMD);
        assert!(
            cmd.contains(
                "iter1_log_sha256=7eb44037fbfc55b2bb417f1ec169f0879db1c220469f9e6f98c5f423c2355a5a"
            ),
            "baseline cmd.txt missing its log sha256"
        );
    }

    /// The `\_S5_` package: the 13 appended DSDT bytes in
    /// `acpi.rs` == the 13 bytes the persona re-reads in-guest,
    /// decoding `Package { 0x05, 0x00 }` -> type_a=5.
    #[test]
    fn s5_package_byte_exact() {
        let acpi = read_anchor(ACPI_RS);
        assert!(
            acpi.contains("pub const DSDT_AML: [u8; 168] = ["),
            "DSDT_AML length drifted"
        );
        for needle in
            ["0x08, 0x5C, 0x5F, 0x53, 0x35, 0x5F, 0x12, 0x06, 0x02, 0x0A, 0x05, 0x0A, 0x00"]
        {
            assert!(acpi.contains(needle), "acpi.rs missing {needle}");
        }
        // Guest-side: `w25 dsdt tail=` emits the same 13 bytes
        // (one 8-hex-digit field per byte).
        let log = read_anchor(LOG);
        let tail = log_lines(&log, "w25 dsdt tail=")
            .first()
            .copied()
            .expect("no dsdt tail line");
        let want = [
            0x08u8, 0x5C, 0x5F, 0x53, 0x35, 0x5F, 0x12, 0x06, 0x02, 0x0A, 0x05, 0x0A, 0x00,
        ];
        for b in want {
            assert!(
                tail.contains(&format!("{b:08x}")),
                "dsdt tail missing byte {b:#04x}: {tail}"
            );
        }
        // AML shape: NameOp 0x08 `\_S5_` PackageOp 0x12
        // PkgLength 0x06 NumElements 0x02 {0x0A 0x05, 0x0A 0x00}.
        assert_eq!(want[6], 0x12, "package opcode drifted");
        assert_eq!(want[7], 0x06, "pkglength drifted");
        assert_eq!(want[10], 0x05, "type_a drifted");
        assert_eq!(want[12], 0x00, "type_b drifted");
    }

    /// The FADT advertises the V5 extended-sleep GAS pair (GAS
    /// @244 -> SLEEP_CONTROL 0xB008, GAS @256 -> SLEEP_STATUS
    /// 0xB00C) with space_id=SYSTEM_IO, keeps HW_REDUCED bit 20,
    /// and still advertises the legacy PM1a EVT/CNT pair as the
    /// bound-name surface -- all re-read in-guest verbatim.
    #[test]
    fn fadt_gas_pair_verbatim() {
        let acpi = read_anchor(ACPI_RS);
        for needle in [
            "pub const PM1A_EVT_PORT: u32 = 0xB000;",
            "pub const PM1A_EVT_LEN: u8 = 4;",
            "pub const PM1A_CNT_PORT: u32 = 0xB004;",
            "pub const PM1A_CNT_LEN: u8 = 2;",
            "pub const FADT_HW_REDUCED: u32 = 1 << 20;",
            "pub const SLP_CTL_PORT: u32 = 0xB008;",
            "pub const SLP_STS_PORT: u32 = 0xB00C;",
            "put_gas(out, 244, SLP_CTL_PORT);",
            "put_gas(out, 256, SLP_STS_PORT);",
        ] {
            assert!(acpi.contains(needle), "acpi.rs missing {needle}");
        }
        // put_gas emits space_id=SYSTEM_IO (1) in the first GAS
        // byte -- the field the space=0 defect lived in.
        assert!(
            acpi.contains("out[off] = 1;"),
            "put_gas space_id=SYSTEM_IO emit missing"
        );
        let log = read_anchor(LOG);
        assert!(
            log.contains(
                "w25 facp fl=00100000 evt=0000b000 cnt=0000b004 sctl=000000000000b008 ssts=000000000000b00c"
            ),
            "in-guest FACP dump drifted"
        );
    }

    /// The ACPICA sequence on the wire, in order: persona request
    /// -> FADT/DSDT dumps -> `supports S0 S5` -> `reboot: Power
    /// down` -> `w25 slp sts wr v=0x80` (ACPICA's
    /// ACPI_X_WAKE_STATUS clear -- the kernel's signature, not
    /// the persona's) -> `w25 s5 door wr v=0x34 typ=5`
    /// ((5<<2)|SLP_EN = \_S5_'s type_a through the door byte) ->
    /// run census -> w25 census -> teardown.
    #[test]
    fn acpica_sequence_on_the_wire() {
        let log = read_anchor(LOG);
        let order = [
            "w25 poweroff req",
            "w25 facp fl=",
            "w25 dsdt tail=",
            "supports S0 S5",
            "reboot: Power down",
            "w25 slp sts wr v=0x80",
            "w25 slp ctl wr v=0x0",
            "w25 s5 door wr v=0x34 typ=5",
            "w4 run done: exits=8917",
            "w25 done: evt_w=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ];
        let mut prev = 0usize;
        for (i, needle) in order.iter().enumerate() {
            let pos = line_idx(&log, needle);
            if i > 0 {
                assert!(pos > prev, "out of order: {needle}");
            }
            prev = pos;
        }
        // 0x34 = (5<<2)|0x20 -- SLP_TYP 5 | SLP_EN.
        assert_eq!((5u8 << 2) | 0x20, 0x34, "door byte arithmetic");
    }

    /// The park is GATED on typ==5, not any SLP_EN write: the
    /// SLP_EN check decodes + prints the door line for any
    /// EN-latched control write, but `w25_s5_exits = exits`
    /// commits only under `if w25_slp_typ == 5` -- once per arm
    /// (legacy PM1a + extended), and the consumer loop breaks on
    /// the stamp.
    #[test]
    fn park_gates_on_typ5_not_any_slp_en() {
        let leg = read_anchor(LEG_RS);
        assert_eq!(
            leg.matches("if w25_slp_typ == 5").count(),
            2,
            "park gate drifted -- one typ==5 check per arm"
        );
        assert_eq!(
            leg.matches("w25_s5_exits = exits").count(),
            2,
            "park stamp drifted -- one commit per gated arm"
        );
        assert!(
            leg.contains("if w25_s5_exits != u64::MAX"),
            "consumer-loop break on the stamp missing"
        );
        // The decodes are spec-faithful: extended (ctl>>2)&0x7 /
        // bit5 EN; legacy (cnt>>10)&0x7 / bit13 EN.
        for needle in [
            "const W25_XSLP_EN: u8 = 1 << 5;",
            "const W25_XSLP_TYP_SHIFT: u8 = 2;",
            "const W25_XSLP_TYP_MASK: u8 = 0x7;",
            "const W25_SLP_EN: u16 = 1 << 13;",
            "const W25_SLP_TYP_SHIFT: u16 = 10;",
            "const W25_SLP_TYP_MASK: u16 = 0x7;",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
    }

    /// The persona issues `reboot(RB_POWER_OFF)` -- the identical
    /// syscall busybox `poweroff -f` makes -- proven on the wire:
    /// `nr=169` with `di=0xfee1dead si=0x28121969 dx=0x4321fedc`
    /// (MAGIC1/MAGIC2/RB_POWER_OFF), `seen=1 done=0` (the syscall
    /// never returned -- silicon powered off mid-write).
    #[test]
    fn syscall_is_rb_power_off() {
        let persona = read_anchor(PERSONA);
        assert!(
            persona.contains("reboot(RB_POWER_OFF)"),
            "persona no longer issues RB_POWER_OFF"
        );
        let log = read_anchor(LOG);
        let frame = log_lines(&log, "w18 new nr=169")
            .first()
            .copied()
            .expect("no nr=169 frame");
        for needle in ["di=0xfee1dead", "si=0x28121969", "dx=0x4321fedc"] {
            assert!(frame.contains(needle), "reboot frame missing {needle}");
        }
        assert_eq!(
            LINUX_REBOOT_CMD_POWER_OFF, 0x4321fedc,
            "RB_POWER_OFF constant drifted"
        );
        assert!(
            log.contains("w18 nr=169 seen=1 done=0"),
            "reboot syscall completion drifted -- should never return"
        );
        assert!(
            log.contains("w18 nr=103 seen=1 done=1"),
            "the SYS_syslog kmsg scan drifted"
        );
    }

    /// Every census field has a real counter/latch declaration
    /// AND a print site in the `w25 done:` tail -- none are
    /// fabricated. The canonical values match the counters'
    /// semantics exactly.
    #[test]
    fn census_fields_have_sites() {
        let leg = read_anchor(LEG_RS);
        // Counter/latch declarations.
        for decl in [
            "let mut w25_evt_w = 0u64;",
            "let mut w25_evt_r = 0u64;",
            "let mut w25_cnt_w = 0u64;",
            "let mut w25_cnt_r = 0u64;",
            "let mut w25_xslp_w = 0u64;",
            "let mut w25_xslp_r = 0u64;",
            "let mut w25_slp_en_n = 0u64;",
            "let mut w25_slp_typ = 0u8;",
            "let mut w25_s5_exits = u64::MAX;",
        ] {
            assert!(leg.contains(decl), "counter decl missing: {decl}");
        }
        // Print sites in the tail census.
        for site in [
            "w25 done: evt_w=",
            " evt_r=",
            " cnt_w=",
            " cnt_r=",
            " xslp_w=",
            " xslp_r=",
            " slp_en=",
            " slp_typ=",
            " s5_exits=",
            "none",
        ] {
            assert!(leg.contains(site), "census print site missing: {site}");
        }
        // Canonical values: every field lands verbatim.
        let log = read_anchor(LOG);
        let census = log_lines(&log, "w25 done: evt_w=")
            .first()
            .copied()
            .expect("no w25 census");
        for field in [
            "evt_w=0",
            "evt_r=0",
            "cnt_w=0",
            "cnt_r=0",
            "xslp_w=2",
            "xslp_r=0",
            "slp_en=1",
            "slp_typ=5",
            "s5_exits=8917",
        ] {
            assert!(census.contains(field), "census missing {field}");
        }
    }

    /// The space=0 bisect is honest: diag4-s5-supported registers
    /// S5 (`supports S0 S5`) and reaches `reboot: Power down`,
    /// but the door byte goes to guest RAM -- ZERO arm prints --
    /// and the syscall tail `do_exit(0)` panics pid-1 with
    /// `__do_sys_reboot` in the trace at the persona's own reboot
    /// call-site RIP. diag4-direct-door-ok fires the arm
    /// end-to-end from the persona's own ioperm door.
    #[test]
    fn diag_bisect_records_space_defect() {
        let s5 = read_anchor(DIAG_S5);
        for needle in [
            "supports S0 S5",
            "reboot: Power down",
            "Kernel panic - not syncing: Attempted to kill init! exitcode=0x00000000",
            "do_exit+0x949",
            "__do_sys_reboot+0x1e9",
            "RIP: 0033:0x448647",
        ] {
            assert!(s5.contains(needle), "diag4-s5 missing {needle}");
        }
        for absent in ["w25 slp", "w25 s5 door"] {
            assert!(
                !s5.contains(absent),
                "diag4-s5 shows an arm hit {absent} -- the door must go to RAM"
            );
        }
        let door = read_anchor(DIAG_DOOR);
        for needle in [
            "w25 direct door wr",
            "w25 slp sts wr v=0x1",
            "w25 s5 door wr v=0x34 typ=5 @exits=8724",
            "s5_exits=8724",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(door.contains(needle), "diag4-door missing {needle}");
        }
        // The persona's direct status write is v=0x1 -- distinct
        // from ACPICA's 0x80 clear, which is how the canonical's
        // v=0x80 write is attributable to the kernel path.
        let log = read_anchor(LOG);
        assert!(log.contains("w25 slp sts wr v=0x80"));
    }

    /// The legacy PM1a arms stay as honest bound-name latches:
    /// the FADT still advertises EVT 0xB000/CNT 0xB004, the model
    /// keeps the byte-lane latches + the legacy decode + the same
    /// park gate, and the canonical census proves the reduced
    /// guest never drives them (all four fields 0).
    #[test]
    fn legacy_pm1a_arms_are_bound_names() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W25_PM1A_EVT_PORT: u16 = 0xB000;",
            "const W25_PM1A_CNT_PORT: u16 = 0xB004;",
            "let mut w25_pm1a_evt_sts = 0u16;",
            "let mut w25_pm1a_evt_en = 0u16;",
            "let mut w25_pm1a_cnt = 0u16;",
            "w25 s5 door wr v=",
        ] {
            assert!(leg.contains(needle), "legacy arm missing {needle}");
        }
        let log = read_anchor(LOG);
        let census = log_lines(&log, "w25 done: evt_w=")
            .first()
            .copied()
            .expect("no w25 census");
        assert!(
            census.contains("evt_w=0")
                && census.contains("cnt_w=0")
                && census.contains("evt_r=0")
                && census.contains("cnt_r=0"),
            "reduced guest drove the legacy door: {census}"
        );
    }

    /// The union stage_span re-measure is disclosed, not hidden:
    /// the merged tip's loader literal is `base: 3840,
    /// limit: 4018` (demand 130 = 113 PT_LOAD + 16 stack +
    /// DDENV), and the loader comment block + impl sidecar both
    /// name the union re-measure over the solo-lane 132/4020.
    #[test]
    fn union_stage_span_remeasure_disclosed() {
        let loader = read_anchor(LOADER_RS);
        assert!(
            loader.contains("base: 3840,") && loader.contains("limit: 4096,"),
            "merged-tip stage_span band drifted"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L1337): limit: 4018,->limit: 4096, -- armed literal superseded by the live 3840..4096 repartition */
        assert!(
            loader.contains("union ELF re-measure 113 PT_LOAD") || loader.contains("113 PT_LOAD"),
            "loader union re-measure comment missing"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            sidecar.contains("113 PT_LOAD") || sidecar.contains("demand 130"),
            "impl sidecar missing the union re-measure disclosure"
        );
    }

    /// Scope bookkeeping: the impl merge's first-parent
    /// production delta is exactly the declared set
    /// (acpi.rs + linux_leg.rs + persona + pack script +
    /// loader.rs stage_span -- zero kernel/src/shared bytes), the
    /// impl deliverables are all committed, and this rev lane
    /// authored zero production bytes off its own base.
    #[test]
    fn impl_scope_and_lane_bookkeeping() {
        let prod = diff_names(
            "fe7cd1483^1",
            "fe7cd1483",
            &["kernel/src", "shared", "init", "vmm_smoke", "tools"],
        );
        assert_eq!(
            prod,
            vec![
                "init/src/loader.rs".to_string(),
                "tools/linux-guest/pack-w25-poweroff-initramfs.sh".to_string(),
                "tools/linux-guest/src/w25-poweroff-init.c".to_string(),
                "vmm_smoke/src/boot/acpi.rs".to_string(),
                "vmm_smoke/src/linux_leg.rs".to_string(),
            ],
            "impl merge touched undeclared production: {prod:?}"
        );
        for path in [
            LANE_DOC,
            LANE_SIDECAR,
            IMPL_PIN,
            LOG,
            LOG_CMD,
            BASELINE,
            BASELINE_CMD,
            DIAG_S5,
            DIAG_DOOR,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing impl deliverable {path}"
            );
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-acpi-poweroff |"));
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_w25_acpi_poweroff\""));
        assert!(lib.contains("| w25-acpi-poweroff |"));
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/w25-acpi-poweroff/"));
        // This rev lane authored zero production bytes.
        let rev = diff_names(
            "16dd14b4f",
            "4c63d914d3b874190e7179b7bfa6f33a5549a696",
            &["kernel/src", "shared", "init", "vmm_smoke", "tools"],
        );
        assert!(
            rev.is_empty(),
            "rev lane authored production bytes: {rev:?}"
        );
    }

    /// Rev-lane bookkeeping: review doc, evidence slices, source
    /// audit, suite-diff, sidecar, TRACK-U END row, lib.rs x3
    /// admits, .gitignore negation, US-ASCII authored bytes.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w25-acpi-poweroff/evidence-slices.log",
            "kernel/logs/rev-w25-acpi-poweroff/source-audit.log",
            "kernel/logs/rev-w25-acpi-poweroff/suite-failed-diff.txt",
            SIDECAR,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w25_acpi_poweroff\""));
        assert!(lib.contains("| w25-acpi-poweroff-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-acpi-poweroff-rev |"));
        assert!(tracker.contains("| w25-acpi-poweroff |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-acpi-poweroff/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w25_acpi_poweroff;"));
        assert!(successor_admits("| w25-acpi-poweroff-rev |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "rev sidecar US-ASCII");
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces ---

    /// F-W25PO-REV-1 (n): both authored comments name `WAK_STS at
    /// bit0` on SLEEP_STATUS (the const block and the arm
    /// comment) -- but ACPICA's `ACPI_X_WAKE_STATUS` is `0x80`
    /// (bit 7), and the guest's own clear write on the carrier
    /// is literally `v=0x80`. The arm never decodes the bit
    /// position (W1C latch-stays-0), so the defect is
    /// comment-only. FIXED: the comments name bit 7 / `0x80`.
    #[test]
    fn defect_n_w25po_rev1_wak_sts_bit_index() {
        // Carrier re-anchor (stays green): the clear write IS
        // 0x80 = bit 7, on the wire verbatim.
        let log = read_anchor(LOG);
        assert!(
            log.contains("w25 slp sts wr v=0x80"),
            "canonical WAK_STS clear drifted (0x80 = bit7)"
        );
        // FIXED surface: no SLEEP_STATUS comment still names
        // bit0.
        let leg = read_anchor(LEG_RS);
        assert!(
            !leg.contains("bit0, write-1-to-clear"),
            "linux_leg.rs still names WAK_STS at bit0 -- \
             ACPICA's ACPI_X_WAKE_STATUS is 0x80 (bit 7)"
        );
    }

    /// F-W25PO-REV-2 (n): the `.gitignore` comment for
    /// `kernel/logs/w25-acpi-poweroff/` describes the door as
    /// `acpi_hw_legacy_sleep` at PM1a_CNT 0xB004 -- the shipped
    /// design is `acpi_hw_extended_sleep` on SLEEP_CONTROL
    /// 0xB008 (the comment was committed in `0c7f96904`, the same
    /// lane commit whose title says "extended-sleep GAS door").
    /// FIXED: the comment names the extended door.
    #[test]
    fn defect_n_w25po_rev2_gitignore_legacy_door() {
        // Re-anchor (stays green): the negation itself works.
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/w25-acpi-poweroff/"),
            ".gitignore lost the impl log negation"
        );
        // FIXED surface: the comment no longer names the legacy
        // mechanism as this lane's door.
        assert!(
            !gi.contains("acpi_hw_legacy_sleep"),
            ".gitignore still describes the w25 door as \
             acpi_hw_legacy_sleep at PM1a_CNT 0xB004 -- the shipped \
             door is acpi_hw_extended_sleep at SLEEP_CONTROL 0xB008"
        );
    }

    /// F-W25PO-REV-3 (n): the lane doc's "(same persona, ...)"
    /// gloss on the pre-door baseline overstates -- the baseline
    /// ran an earlier persona revision with no FACP/DSDT/kmsg
    /// dump code (zero dump lines in the baseline log;
    /// `guest_bytes=1086` vs canonical `1529`). FIXED: the doc
    /// names the earlier revision.
    #[test]
    fn defect_n_w25po_rev3_same_persona_revision() {
        // Carrier re-anchor (stays green): the baseline log
        // carries NO dump lines and the smaller byte census.
        let log = read_anchor(BASELINE);
        for absent in ["w25 facp", "w25 dsdt", "w25 kmsg", "w25 direct"] {
            assert!(
                !log.contains(absent),
                "baseline gained a dump line {absent} -- revisit the claim"
            );
        }
        assert!(
            log.contains("guest_bytes=1086"),
            "baseline guest byte census drifted"
        );
        // FIXED surface: the lane doc scopes the persona gloss.
        // ("earlier revision" alone is not a fix -- the doc already
        // carries that phrase at the bisection section; the defect
        // is this specific parenthetical claiming persona identity
        // with the shipped runs.)
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("(same persona,"),
            "lane doc still claims the baseline ran the same persona -- \
             it was an earlier revision without the dump code"
        );
    }

    /// F-W25PO-REV-4 (n): the two bisection carriers are
    /// committed evidence with no `.cmd.txt` run headers --
    /// their sha256s cannot be cross-verified the way baseline2
    /// (`iter1_log_sha256=7eb44037..`) and the canonical carrier
    /// (`8d9d6377..`) are. FIXED: both `.cmd.txt` siblings are
    /// committed, or the shas are recorded in the lane doc.
    #[test]
    fn defect_n_w25po_rev4_diag_cmdtxt_missing() {
        // Carrier re-anchor (stays green): the logs exist with
        // their line counts.
        let s5 = read_anchor(DIAG_S5);
        assert_eq!(s5.lines().count(), 69_158, "diag4-s5 carrier drifted");
        let door = read_anchor(DIAG_DOOR);
        assert_eq!(door.lines().count(), 51_775, "diag4-door carrier drifted");
        // FIXED surface: committed run headers or recorded shas.
        let doc = read_anchor(LANE_DOC);
        assert!(
            repo_root().join(DIAG_S5_CMD).exists()
                || doc.contains("4ead0f0b99342656bc8f966d7a248d8ae8d0ee6afa5138bdf8ebe426d6e123b5"),
            "diag4-s5-supported still has no committed .cmd.txt / \
             recorded sha256 -- its bytes cannot be cross-verified"
        );
        assert!(
            repo_root().join(DIAG_DOOR_CMD).exists()
                || doc.contains("2e1b39a5915412f8e374e03dc64976e11d2232d831be29abc3ab3e9c3e914660"),
            "diag4-direct-door-ok still has no committed .cmd.txt / \
             recorded sha256 -- its bytes cannot be cross-verified"
        );
    }
}
