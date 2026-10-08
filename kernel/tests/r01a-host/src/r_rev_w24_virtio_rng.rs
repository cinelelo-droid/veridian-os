//! Lane `rev-w24-virtio-rng`: the hostile independent review of
//! `w24-virtio-rng` (impl `c3f431fb0`, merged into
//! `wave1/integration` at `c103b6857`). Verdict: **REVISE** --
//! 0 critical / 0 major / 2 minor / 1 note. Review doc
//! `docs/reviews/REVIEW-W24-VIRTIO-RNG.md`; evidence
//! `kernel/logs/rev-w24-virtio-rng/`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! rngprobe re-arm at the cmdline tail (`reboot=t rngprobe`, no
//! `nohz=off rngprobe` adjacency) with the /init gate ordered
//! ahead of pfprobe; the guest bind chain (pci 00:04.0
//! 0x1af4:0x1044 -> virtio-pci -> virtio_rng -> hwrng
//! avail/cur=virtio_rng.0) as COM1 ordered subsequences; the
//! negotiation stages `0x0 -> 0x1 -> 0x3 -> 0xb` verbatim plus
//! the closing `w17 rng done`/`w13 done`/`w14 rng done`
//! censuses byte-for-byte; the seeded xorshift64* stream
//! re-derived from `0x57135EEDD11CE47E` matching all four
//! printed `fp=` heads at their cumulative stream offsets and
//! the guest's 64-byte `dd` hex block equal to chain 1's fill;
//! `vmm_smoke/src/virtio/rng.rs` byte-untouched and the impl
//! delta confined to `{vmm_smoke/src/linux_leg.rs,
//! init/src/loader.rs}` + lane files; regression legs and the
//! clean teardown. And the MSI-X completion claim VERIFIED the
//! way the impl pin failed to: four `data=0x24` injects, each
//! one line ahead of its `w13 rng head=` chain print, with the
//! console's `0x21`/`0x22` and blk's `0x25` injects attributed
//! to their own devices.
//!
//! Three `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals them:
//!
//! - `defect_m_w24vr_rev1_msix_data_vector_misattributed` --
//!   the lane doc, sidecar, commit subject, and TRACK-U row all
//!   cite `w14 irq inject ... data=0x21` as the rng completion;
//!   that vector is the virtio-console rx queue's (the only
//!   0x21 in the log, :41763 -> `w22 rx head=0`). The rng's
//!   delivered data word is `0x24` (x4, each adjacent to a
//!   `w13 rng head=` print). The impl pin compounds it:
//!   `0x20 + vec_index` fabricates want {0x20,0x21} from the
//!   TABLE-ENTRY indices and passes on the console's delivery,
//!   never observing rng's `0x24` -- green even with zero rng
//!   interrupts. Stale w19 citation (rng really was 0x21 in
//!   that console-less run). FIXED: surfaces name `0x24`.
//! - `defect_m_w24vr_rev2_first_read_claim_falsified` -- the
//!   headline "FIRST real virtio_rng entropy read" is falsified
//!   by `kernel/logs/w19-rng-bind/carrier-release.host-smp1-
//!   m768.log` :56859, which commits the byte-identical `dd
//!   rc=64 bytes=64 hex=c78ba3cd9abd352b...` userspace read;
//!   the doc body even concedes it ("w19 proved the bind+read
//!   path") while the title/TRACK-U/commit repeat FIRST.
//!   FIXED: surfaces name the honest novelty (first
//!   byte-exact-verified read / first on the post-w20 cmdline).
//! - `defect_n_w24vr_rev3_shipped_initramfs_artifact` -- "the
//!   shipped initramfs" names the wrong artifact: the committed
//!   `kernel/payloads/linux/initramfs.cpio` (w15 stock pair)
//!   contains no probe strings at all; the booted payload is
//!   the runtime-built `target/linux-guest/initramfs.cpio`.
//!   FIXED: the doc names the real artifact.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w24_virtio_rng.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const PCIHOST_RS: &str = "vmm_smoke/src/boot/pcihost.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const RNG_RS: &str = "vmm_smoke/src/virtio/rng.rs";
    const RNG_PROBE_C: &str = "tools/linux-guest/src/rng-probe.c";
    const GUEST_INIT: &str = "tools/linux-guest/rootfs-overlay/init";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W24_VIRTIO_RNG.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-virtio-rng.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w24_virtio_rng.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-VIRTIO-RNG.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w24-virtio-rng.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w24-virtio-rng/carrier-release.host-smp1-m768.log";
    const W19_LOG: &str = "kernel/logs/w19-rng-bind/carrier-release.host-smp1-m768.log";
    const W19_LOG_CMD: &str = "kernel/logs/w19-rng-bind/carrier-release.host-smp1-m768.cmd.txt";

    const W13_RNG_SEED: u64 = 0x5713_5EED_D11C_E47E;

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// Pull `key=value` fields out of one census line and parse the
    /// value for `want` as u64 -- first number of a list field.
    fn census_field_u64(line: &str, want: &str) -> Option<u64> {
        for tok in line.split_whitespace() {
            if let Some((k, v)) = tok.split_once('=') {
                if k == want {
                    return v.split(',').next()?.parse::<u64>().ok();
                }
            }
        }
        None
    }

    /// The committed log's lines that contain `prefix`.
    fn log_lines<'a>(log: &'a str, prefix: &str) -> Vec<&'a str> {
        log.lines().filter(|l| l.contains(prefix)).collect()
    }

    /// The last line carrying `marker`, for run-end censuses.
    fn last_census<'a>(log: &'a str, marker: &str) -> &'a str {
        log.lines()
            .filter(|l| l.contains(marker))
            .last()
            .unwrap_or("")
    }

    /// Byte-offset of a needle's first hit (for ordered-needle
    /// assertions).
    fn at(src: &str, needle: &str) -> usize {
        src.find(needle)
            .unwrap_or_else(|| panic!("missing needle {needle}"))
    }

    /// Re-derive the seeded xorshift64* stream `W13Entropy::fill`
    /// emits: each 8-byte block is one state advance emitting the
    /// state's star product little-endian. Every logged rng chain
    /// is a single <=512-byte fill of an 8-aligned desc, so stream
    /// position == cumulative emitted bytes.
    fn rng_stream(n: usize) -> Vec<u8> {
        let mut s = W13_RNG_SEED;
        let mut out = Vec::with_capacity(n + 8);
        while out.len() < n {
            s ^= s >> 12;
            s ^= s << 25;
            s ^= s >> 27;
            let v = s.wrapping_mul(0x2545_F491_4F6C_DD1D);
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.truncate(n);
        out
    }

    /// The guest's COM1 byte stream: every `[guest] ` relay line's
    /// payload concatenated. The shared UART interleaves writers
    /// mid-line, so guest-side markers are pinned as ordered
    /// subsequences of this stream -- every expected byte present
    /// in order, foreign bytes skipped -- never as verbatim lines.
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
        subseq_end(hay, needle).is_some()
    }

    /// `needle` as an ordered subsequence of `hay`, returning the
    /// byte offset just past the last matched char.
    fn subseq_end(hay: &str, needle: &str) -> Option<usize> {
        subseq_after(hay, needle, 0)
    }

    /// `needle` as an ordered subsequence of `hay` at or after
    /// byte offset `from`, returning the offset just past the
    /// last matched char. Cumulative chains need this: an
    /// unordered `subseq_end` reports each needle's earliest
    /// (possibly spurious, scattered-byte) match, which must not
    /// feed an ordering assertion.
    fn subseq_after(hay: &str, needle: &str, from: usize) -> Option<usize> {
        let mut pos = from;
        'outer: for c in needle.chars() {
            for h in hay[pos..].chars() {
                pos += h.len_utf8();
                if h == c {
                    continue 'outer;
                }
            }
            return None;
        }
        Some(pos)
    }

    /// Map a `com1_stream` byte offset back to the log line index
    /// whose `[guest] ` relay line covers it.
    fn com1_line_index(log: &str, off: usize) -> usize {
        let mut acc = 0usize;
        for (i, l) in log.lines().enumerate() {
            if let Some(j) = l.find("[guest] ") {
                acc += l[j + 8..].len() + 1;
                if acc >= off {
                    return i;
                }
            }
        }
        usize::MAX
    }

    /// `(bytes, descs, fp, line_index)` per `w13 rng head=` chain
    /// print, in log order. The print is bounded at 16, so this is
    /// the log's rng-chain prefix.
    fn rng_chains(log: &str) -> Vec<(u64, u64, [u8; 8], usize)> {
        let mut out = Vec::new();
        for (i, l) in log.lines().enumerate() {
            if !l.contains("w13 rng head=") {
                continue;
            }
            let bytes = census_field_u64(l, "bytes").expect("w13 rng bytes field");
            let descs = census_field_u64(l, "descs").expect("w13 rng descs field");
            let fp_txt = l
                .split("fp=")
                .nth(1)
                .and_then(|t| t.split_whitespace().next())
                .expect("w13 rng fp field");
            assert_eq!(fp_txt.len(), 16, "fp field not 8 bytes: {fp_txt}");
            let mut fp = [0u8; 8];
            for (k, b) in fp.iter_mut().enumerate() {
                *b = u8::from_str_radix(&fp_txt[k * 2..k * 2 + 2], 16).expect("fp not hex");
            }
            out.push((bytes, descs, fp, i));
        }
        out
    }

    /// `(data_word, next_device_line)` for every
    /// `w14 irq inject addr=0xfee00000 data=0xNN` -- the
    /// attribution table: which device print follows each inject.
    fn inject_attribution(log: &str) -> Vec<(String, String)> {
        let lines: Vec<&str> = log.lines().collect();
        let mut out = Vec::new();
        for (i, l) in lines.iter().enumerate() {
            if !l.contains("w14 irq inject addr=0xfee00000 data=") {
                continue;
            }
            let data = l
                .split("data=")
                .nth(1)
                .and_then(|t| t.split_whitespace().next())
                .expect("inject data field")
                .to_string();
            let mut next = String::new();
            for j in (i + 1)..lines.len() {
                if lines[j].contains("[vmm_smoke] w") && !lines[j].contains("w14 irq") {
                    next = lines[j].to_string();
                    break;
                }
            }
            out.push((data, next));
        }
        out
    }

    /// Git diff --name-only between two refs over `paths`.
    fn diff_names(from: &str, to: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{from}..{to}");
        let mut args = vec!["diff", "--name-only", range.as_str()];
        args.push("--");
        args.extend_from_slice(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|l| l.to_string())
            .filter(|l| !l.is_empty())
            .collect()
    }

    // --- A. carrier identity + source wiring ---

    /// The committed carrier is the named evidence: the .cmd.txt
    /// sha256/terminal-marker match the committed log bytes, the
    /// guest's own cmdline echo carries the rngprobe tail, and the
    /// merge-22 forbidden adjacency stays absent in source.
    #[test]
    fn carrier_identity_and_cmdline_rearm() {
        assert!(anchor_path(CARRIER_LOG).exists(), "carrier log missing");
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 332_494, "carrier line count drifted");
        let cmd = read_anchor("kernel/logs/w24-virtio-rng/carrier-release.host-smp1-m768.cmd.txt");
        assert!(
            cmd.contains(
                "iter1_log_sha256=4111b10c07f86f8b01b3e6fdcd38032c9f0925f353ba7b231da6c5eee86c84c1"
            ),
            "cmd.txt sha256 mismatch"
        );
        assert!(cmd.contains("iter1_terminal_marker=observed"));
        assert!(log.contains(
            "Command line: console=ttyS0,115200 earlycon=uart,io,0x3f8,115200 nokaslr rdinit=/init rodata=off pfprobe conprobe loglevel=3 nohz=off reboot=t rngprobe"
        ));
        let raw = read_anchor(LEG_RS);
        let leg = flat(&raw);
        assert!(
            leg.contains("reboot=trngprobe"),
            "CMDLINE tail missing rngprobe"
        );
        assert!(
            !raw.contains("nohz=off rngprobe"),
            "forbidden nohz=off rngprobe adjacency present"
        );
    }

    /// The probe is the w19 one: `tools/linux-guest/src/rng-probe.c`
    /// emits the `dd rc=` / begin/end marks, `post-build.sh` stages
    /// it as /usr/bin/rng-probe, and the shipped /init gates it
    /// ahead of the pfprobe block (probe FIRST). The impl delta
    /// authored zero tools/linux-guest bytes.
    #[test]
    fn rngprobe_persona_and_init_gate_order() {
        let probe = read_anchor(RNG_PROBE_C);
        for needle in [
            "w19 rngprobe begin",
            "w19 rngprobe end",
            "[rngprobe] pci 00:04.0 vendor=%s device=%s driver=%s",
            "hwrng avail=%s cur=%s name=%s",
            "dd rc=%d bytes=%d hex=%s",
        ] {
            assert!(probe.contains(needle), "rng-probe.c missing {needle}");
        }
        let init = read_anchor(GUEST_INIT);
        let rng_gate = init.find("grep -qw rngprobe").expect("rngprobe gate");
        let pf_gate = init.find("grep -qw pfprobe").expect("pfprobe gate");
        assert!(
            rng_gate < pf_gate,
            "rngprobe gate not ordered ahead of pfprobe"
        );
        // The impl authored zero tools/ bytes -- the probe is the
        // w19 payload binary as-is.
        let names = diff_names("d7f7f2432", "c103b6857", &["tools"]);
        assert!(names.is_empty(), "impl touched tools/: {names:?}");
    }

    /// The guest-side bind chain as COM1 ordered subsequences:
    /// probe begin -> pci 00:04.0 vendor/device driver=virtio-pci
    /// -> virtio virtio2 id=0x0004 status=0x0000000f
    /// driver=virtio_rng -> hwrng avail/cur=virtio_rng.0 -> dd
    /// read -> probe end.
    /// Then `w21 conprobe done` lands after `rngprobe end`.
    #[test]
    fn guest_bind_chain_ordered_subsequences() {
        let log = read_anchor(CARRIER_LOG);
        let com1 = com1_stream(&log);
        // `virtio virtio2 id=0x0004 status=0x0000000f driver=virtio_rng`
        // is one probe print -- id/status/driver in that order.
        let needles = [
            "veridian-ldd guest: w19 rngprobe begin",
            "[rngprobe] pci 00:04.0 vendor=0x1af4 device=0x1044 driver=virtio-pci",
            "id=0x0004",
            "status=0x0000000f",
            "driver=virtio_rng",
            "avail=virtio_rng.0",
            "cur=virtio_rng.0",
            "dd rc=64 bytes=64 hex=",
            "veridian-ldd guest: w19 rngprobe end",
        ];
        let mut prev = 0usize;
        for n in needles {
            prev = subseq_after(&com1, n, prev)
                .unwrap_or_else(|| panic!("com1 stream missing ordered subseq {n}"));
        }
        assert!(
            at(&log, "w21 conprobe done") > at(&log, "w19 rngprobe end"),
            "conprobe ran before the rng probe finished"
        );
    }

    /// Negotiation + run-end censuses verbatim: the four
    /// status-register writes in order and the last `w17 rng
    /// done` / `w13 done` / `w14 rng done` census lines carrying
    /// the claimed field values byte-for-byte.
    #[test]
    fn negotiation_and_census_verbatim() {
        let log = read_anchor(CARRIER_LOG);
        let mut prev = 0usize;
        for n in [
            "w17 rng io wr off=20 n=1 v=0x0",
            "w17 rng io wr off=20 n=1 v=0x1",
            "w17 rng io wr off=20 n=1 v=0x3",
            "w17 rng io wr off=20 n=1 v=0xb",
        ] {
            let p = at(&log, n);
            assert!(p >= prev, "negotiation stage {n} out of order");
            prev = p;
        }
        let w17 = last_census(&log, "w17 rng done:");
        for (f, want) in [
            ("dok", 1u64),
            ("fok", 2),
            ("qpgm", 19),
            ("qen", 1),
            ("vecw", 4),
            ("isr", 0),
            ("dcfg", 0),
            ("bell", 1),
            ("st", 13),
            ("dfeat", 12),
        ] {
            assert_eq!(
                census_field_u64(w17, f),
                Some(want),
                "w17 rng done {f} drifted"
            );
        }
        let w13 = last_census(&log, "w13 done: rng_present=");
        for (f, want) in [
            ("rng_present", 1u64),
            ("rng_fills", 4),
            ("rng_bytes", 256),
            ("rng_needs_reset", 0),
            ("rng_notify", 1),
            ("req", 4),
        ] {
            assert_eq!(census_field_u64(w13, f), Some(want), "w13 done {f} drifted");
        }
        let w14 = last_census(&log, "w14 rng done:");
        for (f, want) in [
            ("en", 1u64),
            ("fm", 0),
            ("vprog", 2),
            ("tblwr", 10),
            ("tblrd", 4),
            ("pba", 0),
        ] {
            assert_eq!(
                census_field_u64(w14, f),
                Some(want),
                "w14 rng done {f} drifted"
            );
        }
        assert!(w14.contains("vec=0x0,0x1,0xffff"), "rng vec field drifted");
        assert_eq!(
            census_field_u64(w14, "msi"),
            Some(4),
            "rng inject-side count drifted"
        );
        let w14done = last_census(&log, "w14 done: msi_delivered=");
        for (f, want) in [
            ("msi_delivered", 9u64),
            ("msi_seen", 35),
            ("latched", 35),
            ("nonapic", 0),
            ("remote", 0),
            ("undec", 0),
            ("illegal", 0),
            ("parked", 0),
        ] {
            assert_eq!(
                census_field_u64(w14done, f),
                Some(want),
                "w14 done {f} drifted"
            );
        }
    }

    /// Byte-exactness, re-derived independently: the xorshift64*
    /// stream from the named seed reproduces every printed `fp=`
    /// at its cumulative stream offset, all four distinct, and
    /// the guest's `dd` hex block equals chain 1's full fill --
    /// `dd rc=64 bytes=64 hex=` as a COM1 subsequence matching
    /// stream[64..128] verbatim, printed after chain 1's line.
    #[test]
    fn stream_fp_ring_and_dd_byte_exact() {
        let log = read_anchor(CARRIER_LOG);
        let chains = rng_chains(&log);
        assert_eq!(chains.len(), 4, "rng chain count drifted");
        for (bytes, descs, _, _) in &chains {
            assert_eq!(*descs, 1, "multi-desc chain");
            assert_eq!(*bytes, 64, "chain byte count drifted");
        }
        let total: usize = chains.iter().map(|c| c.0 as usize).sum();
        let stream = rng_stream(total + 64);
        let mut pos = 0usize;
        let mut fps = Vec::new();
        for (bytes, _, fp, _) in &chains {
            assert_eq!(
                &stream[pos..pos + 8],
                &fp[..],
                "chain fp != stream[{pos}..+8]"
            );
            fps.push(*fp);
            pos += *bytes as usize;
        }
        let mut uniq = fps.clone();
        uniq.sort();
        uniq.dedup();
        assert_eq!(uniq.len(), fps.len(), "chain fps not distinct");
        // Named head values, re-derived (fp prints the bytes in
        // order: `cf2e19c3d0f8df08` == stream[0..8]).
        assert_eq!(
            &stream[0..8],
            &[0xcf, 0x2e, 0x19, 0xc3, 0xd0, 0xf8, 0xdf, 0x08]
        );
        assert_eq!(
            &stream[64..72],
            &[0xc7, 0x8b, 0xa3, 0xcd, 0x9a, 0xbd, 0x35, 0x2b]
        );
        // The dd hex = chain 1's fill (stream[64..128]), printed
        // after chain 1's own line.
        let com1 = com1_stream(&log);
        let dd_off = subseq_end(&com1, "dd rc=64 bytes=64 hex=").expect("dd marker missing");
        let dd_line = com1_line_index(&log, dd_off);
        assert!(dd_line > chains[1].3, "dd precedes chain1 print");
        let blk_hex: String = stream[64..128].iter().map(|b| format!("{b:02x}")).collect();
        let pat = format!("dd rc=64 bytes=64 hex={blk_hex}");
        assert!(
            subseq_of(&com1, &pat),
            "dd block not byte-exact chain1 fill"
        );
    }

    /// The MSI-X completion, attributed correctly this time:
    /// rng's delivered data word is `data=0x24` -- four injects,
    /// each immediately followed by a `w13 rng head=` print --
    /// while `data=0x21` is the console rx queue's single
    /// delivery (next device print `w22 rx head=0`) and
    /// `data=0x25` is blk's (`w11 svc`). The per-device census
    /// agrees: con msi=29, rng msi=4, blk msi=2, net msi=0.
    #[test]
    fn msix_completion_attributed_per_device() {
        let log = read_anchor(CARRIER_LOG);
        let pairs = inject_attribution(&log);
        assert_eq!(pairs.len(), 35, "inject count drifted");
        let mut rng = 0u64;
        let mut con_rx = 0u64;
        let mut con_tx = 0u64;
        let mut blk = 0u64;
        for (data, next) in &pairs {
            match data.as_str() {
                "0x24" => {
                    // rng's delivered word: strict 1:1 adjacency,
                    // each inject immediately before its chain.
                    assert!(
                        next.contains("w13 rng head="),
                        "0x24 inject not paired to rng chain: {next}"
                    );
                    rng += 1;
                }
                "0x21" => {
                    // the console rx queue's single delivery.
                    assert!(
                        next.contains("w22 rx head="),
                        "0x21 inject not the console rxq: {next}"
                    );
                    con_rx += 1;
                }
                "0x22" => {
                    // console txq: interposed w8/w9 lines mean the
                    // pairing is count-level (con msi=29 = 1+28),
                    // not strict-adjacent.
                    con_tx += 1;
                }
                "0x25" => {
                    assert!(next.contains("w11 svc"), "0x25 inject not blk: {next}");
                    blk += 1;
                }
                other => panic!("unattributed inject data {other}"),
            }
        }
        assert_eq!(rng, 4, "rng delivered-vector count drifted");
        assert_eq!(con_rx, 1, "console rxq inject count drifted");
        assert_eq!(con_tx, 28, "console txq inject count drifted");
        assert_eq!(blk, 2, "blk inject count drifted");
        // Census decomposition is a complete partition: con
        // msi=29 (0x21 x1 + 0x22 x28), blk msi=2 (0x25 x2), rng
        // msi=4 (0x24 x4), net msi=0 -- sum = the 35 injects.
        let con_done = last_census(&log, "w14 con done:");
        assert_eq!(census_field_u64(con_done, "msi"), Some(29));
        let blk_done = last_census(&log, "w14 blk done:");
        assert_eq!(census_field_u64(blk_done, "msi"), Some(2));
        let net_done = last_census(&log, "w14 net done:");
        assert_eq!(census_field_u64(net_done, "msi"), Some(0));
        let w14 = last_census(&log, "w14 rng done:");
        assert_eq!(census_field_u64(w14, "en"), Some(1));
        assert_eq!(census_field_u64(w14, "msi"), Some(4));
        assert_eq!(census_field_u64(w14, "dec"), Some(4));
        // The vector the lane surfaces cited -- 0x21 -- is the
        // console's, not rng's (F-W24VR-REV-1).
        let only_21 = log_lines(&log, "w14 irq inject addr=0xfee00000 data=0x21");
        assert_eq!(only_21.len(), 1, "more than the console's one 0x21");
    }

    /// Regression legs in the same boot + clean teardown: blk and
    /// con negotiated DRIVER_OK and moved traffic; teardown via
    /// SYS_PROCESS_EXIT is the final line.
    #[test]
    fn regression_legs_and_teardown() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w11 virtio-blk present: pci 00:02.0 id 0x1042",
            "w22 virtio-console present: pci 00:05.0 id 0x1043",
        ] {
            assert!(log.contains(needle), "missing {needle}");
        }
        let blk = last_census(&log, "w17 blk done:");
        assert_eq!(census_field_u64(blk, "dok"), Some(1), "blk regressed");
        assert_eq!(census_field_u64(blk, "dcfg"), Some(2), "blk dcfg drifted");
        let con = last_census(&log, "w17 con done:");
        assert_eq!(census_field_u64(con, "dok"), Some(1), "con regressed");
        let condone = last_census(&log, "w22con done:");
        assert_eq!(census_field_u64(condone, "present"), Some(1));
        assert_eq!(
            census_field_u64(condone, "txb"),
            Some(35),
            "con txb drifted"
        );
        assert_eq!(
            census_field_u64(condone, "rxb"),
            Some(26),
            "con rxb drifted"
        );
        let last = log.lines().last().unwrap_or("");
        assert!(
            last.contains("teardown via SYS_PROCESS_EXIT"),
            "no clean teardown marker: {last}"
        );
    }

    /// Scope audit: the impl delta (merge's first parent ->
    /// merge) touches exactly `{init/src/loader.rs,
    /// vmm_smoke/src/linux_leg.rs}` in production space -- zero
    /// kernel/src, shared, tools, or rng-model bytes -- and this
    /// review lane authors zero production bytes of its own.
    #[test]
    fn impl_scope_and_zero_rev_production_bytes() {
        let names = diff_names(
            "d7f7f2432",
            "c103b6857",
            &["kernel/src", "shared", "init", "vmm_smoke/src", "tools"],
        );
        let mut prod = names.clone();
        prod.sort();
        assert_eq!(
            prod,
            vec![
                "init/src/loader.rs".to_string(),
                "vmm_smoke/src/linux_leg.rs".to_string()
            ],
            "impl production delta drifted: {prod:?}"
        );
        let rng_diff = diff_names("d7f7f2432", "c103b6857", &[RNG_RS]);
        assert!(rng_diff.is_empty(), "rng model touched: {rng_diff:?}");
        // This lane's own purity: zero production bytes vs the
        // merge it branched from.
        let rev = diff_names(
            "c103b6857",
            "a3da1f15dfc4050a3da06c77b9b89fc72194542b",
            &["kernel/src", "shared", "init", "vmm_smoke/src", "tools"],
        );
        assert!(
            rev.is_empty(),
            "rev lane authored production bytes: {rev:?}"
        );
    }

    /// The named constants and wiring sites exist in the merged
    /// sources: the seeded backend + fp ring in linux_leg.rs, the
    /// rng function in pcihost.rs, the CHUNK-sliced fill in
    /// rng.rs, the stage-span re-aim in loader.rs.
    #[test]
    fn source_needles_audit() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "w13 virtio-rng present: pci 00:04.0 id 0x1044",
            "rng::VirtioRng::new",
            "W13Entropy",
            "W13_RNG_SEED",
            "xorshift64",
            "queue_engine(rng::Q_REQ)",
            "fp: [[u8; 8]; 16],",
            "fp: [[0u8; 8]; 16],",
            "fn print_fp8",
            "let f0 = entropy.fills;",
            "entropy.fills > f0",
            "print(\" fp=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
        let host = read_anchor(PCIHOST_RS);
        for needle in ["DEV_VIRTIO_RNG", "PciFunc::VirtioRng"] {
            assert!(host.contains(needle), "pcihost missing {needle}");
        }
        let rng = read_anchor(RNG_RS);
        for needle in ["pub const CHUNK: usize = 512", "backend.fill"] {
            assert!(rng.contains(needle), "rng.rs missing {needle}");
        }
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "base: 3840,",
            "limit: 4096,",
            "Re-aim (w24-virtio-rng)", /* heal (w25-heal-mechanical, AMBIENT_RED L1328): limit: 4010 -> limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
    }

    /// Rev-lane bookkeeping: review doc, evidence slices, source
    /// audit, suite-diff, sidecar, TRACK-U END row, lib.rs x3
    /// admits, .gitignore negation, US-ASCII authored bytes.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w24-virtio-rng/evidence-slices.log",
            "kernel/logs/rev-w24-virtio-rng/source-audit.log",
            "kernel/logs/rev-w24-virtio-rng/suite-failed-diff.txt",
            SIDECAR,
            LANE_DOC,
            LANE_SIDECAR,
            CARRIER_LOG,
            IMPL_PIN,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w24_virtio_rng\""));
        assert!(lib.contains("| w24-virtio-rng-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w24-virtio-rng-rev |"));
        assert!(tracker.contains("| w24-virtio-rng |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w24-virtio-rng/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w24_virtio_rng;"));
        assert!(successor_admits("| w24-virtio-rng-rev |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces ---

    /// F-W24VR-REV-1 (m): every lane surface cites `data=0x21` as
    /// the rng queue's MSI-X delivery -- stale from the w19 era
    /// (rng genuinely used 0x21 when no console was presented).
    /// In this log the rng requestq's delivered data word is
    /// `0x24`: four injects, each one line before a `w13 rng
    /// head=` print; rng's own `msi=4` accounts for exactly
    /// those. The impl pin's `0x20 + vec_index` formula
    /// fabricates want {0x20,0x21} out of the TABLE-ENTRY indices
    /// and passes on the console's sole `0x21` -- it can never
    /// detect rng delivering zero interrupts. FIXED: the impl
    /// pin asserts rng's real delivered data word (0x24 in this
    /// log) and the lane doc / sidecar / TRACK-U name `0x24`.
    #[test]
    fn defect_m_w24vr_rev1_msix_data_vector_misattributed() {
        let doc = read_anchor(LANE_DOC);
        let pin = read_anchor(IMPL_PIN);
        let sc = read_anchor(LANE_SIDECAR);
        let tr = read_anchor(TRACKER);
        let row = tr
            .lines()
            .find(|l| l.starts_with("| w24-virtio-rng |"))
            .unwrap_or("");
        for (surface, text) in [
            ("lane doc", doc.as_str()),
            ("impl pin", pin.as_str()),
            ("sidecar", sc.as_str()),
            ("TRACK-U row", row),
        ] {
            assert!(
                text.contains("0x24"),
                "{surface} still names no delivered rng vector 0x24 \
                 (rng's real data word in this log)"
            );
        }
        assert!(
            !doc.contains("data=0x21"),
            "lane doc still cites the console's data=0x21 as rng's"
        );
        assert!(
            !row.contains("data=0x21"),
            "TRACK-U row still cites the console's data=0x21 as rng's"
        );
        assert!(
            !sc.contains("data=0x21"),
            "sidecar still cites the console's data=0x21 as rng's"
        );
        assert!(
            !pin.contains("0x20 + v"),
            "impl pin still fabricates want = 0x20 + table_index"
        );
    }

    /// F-W24VR-REV-2 (m): the "guest's FIRST real virtio_rng
    /// entropy read" headline is falsified by the lane's own
    /// predecessor: `kernel/logs/w19-rng-bind/
    /// carrier-release.host-smp1-m768.log` :56859 commits the
    /// byte-identical `dd rc=64 bytes=64 hex=c78ba3cd9abd352b...`
    /// userspace read (same probe binary, same seeded stream);
    /// the w19 review re-derived it as the gated rngprobe read.
    /// The doc body concedes it ("w19 proved the bind+read
    /// path") while the title, TRACK-U claim cell ("no guest
    /// data path through it had ever been proven"), and commit
    /// subject repeat the unqualified FIRST. FIXED: the
    /// surfaces name the honest novelty (first
    /// byte-exact-verified read; first on the post-w20 cmdline).
    #[test]
    fn defect_m_w24vr_rev2_first_read_claim_falsified() {
        // The falsification itself, re-derived: w19's committed
        // log carries the identical userspace read.
        let w19 = read_anchor(W19_LOG);
        let com1 = com1_stream(&w19);
        assert!(
            subseq_of(
                &com1,
                "dd rc=64 bytes=64 hex=c78ba3cd9abd352b1093f67b0f0acb6d"
            ),
            "w19 log lost its dd read evidence"
        );
        assert!(
            repo_root().join(W19_LOG_CMD).exists(),
            "w19 cmd.txt missing"
        );
        // FIXED state: the w24 doc title line and the TRACK-U
        // claim cell no longer assert the unqualified FIRST.
        let doc = read_anchor(LANE_DOC);
        let title = doc.lines().next().unwrap_or("");
        assert!(
            title.contains("w24-virtio-rng"),
            "doc title line lost the lane name"
        );
        assert!(
            !title.contains("FIRST"),
            "doc title still claims the falsified FIRST"
        );
        let tr = read_anchor(TRACKER);
        let row = tr
            .lines()
            .find(|l| l.starts_with("| w24-virtio-rng |"))
            .unwrap_or("");
        assert!(
            !row.contains("no guest data path through it had ever been proven"),
            "TRACK-U row still asserts the falsified never-proven"
        );
        assert!(
            !row.contains("FIRST real virtio_rng"),
            "TRACK-U row still claims the falsified FIRST"
        );
    }

    /// F-W24VR-REV-3 (n): "the shipped initramfs carries the
    /// w19 probe binary as-is" names the wrong artifact -- the
    /// only committed initramfs, `kernel/payloads/linux/
    /// initramfs.cpio` (w15-era stock pair, last touched by
    /// `1488cf786`), is a single glibc init + dev nodes with
    /// zero probe strings and is not what this carrier boots.
    /// The booted payload is the runtime-built
    /// `target/linux-guest/initramfs.cpio` (Buildroot recipe +
    /// post-build.sh staging /usr/bin/rng-probe); the pack
    /// scripts state verbatim "the committed
    /// kernel/payloads/linux pair is not modified". Zero
    /// userspace bytes authored and probe-as-shipped both hold;
    /// only the artifact name is wrong. FIXED: the doc names
    /// the real artifact.
    #[test]
    fn defect_n_w24vr_rev3_shipped_initramfs_artifact() {
        // Re-derived: the committed payload pair has no probe.
        let cpio_path = repo_root().join("kernel/payloads/linux/initramfs.cpio");
        assert!(cpio_path.exists(), "committed payload pair missing");
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("target/linux-guest")
                || doc.contains("tools/linux-guest payload")
                || doc.contains("payload recipe"),
            "lane doc still names only 'the shipped initramfs' -- \
             the booted artifact is target/linux-guest/initramfs.cpio \
             (the committed kernel/payloads/linux pair carries no probe)"
        );
    }
}
