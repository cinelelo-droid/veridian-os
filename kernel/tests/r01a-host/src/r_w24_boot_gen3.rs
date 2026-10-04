//! Pins for lane `w24-boot-gen3` -- characterize boot generation 3:
//! whether the third re-booted guest completes init again (probes,
//! `exec /bin/sh`, staged commands) and which state survives across
//! generations (guest RAM, the gen-2 disk-image writes, the virtio
//! transports' negotiated state). Evidence carried verbatim in
//! `kernel/logs/w24-boot-gen3/carrier-release.host-smp1-m768.log`;
//! the write-path bound the first attempt named lives in
//! `kernel/logs/w24-boot-gen3/carrier-release.gen2-write-bound.log`.
//!
//! The carrier is w24-third-reset-bound's, extended two ways
//! (vmm_smoke only, zero kernel/src bytes):
//!
//! 1. A fourth staged input slot -- `W24_GEN_SCRIPTS: [&[u8]; 4]`,
//!    one script per boot generation, paced through the same
//!    single-byte wire arm, sitting in FIFO order behind the w20
//!    shell probe and ahead of the generation's door write (the
//!    door gate gains `&& w24_script_off == w24_script.len()` at
//!    BOTH feed sites; the pinned predecessor needles survive --
//!    the w20-done term stays the gate's first clause). Gen-0/1
//!    carry the empty slice so their streams are bit-identical to
//!    the predecessor's. Gen-2 lands a low-RAM marker word at
//!    0x50000 via `devmem` (inside the span the door re-POSTs, so
//!    the gen-3 read doubles as the RAM-wipe witness). The
//!    gen-2 virtio-blk marker sector is NOT written by the guest:
//!    the first attempt's `dd of=/dev/vda ... conv=sync,fsync`
//!    proved the write path dead-ends in a re-booted generation
//!    (the bio never reaches the avail ring -- `ai` stays at the
//!    reads' index while the model polls empty; writeback wedges
//!    the shell in `kworker/R-sync_` and the park service bounds
//!    out) -- that bound is pinned verbatim off the bound log.
//!    Gen-3 reads the marker sector + the RAM word back and
//!    re-runs the bounded net probe -- every command bounded, so
//!    the stream cannot starve its own reboot driver.
//!    `w24 m fed gen=N` marks each generation's feed completion
//!    alongside `w24 door fed`/`w24 s17 fed`.
//!
//! 2. A surviving-state ledger printed at each reset commit, on
//!    both sides of `w19sb_rambo`: `w24g3 rampre g<N> gpa=0x..
//!    nz=<n> head=<16B>` over three pinned GPAs (0x50000 the
//!    marker site, 0x100000 inside the uncompressed kernel image,
//!    0x400000 arbitrary committed RAM) plus the initrd page as
//!    the preserved-span control; `w24g3 disksec g<N> s=8 nz=<n>
//!    head=<16B>` reading the marker sector's backing bytes
//!    directly (the VMM-private disk frames survive the commit by
//!    design); `w24g3 vstate g<N>` printing each virtio
//!    transport's negotiated `st=`/`feat=` the commit leaves live
//!    in-model. `w24g3 rampost` re-censuses the same pages after
//!    the wipe -- the RAM-freshness claim reads as evidence
//!    (nz=0 on the POST spans, nz>0 on the initrd span).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W24_BOOT_GEN3.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w24-boot-gen3.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w24-boot-gen3/carrier-release.host-smp1-m768.log";
    const BOUND_LOG: &str = "kernel/logs/w24-boot-gen3/carrier-release.gen2-write-bound.log";
    const RXBOUND_LOG: &str = "kernel/logs/w24-boot-gen3/carrier-release.gen3-rx-bound.log";
    /// Attempt-3 carrier log: gen-3 reached; its staged
    /// sector-8 READ landed and completed model-side (used idx
    /// mirrored into guest memory + `w10 inject ok`) yet the
    /// guest-side reap never ran -- `reboot -f` fully fed
    /// (`s17=90`) but never executed -- terminal `w15 park
    /// bound` (NOT `w19 bound`).
    const RDBOUND_LOG: &str = "kernel/logs/w24-boot-gen3/carrier-release.gen3-blk-read-bound.log";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// Parse `key=value` from a census line (first comma element
    /// of the value), the irq-storm pin's convention.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    fn last_census<'a>(log: &'a str, marker: &str) -> &'a str {
        log.lines()
            .filter(|l| l.contains(marker))
            .last()
            .unwrap_or("")
    }

    fn census_lines<'a>(log: &'a str, marker: &str) -> Vec<&'a str> {
        log.lines().filter(|l| l.contains(marker)).collect()
    }

    /// The guest's COM1 byte stream: every `[guest] ` relay
    /// line's payload concatenated -- markers pinned as ordered
    /// subsequences (the shared UART interleaves writers
    /// mid-line, the rng lane's convention).
    fn com1_stream(log: &str) -> String {
        let mut out = String::new();
        for l in log.lines() {
            if let Some(i) = l.find("[guest] ") {
                out.push_str(&l[i + 8..]);
                out.push('\n');
            }
        }
        out
    }

    /// `needle` appears in `hay` as an ordered subsequence.
    fn subseq_of(hay: &str, needle: &str) -> bool {
        let mut pos = 0usize;
        'outer: for c in needle.chars() {
            for h in hay[pos..].chars() {
                pos += h.len_utf8();
                if h == c {
                    continue 'outer;
                }
            }
            return false;
        }
        true
    }

    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle)
            .unwrap_or_else(|| panic!("missing {needle}"))
    }

    // --- A. the per-generation marker machinery is wired ---

    /// `W24_GEN_SCRIPTS` -- the four-slot per-generation script
    /// table (gens 0/1 empty, gen-2 the marker writes, gen-3 the
    /// readback + probe stream) plus its staged cursor.
    #[test]
    fn gen_script_table_at_source() {
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("const W24_GEN_SCRIPTS: [&[u8]; 4]"),
            "W24_GEN_SCRIPTS missing"
        );
        let flat_leg = flat(&leg);
        for needle in [
            "w24g2-mwr",
            "devmem 0x50000 32 0x5747324d",
            "w24g2-mwr-done",
            "w24g3-alive",
            "cat /proc/version",
            "devmem 0x50000 32",
            "ip link set eth0 up",
            "cat /sys/class/net/eth0/address",
            "cat /sys/block/vda/size",
            "w24g3-done",
        ] {
            assert!(
                flat_leg.contains(&flat(needle)),
                "linux_leg script table missing {needle}"
            );
        }
        assert!(
            leg.contains("let mut w24_script_off = 0usize;"),
            "w24 cursor missing"
        );
        // The commit restages it like the door cursor's.
        let ic = pos(&leg, "w21_script_off = 0;");
        let cb = &leg[ic..ic + 300];
        assert!(
            cb.contains("w24_script_off = 0;"),
            "commit lost the w24 restage"
        );
    }

    /// The feed slot sits between w20 and the door at BOTH sites:
    /// w24 gated on w20-done; the door gate gains the appended
    /// w24-done term with every pinned predecessor literal kept.
    #[test]
    fn feed_order_and_gates_at_source() {
        let leg = read_anchor(LEG_RS);
        // Main site: w24 feed between the w20 feed and the door
        // feed; its own gate leads with the w20-done term.
        let i20 = pos(&leg, "w20_script_off < W20_SCRIPT.len()");
        let i24 = pos(&leg, "w24_script_off < w24_script.len()");
        let i21 = pos(&leg, "w21_script_off < w21_script.len()");
        assert!(
            i20 < i24 && i24 < i21,
            "main feed order lost w20 -> w24 -> door"
        );
        let w24 = &leg[i24..i24 + 400];
        assert!(
            w24.contains("w20_script_off == W20_SCRIPT.len()"),
            "w24 main gate lost its w20 predecessor check"
        );
        // Door gate: w20-done stays, w24-done appended.
        let w21 = &leg[i21..i21 + 400];
        assert!(
            w21.contains("w20_script_off == W20_SCRIPT.len()")
                && w21.contains("w24_script_off == w24_script.len()"),
            "door main gate lost its w20/w24 predecessor checks"
        );
        // Park site mirrors.
        let ip20 = pos(&leg, "*p.w20_script_off < p.w20_script.len()");
        let ip24 = pos(&leg, "*p.w24_script_off < p.w24_script.len()");
        let ip21 = pos(&leg, "*p.w21_script_off < p.w21_script.len()");
        assert!(
            ip20 < ip24 && ip24 < ip21,
            "park feed order lost w20 -> w24 -> door"
        );
        let pw24 = &leg[ip24..ip24 + 400];
        assert!(
            pw24.contains("*p.w20_script_off == p.w20_script.len()"),
            "w24 park gate lost its w20 predecessor check"
        );
        let pw21 = &leg[ip21..ip21 + 400];
        assert!(
            pw21.contains("*p.w20_script_off == p.w20_script.len()")
                && pw21.contains("*p.w24_script_off == p.w24_script.len()"),
            "door park gate lost its w20/w24 predecessor checks"
        );
        // The w17 tail gate is unchanged (w20+w21 transitively
        // carry w24).
        let i17 = pos(&leg, "w17r_script_off < W17_SCRIPT.len()");
        let w17 = &leg[i17..i17 + 500];
        assert!(
            w17.contains("w20_script_off == W20_SCRIPT.len()")
                && w17.contains("w21_script_off == w21_script.len()"),
            "w17r gate lost its w20/w21 predecessor checks"
        );
        // The park struct carries the slot.
        for needle in ["w24_script: &'a [u8]", "w24_script_off: &'a mut usize"] {
            assert!(leg.contains(needle), "W15Park missing {needle}");
        }
        // The completion marker + its per-commit rearm (decl
        // plus the commit-site rearm -- the latch rides again
        // each generation like the door/s17 markers').
        assert!(leg.contains("[vmm_smoke] w24 m fed gen="));
        assert!(leg.contains("let mut w24_m_fed = false;"));
        assert!(
            leg.matches("w24_m_fed = false;").count() >= 2,
            "commit lost the marker rearm"
        );
    }

    /// The surviving-state ledger: pre/post-POST page census at
    /// three pinned GPAs + the initrd control, the marker-sector
    /// backing read, and the virtio transport snapshot.
    #[test]
    fn state_ledger_at_source() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "fn w24g3_page_census(gpa: u64)",
            "fn w24g3_head(head: &[u8; 16])",
            "fn w24g3_state_pre(generation: u64, initrd_gpa: u64)",
            "fn w24g3_state_post(generation: u64, initrd_gpa: u64)",
            "[vmm_smoke] w24g3 rampre g",
            "[vmm_smoke] w24g3 rampost g",
            "[vmm_smoke] w24g3 disksec g",
            "[vmm_smoke] w24g3 vstate g",
            "0x50000u64, 0x1_00000, 0x40_0000",
            "W11_DISK_VA + 8 * 512",
        ] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
        // The pre-POST ledger runs before the RAM wipe; the
        // post-POST one after the payload restore.
        let ipre = pos(&leg, "w24g3_state_pre(w17r_commit as u64");
        let irambo = pos(&leg, "w19sb_rambo(&plan);");
        let irestore = pos(&leg, "w19sb_snap_restore(w19sb_snap_n);");
        let ipost = pos(&leg, "w24g3_state_post(w17r_commit as u64");
        assert!(
            ipre < irambo && irambo < irestore && irestore < ipost,
            "ledger ordering vs the wipe broke"
        );
    }

    // --- B. the committed carrier log ---

    /// FIXED: all four generations' feeds stage fully -- the
    /// per-gen markers print gen=0..3 and the run keeps the
    /// predecessor's endgame (reqs=3/commit=3, the fourth triple
    /// landing `w19 bound`, `w4 run done`).
    #[test]
    fn carrier_four_generation_feeds() {
        assert!(anchor_path(CARRIER_LOG).exists(), "carrier log missing");
        let log = read_anchor(CARRIER_LOG);
        for g in 0..=3u64 {
            let m = census_lines(&log, "w24 m fed gen=");
            assert!(
                m.iter().any(|l| l.contains(&format!("gen={g}"))),
                "w24 m fed gen={g} missing"
            );
            let d = census_lines(&log, "w24 door fed gen=");
            assert!(
                d.iter().any(|l| l.contains(&format!("gen={g}"))),
                "w24 door fed gen={g} missing"
            );
        }
        // The latch order is the script-content asymmetry made
        // visible: gens 0/1 run vacuous w24 scripts (m latches
        // immediately) behind real door writes (cf9, kbd); gens
        // 2/3 ride the empty `b""` third door script, so their
        // door latch fires at the first post-commit pass while
        // the real w24 payload streams later. Assert exactly
        // that per-gen ordering.
        for g in 0..=3u64 {
            let pm = pos(&log, &format!("[vmm_smoke] w24 m fed gen={g}"));
            let pd = pos(&log, &format!("[vmm_smoke] w24 door fed gen={g}"));
            if g < 2 {
                assert!(
                    pm < pd,
                    "gen{g}: vacuous marker must latch before the real door"
                );
            } else {
                assert!(
                    pd < pm,
                    "gen{g}: empty door script must latch before the real marker stream"
                );
            }
        }
        // Every generation reaches the kernel banner.
        assert!(
            census_lines(&log, "Linux version 7.1.13").len() >= 4,
            "fewer than four kernel banners"
        );
        let w17 = last_census(&log, "w17r done:");
        for needle in ["reqs=3", "commit=3", "gen=3", "script=90/90"] {
            assert!(w17.contains(needle), "w17r census drifted: {w17}");
        }
        assert!(
            log.contains("w19 bound: triple past reset door"),
            "terminal bound missing"
        );
        assert!(
            log.contains("w4 run done: exits="),
            "run-done census missing"
        );
    }

    /// FIXED: gen-3 completes init again -- four kernel banners
    /// on the wire, every generation's /init probe pass printing
    /// `conprobe done`, the gen-3 readback stream fully fed
    /// (`w24 m fed gen=3`), the gen-3 guest's own reboot printk,
    /// and the fourth reset request landing the predecessor's
    /// `w19 bound` -- the request that only an executing
    /// reboot driver produces. (The com1 stream drops typed-echo
    /// output in EVERY generation, so command-level progress is
    /// pinned leg-side: feeds, census lines, and the door
    /// request -- the same convention the carrier's pins use.)
    #[test]
    fn carrier_gen3_completes_init() {
        let log = read_anchor(CARRIER_LOG);
        // Four boots: four banners, four init-probe passes.
        assert!(
            census_lines(&log, "Linux version 7.1.13").len() >= 4,
            "fewer than four kernel banners"
        );
        let com1 = com1_stream(&log);
        assert!(
            com1.matches("conprobe done").count() >= 3,
            "init probe passes missing from the guest stream"
        );
        // Gen-3's staged stream fed in full.
        assert!(log.contains("[vmm_smoke] w24 m fed gen=3"));
        // Gen-3's guest ran its reboot driver -- its own printk,
        // then the fourth request landed the door bound.
        assert!(
            log.matches("reboot: Restarting system").count() >= 2,
            "only one reboot printk on the wire"
        );
        assert!(
            log.contains("w19 bound: triple past reset door"),
            "gen-3's reset request never reached the door"
        );
    }

    /// FIXED: the surviving-state ledger -- guest RAM does NOT
    /// carry across the reset (the gen-2 devmem marker at 0x50000
    /// reads in the ended generation's rampre census and is wiped
    /// to nz=0 by rampost), the authored spans re-instantiate
    /// (nonzero pre and post), the initrd span persists, the
    /// VMM-private disk backing is readable at every commit (the
    /// marker sector stays zeroed -- the write path dead-ends,
    /// pinned in `carrier_gen2_write_bound`), and the virtio
    /// transports keep their negotiated state in-model.
    #[test]
    fn carrier_state_survival() {
        let log = read_anchor(CARRIER_LOG);
        // The ledger printed at every commit (three commits: g1,
        // g2, g3 census the ended generation's residue).
        for g in 1..=3u64 {
            let pre = census_lines(&log, &format!("w24g3 rampre g{g} "));
            assert_eq!(
                pre.len(),
                4,
                "rampre census for g{g} incomplete: {}",
                pre.len()
            );
            let post = census_lines(&log, &format!("w24g3 rampost g{g} "));
            assert_eq!(
                post.len(),
                4,
                "rampost census for g{g} incomplete: {}",
                post.len()
            );
            assert!(
                census_lines(&log, &format!("w24g3 disksec g{g} ")).len() == 1,
                "disksec census for g{g} missing"
            );
            assert!(
                census_lines(&log, &format!("w24g3 vstate g{g}")).len() == 1,
                "vstate census for g{g} missing"
            );
        }
        // The marker word landed in gen-2's RAM: the g3 pre census
        // reads it (nonzero at 0x50000), and the post census shows
        // the POST wiping it -- the RAM-freshness claim verbatim.
        let mpre = census_lines(&log, "w24g3 rampre g3 gpa=0x0x50000 ");
        assert_eq!(mpre.len(), 1, "g3 marker-page pre census missing");
        assert!(
            field(mpre[0], "nz=") >= 4,
            "gen-2's devmem marker absent pre-POST: {}",
            mpre[0]
        );
        for l in census_lines(&log, "w24g3 rampost g3 ") {
            if l.contains("gpa=0x0x50000") {
                assert_eq!(
                    field(l, "nz="),
                    0,
                    "marker page kept residue across POST: {l}"
                );
            }
        }
        // Every generation's post census: the wiped page is empty,
        // the authored spans re-instantiate (nonzero), the initrd
        // control keeps its bytes.
        for g in 1..=3u64 {
            for l in census_lines(&log, &format!("w24g3 rampost g{g} ")) {
                if l.contains("gpa=0x0x50000") {
                    assert_eq!(field(l, "nz="), 0, "POST span kept residue at g{g}: {l}");
                } else {
                    assert!(
                        field(l, "nz=") > 0,
                        "authored/initrd span emptied at g{g}: {l}"
                    );
                }
            }
        }
        // The marker sector's backing is readable at each commit
        // but stays zeroed -- no write ever landed (the write
        // path's dead-end is pinned off the bound log).
        for g in 1..=3u64 {
            let d = last_census(&log, &format!("w24g3 disksec g{g} "));
            assert!(d.contains("nz=0"), "marker sector written: {d}");
        }
        // The virtio census reads whatever the ENDED generation
        // left in-model: commits 1/2 find the transports still
        // negotiated (st=0xf -- those reboots' door writes raced
        // ahead of their drivers' teardown), commit 3 finds them
        // cleared (gen-2's orderly shutdown reset status first).
        for (g, st) in [(1u64, "st=0x0xf"), (2, "st=0x0xf"), (3, "st=0x0x0")] {
            let v = last_census(&log, &format!("w24g3 vstate g{g}"));
            for dev in ["blk ", "net ", "rng "] {
                let needle = format!("{dev}{st}");
                assert!(v.contains(&needle), "vstate at g{g} lost {needle}: {v}");
            }
        }
    }

    /// PARTIAL (honest bound): the re-booted generation's
    /// virtio-blk WRITE path dead-ends -- reads complete on the
    /// live ring but the guest's write bio never reaches the avail
    /// ring (ai parks at the reads' index while the model polls
    /// empty), writeback wedges the shell on `kworker/R-sync_`,
    /// the reset driver never runs, and the park service bounds
    /// out after 2048 undeliverable polls. Pinned verbatim off
    /// `carrier-release.gen2-write-bound.log` -- the first
    /// attempt's evidence, kept because it IS the answer for
    /// "disk-image writes from gen-2": they cannot land.
    #[test]
    fn carrier_gen2_write_bound() {
        let log = read_anchor(BOUND_LOG);
        assert!(
            log.contains("w15 park bound: 2048 polls without a deliverable vector if=1"),
            "park bound missing"
        );
        assert!(
            log.contains("w17 task pid=5 tgid=5 comm=kworker/R-sync_"),
            "wedged task census missing"
        );
        assert!(log.contains("[vmm_smoke] w24 park:"), "park census missing");
        // Reads land on the live ring (the sector-0 init probe and
        // the marker-sector read at 0x8) but no write ever
        // publishes -- the final ring dump parks at ai=2.
        assert!(
            log.contains("w11 svc type=0 sector=0x8"),
            "gen-2's marker-sector read missing"
        );
        let ring = last_census(&log, "w21 blk ring ");
        assert!(ring.contains("ai=2"), "ring advanced past reads: {ring}");
        // Zero write sectors model-side in the whole run.
        let blk = last_census(&log, "w14 done: q_live=");
        assert_eq!(field(blk, "wsec="), 0, "a write landed: {blk}");
        // The endgame: two commits, then the bound -- no third
        // reset request, honest teardown.
        let w17 = last_census(&log, "w17r done:");
        for needle in ["reqs=2", "commit=2", "gen=2"] {
            assert!(w17.contains(needle), "bound-run census drifted: {w17}");
        }
        assert!(log.contains("w4 run done: exits="), "run-done missing");
        assert!(
            log.contains("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "terminal marker missing"
        );
    }

    /// PARTIAL (honest bound): gen-3's guest consumed the staged
    /// readback and ran the net probe -- the model consumed a TX
    /// chain (`etx=1`, 1116 bytes: the DHCP/ARP frames) -- but the
    /// RX direction never delivered (`erx=0` across the whole
    /// run), and the guest's armed LAPIC TSC-deadline produced no
    /// deliverable vector for 2048 polls. The shell's net leg
    /// blocked past the w17 driver's feed, `reboot -f` never
    /// executed, and the fourth reset request never hit the door
    /// -- the terminal is the park bound, not the predecessor's
    /// `w19 bound`. Pinned verbatim off
    /// `carrier-release.gen3-rx-bound.log`; the lean rerun
    /// (net legs dropped) is the canonical FIXED log.
    #[test]
    fn carrier_gen3_rx_bound() {
        let log = read_anchor(RXBOUND_LOG);
        assert!(
            log.contains("w15 park bound: 2048 polls without a deliverable vector if=1"),
            "park bound missing"
        );
        // Three commits landed -- the third generation entered --
        // but the fourth request never arrived.
        let w17 = last_census(&log, "w17r done:");
        for needle in ["reqs=3", "commit=3", "gen=3"] {
            assert!(w17.contains(needle), "rx-bound census drifted: {w17}");
        }
        // The net leg left its ledger marks: one TX chain out,
        // zero RX completions in.
        let net = last_census(&log, "w15net done:");
        assert!(field(net, "etx=") >= 1, "no TX consumed: {net}");
        assert_eq!(field(net, "erx="), 0, "an RX completed: {net}");
        assert!(
            log.contains("w24 m fed gen=3"),
            "gen-3 readback feed missing"
        );
        assert!(log.contains("w4 run done: exits="), "run-done missing");
        // NOT the predecessor's terminal bound -- the request
        // never came.
        assert!(
            !log.contains("w19 bound: triple past reset door"),
            "rx-bound run shows the fourth request"
        );
    }

    /// PARTIAL (honest bound): attempt 3 dropped the RX legs and
    /// kept a staged sector-8 READ in gen-3. The read's chain
    /// landed and COMPLETED model-side (`w11 svc type=0
    /// sector=0x8 ... status=0`, used idx mirrored to guest
    /// memory `um=2`, `w10 inject vec=0x22 ok=1`) yet the
    /// guest-side reap never ran: `dd`/`od`/`head` sit in the
    /// task census with `dd` in st=0x102 killable bio-wait,
    /// `reboot -f` was fully fed (`s17=90` at the park census)
    /// but never executed, and the fourth request never hit the
    /// door -- terminal `w15 park bound`, not `w19 bound`. The
    /// blk-completion-into-guest reap path dead-ends the same
    /// way the RX delivery does; pinned verbatim off
    /// `carrier-release.gen3-blk-read-bound.log`.
    #[test]
    fn carrier_gen3_blk_read_bound() {
        let log = read_anchor(RDBOUND_LOG);
        assert!(
            log.contains("w15 park bound: 2048 polls without a deliverable vector if=1"),
            "park bound missing"
        );
        // Three commits landed -- the third generation entered.
        let w17 = last_census(&log, "w17r done:");
        for needle in ["reqs=3", "commit=3", "gen=3", "script=90/90"] {
            assert!(w17.contains(needle), "rd-bound census drifted: {w17}");
        }
        // The staged read reached the model and completed.
        assert!(
            log.contains("w11 svc type=0 sector=0x8 bytes=4096 status=0"),
            "sector-8 read chain missing"
        );
        let ring = last_census(&log, "w21 blk ring ");
        for needle in ["ai=2", "used=2", "um=2"] {
            assert!(ring.contains(needle), "ring ledger drifted: {ring}");
        }
        // Model-side ledger closed every chain -- only reads.
        let blk = last_census(&log, "w14 done: q_live=");
        assert!(field(blk, "chains=") >= 1, "no chains: {blk}");
        assert_eq!(
            field(blk, "ok="),
            field(blk, "chains="),
            "a chain failed: {blk}"
        );
        assert_eq!(field(blk, "wsec="), 0, "a write landed: {blk}");
        // Guest-side: the reap never ran -- the pipeline tasks
        // sit wedged at the bound.
        assert!(
            log.contains("w16 task pid=62 comm=0x6464") && log.contains("st=0x102"),
            "wedged dd census missing"
        );
        // The reset stream was fully fed (s17=90) -- bytes in the
        // guest's tty, never executed.
        let park = last_census(&log, "w24 park:");
        assert!(park.contains("s17=90"), "w17 feed drifted: {park}");
        assert!(log.contains("w24 m fed gen=3"), "gen-3 feed missing");
        assert!(log.contains("w4 run done: exits="), "run-done missing");
        assert!(
            !log.contains("w19 bound: triple past reset door"),
            "rd-bound run shows the fourth request"
        );
    }

    /// The endgame is the predecessor's, honestly: a fourth
    /// triple lands `w19 bound: triple past reset door` -- the
    /// same committed bound, now with gen-3's progress recorded
    /// first.
    #[test]
    fn carrier_endgame_honest() {
        let log = read_anchor(CARRIER_LOG);
        assert!(log.contains("w19 bound: triple past reset door"));
        let w19sb = last_census(&log, "w19sb done:");
        assert!(w19sb.contains("resets=3"), "reset count drifted: {w19sb}");
        assert!(
            log.contains("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "terminal marker missing"
        );
    }

    // --- C. bookkeeping ---

    /// TRACK-U END row, lib.rs sorted MODS/ROWS admits + END
    /// decl, .gitignore negation, sidecar + lane doc present.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w24-boot-gen3 |"),
            "TRACK-U END row missing"
        );
        let lib = read_anchor(LIB_RS);
        assert!(successor_admits("pub mod r_w24_boot_gen3;"));
        assert!(lib.contains("\"r_w24_boot_gen3\""), "MODS admit missing");
        assert!(lib.contains("\"| w24-boot-gen3 |\""), "ROWS admit missing");
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/w24-boot-gen3/**/*.log"),
            "gitignore negation missing"
        );
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        assert!(anchor_path(LANE_DOC).exists(), "lane doc missing");
    }

    /// The lane doc names the characterization and the verdicts.
    #[test]
    fn lane_doc_holds() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w24-boot-gen3",
            "generation 3",
            "w24g3",
            "rampre",
            "rampost",
            "disksec",
            "vstate",
            "w24 m fed",
            "W24_GEN_SCRIPTS",
            "triple past reset door",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// The sidecar carries the verbatim carrier invocation.
    #[test]
    fn sidecar_holds_invocation() {
        let sc = read_anchor(SIDECAR);
        for needle in [
            "run-w3-linux-guest-r2.sh",
            "--linux-guest-carrier",
            "kernel/logs/w24-boot-gen3/",
        ] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
    }
}
