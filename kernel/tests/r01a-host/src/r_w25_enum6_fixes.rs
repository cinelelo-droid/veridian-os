//! W25-ENUM6-FIXES lane -- the vmm_smoke-src grant implementing the
//! one defect the ext-cpuid-msr formal lane proved with a
//! production-executed witness and retained expected-red
//! (docs/tracku/EXT_CPUID_MSR_POLICY.md; products
//! docs/verification/interrupt_projection.py --enum over
//! enumeration_products.rs):
//!
//!   F-ENUM-6 (read-only x2APIC VERSION mutates) --
//!     vmm_smoke/src/boot/consumer.rs's `Lapic::write` bound every
//!     unlisted register in the 0x800..=0x8FF window through the
//!     catch-all `*self.reg(msr) = value as u32`, so a WRMSR to the
//!     read-only VERSION register (0x803) overwrote the reset value
//!     and the next RDMSR echoed the guest's store (witness
//!     0xdeadbeef) instead of the architected 0x0005_0014. The
//!     production-executed witness: 3 states / 3 transitions / 1
//!     violation on the `F-ENUM-6 APIC read-only overlap` product in
//!     every compiler mode. The store is now dropped -- the policy
//!     the file already applies to a non-binding write (TMICT under
//!     deadline mode; the `_` arm's swallow) -- so the register file
//!     keeps the architected seed and every read yields it. The
//!     corrected product re-derives 4 states; 3 transitions; 0
//!     violations at head (the formerly violated edge expands to a
//!     terminal safe state, the F-CFG-8/F-IOMMU-2 witness shape).
//!
//! Scope: the dispatch's kernel-src grant resolved vmm_smoke-side --
//! the defect site is the host LAPIC emulation
//! (vmm_smoke/src/boot/consumer.rs), so the fix lands THERE and
//! kernel/src + shared + libveridian + init/src carry zero bytes
//! (disclosed per the dispatch's own instruction: "if the defect
//! site is vmm_smoke-side (host APIC emulation), fix THERE and say
//! so"). Everything else is records/test-domain: this pin file, the
//! ext-cpuid-msr defect_m_enum_6 re-anchor (Re-aim (w25-enum6-fixes)
//! tags; the pin goes live renamed f_enum_6_fixed_*), the lane doc +
//! sidecar + gate logs, lib.rs x3 admits, TRACK-U row, .gitignore
//! negations.
//!
//! Lane doc `docs/tracku/W25_ENUM6_FIXES.md`; sidecar
//! `kernel/logs/solo-integration/w25-enum6-fixes.cmd.txt`;
//! gate logs `kernel/logs/w25-enum6-fixes/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;
    use std::sync::OnceLock;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_enum6_fixes.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const EXT_ENUM_RS: &str = "kernel/tests/r01a-host/src/r_ext_cpuid_msr_policy.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const GITIGNORE: &str = ".gitignore";
    const LANE_DOC: &str = "docs/tracku/W25_ENUM6_FIXES.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-enum6-fixes.cmd.txt";

    /// Whitespace-collapsed text (the flat-needle shape).
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// `needle`'s brace-balanced body inside `text`.
    fn body(text: &str, needle: &str) -> String {
        let start = text.find(needle).unwrap();
        let brace = start + text[start..].find('{').unwrap();
        let mut depth = 0;
        for (i, c) in text[brace..].char_indices() {
            if c == '{' {
                depth += 1;
            } else if c == '}' {
                depth -= 1;
                if depth == 0 {
                    return text[start..brace + i + 1].into();
                }
            }
        }
        panic!("unclosed body for {needle}")
    }

    /// The production products, re-derived at head: extracts the
    /// verbatim production bodies (the LAPIC register model's own
    /// `Lapic::write`/`Lapic::read` arms are compiled byte-identically),
    /// runs them on the shared BFS engine, returns stdout.
    fn products() -> &'static str {
        static OUTPUT: OnceLock<String> = OnceLock::new();
        OUTPUT.get_or_init(|| {
            let dir = repo_root().join("target/w25-enum6-fixes-host");
            let _generator_turn = crate::source_pins::generator_turn();
            let output = Command::new("python3")
                .arg(repo_root().join("docs/verification/interrupt_projection.py"))
                .arg("--repo")
                .arg(repo_root())
                .arg("--harness")
                .arg(repo_root())
                .arg("--out")
                .arg(&dir)
                .arg("--enum")
                .current_dir(repo_root().join("docs/verification"))
                .env("RUSTUP_TOOLCHAIN", "nightly-2026-09-02")
                .output()
                .unwrap();
            let stdout = String::from_utf8(output.stdout).unwrap();
            assert!(
                output.status.success(),
                "production products failed: {stdout}\n{}",
                String::from_utf8_lossy(&output.stderr)
            );
            stdout
        })
    }

    /// The lane's own window is pinned literally (the
    /// head-relative class): `git merge-base HEAD
    /// origin/wave1/integration` resolves to HEAD itself once
    /// this lane is merged, which would empty every
    /// `base..HEAD` delta these guards re-derive. Base = the
    /// integration tip this lane branched off (`68dcca0bf`
    /// -- the corr-w25-mempolicy heal tip); head = this
    /// lane's tip, resolved live.
    const LANE_HEAD: &str = "HEAD";
    fn merge_base() -> String {
        "68dcca0bf674a4ae4922f28ead04a45cab51d801".to_string()
    }

    /// `git diff --name-only <base>..<LANE_HEAD> -- <paths>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend_from_slice(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// F-ENUM-6 FIXED: `Lapic::write` drops the VERSION store --
    /// the read-only register binds nothing on either window, so
    /// the reset 0x0005_0014 always reads back, while the catch-all
    /// still binds every writable sibling register in the window.
    #[test]
    fn defect_f_enum_6_version_store_dropped() {
        let consumer = read_anchor(CONSUMER_RS);
        let write = body(&consumer, "pub fn write(&mut self, msr: u32");
        let flat_write = flat(&write);
        // The read-only arm: the VERSION store binds nothing.
        assert!(
            flat_write.contains("LAPIC_VER=>{}"),
            "Lapic::write lost the read-only VERSION drop arm"
        );
        // The arm sits ahead of the window catch-all so the store no
        // longer reaches the register file.
        let ver = write.find("LAPIC_VER => {}").unwrap();
        let catch = write.find("LAPIC_MSR_FIRST..=LAPIC_MSR_LAST =>").unwrap();
        assert!(
            ver < catch,
            "the drop arm no longer precedes the window arm"
        );
        // Every other window register still binds the guest's store.
        assert!(
            flat_write.contains("LAPIC_MSR_FIRST..=LAPIC_MSR_LAST=>{*self.reg(msr)=valueasu32;}"),
            "the window catch-all no longer binds writable siblings"
        );
        // The architected seed and the register name are pinned.
        assert!(
            consumer.contains("regs[(0x803 - 0x800) as usize] = 0x0005_0014;"),
            "Lapic::new lost the architected VERSION reset value"
        );
        assert!(
            consumer.contains("pub const LAPIC_VER: u32 = 0x803;"),
            "the VERSION register constant is gone"
        );
        // The read path is the plain register file -- with the store
        // dropped it can only ever hold the architected value.
        let read = body(&consumer, "pub fn read(&mut self, msr: u32");
        assert!(
            read.contains("LAPIC_MSR_FIRST..=LAPIC_MSR_LAST => *self.reg(msr) as u64"),
            "the window read arm moved off the register file"
        );
        // Behavioral: the production-executed product re-derived at
        // head reports the corrected state and no witness.
        assert!(products()
            .contains("F-ENUM-6 APIC read-only overlap: 4 states; 3 transitions; 0 violations;"));
        assert!(products().contains(
            "F-ENUM-6 APIC read-only overlap: 0 states cannot reach a terminal via safe edges"
        ));
        assert!(
            !products().contains("WITNESS F-ENUM-6"),
            "F-ENUM-6 still emits a witness"
        );
    }

    /// The positive products and the fixed F-ENUM-1..5/7/8 defect
    /// subproducts do not move -- the drop arm perturbs nothing
    /// outside the one read-only register.
    #[test]
    fn positive_products_unchanged() {
        for needle in [
            "ENUM CPUID contract I1 I2 I4 I6: 1961 states; 1960 transitions; 0 violations;",
            "ENUM MSR live state I3 I5 I6: 1555 states; 1554 transitions; 0 violations;",
            "ENUM fallback policy I3 I4 I5 I6: 778 states; 777 transitions; 0 violations;",
            "ENUM bitmap all 16384 indexes: 169 states; 168 transitions; 0 violations;",
            "ENUM classes all 16384 indexes: 57 states; 56 transitions; 0 violations;",
            "ENUM SVM MSRPM all 24576 indexes: 169 states; 168 transitions; 0 violations;",
            "ENUM APIC_BASE masked policy: 313 states; 312 transitions; 0 violations;",
            "ENUM EFER legality classes: 293 states; 292 transitions; 0 violations;",
            "F-ENUM-1 indexed leaf7: 3 states; 2 transitions; 0 violations;",
            "F-ENUM-2 FS GS live read: 4 states; 3 transitions; 0 violations;",
            "F-ENUM-3 EFER LMA live read: 4 states; 3 transitions; 0 violations;",
            "F-ENUM-4 AP fallback symmetry: 3 states; 2 transitions; 0 violations;",
            "F-ENUM-5 absent MSR facilities: 3 states; 2 transitions; 0 violations;",
            "F-ENUM-7 topology terminator: 3 states; 2 transitions; 0 violations;",
            "F-ENUM-8 Intel reserved extended bits: 3 states; 2 transitions; 0 violations;",
            "SPEC-ENUM-1 raw symmetry: 3 states; 3 transitions; 1 violations;",
            "SPEC-ENUM-2 address widths: phys=40 virt=48",
        ] {
            assert!(products().contains(needle), "{needle} moved");
        }
    }

    /// The ext-cpuid-msr pin file re-anchored: defect_m_enum_6 is
    /// renamed f_enum_6_fixed_* and live (F-ENUM-6 fixed here).
    #[test]
    fn ext_cpuid_msr_re_anchors_f_enum_6_live() {
        let ext = read_anchor(EXT_ENUM_RS);
        assert!(ext.contains("Re-aim (w25-enum6-fixes)"));
        // The corrected-state pin replaced the expected-red pin.
        assert!(ext.contains("fn f_enum_6_fixed_read_only_x2apic_version_never_mutates"));
        assert!(
            !ext.contains("fn defect_m_enum_6"),
            "the expected-red defect pin survives the fix"
        );
        // Live: the pin's EXPECTED-RED prose is gone -- it asserts
        // the corrected state directly.
        let idx = ext
            .find("fn f_enum_6_fixed_read_only_x2apic_version_never_mutates")
            .unwrap();
        assert!(
            !ext[..idx].contains("#[ignore"),
            "the re-anchored pin is ignored"
        );
        assert!(ext[..idx].contains("EXPECTED-RED corrected-state pin\n    /// is now live"));
    }

    /// The dispatch's grant covers exactly the proven defect site:
    /// consumer.rs's LAPIC register model (the host-side x2APIC
    /// emulation). kernel/src + shared + libveridian + init/src carry
    /// zero bytes -- the defect is vmm_smoke-side, and nothing else
    /// under vmm_smoke/src may differ.
    #[test]
    fn scope_vmm_smoke_limited_to_proven_site() {
        let names = diff_names(
            &"68dcca0bf674a4ae4922f28ead04a45cab51d801",
            &["kernel/src", "shared", "libveridian", "init/src"],
        );
        assert!(
            names.is_empty(),
            "kernel-side bytes touched outside the vmm_smoke grant: {names:?}"
        );
        let mut names = diff_names(
            &"68dcca0bf674a4ae4922f28ead04a45cab51d801",
            &["vmm_smoke/src"],
        );
        names.sort();
        assert_eq!(
            names,
            vec!["vmm_smoke/src/boot/consumer.rs".to_string(),],
            "vmm_smoke scope beyond the defect site: {names:?}"
        );
    }

    /// The lane's own bookkeeping: TRACK-U END row, lib.rs x3 admits,
    /// lane doc + sidecar authored, .gitignore negations, US-ASCII on
    /// authored surfaces.
    #[test]
    fn lane_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-enum6-fixes |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| w25-enum6-fixes |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_w25_enum6_fixes;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_w25_enum6_fixes;"));
        assert!(lib.contains("\"r_w25_enum6_fixes\""));
        assert!(lib.contains("\"| w25-enum6-fixes |\""));
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        for path in [SELF_RS, LANE_DOC] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let ignore = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-enum6-fixes/**/*.log",
            "!kernel/logs/w25-enum6-fixes/**/*.txt",
        ] {
            assert!(ignore.contains(needle), ".gitignore missing {needle}");
        }
    }
}
