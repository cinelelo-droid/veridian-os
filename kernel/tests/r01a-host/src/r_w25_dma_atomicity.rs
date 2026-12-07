//! W25-DMA-ATOMICITY lane -- the kernel-src grant implementing the
//! three defects the audit-dma-1 review confirmed line-by-line at the
//! dispatch tip (the shared class: a failed hardware leg must never
//! leave the translation and the bookkeeping disagree -- a live leaf
//! with no ledger record, or a dead leaf with a live one, or a
//! wedged release path that strands positive retention forever):
//!
//!   F-DMA-1 (map leg non-transactional) -- `map_iova`
//!     (kernel/src/iommu/mod.rs, `iommu-program` arm) programmed the
//!     SLPT then propagated `flush_domain`'s error BEFORE the record
//!     push: a flush failure left a live translation with no record
//!     while the caller unwound its frame retention. Both backends had
//!     the shape. The leg is now transactional: `map_domain_range`
//!     then `flush_domain` commit as one step via `and_then`; a
//!     failure tears the whole install down through the shared
//!     `unwind_installed_range` helper (leaf clear + invalidate on the
//!     same backend, every residue serial-logged). A clean unwind
//!     propagates the original error verbatim; a dirty unwind retains
//!     the in-memory record (the slot was pre-reserved) so the ledger
//!     still names the range and the drain path can retire it, and
//!     returns typed `IommuError::TranslationResidue`. The record-push
//!     failure arm lands the same quarantine class when its own unwind
//!     leaves residue. On the caller side `dma_map_and_record`
//!     (kernel/src/syscall/mod.rs) keeps the frame retention exactly
//!     when the error is `TranslationResidue` (a later DMA_UNMAP finds
//!     the quarantined record and retires it by its own hpa), and the
//!     record-window failure arm gates the retention release on the
//!     drain actually succeeding -- a failed drain keeps record +
//!     retention together.
//!
//!   F-DMA-3 (second invalidation wedge) -- SYS_VIRTIO_DMA_UNMAP's
//!     epilogue ran a redundant `flush_iotlb_domain` whose error
//!     returned EARLY, before `dma_release_phys_range` and
//!     `clear_window_on_unmap` could retire the bookkeeping halves --
//!     permanent positive retention beside a translation already dead
//!     and a record already consumed. The redundant invalidate is now
//!     log-and-continue (residue serial-logged, never discarded); the
//!     release and the window clear always run.
//!
//!   F-DMA-4 (discarded hardware drain on record retire) --
//!     `dma_domain_unmap` and `drop_shared_dma_record`
//!     (kernel/src/cap/space.rs) removed the ledger record and
//!     decremented `dma_ref_count` with both hardware unmaps' results
//!     discarded under `let _ =` -- a failed drain left a possibly-live
//!     translation beside a dead record and a released retention. Both
//!     sites now drain BEFORE retiring: real drain errors propagate
//!     (`map_iommu_error`) in the fallible door, or keep the whole row
//!     in the drop helper (serial-logged residue; the next
//!     `dma_domain_unmap` or drop pass retries). The dry-run refusals
//!     still absorb -- `UnsupportedMapping`/`DomainNotFound` name the
//!     absence of hardware work, never a failed drain. `map_iommu_error`
//!     widened `any(test, iommu-program)` -> `any(test, iommu)` to sit
//!     under the wider caller gate.
//!
//! Scope: kernel/src bytes limited to iommu/mod.rs + syscall/mod.rs +
//! cap/space.rs (the proven defect sites -- pinned by
//! scope_kernel_src_limited_to_proven_sites). Everything else is
//! records/test-domain: this pin file, lib.rs x3 admits, TRACK-U END
//! row, the lane doc + sidecar + gate logs, .gitignore negations.
//!
//! Lane doc `docs/tracku/W25_DMA_ATOMICITY.md`; sidecar
//! `kernel/logs/solo-integration/w25-dma-atomicity.cmd.txt`; gate logs
//! `kernel/logs/w25-dma-atomicity/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;
    use std::sync::OnceLock;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_w25_dma_atomicity.rs";
    const IOMMU_MOD_RS: &str = "kernel/src/iommu/mod.rs";
    const SYSCALL_RS: &str = "kernel/src/syscall/mod.rs";
    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const GITIGNORE: &str = ".gitignore";
    const LANE_DOC: &str = "docs/tracku/W25_DMA_ATOMICITY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-dma-atomicity.cmd.txt";

    /// Whitespace-collapsed text (the flat-needle shape).
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// The body of the item starting at `marker` in `src`, bounded by
    /// the next 4-indent fn decl (the sibling shape for ordering
    /// assertions inside one function).
    fn fn_segment<'a>(src: &'a str, marker: &str) -> &'a str {
        let start = src.find(marker).expect("fn marker present");
        let tail = &src[start + marker.len()..];
        let end = [
            "\n    fn ",
            "\n    pub fn ",
            "\n    pub(crate) fn ",
            "\n    pub(super) fn ",
        ]
        .iter()
        .filter_map(|m| tail.find(m))
        .min()
        .map(|i| start + marker.len() + i)
        .unwrap_or(src.len());
        &src[start..end]
    }

    /// A match arm's body: from `marker` to the next bare `SYS_` arm
    /// label at dispatch indent (the virtio door's arm shape).
    fn arm_segment<'a>(src: &'a str, marker: &str) -> &'a str {
        let start = src.find(marker).expect("arm marker present");
        let tail = &src[start + marker.len()..];
        let end = tail
            .find("\n        SYS_")
            .map(|i| start + marker.len() + i)
            .unwrap_or(src.len());
        &src[start..end]
    }

    /// The production products, re-derived at head: extracts the
    /// verbatim production bodies, runs them on the shared BFS
    /// engine, returns stdout.
    fn products() -> &'static str {
        static OUTPUT: OnceLock<String> = OnceLock::new();
        OUTPUT.get_or_init(|| {
            let dir = repo_root().join("target/w25-dma-atomicity-host");
            let _generator_turn = crate::source_pins::generator_turn();
            let output = Command::new("python3")
                .arg(repo_root().join("docs/verification/interrupt_projection.py"))
                .arg("--repo")
                .arg(repo_root())
                .arg("--harness")
                .arg(repo_root())
                .arg("--out")
                .arg(&dir)
                .arg("--iommu")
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

    /// `git merge-base HEAD origin/wave1/integration` -- the lane's
    /// live window while it is unmerged (the head-relative class; a
    /// post-merge integrator heal re-anchors this window literally,
    /// per the r_w25_iommu2_fixes / r_corr_w25_vfs_links pattern).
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

    /// F-DMA-1 FIXED: the `iommu-program` map leg commits the table
    /// install and the publish invalidate as one step; a failure
    /// unwinds the install (leaf clear + invalidate, every residue
    /// serial-logged); a dirty unwind retains the record and returns
    /// the typed quarantine error the caller must not release
    /// retention against.
    #[test]
    fn defect_f_dma_1_map_leg_is_transactional() {
        let src = read_anchor(IOMMU_MOD_RS);
        let flat_mod = flat(&src);
        // The typed residue error exists and is the unwind-dirty
        // return both places the install can fail.
        assert!(
            flat_mod.contains("TranslationResidue,"),
            "IommuError::TranslationResidue variant absent"
        );
        assert!(
            flat_mod.contains("fnunwind_installed_range("),
            "the shared unwind helper is absent"
        );
        // The commit step: map then invalidate under one and_then.
        assert!(
            flat_mod.contains("letprogrammed=matchbackend{"),
            "the transactional install arm is absent"
        );
        assert!(
            flat_mod.contains("map_iovaquarantine:unwindresidue"),
            "the quarantine serial record is absent"
        );
        // The old non-transactional shape -- `?` propagating the
        // invalidate while the leaf stays installed -- is gone.
        for gone in [
            "map_domain_range(self,root,iova,hpa,len,perms,aw)?;",
            "map_domain_range(self,root,iova,hpa,len,perms)?;",
        ] {
            assert!(
                !flat_mod.contains(gone),
                "the non-transactional map leg is back: {gone}"
            );
        }
        // Ordering inside the `iommu-program` map leg (the dry-run
        // arm shares the name -- anchor on its cfg'd decl): the
        // unwind runs before any record push in the programmed-
        // failure arm.
        let seg = fn_segment(
            &src,
            "#[cfg(feature = \"iommu-program\")]\n    pub fn map_iova(",
        );
        let p_fail = seg.find("if let Err(err) = programmed").unwrap();
        let p_unwind = seg.find("self.unwind_installed_range(backend, root, domain, iova, len)");
        let p_ret = seg.find("return Err(IommuError::TranslationResidue)");
        let p_recorded = seg.find("let recorded = {");
        assert!(p_unwind.is_some() && p_unwind.unwrap() > p_fail);
        assert!(p_ret.is_some() && p_ret.unwrap() > p_unwind.unwrap());
        assert!(p_recorded.is_some() && p_recorded.unwrap() > p_ret.unwrap());
    }

    /// F-DMA-1 caller side: `dma_map_and_record` keeps the frame
    /// retention exactly on `TranslationResidue` (the quarantined
    /// record names the range for the later drain), and the
    /// record-window failure arm releases only after a successful
    /// drain -- a failed drain keeps record + retention.
    #[test]
    fn defect_f_dma_1_caller_retention_gates_on_residue() {
        let flat_sys = flat(&read_anchor(SYSCALL_RS));
        assert!(
            flat_sys.contains("matches!(err,crate::iommu::IommuError::TranslationResidue)"),
            "dma_map_and_record lost the residue discrimination"
        );
        assert!(
            flat_sys.contains("else{space.dma_release_phys_range(hpa,len);}"),
            "the release arm must stay the non-residue path"
        );
        assert!(
            flat_sys.contains("record+retentionkept"),
            "the window-record unwind quarantine record is absent"
        );
        // The record-window unwind's drain result gates the release
        // -- the discarded-result arm is gone.
        assert!(
            flat_sys.contains(
                "matchcrate::iommu::unmap_domain_iova(domain,crate::iommu::Iova(vaddr),len){"
            ),
            "the window unwind no longer gates on the drain result"
        );
        assert!(
            !flat_sys.contains(
                "let_=crate::iommu::unmap_domain_iova(domain,crate::iommu::Iova(vaddr),len);"
            ),
            "the discarded drain result is back"
        );
    }

    /// F-DMA-3 FIXED: SYS_VIRTIO_DMA_UNMAP's redundant invalidate is
    /// log-and-continue -- `dma_release_phys_range` and
    /// `clear_window_on_unmap` run unconditionally after it.
    #[test]
    fn defect_f_dma_3_redundant_flush_cannot_wedge() {
        let src = read_anchor(SYSCALL_RS);
        let flat_sys = flat(&src);
        assert!(
            flat_sys.contains("ifletErr(err)=crate::iommu::flush_iotlb_domain(domain){"),
            "the redundant invalidate no longer binds its error"
        );
        assert!(
            flat_sys.contains("redundantinvalidateresidue:"),
            "the residue serial record is absent"
        );
        // The wedge shape -- the early return that stranded the
        // bookkeeping halves -- is gone.
        assert!(
            !flat_sys
                .contains("ifcrate::iommu::flush_iotlb_domain(domain).is_err(){returnu64::MAX;}"),
            "the wedging early return is back"
        );
        // Ordering inside the unmap arm: invalidate precedes the
        // release and the window clear, both still present.
        let seg = arm_segment(&src, "SYS_VIRTIO_DMA_UNMAP =>");
        let p_flush = seg.find("flush_iotlb_domain(domain)").unwrap();
        let p_release = seg
            .find("space.dma_release_phys_range(m.hpa.0, m.len)")
            .unwrap();
        let p_clear = seg.find("clear_window_on_unmap(iova, len)").unwrap();
        assert!(
            p_release > p_flush,
            "release must follow the redundant invalidate"
        );
        assert!(p_clear > p_release, "window clear must follow the release");
    }

    /// F-DMA-4 FIXED: `dma_domain_unmap` and `drop_shared_dma_record`
    /// drain the hardware twins BEFORE the record/`dma_ref_count`
    /// retire; real drain failures propagate (the door) or keep the
    /// whole row (the drop helper); the dry-run refusals absorb.
    #[test]
    fn defect_f_dma_4_drain_before_record_retire() {
        let src = read_anchor(SPACE_RS);
        let flat_space = flat(&src);
        // The absorb list and the propagation fold.
        assert!(
            flat_space.contains(
                "Err(crate::iommu::IommuError::UnsupportedMapping)|Err(crate::iommu::IommuError::DomainNotFound)=>{}"
            ),
            "the dry-run absorb list is absent"
        );
        assert!(
            flat_space.contains("returnErr(map_iommu_error(err))"),
            "the drain-failure propagation is absent"
        );
        assert!(
            flat_space.contains("#[cfg(any(test,feature=\"iommu\"))]fnmap_iommu_error("),
            "map_iommu_error lost the widened gate"
        );
        // dma_domain_unmap: drain calls precede the record remove and
        // the ref decrement; no discarded result inside the fn.
        let door = fn_segment(&src, "pub(crate) fn dma_domain_unmap(");
        let p_iova = door.find("crate::iommu::unmap_domain_iova(").unwrap();
        let p_fl = door.find("crate::iommu::unmap_domain_fl(").unwrap();
        // Re-aim (fix-w25-pmm-cdt, F-PC-4): the decrement is now
        // `Self::dma_ref_dec` and lands BEFORE the record remove --
        // the frame pin releases, then the row retires.
        let p_rm = door.find("domain.mappings.remove(idx)").unwrap();
        let p_ref = door.find("Self::dma_ref_dec(").unwrap();
        assert!(
            p_fl > p_iova && p_ref > p_fl && p_rm > p_ref,
            "dma_domain_unmap ordering broke: iova {p_iova} fl {p_fl} ref {p_ref} rm {p_rm}"
        );
        assert!(
            !door.contains("let _ = crate::iommu::unmap_domain"),
            "a discarded drain result survives in dma_domain_unmap"
        );
        // drop_shared_dma_record: the position lookup precedes the
        // drains, the drains precede the remove + ref decrement, and
        // a residue keeps the whole row.
        let drop = fn_segment(&src, "fn drop_shared_dma_record(");
        let p_pos = drop.find(".position(|m| *m == dma.mapping)").unwrap();
        let p_drained = drop.find("let mut drained = true").unwrap();
        let p_res = drop.find("shared dma drop residue:").unwrap();
        let p_keep = drop.find("if !drained {").unwrap();
        // Re-aim (fix-w25-pmm-cdt, F-PC-4): dec-then-remove -- the
        // frame pin releases before the ledger row retires.
        let p_rm2 = drop.find("domain.mappings.remove(idx)").unwrap();
        let p_ref2 = drop.find("Self::dma_ref_dec(").unwrap();
        assert!(p_drained > p_pos && p_res > p_drained && p_keep > p_res && p_ref2 > p_keep && p_rm2 > p_ref2,
            "drop_shared_dma_record ordering broke: pos {p_pos} drained {p_drained} res {p_res} keep {p_keep} ref {p_ref2} rm {p_rm2}");
        assert!(
            !drop.contains("let _ = crate::iommu::unmap_domain"),
            "a discarded drain result survives in drop_shared_dma_record"
        );
    }

    /// The positive products do not move -- the atomicity rework
    /// perturbs nothing the extracted production bodies cover
    /// (interrupt/DMA leaf encodings, lifecycle, invalidation policy).
    #[test]
    fn positive_iommu_products_unchanged() {
        for needle in [
            "IOMMU RID domain lifecycle: 112348 states; 112347 transitions; 0 violations;",
            "IOMMU cache scope publication: 112348 states; 112347 transitions; 0 violations;",
            "IOMMU hierarchical R/W: 37489 states; 37488 transitions; 0 violations;",
            "IOMMU fault remap copies: 14044 states; 14043 transitions; 0 violations;",
            "IOMMU context TT refusal: 5457 states; 5456 transitions; 0 violations;",
            "IOMMU boundaries reuse overflow: 79 states; 78 transitions; 0 violations;",
            "IOMMU native invalidation policy: 49 states; 48 transitions; 0 violations;",
            "F-IOMMU-2 native write-only widening: 3 states; 2 transitions; 0 violations;",
            "SPEC I1 bypass premise: 1 states; 1 transitions; 1 violations;",
            "SPEC I3 publish premise: 1 states; 1 transitions; 1 violations;",
            "SPEC I5 omitted context: 1 states; 1 transitions; 1 violations;",
        ] {
            assert!(products().contains(needle), "{needle} moved");
        }
    }

    /// The dispatch's kernel-src grant covers exactly the proven
    /// defect sites: iommu/mod.rs (map leg + unwind helper +
    /// residue variant), syscall/mod.rs (caller retention gate +
    /// redundant-invalidate wedge), cap/space.rs (both
    /// drain-then-retire sites + the widened error fold). Nothing
    /// else under kernel/src may differ.
    #[test]
    fn scope_kernel_src_limited_to_proven_sites() {
        let mut names = diff_names(&"85792890edc64520cdb6ab6f19321b4d849345cc", &["kernel/src"]);
        names.sort();
        assert_eq!(
            names,
            vec![
                "kernel/src/cap/space.rs".to_string(),
                "kernel/src/iommu/mod.rs".to_string(),
                "kernel/src/syscall/mod.rs".to_string(),
            ],
            "kernel/src scope beyond the defect sites: {names:?}"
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
            last_row.starts_with("| w25-dma-atomicity |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| w25-dma-atomicity |"));
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_w25_dma_atomicity;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_w25_dma_atomicity;"));
        assert!(lib.contains("\"r_w25_dma_atomicity\""));
        assert!(lib.contains("\"| w25-dma-atomicity |\""));
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        for path in [SELF_RS, LANE_DOC] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let ignore = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-dma-atomicity/**/*.log",
            "!kernel/logs/w25-dma-atomicity/**/*.txt",
        ] {
            assert!(ignore.contains(needle), ".gitignore missing {needle}");
        }
    }
}
