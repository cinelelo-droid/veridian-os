//! CORRECTIVE leg -- lane `corr-w24-virtio-rng` closing all
//! three findings of the hostile review `rev-w24-virtio-rng`
//! (verdict REVISE -- 0c/0M/2m/1n, report
//! `docs/reviews/REVIEW-W24-VIRTIO-RNG.md`). The
//! `defect_*_w24vr_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w24_virtio_rng.rs assert
//! the corrected states and flip green on this tree with zero
//! edits to the review file and zero edits to the review doc's
//! findings (append-only corrective addendum). Every closure
//! is doc/record-side: the impl lane doc, the impl sidecar,
//! the impl TRACK-U row, the impl pin file's extraction +
//! comments, and the lib.rs END-decl comment. Zero
//! kernel/src/shared/init/tools/vmm_smoke bytes.
//!
//! No corrective carrier re-run is owed: every finding is an
//! evidence-attribution or claim defect against
//! already-committed artifacts -- the committed canonical
//! carrier log stays the runtime evidence under the frozen
//! pins. Each fix's behavioral obligation is re-derived
//! host-side below (the committed logs are re-censused live,
//! not paraphrased).
//!
//! Closures (each re-derived live, not just grepped):
//!  F-W24VR-REV-1 (m) -- every lane surface cited `data=0x21`
//!      as the rng queue's MSI-X delivery; in the committed
//!      log that word is the virtio-console rx queue's single
//!      delivery (:41763 -> `w22 rx head=0`), a stale w19-era
//!      citation (rng really was 0x21 in that console-less
//!      run). rng's delivered data word is `0x24` -- four
//!      injects, each one line before a `w13 rng head=` chain
//!      print, rng `msi=4` accounting for exactly those -- and
//!      the impl pin's `0x20 + vec_index` formula fabricated a
//!      want-set {0x20,0x21} that passed on the console's
//!      delivery while never observing rng's. The lane doc,
//!      sidecar, TRACK-U row, and the pin's extraction +
//!      comments now name `0x24`; the pin extracts rng's own
//!      deliveries by `w13 rng head=` adjacency and asserts
//!      each data word == 0x24 with count == `msi` census.
//!  F-W24VR-REV-2 (m) -- the "guest's FIRST real virtio_rng
//!      entropy read" headline was falsified by the lane's own
//!      predecessor: w19-rng-bind's committed carrier logs the
//!      byte-identical `dd rc=64 bytes=64
//!      hex=c78ba3cd9abd352b...` userspace read. The doc title,
//!      TRACK-U claim cell, impl pin header, and lib.rs
//!      END-decl comment now name the honest novelty: the
//!      first byte-exact-verified read and the first userspace
//!      read on the shipped cmdline since w19's own gated
//!      proof. (The merged impl commit subject and its
//!      verbatim quotes are immutable history.)
//!  F-W24VR-REV-3 (n) -- "the shipped initramfs" named the
//!      wrong artifact: the only committed initramfs
//!      (`kernel/payloads/linux/initramfs.cpio`, w15-era stock)
//!      contains zero probe strings; the booted payload is the
//!      runtime-built `target/linux-guest/initramfs.cpio`
//!      (tools/linux-guest Buildroot recipe; `post-build.sh`
//!      stages `/usr/bin/rng-probe`). Every surface now names
//!      the real artifact.
//!
//! Corr doc `docs/tracku/CORR_W24_VIRTIO_RNG.md`; sidecar
//! `kernel/logs/solo-integration/corr-w24-virtio-rng.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w24_virtio_rng.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w24_virtio_rng.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-VIRTIO-RNG.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W24_VIRTIO_RNG.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w24-virtio-rng.cmd.txt";
    const IMPL_DOC: &str = "docs/tracku/W24_VIRTIO_RNG.md";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w24-virtio-rng.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w24_virtio_rng.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const MARK: &str = "corr-w24-virtio-rng";

    const CARRIER_LOG: &str = "kernel/logs/w24-virtio-rng/carrier-release.host-smp1-m768.log";
    const W19_LOG: &str = "kernel/logs/w19-rng-bind/carrier-release.host-smp1-m768.log";
    const W19_LOG_CMD: &str = "kernel/logs/w19-rng-bind/carrier-release.host-smp1-m768.cmd.txt";
    const PAYLOAD_CPIO: &str = "kernel/payloads/linux/initramfs.cpio";
    const POST_BUILD: &str = "tools/linux-guest/post-build.sh";

    /// Pull `key=value` fields out of one census line and parse
    /// the value for `want` as u64 -- first number of a list
    /// field.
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

    /// The last line carrying `marker`, for run-end censuses.
    fn last_census<'a>(log: &'a str, marker: &str) -> &'a str {
        log.lines()
            .filter(|l| l.contains(marker))
            .last()
            .unwrap_or("")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// The guest's COM1 byte stream: every `[guest] ` relay
    /// line's payload concatenated. The shared UART interleaves
    /// writers mid-line, so guest-side markers are matched as
    /// ordered subsequences of this stream.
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

    /// `(data_word, next_device_line)` for every `w14 irq
    /// inject addr=0xfee00000 data=0xNN` -- the per-device
    /// attribution: which device print follows each inject.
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

    // === F-W24VR-REV-1: rng's delivered data word is `0x24`,
    //     attributed by `w13 rng head=` adjacency ===

    /// The correction re-derived behaviorally: extract the rng
    /// requestq's OWN deliveries from the committed log (every
    /// `w14 irq inject` whose next device print is a `w13 rng
    /// head=` chain print), assert each carries `data=0x24`,
    /// assert the count equals the rng `msi=` census, and
    /// confirm the per-device partition the surfaces now state
    /// (0x21 -> console rx, 0x22 -> console tx, 0x25 -> blk).
    /// Then assert every corrected surface names `0x24` and no
    /// surface still cites the console's word as rng's.
    #[test]
    fn corr_rev1_msix_vector_attributed() {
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
                    assert!(
                        next.contains("w13 rng head="),
                        "0x24 inject not paired to an rng chain: {next}"
                    );
                    rng += 1;
                }
                "0x21" => {
                    assert!(
                        next.contains("w22 rx head="),
                        "0x21 inject not the console rxq: {next}"
                    );
                    con_rx += 1;
                }
                "0x22" => con_tx += 1,
                "0x25" => {
                    assert!(next.contains("w11 svc"), "0x25 inject not blk: {next}");
                    blk += 1;
                }
                other => panic!("unattributed inject data {other}"),
            }
        }
        assert_eq!(rng, 4, "rng delivered-word count drifted");
        assert_eq!(con_rx, 1, "console rxq inject count drifted");
        assert_eq!(con_tx, 28, "console txq inject count drifted");
        assert_eq!(blk, 2, "blk inject count drifted");
        // The per-device census partition: rng msi=4 == the four
        // 0x24 injects; con msi=29 == 1+28; blk msi=2; net msi=0.
        let w14 = last_census(&log, "w14 rng done:");
        assert_eq!(census_field_u64(w14, "msi"), Some(rng));
        assert_eq!(census_field_u64(w14, "en"), Some(1));
        let con_done = last_census(&log, "w14 con done:");
        assert_eq!(census_field_u64(con_done, "msi"), Some(con_rx + con_tx));
        let blk_done = last_census(&log, "w14 blk done:");
        assert_eq!(census_field_u64(blk_done, "msi"), Some(blk));
        // Every corrected surface names the rng requestq's real
        // delivered word 0x24, and none still cites the
        // console's word as rng's (the "data=" prefix is what
        // carried the misattribution -- bare `0x21` may be
        // named as the console's own delivery).
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w24-virtio-rng");
        for (surface, text) in [
            ("lane doc", read_anchor(IMPL_DOC)),
            ("impl pin", read_anchor(IMPL_PIN)),
            ("impl sidecar", read_anchor(IMPL_SIDECAR)),
        ] {
            assert!(
                text.contains("0x24"),
                "{surface} names no delivered rng vector 0x24"
            );
            assert!(
                !text.contains("data=0x21"),
                "{surface} still cites the console's word as rng's"
            );
        }
        assert!(row.contains("0x24"), "TRACK-U row names no 0x24");
        assert!(
            !row.contains("data=0x21"),
            "TRACK-U row still cites the console's word as rng's"
        );
        // The impl pin's fabricated want-set is gone: it can no
        // longer derive a delivered word from the vec= TABLE
        // indices -- the deliveries are extracted by rng-chain
        // adjacency instead.
        let pin = read_anchor(IMPL_PIN);
        assert!(
            !pin.contains("0x20 + v"),
            "impl pin still fabricates want = base + table index"
        );
        assert!(
            pin.contains("w13 rng head=") && pin.contains("0x24"),
            "impl pin does not attribute rng's own deliveries"
        );
    }

    // === F-W24VR-REV-2: the unqualified FIRST is retitled ===

    /// The falsification re-derived (w19's committed log still
    /// carries the byte-identical userspace `dd` read), then
    /// every claim surface checked for the honest novelty --
    /// the first byte-exact-verified read and the first
    /// userspace read on the shipped cmdline since w19's own
    /// gated proof -- with the unqualified FIRST headline and
    /// the never-proven phrasing gone.
    #[test]
    fn corr_rev2_first_claim_retitled() {
        // w19's predecessor read, re-matched live.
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
        // The honest novelty, named on every live surface. The
        // merged impl commit subject stays immutable history.
        let doc = read_anchor(IMPL_DOC);
        let title = doc.lines().next().unwrap_or("");
        assert!(
            title.contains("w24-virtio-rng"),
            "doc title line lost the lane name"
        );
        assert!(
            !title.contains("FIRST"),
            "doc title still claims the falsified FIRST"
        );
        assert!(
            title.contains("byte-exact-verified"),
            "doc title does not name the honest novelty"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w24-virtio-rng");
        assert!(
            !row.contains("no guest data path through it had ever been proven"),
            "TRACK-U row still asserts the falsified never-proven"
        );
        assert!(
            !row.contains("FIRST real virtio_rng"),
            "TRACK-U row still claims the falsified FIRST"
        );
        assert!(
            row.contains("byte-exact-verified"),
            "TRACK-U row does not name the honest novelty"
        );
        // The impl pin header + lib.rs END-decl comment name it
        // too -- the surfaces the review enumerates.
        let pin = read_anchor(IMPL_PIN);
        let pin_head: String = pin.lines().take(12).collect();
        assert!(
            !pin_head.contains("FIRST"),
            "impl pin header still claims the falsified FIRST"
        );
        assert!(
            pin_head.contains("byte-exact-verified"),
            "impl pin header does not name the honest novelty"
        );
        let lib = read_anchor(LIB);
        let decl_at = lib
            .find("// `r_w24_virtio_rng`")
            .expect("r_w24_virtio_rng END-decl comment");
        let decl_end = decl_at
            + lib[decl_at..]
                .find("pub mod r_w24_virtio_rng;")
                .expect("r_w24_virtio_rng decl");
        let decl_block = &lib[decl_at..decl_end];
        assert!(
            decl_block.contains("byte-exact-verified"),
            "lib.rs END-decl comment does not name the novelty"
        );
        assert!(
            !decl_block.contains("FIRST"),
            "lib.rs END-decl comment still claims the FIRST"
        );
    }

    // === F-W24VR-REV-3: the booted artifact is named ===

    /// The wrong-artifact premise re-derived: the committed
    /// `kernel/payloads/linux/initramfs.cpio` is scanned for
    /// probe evidence and carries none (w15-era stock pair),
    /// while the tools/linux-guest recipe (`post-build.sh`)
    /// stages `/usr/bin/rng-probe` from `src/rng-probe.c` --
    /// the real booted payload. Then the corrected surfaces are
    /// asserted to name `target/linux-guest`.
    #[test]
    fn corr_rev3_initramfs_artifact_named() {
        // The committed pair carries zero probe strings --
        // re-scanned byte-wise, not quoted from the review.
        let cpio_path = repo_root().join(PAYLOAD_CPIO);
        assert!(cpio_path.exists(), "committed payload pair missing");
        let bytes = std::fs::read(&cpio_path).expect("cpio readable");
        for needle in [
            b"rngprobe".as_slice(),
            b"rng-probe".as_slice(),
            b"hwrng".as_slice(),
            b"dd rc=".as_slice(),
        ] {
            assert!(
                !bytes.windows(needle.len()).any(|w| w == needle),
                "committed cpio carries probe evidence {:?}",
                String::from_utf8_lossy(needle)
            );
        }
        // The real artifact's recipe, re-read: post-build.sh
        // stages /usr/bin/rng-probe from src/rng-probe.c.
        let pb = read_anchor(POST_BUILD);
        for needle in ["usr/bin/rng-probe", "src/rng-probe.c"] {
            assert!(
                pb.contains(needle),
                "post-build.sh missing {needle} -- the booted payload's staging recipe"
            );
        }
        // Every corrected surface names the runtime-built
        // artifact.
        let doc = read_anchor(IMPL_DOC);
        assert!(
            doc.contains("target/linux-guest"),
            "lane doc does not name the booted target/linux-guest artifact"
        );
        let pin = read_anchor(IMPL_PIN);
        assert!(
            pin.contains("target/linux-guest"),
            "impl pin does not name the booted artifact"
        );
        let sc = read_anchor(IMPL_SIDECAR);
        assert!(
            sc.contains("target/linux-guest"),
            "impl sidecar does not name the booted artifact"
        );
        let lib = read_anchor(LIB);
        let decl_at = lib
            .find("// `r_w24_virtio_rng`")
            .expect("r_w24_virtio_rng END-decl comment");
        let decl_end = decl_at
            + lib[decl_at..]
                .find("pub mod r_w24_virtio_rng;")
                .expect("r_w24_virtio_rng decl");
        let decl_block = &lib[decl_at..decl_end];
        assert!(
            decl_block.contains("target/linux-guest"),
            "lib.rs END-decl comment does not name the artifact"
        );
    }

    // === defect pins + addendum ===

    /// Every `defect_*_w24vr_rev*` pin is present verbatim in
    /// the frozen review file, all three finding ids are named
    /// in the review doc, and the corrective addendum closes
    /// exactly the three findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w24vr_rev1_msix_data_vector_misattributed",
            "defect_m_w24vr_rev2_first_read_claim_falsified",
            "defect_n_w24vr_rev3_shipped_initramfs_artifact",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        for n in 1..=3 {
            assert!(
                doc.contains(&format!("F-W24VR-REV-{n}")),
                "finding F-W24VR-REV-{n} absent from review doc"
            );
        }
        let addendum = doc
            .split("## Corrective addendum")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            3,
            "addendum must close exactly the three findings"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar all present; US-ASCII on this file, the
    /// corr doc, the review doc, and the corrected impl
    /// surfaces. No .gitignore negation this lane -- no log
    /// files are authored.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w24-virtio-rng |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w24-virtio-rng |"));
        assert!(
            tracker_row(&ledger, "w24-virtio-rng").is_ascii(),
            "the corrected impl ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w24_virtio_rng;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w24_virtio_rng;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w24_virtio_rng\""), "MODS admit");
        assert!(lib.contains("\"| corr-w24-virtio-rng |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for n in 1..=3 {
            assert!(
                corr.contains(&format!("F-W24VR-REV-{n}")),
                "corr doc missing F-W24VR-REV-{n}"
            );
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            IMPL_DOC,
            IMPL_SIDECAR,
            IMPL_PIN,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}
