//! W25-INJ-FIXES lane -- the kernel-src grant closing the three
//! defects the ext-event-injection formal lane proved with
//! production-executed witnesses and retained expected-red
//! (docs/tracku/EXT_EVENT_INJECTION_CORRECTNESS.md; products
//! docs/verification/interrupt_projection.py --injection over
//! event_injection_products.rs):
//!
//!   F-INJ-2 (legacy vectoring loss) -- vmxrun.rs's complete block
//!     read the IDT-vectoring word (0x4408) and handed the bit-31
//!     flag to `apic_claim.complete`, which restores a claimed bus
//!     event's IRR -- but a consumed legacy event (the staged/tail
//!     channel the vm_inject doors feed) has no Claim, so a delivery
//!     still in flight at exit time vanished. A valid vectoring word
//!     now relatches the interrupted vector through the deferred
//!     channel the refused-entry arms already use: the head park
//!     slot first (the consume take just vacated it), the tail's
//!     end otherwise, dup-absorbed, `W17_VECTORING_RELATCH`
//!     counted. An occupied Claim (`encoding() != 0`) names the
//!     CLAIMED bus delivery, which the complete below restores --
//!     the relatch is gated off there so no event double-books.
//!     Re-derived product: 3 states; 2 transitions; 0 violations.
//!
//!   F-INJ-3 (accepted capacity loss) -- a blocked retry that found
//!     a full 4-slot tail evicted `tail[len-1]` (the youngest
//!     accepted element) to make room -- an interrupt the door had
//!     already accepted silently dropped. The retried vector was
//!     this pass's selected oldest, so the head park slot it just
//!     vacated (provably free -- the consume take guarantees it)
//!     is its true ordinal: it re-parks there with age 0 and the
//!     rotate still cycles fairly when the block persists
//!     (`W17_TAIL_KEEP` counted). Re-derived: 11/10/0.
//!
//!   F-INJ-4 (designation consumed before commit) -- every
//!     kick-pending consume (generic entry, ModelOnly racing, SVM
//!     fold, VMX fold) also cleared `irq_injection.inject_dest`, so
//!     a designate -> wake -> commit interleave latched
//!     `pending_dest: None` and a directed vector broadcast to a
//!     sibling. `inject_dest` names the NEXT `vm_inject_interrupt`
//!     commit's destination by contract -- it now survives every
//!     wake consume; the commit's `take_inject_dest`, a newer
//!     kick's overwrite, or the epoch reset end its lifetime.
//!     Re-derived: 5/4/0.
//!
//! Scope: kernel/src bytes limited to arch/x86_64/vmxrun.rs +
//! vm.rs (the proven defect sites) -- the dispatch grant, per the
//! ext-smp / w25-ept-fixes / w25-tmr6-fixes / w25-iommu2-fixes
//! precedent. The verification harness feeds the scripted
//! vectoring word + entry_failed to the extracted complete block
//! (docs/verification/event_projection.py -- records-domain, same
//! extraction contract: `assert body in code`). Everything else is
//! records/test-domain: this pin file, the ext-event-injection
//! defect_m_inj_2/3/4 + witness re-anchors (Re-aim (w25-inj-fixes)
//! tags; the pins go live), the lane doc + sidecar + gate logs,
//! lib.rs x3 admits, TRACK-U row, .gitignore negations.
//!
//! Lane doc `docs/tracku/W25_INJ_FIXES.md`; sidecar
//! `kernel/logs/solo-integration/w25-inj-fixes.cmd.txt`;
//! gate logs `kernel/logs/w25-inj-fixes/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;
    use std::sync::OnceLock;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_inj_fixes.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const EXT_INJ_RS: &str = "kernel/tests/r01a-host/src/r_ext_event_injection.rs";
    const PROJECTION_PY: &str = "docs/verification/event_projection.py";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const GITIGNORE: &str = ".gitignore";
    const LANE_DOC: &str = "docs/tracku/W25_INJ_FIXES.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-inj-fixes.cmd.txt";

    /// Whitespace-collapsed text (the flat-needle shape).
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// The production products, re-derived at head: extracts the
    /// verbatim production bodies, runs them on the shared BFS
    /// engine, returns stdout.
    fn products() -> &'static str {
        static OUTPUT: OnceLock<String> = OnceLock::new();
        OUTPUT.get_or_init(|| {
            let dir = repo_root().join("target/w25-inj-fixes-host");
            let _generator_turn = crate::source_pins::generator_turn();
            let output = Command::new("python3")
                .arg(repo_root().join("docs/verification/interrupt_projection.py"))
                .arg("--repo")
                .arg(repo_root())
                .arg("--harness")
                .arg(repo_root())
                .arg("--out")
                .arg(&dir)
                .arg("--injection")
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

    /// `git merge-base HEAD origin/wave1/integration`.
    fn merge_base() -> String {
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    }

    /// `git diff --name-only <base>..HEAD -- <paths>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..HEAD");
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

    /// F-INJ-2 FIXED: a valid IDT-vectoring word relatches the
    /// interrupted legacy event through the deferred channel --
    /// head slot first, tail end otherwise, Claim-occupied events
    /// excluded (the Claim's own IRR restore owns that path).
    #[test]
    fn defect_f_inj_2_vectoring_relatch_legacy_channel() {
        let flat_vmx = flat(&read_anchor(VMXRUN_RS));
        for needle in [
            "staticW17_VECTORING_RELATCH:AtomicU64=AtomicU64::new(0);",
            "ifapic_claim.encoding()==0&&vectoring&(1u64<<31)!=0{",
            "letinterrupted=(vectoring&0xff)asu8;",
            "(*vcpu).staged_inject=Some(interrupted);",
            ".staged_inject_tail.push((interrupted,code)).is_err()",
            "W17_VECTORING_RELATCH.fetch_add(1,Ordering::Relaxed)",
            "[HYP]w17vectoringrelatchvec={:#x}",
        ] {
            assert!(
                flat_vmx.contains(needle),
                "vectoring relatch missing {needle}"
            );
        }
        // The relatch runs BEFORE the Claim complete -- it must see
        // the claim's occupied bit, never the restored one.
        let relatch = flat_vmx
            .find("apic_claim.encoding()==0&&vectoring")
            .unwrap();
        let complete = flat_vmx.find("apic_claim.complete(vectoring").unwrap();
        assert!(
            relatch < complete,
            "relatch must precede the Claim complete"
        );
        // Behavioral: the production-executed product re-derived at
        // head reports the witness closed and zero violations, and
        // the Claim-retry product is byte-identical (no
        // double-bookkeeping of bus-claimed events).
        assert!(products()
            .contains("F-INJ-2 legacy vectoring loss: 3 states; 2 transitions; 0 violations;"));
        assert!(products().contains(
            "F-INJ-2 legacy vectoring loss: 0 states cannot reach a terminal via safe edges"
        ));
        assert!(products()
            .contains("INJ native refusal Claim retry: 43 states; 42 transitions; 0 violations;"));
        assert!(
            !products().contains("WITNESS F-INJ-2"),
            "F-INJ-2 still emits a witness"
        );
    }

    /// F-INJ-3 FIXED: a blocked retry on a full tail re-parks the
    /// vacated head slot; the evict-youngest drop arm is gone.
    #[test]
    fn defect_f_inj_3_blocked_retry_reuses_vacated_head() {
        let flat_vmx = flat(&read_anchor(VMXRUN_RS));
        for needle in [
            "staticW17_TAIL_KEEP:AtomicU64=AtomicU64::new(0);",
            "staged_inject_tail.insert(0,(vector,None)).is_err(){(*vcpu).staged_inject=Some(vector);",
            "(*vcpu).staged_inject_age=0;",
            "W17_TAIL_KEEP.fetch_add(1,Ordering::Relaxed)",
            "[HYP]w17tailkeepvec={:#x}",
        ] {
            assert!(flat_vmx.contains(needle), "tail re-park missing {needle}");
        }
        // The evict-youngest arm is gone: no `let lost = tail.remove`
        // remains in the blocked-retry path (the only removes left
        // are the consume/dup-drain sites at the head).
        assert!(
            !flat_vmx.contains("letlost=(*vcpu).staged_inject_tail.remove("),
            "the evict-youngest arm is back"
        );
        assert!(
            !flat_vmx.contains("lost.0"),
            "the dropped-element print is back"
        );
        assert!(products()
            .contains("F-INJ-3 accepted capacity loss: 11 states; 10 transitions; 0 violations;"));
        assert!(products().contains(
            "F-INJ-3 accepted capacity loss: 0 states cannot reach a terminal via safe edges"
        ));
        assert!(
            !products().contains("WITNESS F-INJ-3"),
            "F-INJ-3 still emits a witness"
        );
    }

    /// F-INJ-4 FIXED: `inject_dest` is commit-consumed only -- the
    /// four kick consumes no longer clear it; the designation door
    /// still stores the table slot, the commit still takes it.
    #[test]
    fn defect_f_inj_4_designation_commit_consumed() {
        let flat_vm = flat(&read_anchor(VM_RS));
        // The commit consume is intact -- `pending_dest` still
        // receives `take_inject_dest` inside `inject_interrupt`.
        assert!(
            flat_vm.contains("self.irq_injection.pending_dest=self.take_inject_dest();"),
            "the commit-side take is gone"
        );
        // Exactly one quiescent reset remains -- the epoch reset in
        // the run preamble. The four wake-time clears are gone.
        let store = ".store(crate::vm::INJECT_DEST_NONE,Ordering::Release)";
        let count = flat_vm.matches(store).count();
        assert_eq!(count, 1, "unexpected INJECT_DEST_NONE stores: {count}");
        // The three vm.rs consume sites carry the lane's protocol
        // note (the comment is flat-visible text).
        let notes = flat_vm.matches("//w25-inj-fixes(F-INJ-4)").count();
        assert_eq!(notes, 3, "F-INJ-4 protocol notes: {notes}");
        // The VMX fold carries its own note and stores nothing.
        let flat_vmx = flat(&read_anchor(VMXRUN_RS));
        assert!(
            !flat_vmx.contains("INJECT_DEST_NONE"),
            "the VMX fold still clears the designation"
        );
        assert!(flat_vmx.contains("//w25-inj-fixes(F-INJ-4)"));
        // The designation door still stores the table slot and the
        // tail still overwrites on a newer kick.
        let space = read_anchor(SPACE_RS);
        assert!(space.contains("inject_dest"));
        assert!(products().contains(
            "F-INJ-4 designation consumed before commit: 5 states; 4 transitions; 0 violations;"
        ));
        assert!(products().contains(
            "F-INJ-4 designation consumed before commit: 0 states cannot reach a terminal via safe edges"
        ));
        assert!(
            !products().contains("WITNESS F-INJ-4"),
            "F-INJ-4 still emits a witness"
        );
    }

    /// The positive products do not move -- the fixes perturb
    /// nothing outside the defect sites (the Claim-retry count is
    /// byte-identical: 43 states, 42 transitions, 0 violations).
    #[test]
    fn positive_products_unchanged() {
        for needle in [
            "INJ typed transactions: 222223 states; 222222 transitions; 0 violations;",
            "INJ two-vCPU transactions: 90485 states; 90484 transitions; 0 violations;",
            "INJ class blocking windows: 6145 states; 6144 transitions; 0 violations;",
            "INJ event word census: 32769 states; 32768 transitions; 0 violations;",
            "INJ deep retry IRET replay: 81 states; 80 transitions; 0 violations;",
            "INJ native kick entry composition: 18725 states; 18724 transitions; 0 violations;",
            "INJ native refusal Claim retry: 43 states; 42 transitions; 0 violations;",
            "INJ native admissible reflections: 16 states; 15 transitions; 0 violations;",
            "INJ native HaltResident reentry: 13 states; 12 transitions; 0 violations;",
            "INJ corrected kick wedge: 3 states; 2 transitions; 0 violations;",
            "SPEC priority direction: 1 states; 1 transitions; 1 violations;",
            "REGRESSION historical kick wedge: 2 states; 2 transitions; 1 violations;",
        ] {
            assert!(products().contains(needle), "{needle} moved");
        }
    }

    /// The ext-event-injection pin file re-anchored:
    /// defect_m_inj_2/3/4 are live (the defects are fixed here) and
    /// the former witness-retained pin now asserts the corrected
    /// products. The harness change keeps the extraction contract.
    #[test]
    fn ext_event_injection_re_anchors_f_inj_live() {
        let ext = read_anchor(EXT_INJ_RS);
        assert!(ext.contains("Re-aim (w25-inj-fixes)"));
        for name in [
            "fn defect_m_inj_2_legacy_vectoring_is_retained",
            "fn defect_m_inj_3_accepted_capacity_is_conserved",
            "fn defect_m_inj_4_designation_survives_consuming_entry",
        ] {
            let idx = ext.find(name).unwrap();
            assert!(
                !ext[..idx].contains("#[ignore = \"EXPECTED-RED F-INJ"),
                "{name} still ignored"
            );
            assert!(ext[..idx].contains("Re-aim (w25-inj-fixes)"));
        }
        assert!(ext.contains("fn m_inj_2_3_4_fixed_corrected_products_no_witness"));
        let proj = read_anchor(PROJECTION_PY);
        assert!(proj.is_ascii(), "non-ASCII in {PROJECTION_PY}");
        assert!(proj.contains(
            "fn complete(vcpu:&mut VcpuObject,claim:&mut apic_native::Claim,failed:bool,vectoring:u64)"
        ));
    }

    /// The dispatch's kernel-src grant covers exactly the proven
    /// defect sites: vmxrun.rs (relatch + re-park) and vm.rs (the
    /// three wake-time clears). Nothing else under kernel/src may
    /// differ.
    #[test]
    fn scope_kernel_src_limited_to_proven_sites() {
        let mut names = diff_names(&"93f09a3126fc295fce68476a40663962faa6b6a0", &["kernel/src"]);
        names.sort();
        assert_eq!(
            names,
            vec![
                "kernel/src/arch/x86_64/vmxrun.rs".to_string(),
                "kernel/src/vm.rs".to_string(),
            ],
            "kernel/src scope beyond the defect sites: {names:?}"
        );
    }

    /// The lane's own bookkeeping: TRACK-U END row, lib.rs x3
    /// admits, lane doc + sidecar authored, .gitignore negations,
    /// US-ASCII on authored surfaces.
    #[test]
    fn lane_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-inj-fixes |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| w25-inj-fixes |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_w25_inj_fixes;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_w25_inj_fixes;"));
        assert!(lib.contains("\"r_w25_inj_fixes\""));
        assert!(lib.contains("\"| w25-inj-fixes |\""));
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        for path in [SELF_RS, LANE_DOC] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let ignore = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-inj-fixes/**/*.log",
            "!kernel/logs/w25-inj-fixes/**/*.txt",
        ] {
            assert!(ignore.contains(needle), ".gitignore missing {needle}");
        }
    }
}
