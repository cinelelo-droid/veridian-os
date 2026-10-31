//! CORRECTIVE leg -- lane `corr-w24-hvc0-input` closing the
//! three findings of the hostile review `rev-w24-hvc0-input`
//! (verdict SOUND -- 0c/0M/0m/3n, report
//! `docs/reviews/REVIEW-W24-HVC0-INPUT.md`). The
//! `defect_n_w24hci_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w24_hvc0_input.rs assert
//! the corrected states and flip green on this tree with zero
//! edits to the review file and zero edits to the review
//! doc's findings (append-only corrective addendum). All
//! three findings are doc-wording (n-class) defects on the
//! impl lane doc `docs/tracku/W24_HVC0_INPUT.md`:
//!
//!  F-W24HCI-REV-1 (n) -- the doc called the receiveq "a
//!      device-readable queue per spec"; the direction is
//!      backwards (the rxq carries device-WRITABLE buffers;
//!      device-readable is the transmitq). The parenthetical
//!      now names the rxq device-writable.
//!  F-W24HCI-REV-2 (n) -- the doc claimed the ldisc echoes
//!      "precede userspace"; the persona is userspace and its
//!      `begin` marker (:46601) precedes the first echo
//!      (:48035). The chronology now names what the echoes
//!      actually precede -- the persona's hvc0 open (:67202)
//!      and the shell; the "consumed at fill time" clause is
//!      kept.
//!  F-W24HCI-REV-3 (n) -- the doc called the :37448 census
//!      "the pre-boot census pair"; it is mid-boot (guest
//!      cmdline :17363, inside the `w4 guest halt` dump at
//!      exits=4855) -- pre-FILL, not pre-boot. The census is
//!      now named for what it precedes (the first fill).
//!
//! No corrective carrier re-run is owed: the findings are
//! doc-wording defects whose evidence is already on the
//! committed carrier (the review re-derived it there), so
//! the committed carrier stays the runtime evidence under
//! the frozen pins, and each fix's obligation is re-derived
//! host-side below -- the queue directions re-parsed off
//! `vmm_smoke/src/virtio/console.rs`, the carrier's
//! chronology + census lines re-asserted in order, and the
//! corrected doc surfaces re-read. Zero kernel/src/shared/
//! init/libveridian/tools/vmm_smoke bytes.
//!
//! Corr doc `docs/tracku/CORR_W24_HVC0_INPUT.md`; sidecar
//! `kernel/logs/solo-integration/corr-w24-hvc0-input.cmd.txt`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w24_hvc0_input.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w24_hvc0_input.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-HVC0-INPUT.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W24_HVC0_INPUT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w24-hvc0-input.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W24_HVC0_INPUT.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-hvc0-input.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const CONSOLE_RS: &str = "vmm_smoke/src/virtio/console.rs";
    const CARRIER_LOG: &str = "kernel/logs/w24-hvc0-input/carrier-release.host-smp1-m768.log";
    const MARK: &str = "corr-w24-hvc0-input";

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// `git merge-base HEAD origin/wave1/integration`.
    fn merge_base() -> String {
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs");
        assert!(out.status.success(), "merge-base failed");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// `git diff --name-only <base>..HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..HEAD");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    /// Whitespace-flattened view of a doc (line wraps are not
    /// load-bearing).
    fn flat(rel: &str) -> String {
        read_anchor(rel)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    // === F-W24HCI-REV-1: the rxq direction is named honestly ==

    /// Re-derived: the receiveq carries device-WRITABLE buffers.
    /// `console.rs` documents + enforces both directions: the
    /// receiveq (queue 0) fills guest-posted writable buffers
    /// (`service_rx`'s direction gate rejects any descriptor
    /// without `WRITE` -> `RxDescNotWritable`); the transmitq
    /// (queue 1) drains guest output -- all-readable, a `WRITE`
    /// flag there is `TxDescWritable`. The lane doc now names
    /// the rxq device-writable; "a device-readable queue" is
    /// gone doc-wide.
    #[test]
    fn corr_rev1_rxq_direction_label_fixed() {
        let con = read_anchor(CONSOLE_RS);
        // The spec direction, re-parsed off the model itself
        // (contiguous needles only -- the //! doc lines wrap).
        for needle in [
            "chains must be all-writable",
            "chains all-readable",
            "RxDescNotWritable",
            "TxDescWritable",
            "receiveq descriptor not writable",
            "transmitq descriptor writable",
            "device fills guest-posted writable buffers",
            "every data descriptor must be device-writable",
        ] {
            assert!(con.contains(needle), "console.rs lost {needle}");
        }
        // FIXED surface: the parenthetical names the rxq
        // device-writable; the backwards label is gone.
        let f = flat(LANE_DOC);
        assert!(
            !f.contains("a device-readable queue"),
            "lane doc still calls the rxq device-readable -- the \
             direction is backwards per spec (device-writable)"
        );
        assert!(
            f.contains("a device-writable queue per spec"),
            "lane doc never named the rxq device-writable"
        );
        // The sentence's own correct half still stands.
        assert!(
            f.contains("writable descriptor chains on the receiveq"),
            "lane doc lost the writable-chains clause"
        );
    }

    // === F-W24HCI-REV-2: the echo chronology names what the
    //     echoes actually precede ===

    /// Re-derived off the carrier: the persona is userspace and
    /// its first `veridian-ldd` marker lands BEFORE the first
    /// ldisc echo -- "the echoes precede userspace" was
    /// literally falsified. The echoes precede the persona's
    /// own `hvc0 open` and the `shell exec`; "input was
    /// consumed at fill time" stays true (rxpend drained
    /// pre-open). The doc's chronology now names the port open
    /// and the shell; the wrong claim is gone.
    #[test]
    fn corr_rev2_echo_chronology_fixed() {
        let log = read_anchor(CARRIER_LOG);
        // The real ordering, re-asserted off the wire:
        // persona activity < first echo < hvc0 open < shell
        // exec.
        let persona = log.find("veridian-ldd").expect("persona marker");
        let echo = log
            .find("[VMM][hvc0] w22-con-rx e2e-mark-0x022")
            .expect("first echo");
        let open = log.find("hvc0init hvc0 open").expect("hvc0 open");
        let exec = log.find("hvc0init shell exec").expect("shell exec");
        assert!(
            persona < echo,
            "persona (userspace) must precede the first echo"
        );
        assert!(
            echo < open && open < exec,
            "echoes must precede the port open and the shell"
        );
        // The load-bearing truth stays anchored: input really
        // was consumed at fill time (rxpend drained pre-open).
        assert!(
            log.contains("rxpend=60"),
            "mid-run census proving the staged state gone"
        );
        // FIXED surface: the doc names what the echoes precede;
        // the "precede userspace" claim is gone doc-wide.
        let f = flat(LANE_DOC);
        assert!(
            !f.contains("precede userspace"),
            "lane doc still claims echoes precede userspace -- the \
             persona's begin marker precedes the first echo"
        );
        assert!(
            f.contains("precede the persona's own hvc0 open and the shell"),
            "lane doc never named what the echoes precede"
        );
        assert!(
            f.contains("consumed at fill time"),
            "lane doc lost the consumed-at-fill clause"
        );
    }

    // === F-W24HCI-REV-3: the census is named for what it
    //     precedes ===

    /// Re-derived off the carrier: the :37448 `w22con done:`
    /// census is mid-boot -- the guest kernel cmdline printed
    /// at :17363 and the census sits inside the `w4 guest
    /// halt` dump at exits=4855 -- and it is pre-FILL:
    /// `rxpend=60` proves every staged byte still pending, the
    /// console still `st=1` ACKNOWLEDGE-only, `txb=0`. The doc
    /// now calls it the pre-fill census pair; "pre-boot
    /// census" is gone.
    #[test]
    fn corr_rev3_census_label_fixed() {
        let log = read_anchor(CARRIER_LOG);
        let cmdline = log
            .find("Command line: console=ttyS0")
            .expect("guest cmdline");
        let halt = log.find("w4 guest halt").expect("halt dump");
        let mid = log.find("rxpend=60").expect("mid-run census");
        let first_fill_echo = log
            .find("[VMM][hvc0] w22-con-rx e2e-mark-0x022")
            .expect("first echo");
        assert!(
            cmdline < mid,
            "census must sit mid-boot (after the guest cmdline)"
        );
        assert!(halt < mid, "census must sit inside the w4 guest halt dump");
        assert!(
            mid < first_fill_echo,
            "the census must precede the first fill/delivery"
        );
        // The census line itself proves pre-fill: all 60 staged
        // bytes pending, ACKNOWLEDGE-only status, zero emitted.
        let line = log
            .lines()
            .find(|l| l.contains("rxpend=60"))
            .expect("mid-run census line");
        assert!(line.contains("w22con done:"));
        assert!(line.contains("st=1"));
        assert!(line.contains("txb=0"));
        // FIXED surface: named for what it precedes.
        let f = flat(LANE_DOC);
        assert!(
            !f.contains("pre-boot census"),
            "lane doc still calls the mid-boot census pre-boot"
        );
        assert!(
            f.contains("pre-fill census pair"),
            "lane doc never named the census pre-fill"
        );
    }

    // === defect pins + addendum ===

    /// The three `defect_n_w24hci_rev*` pins are present
    /// verbatim in the frozen review file, the three finding
    /// ids are named in the review doc, and the corrective
    /// addendum closes exactly the three findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_n_w24hci_rev1_rxq_direction_label",
            "defect_n_w24hci_rev2_echo_timing_label",
            "defect_n_w24hci_rev3_census_label",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        for id in ["F-W24HCI-REV-1", "F-W24HCI-REV-2", "F-W24HCI-REV-3"] {
            assert!(doc.contains(id), "finding {id} absent from review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w24-hvc0-input)")
            .nth(1)
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            3,
            "addendum must close exactly the three findings"
        );
    }

    // === scope ===

    /// Record correction only: the lane's delta vs the
    /// integration base carries zero `kernel/src`/`shared`/
    /// `init`/`libveridian`/`tools`/`vmm_smoke/src` bytes, and
    /// the frozen review pin file carries zero bytes in the
    /// delta.
    #[test]
    fn corr_scope_zero_production_bytes() {
        let base = merge_base();
        assert!(!base.is_empty(), "merge-base empty");
        let names = diff_names(
            &base,
            &[
                "kernel/src",
                "shared",
                "init",
                "libveridian",
                "tools",
                "vmm_smoke/src",
            ],
        );
        assert!(
            names.is_empty(),
            "corr lane authored production bytes: {names:?}"
        );
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar all present; US-ASCII on this file, the
    /// corr doc, the review doc, the corrected lane doc/sidecar,
    /// and this lane's sidecar. No .gitignore negation this
    /// lane -- no log files are authored.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w24-hvc0-input |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w24-hvc0-input |"));
        assert!(
            tracker_row(&ledger, "w24-hvc0-input").is_ascii(),
            "the corrected impl ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w24_hvc0_input;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w24_hvc0_input;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w24_hvc0_input\""), "MODS admit");
        assert!(lib.contains("\"| corr-w24-hvc0-input |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W24HCI-REV-1", "F-W24HCI-REV-2", "F-W24HCI-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            LANE_SIDECAR,
            SIDECAR,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}
