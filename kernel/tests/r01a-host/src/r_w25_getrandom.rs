//! Lane `w25-getrandom`: host pins for the guest's
//! getrandom(2)/urandom entropy path proven end to end as the
//! measured object for the first time. Evidence carried
//! verbatim in
//! `kernel/logs/w25-getrandom/carrier-release.host-smp1-m768.log`.
//!
//! The w24-virtio-rng lane proved the virtio-rng DEVICE
//! datapath (requestq chains, byte counts, needs_reset); no
//! getrandom(318) or /dev/[u]random read mark existed
//! anywhere in the tree -- the guest-side syscall leg was
//! unexercised. This lane's persona (one static binary packed
//! as a standalone initramfs, -nostdlib, no busybox -- the
//! w25 family pack shape) runs the getrandom flag doors
//! (GRND_INSECURE never-blocking -> GRND_NONBLOCK honest
//! -EAGAIN-or-fill -> the first BLOCKING call with dt
//! recorded -> GRND_RANDOM source), the two-call
//! byte-distinct pair (an all-equal or all-zero pair is a
//! fabricated read, not entropy), the refusal doors (len-0
//! rc 0, bad-buffer -EFAULT, ~0u flags -EINVAL), the
//! /dev/urandom and first /dev/random device reads (each
//! with its own dt + head fingerprint), the two devices'
//! byte-compare, the 512-byte verbatim-rc request (the
//! kernel's per-call bound is recorded, never invented), and
//! the guest byte total the census-side rng-virtqueue
//! correlation binds to. Every mark emits AFTER its own rc
//! check carrying the rc verbatim -- zero fail marks by
//! construction. The leg's new `w25gr done` census counts
//! the thirteen stage markers and carries the rng leg's
//! device-side ledger verbatim (rqf/rqb/rqq).
//!
//! Entropy-source cross-check: the guest's bytes COULD have
//! come through the rng virtqueue iff the queue served --
//! `rqq>0`/`rqb>0` at teardown names the channel open. The
//! byte STREAMS can never match across the device boundary:
//! the kernel remixes device bytes through its own pool, so
//! a literal `fp==hd` match (device fill fingerprint vs
//! guest buffer head) would be a fabricated stream -- the
//! pin asserts none compare equal.
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure
//! this lane's census arms were due. ZERO kernel/src bytes;
//! vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-getrandom-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-getrandom-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-getrandom-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_GETRANDOM.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-getrandom.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-getrandom/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a signed `key=value` (the errno read-outs are
    /// negative errno values like ef=-14).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a `key=<16-hex>` head fingerprint.
    fn hfield<'a>(line: &'a str, name: &str) -> &'a str {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("")
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the thirteen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, and the
    /// `w25gr done` census print naming every counter plus the
    /// rng leg's device-side ledger (rqf/rqb/rqq) -- printing
    /// strictly after w25-clone3's own `w25cl done:` census
    /// (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25gr_ini",
            "let mut w25gr_ins",
            "let mut w25gr_nbk",
            "let mut w25gr_blk",
            "let mut w25gr_gnr",
            "let mut w25gr_bnd",
            "let mut w25gr_urd",
            "let mut w25gr_rnd",
            "let mut w25gr_dev",
            "let mut w25gr_grn",
            "let mut w25gr_big",
            "let mut w25gr_src",
            "let mut w25gr_all",
            "contains(\"w25gr ini \")",
            "contains(\"w25gr ins \")",
            "contains(\"w25gr nbk \")",
            "contains(\"w25gr blk \")",
            "contains(\"w25gr gnr \")",
            "contains(\"w25gr bnd \")",
            "contains(\"w25gr urd \")",
            "contains(\"w25gr rnd \")",
            "contains(\"w25gr dev \")",
            "contains(\"w25gr grn \")",
            "contains(\"w25gr big \")",
            "contains(\"w25gr src \")",
            "contains(\"w25gr all \")",
            "w25gr done: ini=",
            " rqf=",
            " rqb=",
            " rqq=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same thirteen scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25gr_ini += 1",
            "w25gr_ins += 1",
            "w25gr_nbk += 1",
            "w25gr_blk += 1",
            "w25gr_gnr += 1",
            "w25gr_bnd += 1",
            "w25gr_urd += 1",
            "w25gr_rnd += 1",
            "w25gr_dev += 1",
            "w25gr_grn += 1",
            "w25gr_big += 1",
            "w25gr_src += 1",
            "w25gr_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its
        // own rc check, so every arm is unguarded: the arm
        // closes `) {` on the needle line itself at both
        // sites (a dead `fail` guard would be the
        // rev-w25-inotify exclusion-drift class).
        for stage in [
            "ini", "ins", "nbk", "blk", "gnr", "bnd", "urd", "rnd", "dev", "grn", "big", "src",
            "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25gr {stage} \") {{"))
                    .count(),
                2,
                "w25gr {stage} arm must be unguarded at both sites"
            );
        }
        // The rng-ledger fields bind to the live ledger
        // variables, not literals.
        assert!(leg.contains("print_u64(w13_entropy.fills)"));
        assert!(leg.contains("print_u64(w13_entropy.bytes)"));
        assert!(leg.contains("print_u64(w19_rng_req)"));
        // This lane's census prints strictly after
        // w25-clone3's `w25cl done: ini=` line.
        let cl = leg.find("w25cl done: ini=").unwrap();
        let mine = leg.find("w25gr done: ini=").unwrap();
        assert!(cl < mine, "getrandom census must print after clone3's");
    }

    /// The persona carries the getrandom/urandom chain the
    /// evidence flows through: INSECURE -> NONBLOCK -> first
    /// blocking (dt) -> distinct pair -> refusal doors ->
    /// /dev/urandom + /dev/random device reads (each dt) ->
    /// two-device byte-compare -> GRND_RANDOM -> 512-byte
    /// request -> byte total -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_getrandom(ins_b, 16, W25_GRND_INSECURE)",
            "w25_getrandom(nbk_b, 16, W25_GRND_NONBLOCK)",
            "w25_getrandom(blk_b, 16, 0)",
            "w25_getrandom(a_b, 16, 0)",
            "w25_getrandom(b_b, 16, 0)",
            "w25_getrandom(a_b, 0, 0)",
            "w25_getrandom((void *)1, 16, 0)",
            "w25_getrandom(a_b, 16, 0xffffffffu)",
            "w25_open(\"/dev/urandom\"",
            "w25_open(\"/dev/random\"",
            "w25_getrandom(grn_b, 16, W25_GRND_RANDOM)",
            "w25_getrandom(big_b, 512, 0)",
            "w25gr ini pid=",
            "w25gr ins rc=",
            "w25gr nbk rc=",
            "w25gr blk rc=",
            "w25gr gnr a=",
            "w25gr bnd z=",
            "w25gr urd rc=",
            "w25gr rnd rc=",
            "w25gr dev diff=",
            "w25gr grn rc=",
            "w25gr big req=512 rc=",
            "w25gr src gb=",
            "w25gr all ins=",
        ] {
            assert!(
                init.contains(needle),
                "w25-getrandom-init.c missing {needle}"
            );
        }
        // The door carries the getrandom syscall + clock
        // numbers, the GRND_* flag values (NONBLOCK/RANDOM/
        // INSECURE), CLOCK_MONOTONIC, and the errno values
        // the refusal doors ride.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_clock_gettime    228",
            "W25_SYS_getrandom        318",
            "W25_CLOCK_MONOTONIC 1",
            "W25_GRND_NONBLOCK  0x0001u",
            "W25_GRND_RANDOM    0x0002u",
            "W25_GRND_INSECURE  0x0004u",
            "W25_EFAULT 14",
            "W25_EAGAIN 11",
            "W25_EINVAL 22",
            "static long w25_clock_gettime(long clk",
            "static long w25_getrandom(void *buf",
        ] {
            assert!(
                uart.contains(needle),
                "w25-getrandom-uart.h missing {needle}"
            );
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_write      1",
            "W25_SYS_open       2",
            "W25_SYS_close      3",
            "W25_SYS_ioctl      16",
            "W25_SYS_mount      165",
            "W25_SYS_ioperm     173",
            "W25_SYS_getpid     39",
            "W25_SYS_pause      34",
            "W25_SYS_exit_group 231",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-getrandom-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/random",
            "dev/urandom",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated getrandom(2)/urandom surface --
    /// the flag doors (INSECURE fill, NONBLOCK honest
    /// -EAGAIN-or-fill, first blocking call with dt recorded,
    /// RANDOM source), the two-call byte-distinct pair, the
    /// refusal doors (len-0 rc 0, -EFAULT, -EINVAL), the
    /// device reads (/dev/urandom + /dev/random, distinct
    /// byte-wise), the 512-byte verbatim-rc request, the
    /// guest byte total -- with the aggregate, the census,
    /// and the wire order asserted.
    #[test]
    fn carrier_log_getrandom_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25gr ini pid=",
            "w25gr ins rc=",
            "w25gr nbk rc=",
            "w25gr blk rc=",
            "w25gr gnr a=",
            "w25gr bnd z=",
            "w25gr urd rc=",
            "w25gr rnd rc=",
            "w25gr dev diff=",
            "w25gr grn rc=",
            "w25gr big req=512 rc=",
            "w25gr src gb=",
            "w25gr all ins=",
            "w25gr done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0 / CLOCK_MONOTONIC read rc 0.
        let ini = log
            .lines()
            .find(|l| l.contains("w25gr ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(sfield(ini, "clk="), 0, "clock_gettime rc != 0");
        // ins: GRND_INSECURE never blocks -- 16 real bytes
        // (nonzero), or the honest rc verbatim.
        let ins = log
            .lines()
            .find(|l| l.contains("w25gr ins rc="))
            .unwrap_or("");
        assert_eq!(sfield(ins, "rc="), 16, "INSECURE rc != 16");
        assert_eq!(field(ins, "nz="), 1, "INSECURE buffer all-zero");
        assert_eq!(field(ins, "ok="), 1, "ins stage verdict != 1");
        // nbk: GRND_NONBLOCK -- either 16 real bytes or the
        // honest -EAGAIN; never a fabricated fill.
        let nbk = log
            .lines()
            .find(|l| l.contains("w25gr nbk rc="))
            .unwrap_or("");
        let nbk_rc = sfield(nbk, "rc=");
        assert!(
            nbk_rc == 16 || nbk_rc == -11,
            "NONBLOCK rc {nbk_rc} neither fill nor honest -EAGAIN"
        );
        assert_eq!(field(nbk, "ok="), 1, "nbk stage verdict != 1");
        // blk: the first BLOCKING call -- 16 real bytes; a
        // -EAGAIN under flags=0 is a real model defect. dt is
        // recorded, not asserted.
        let blk = log
            .lines()
            .find(|l| l.contains("w25gr blk rc="))
            .unwrap_or("");
        assert_eq!(sfield(blk, "rc="), 16, "blocking getrandom rc != 16");
        assert_eq!(field(blk, "nz="), 1, "blocking buffer all-zero");
        assert_eq!(field(blk, "ok="), 1, "blk stage verdict != 1");
        assert!(sfield(blk, "dt=") >= 0, "blk dt negative");
        // gnr: two blocking calls, distinct buffers, both
        // nonzero -- the real-bytes proof.
        let gnr = log
            .lines()
            .find(|l| l.contains("w25gr gnr a="))
            .unwrap_or("");
        assert_eq!(sfield(gnr, "a="), 16, "gnr first rc != 16");
        assert_eq!(sfield(gnr, "b="), 16, "gnr second rc != 16");
        assert_eq!(field(gnr, "diff="), 1, "gnr buffers not distinct");
        assert_eq!(field(gnr, "nz="), 1, "gnr buffer all-zero");
        assert_eq!(field(gnr, "ok="), 1, "gnr stage verdict != 1");
        // bnd: len-0 rc 0, bad-pointer -EFAULT verbatim,
        // flags=~0u -EINVAL verbatim.
        let bnd = log
            .lines()
            .find(|l| l.contains("w25gr bnd z="))
            .unwrap_or("");
        assert_eq!(sfield(bnd, "z="), 0, "len-0 rc != 0");
        assert_eq!(sfield(bnd, "ef="), -14, "bad-ptr != -EFAULT");
        assert_eq!(sfield(bnd, "ei="), -22, "~0u flags != -EINVAL");
        assert_eq!(field(bnd, "ok="), 1, "bnd stage verdict != 1");
        // urd: /dev/urandom read -- 16 real bytes.
        let urd = log
            .lines()
            .find(|l| l.contains("w25gr urd rc="))
            .unwrap_or("");
        assert_eq!(sfield(urd, "rc="), 16, "urandom read rc != 16");
        assert_eq!(field(urd, "nz="), 1, "urandom buffer all-zero");
        assert_eq!(field(urd, "ok="), 1, "urd stage verdict != 1");
        // rnd: first /dev/random read -- 16 real bytes, dt
        // recorded.
        let rnd = log
            .lines()
            .find(|l| l.contains("w25gr rnd rc="))
            .unwrap_or("");
        assert_eq!(sfield(rnd, "rc="), 16, "random read rc != 16");
        assert_eq!(field(rnd, "nz="), 1, "random buffer all-zero");
        assert_eq!(field(rnd, "ok="), 1, "rnd stage verdict != 1");
        assert!(sfield(rnd, "dt=") >= 0, "rnd dt negative");
        // dev: the two devices' buffers differ byte-wise --
        // distinct reads, not copies.
        let dev = log
            .lines()
            .find(|l| l.contains("w25gr dev diff="))
            .unwrap_or("");
        assert_eq!(field(dev, "diff="), 1, "devices' buffers equal");
        assert_eq!(field(dev, "ok="), 1, "dev stage verdict != 1");
        // grn: GRND_RANDOM source door -- 16 real bytes, dt
        // recorded.
        let grn = log
            .lines()
            .find(|l| l.contains("w25gr grn rc="))
            .unwrap_or("");
        assert_eq!(sfield(grn, "rc="), 16, "GRND_RANDOM rc != 16");
        assert_eq!(field(grn, "nz="), 1, "GRND_RANDOM buffer all-zero");
        assert_eq!(field(grn, "ok="), 1, "grn stage verdict != 1");
        assert!(sfield(grn, "dt=") >= 0, "grn dt negative");
        // big: the 512-byte request -- the verbatim rc is the
        // kernel's own per-call bound or a full fill; recorded,
        // never invented.
        let big = log
            .lines()
            .find(|l| l.contains("w25gr big req=512 rc="))
            .unwrap_or("");
        assert_eq!(field(big, "req="), 512, "big req != 512");
        assert!(sfield(big, "rc=") > 0, "big rc <= 0");
        assert!(sfield(big, "rc=") <= 512, "big rc > request");
        assert_eq!(field(big, "ok="), 1, "big stage verdict != 1");
        // src: the guest byte total -- every filled stage's rc
        // summed. Positive means entropy flowed.
        let src = log
            .lines()
            .find(|l| l.contains("w25gr src gb="))
            .unwrap_or("");
        assert!(sfield(src, "gb=") > 0, "guest byte total <= 0");
        assert_eq!(field(src, "ok="), 1, "src stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25gr all ins="))
            .unwrap_or("");
        for name in [
            "ins=", "nbk=", "blk=", "gnr=", "bnd=", "urd=", "rnd=", "dev=", "grn=", "big=", "src=",
            "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < ins < nbk < blk < gnr < bnd < urd < rnd < dev
        // < grn < big < src < all < census.
        let ini = log.find("w25gr ini pid=").unwrap();
        let insp = log.find("w25gr ins rc=").unwrap();
        let nbkp = log.find("w25gr nbk rc=").unwrap();
        let blkp = log.find("w25gr blk rc=").unwrap();
        let gnrp = log.find("w25gr gnr a=").unwrap();
        let bndp = log.find("w25gr bnd z=").unwrap();
        let urdp = log.find("w25gr urd rc=").unwrap();
        let rndp = log.find("w25gr rnd rc=").unwrap();
        let devp = log.find("w25gr dev diff=").unwrap();
        let grnp = log.find("w25gr grn rc=").unwrap();
        let bigp = log.find("w25gr big req=512").unwrap();
        let srcp = log.find("w25gr src gb=").unwrap();
        let al = log.find("w25gr all ins=").unwrap();
        let cen = log.find("w25gr done: ini=").unwrap();
        assert!(
            ini < insp
                && insp < nbkp
                && nbkp < blkp
                && blkp < gnrp
                && gnrp < bndp
                && bndp < urdp
                && urdp < rndp
                && rndp < devp
                && devp < grnp
                && grnp < bigp
                && bigp < srcp
                && srcp < al
                && al < cen,
            "getrandom chain wire order wrong"
        );
    }

    /// The `w25gr done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each
    /// stage mark on the wire -- plus the rng leg's
    /// device-side ledger verbatim (rqq>0 names the channel
    /// open: the guest's bytes COULD have come through the
    /// rng virtqueue). A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25gr done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "ins=", "nbk=", "blk=", "gnr=", "bnd=", "urd=", "rnd=", "dev=", "grn=", "big=",
            "src=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The device-side ledger: the requestq served -- the
        // guest's bytes could have come through the rng
        // virtqueue.
        assert!(
            field(line, "rqq=") >= 1,
            "no requestq chain served -- virtqueue never opened"
        );
        assert!(
            field(line, "rqb=") > 0,
            "zero device bytes served -- nothing crossed the queue"
        );
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25gr ini ",
            "w25gr ins ",
            "w25gr nbk ",
            "w25gr blk ",
            "w25gr gnr ",
            "w25gr bnd ",
            "w25gr urd ",
            "w25gr rnd ",
            "w25gr dev ",
            "w25gr grn ",
            "w25gr big ",
            "w25gr src ",
            "w25gr all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The entropy-source cross-check: the guest's byte
    /// buffers carry `hd=` head fingerprints and the device
    /// side carries `fp=` fill fingerprints on the `w13 rng`
    /// chain prints. The kernel remixes device bytes through
    /// its own pool before any getrandom return -- a literal
    /// fp==hd match across the device boundary could only be
    /// a fabricated stream, so no guest hd may equal any
    /// device fp. And the virtqueue served bytes the kernel
    /// could have mixed in (rqb>0, rqq>0 -- the census-side
    /// fields).
    #[test]
    fn entropy_source_crosscheck() {
        let log = read_anchor(CARRIER_LOG);
        // Guest-side head fingerprints.
        let mut hds = Vec::new();
        for name in ["hd=", "hd1=", "hd2="] {
            for line in log.lines() {
                if line.contains("w25gr ") && line.contains(name) {
                    let h = hfield(line, name);
                    assert_eq!(h.len(), 16, "guest {name} not a 16-hex fingerprint: {h}");
                    assert!(
                        h.chars().all(|c| c.is_ascii_hexdigit()),
                        "guest {name} not hex: {h}"
                    );
                    hds.push(h.to_string());
                    if name == "hd1=" {
                        break;
                    }
                }
            }
        }
        // 8 single-hd stages (ins nbk blk urd rnd grn) + gnr's
        // hd1/hd2 pair = 8 fingerprints minimum; the loop above
        // collects each line's own fields.
        assert!(hds.len() >= 8, "fewer than 8 guest fingerprints");
        // Device-side fill fingerprints on the `w13 rng` chain
        // prints.
        let mut fps = Vec::new();
        for line in log.lines() {
            if line.contains("w13 rng head=") && line.contains("fp=") {
                let f = hfield(line, "fp=");
                if f.len() == 16 && f.chars().all(|c| c.is_ascii_hexdigit()) {
                    fps.push(f.to_string());
                }
            }
        }
        assert!(!fps.is_empty(), "no device fp= fingerprints on the wire");
        // No guest hd may equal any device fp -- the kernel
        // remixes, so equality would be a fabricated stream.
        for h in &hds {
            for f in &fps {
                assert_ne!(h, f, "guest hd {h} equals device fp -- fabricated");
            }
        }
        // The virtqueue served bytes the kernel could have
        // mixed into the pool: rqb>0 + rqq>=1 on the census
        // line itself (asserted in census_honest).
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment page-span + 16 stack +
    /// DDENV, feature w22-virtio-console on) -- the thirteen
    /// w25gr arms + `w25gr done` print unioned on top of the
    /// clone3 union, then unioned on top of openat2 on the
    /// merged tip (first LOAD 123 -> 124, demand 167 ->
    /// `limit: 4055`); the lane's provenance entries record
    /// both measures verbatim in the loader's own chain.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["limit: 4096", "base: 3840", "Re-aim (w25-getrandom"] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1672): limit: 4055->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-getrandom",
            "getrandom",
            "GRND_NONBLOCK",
            "GRND_RANDOM",
            "GRND_INSECURE",
            "EFAULT",
            "EINVAL",
            "EAGAIN",
            "/dev/urandom",
            "/dev/random",
            "virtio-rng",
            "w25gr all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-getrandom",
            "RUNNER",
            "VERDICT",
            "run-w3-linux-guest-r2.sh",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits,
    /// END decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-getrandom |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_getrandom\"",
            "\"| w25-getrandom |\"",
            "pub mod r_w25_getrandom;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-getrandom/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_getrandom.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_getrandom;"));
        assert!(successor_admits("| w25-getrandom |"));
    }
}
