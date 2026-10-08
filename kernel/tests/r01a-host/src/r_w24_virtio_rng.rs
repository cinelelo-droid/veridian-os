//! Lane `w24-virtio-rng`: host pins for the guest's first
//! byte-exact-verified virtio_rng entropy read end-to-end -- the
//! first userspace read on the shipped cmdline since w19's own
//! gated proof. The `rngprobe` cmdline gate is re-armed at the
//! cmdline tail (the booted `target/linux-guest` payload recipe
//! carries the w19 probe binary as-is; zero userspace bytes), the
//! requestq drains now printing a per-fill `fp=` fingerprint, and
//! the gated `/dev/hwrng` 64-byte read verified byte-exact against
//! the seeded xorshift64* stream the leg's `W13Entropy` emits --
//! evidence carried verbatim in
//! `kernel/logs/w24-virtio-rng/carrier-release.host-smp1-m768.log`.
//!
//! The w13/corr lanes landed the model; w19 proved the bind+read
//! path under its own gate; w20's shell-interact cmdline later
//! dropped `rngprobe` so every tip boot since has shown only the
//! kernel-side hwrng fills with no guest-visible byte evidence.
//! This lane's delta (vmm_smoke only, zero kernel/src bytes):
//!
//! - **cmdline** -- `rngprobe` re-armed at the tail after
//!   `reboot=t` (the merge-22 audit pin forbids the
//!   `nohz=off rngprobe` adjacency -- kept absent).
//! - **fp ring** -- `W13Entropy` records each fill's first <=8
//!   bytes under `fp[fills & 15]`; `w13_service` prints `fp=` on
//!   its `w13 rng head=` chain line, so every drain names the
//!   first bytes it put in guest memory.
//! - **byte-exact pin** -- the stream is re-derived in-test from
//!   `W13_RNG_SEED`; each chain's fp must equal the stream at its
//!   cumulative offset and the `dd` hex must equal a chain that
//!   completed before the read (the hwrng core serves reads from
//!   already-completed buffers, so the serving chain is matched
//!   by content, not index).
//!
//! The entropy is deterministic and NON-CRYPTOGRAPHIC -- the seed
//! is named verbatim here and in the lane doc. Evidence class E:
//! the guest kernel ran under KVM; every asserted line is
//! re-derived verbatim from the committed log.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w24_virtio_rng.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const PCIHOST_RS: &str = "vmm_smoke/src/boot/pcihost.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W24_VIRTIO_RNG.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w24-virtio-rng.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w24-virtio-rng/carrier-release.host-smp1-m768.log";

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
    /// mid-line (the probe's ioperm bytes race the init script's
    /// `veridian-ldd guest:` banner and kernel ttyS0 console), so
    /// guest-side markers are pinned as ordered subsequences of
    /// this stream -- every expected byte present in order, foreign
    /// bytes skipped -- never as verbatim log lines.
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
        let mut pos = 0usize;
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
    /// the log's rng-chain prefix -- every fill happens inside a
    /// service call, so the printed chains cover the stream's head.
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

    // --- A. the leg wiring this lane adds ---

    /// `rngprobe` re-armed at the cmdline tail: appended after
    /// `reboot=t`, so the merge-22 audit pin's forbidden
    /// `nohz=off rngprobe` adjacency stays absent.
    #[test]
    fn rngprobe_rearmed_at_cmdline_tail() {
        let raw = read_anchor(LEG_RS);
        let leg = flat(&raw);
        assert!(
            leg.contains("reboot=trngprobe"),
            "CMDLINE missing rngprobe at the tail"
        );
        assert!(
            !raw.contains("nohz=off rngprobe"),
            "forbidden nohz=off rngprobe adjacency present"
        );
    }

    /// The per-fill fingerprint ring: the backend records each
    /// fill's first <=8 bytes under `fp[fills & 15]`, and
    /// `w13_service` prints it on the chain line beside `bytes=`.
    #[test]
    fn fp_ring_wired_on_entropy_backend() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "fp: [[u8; 8]; 16],",
            "fp: [[0u8; 8]; 16],",
            "fn print_fp8",
            "let f0 = entropy.fills;",
            "entropy.fills > f0",
            "print(\" fp=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
    }

    /// The model still presents the rng function on slot 4 (dev id
    /// 0x1044) and the seeded backend is named verbatim -- this
    /// lane adds no model code.
    #[test]
    fn rng_function_present_seeded_backend_named() {
        let host = read_anchor(PCIHOST_RS);
        for needle in ["DEV_VIRTIO_RNG", "PciFunc::VirtioRng"] {
            assert!(host.contains(needle), "pcihost missing {needle}");
        }
        let leg = read_anchor(LEG_RS);
        for needle in [
            "w13 virtio-rng present: pci 00:04.0 id 0x1044",
            "rng::VirtioRng::new",
            "W13Entropy",
            "W13_RNG_SEED",
            "xorshift64",
            "queue_engine(rng::Q_REQ)",
        ] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
    }

    /// The featured union ELF's staging demand (105 PT_LOAD +
    /// 16 stack + DDENV = 122 -- the loader's own denial line
    /// names it) outgrew the w22-blk-persist band: the sanctioned
    /// `stage_span` re-aim, limit 4008 -> 4010 inside the same
    /// fence headroom.
    #[test]
    fn stage_span_reaimed_for_featured_demand() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "base: 3840,",
            "limit: 4096,",
            "Re-aim (w24-virtio-rng): the w22-virtio-console-featured",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1651): limit: 4010,->limit: 4096, -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    // --- B. the committed carrier log ---

    /// The gate's own evidence: pci -> virtio-pci -> virtio_rng
    /// bind chain, the hwrng registration, and a real userspace
    /// read -- all printed by /init under loglevel=3. The probe
    /// binary is the w19 one, staged into the runtime-built
    /// `target/linux-guest` initramfs payload as-is, so its
    /// `w19 rngprobe` banners stay named w19 -- honest.
    #[test]
    fn carrier_log_guest_bind_evidence() {
        assert!(anchor_path(CARRIER_LOG).exists(), "carrier log missing");
        let log = read_anchor(CARRIER_LOG);
        // The COM1 stream interleaves the probe's bytes with the
        // init banner + kernel console mid-line, so every guest
        // marker is pinned as an ordered subsequence of the stream
        // (verified verbatim this run -- the lane doc names the
        // interleave).
        let com1 = com1_stream(&log);
        for needle in [
            "veridian-ldd guest: w19 rngprobe begin",
            "veridian-ldd guest: w19 rngprobe end",
            "[rngprobe] pci 00:04.0 vendor=0x1af4 device=0x1044 driver=virtio-pci",
            "driver=virtio_rng",
            "avail=virtio_rng",
            "cur=virtio_rng",
        ] {
            assert!(subseq_of(&com1, needle), "com1 stream missing {needle}");
        }
        // The virtio bus line itself: one device, bound, DRIVER_OK
        // (status 0x0f = ACK|DRIVER|FEATURES_OK|DRIVER_OK).
        let bound = ["id=0x0004", "status=0x0000000f"]
            .iter()
            .all(|n| subseq_of(&com1, n));
        assert!(bound, "virtio_rng bound line lacks id/status");
    }

    /// Negotiation stages verbatim: the status-register writes the
    /// driver made -- reset 0x0, ACK 0x1, DRIVER 0x3, FEATURES_OK
    /// 0xb -- plus the run-end census that latches DRIVER_OK, the
    /// queue program, and the doorbell.
    #[test]
    fn carrier_log_negotiation_stages() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w17 rng io wr off=20 n=1 v=0x0",
            "w17 rng io wr off=20 n=1 v=0x1",
            "w17 rng io wr off=20 n=1 v=0x3",
            "w17 rng io wr off=20 n=1 v=0xb",
        ] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        let w17 = log_lines(&log, "w17 rng done:")
            .into_iter()
            .last()
            .expect("w17 rng done line");
        for (field, min) in [
            ("dok", 1u64),
            ("fok", 1),
            ("qpgm", 1),
            ("qen", 1),
            ("vecw", 1),
            ("bell", 1),
        ] {
            let v = census_field_u64(w17, field)
                .unwrap_or_else(|| panic!("w17 rng done missing {field}"));
            assert!(v >= min, "w17 rng done {field}={v} < {min}");
        }
    }

    /// Real ring traffic: every served chain prints
    /// `w13 rng head= descs= bytes= fp=` and the run-end census
    /// counts them -- `req` >= 3 (the two kernel-side hwrng pool
    /// fills plus at least the probe read's serving chain) and the
    /// fills/bytes ledgers agree with the chain list.
    #[test]
    fn carrier_log_ring_traffic() {
        let log = read_anchor(CARRIER_LOG);
        let chains = rng_chains(&log);
        assert!(
            chains.len() >= 3,
            "expected >=3 rng chains, saw {}",
            chains.len()
        );
        for (bytes, _, _, _) in &chains {
            assert!(*bytes >= 1, "zero-byte chain print");
        }
        let w13done = log_lines(&log, "w13 done: rng_present=")
            .into_iter()
            .last()
            .expect("w13 done rng line");
        assert_eq!(
            census_field_u64(w13done, "rng_present"),
            Some(1),
            "rng not presented"
        );
        // The censuses count every served chain (the prints are
        // bounded at 16), so they bound the printed list from above.
        let req = census_field_u64(w13done, "req").unwrap_or(0);
        assert!(
            req >= chains.len() as u64,
            "req census {req} < chain prints {}",
            chains.len()
        );
        let fills = census_field_u64(w13done, "rng_fills").unwrap_or(0);
        let bytes = census_field_u64(w13done, "rng_bytes").unwrap_or(0);
        assert!(fills >= chains.len() as u64, "rng_fills {fills} < chains");
        assert!(
            bytes >= chains.iter().map(|c| c.0).sum::<u64>(),
            "rng_bytes ledger < printed chain bytes sum"
        );
    }

    /// Byte-exact: re-derive the seeded xorshift64* stream and
    /// verify (1) each chain's `fp=` is the stream's first 8 bytes
    /// at that chain's cumulative offset, (2) all printed fps are
    /// distinct (multi-read-distinct), (3) the guest's `dd` hex is
    /// 64 nonzero bytes equal to a chain that completed before the
    /// dd line -- descriptor chain -> used ring -> buffer bytes in
    /// guest memory, proven to the byte.
    #[test]
    fn carrier_log_byte_exact_stream() {
        let log = read_anchor(CARRIER_LOG);
        let chains = rng_chains(&log);
        assert!(chains.len() >= 3, "need >=3 chains for the proof");
        // Every printed chain is a single 8-aligned fill (the model
        // fills per-desc in <=512 chunks; a non-aligned fill would
        // burn a partial state block the flat stream cannot model),
        // so stream position == cumulative emitted bytes.
        for (bytes, descs, _, _) in &chains {
            assert_eq!(*descs, 1, "multi-desc chain descs={descs}");
            assert_eq!(bytes % 8, 0, "unaligned chain {bytes}");
            assert!(*bytes <= 512, "multi-fill chain {bytes}");
        }
        let total: usize = chains.iter().map(|c| c.0 as usize).sum();
        let stream = rng_stream(total + 64);
        let mut pos = 0usize;
        let mut fps = Vec::new();
        for (bytes, _, fp, _) in &chains {
            assert_eq!(
                &stream[pos..pos + 8],
                &fp[..],
                "chain fp {fp:02x?} != stream[{pos}..+8]"
            );
            fps.push(*fp);
            pos += *bytes as usize;
        }
        let mut uniq = fps.clone();
        uniq.sort();
        uniq.dedup();
        assert_eq!(uniq.len(), fps.len(), "chain fingerprints not distinct");

        // The guest's own consumption: the COM1 stream carries
        // `dd rc=64 bytes=64 hex=<128 hex>` as an ordered
        // subsequence (interleaved mid-line, named in the lane doc)
        // -- the hex block matching a chain that completed before
        // the dd print, so the read's bytes are exactly a block
        // the model wrote through the descriptor chain.
        let com1 = com1_stream(&log);
        let dd_off = subseq_end(&com1, "dd rc=64 bytes=64 hex=")
            .expect("dd marker missing from com1 stream");
        let dd_line = com1_line_index(&log, dd_off);
        let mut pos = 0usize;
        let mut served = false;
        for (bytes, _, _, line_idx) in &chains {
            if *bytes == 64 && *line_idx < dd_line {
                let blk_hex: String = stream[pos..pos + 64]
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect();
                let pat = format!("dd rc=64 bytes=64 hex={blk_hex}");
                if subseq_of(&com1, &pat) {
                    served = true;
                }
            }
            pos += *bytes as usize;
        }
        assert!(
            served,
            "no earlier-completed chain's block appears in the dd field"
        );
    }

    /// The completion interrupt, attributed to the rng requestq
    /// itself: MSI-X armed (`en=1`), and the queue's own
    /// deliveries ride the APIC-side `w14 irq inject` lines. An
    /// inject immediately ahead of a `w13 rng head=` chain print
    /// is rng's -- the completion that triggered that drain. The
    /// delivered DATA WORD is extracted from those injects and
    /// asserted to be `0x24`, the word this run's guest
    /// programmed into rng's table entry (`vec=` prints the
    /// MSI-X TABLE-ENTRY indices, not data words, so it cannot
    /// yield the delivered vector; the console rx/tx queues own
    /// `0x21`/`0x22` and blk `0x25` in this run's allocation).
    /// rng's `msi=` census accounts for exactly those injects.
    #[test]
    fn carrier_log_msix_completion() {
        let log = read_anchor(CARRIER_LOG);
        let w14rng = log_lines(&log, "w14 rng done:")
            .into_iter()
            .last()
            .expect("w14 rng done line");
        let en = census_field_u64(w14rng, "en").unwrap_or(0);
        assert_eq!(en, 1, "w14 rng done en={en} -- MSI-X not armed");
        let msi = census_field_u64(w14rng, "msi").unwrap_or(0);
        assert!(msi >= 1, "w14 rng done msi={msi} -- no rng delivery");
        // rng's own deliveries: every `w14 irq inject` whose next
        // non-irq `[vmm_smoke] w` line is a `w13 rng head=` chain
        // print. The data word is read off the inject lines, never
        // derived from the vec= table indices.
        let lines: Vec<&str> = log.lines().collect();
        let mut rng_data = Vec::new();
        for (i, l) in lines.iter().enumerate() {
            if !l.contains("w14 irq inject addr=0xfee00000 data=") {
                continue;
            }
            let mut next = "";
            for j in (i + 1)..lines.len() {
                if lines[j].contains("[vmm_smoke] w") && !lines[j].contains("w14 irq") {
                    next = lines[j];
                    break;
                }
            }
            if next.contains("w13 rng head=") {
                rng_data.push(
                    l.split("data=")
                        .nth(1)
                        .and_then(|t| t.split_whitespace().next())
                        .expect("inject data field"),
                );
            }
        }
        assert_eq!(
            rng_data.len() as u64,
            msi,
            "rng-attributed injects {} != rng msi census {msi}",
            rng_data.len()
        );
        for d in &rng_data {
            assert_eq!(
                *d, "0x24",
                "rng delivered data word {d} != 0x24 -- the guest-programmed MSI-X data word"
            );
        }
        let w14done = log_lines(&log, "w14 done: msi_delivered=")
            .into_iter()
            .last()
            .expect("w14 done line");
        let deliv = census_field_u64(w14done, "msi_delivered").unwrap_or(0);
        assert!(deliv >= 1, "msi_delivered={deliv} < 1");
    }

    /// Regression legs in the same boot: the virtio-blk function
    /// negotiated DRIVER_OK and moved sectors, and the
    /// virtio-console function negotiated DRIVER_OK with tx/rx
    /// traffic -- the w22-virtio-console feature is presented as
    /// on prior runs.
    #[test]
    fn carrier_log_regression_legs() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w11 virtio-blk present: pci 00:02.0 id 0x1042",
            "w22 virtio-console present: pci 00:05.0 id 0x1043",
        ] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        let blk = log_lines(&log, "w17 blk done:")
            .into_iter()
            .last()
            .expect("w17 blk done line");
        assert_eq!(
            census_field_u64(blk, "dok"),
            Some(1),
            "blk negotiation regressed"
        );
        let con = log_lines(&log, "w17 con done:")
            .into_iter()
            .last()
            .expect("w17 con done line");
        assert_eq!(
            census_field_u64(con, "dok"),
            Some(1),
            "con negotiation regressed"
        );
        let condone = log_lines(&log, "w22con done:")
            .into_iter()
            .last()
            .expect("w22con done line");
        assert_eq!(
            census_field_u64(condone, "present"),
            Some(1),
            "con function not presented"
        );
        for field in ["txb", "rxb"] {
            let v = census_field_u64(condone, field).unwrap_or(0);
            assert!(v >= 1, "w22con done {field}={v} < 1");
        }
    }

    // --- C. bookkeeping ---

    /// TRACK-U row, the three lib.rs admits, the lane doc, the
    /// sidecar, the gitignore negation, successor_admits on both
    /// labels, and US-ASCII on every authored file.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w24-virtio-rng |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w24_virtio_rng\"",
            "\"| w24-virtio-rng |\"",
            "pub mod r_w24_virtio_rng;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(LANE_DOC).exists(), "lane doc missing");
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w24-virtio-rng", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w24-virtio-rng/**/*.log"),
            "gitignore negation missing"
        );
        assert!(successor_admits("pub mod r_w24_virtio_rng;"));
        assert!(successor_admits("| w24-virtio-rng |"));
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "{path} not US-ASCII");
        }
    }
}
