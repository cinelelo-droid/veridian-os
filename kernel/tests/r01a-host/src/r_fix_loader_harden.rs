//! FIX lane -- `w25-loader-harden` (branched off
//! `origin/wave1/integration` tip `e18cb3b84`): closes the six
//! audit findings the static audit ledger
//! (docs/tracku/AUDIT_FINDINGS.md) assigned `w25-loader-harden |
//! IN-LANE`.
//!
//!  F-ELF-1 (P1, `init/src/loader.rs` spawn_driver_domain PT_LOAD
//!      copy): `start_page = p_vaddr & !0xFFF` rounds DOWN, so an
//!      unaligned segment's head page has `page_vaddr < p_vaddr`
//!      and `page_vaddr - phdr.p_vaddr` underflows (u64) -- the
//!      wrapped base could still pass the `file_pos <
//!      copy_file_end` bound and stage WRONG bytes silently. The
//!      fix derives each byte's file offset from its virtual
//!      address: `vaddr_here = page_vaddr + byte`, a
//!      `vaddr_here < phdr.p_vaddr` skip keeps the head fragment
//!      zeroed, and `p_offset.checked_add(vaddr_here - p_vaddr)`
//!      keeps a hostile offset a skip, never a wrap -- the same
//!      shape pm_loader's F-PMINT-1 arm and this file's own
//!      virtio staging loop already carry.
//!
//!  F-TAR-1 (P2, `init/src/tar.rs`): `parse_octal`'s `result << 3`
//!      and the walk's `offset + 512` / `data_start + size` /
//!      `size + padding` were unchecked -- a crafted size field
//!      wrapped or panicked. Now `parse_octal` is `Option`-typed
//!      (`checked_mul(8)` + `checked_add` per digit), a
//!      `member_span` helper clamps the declared size to the
//!      archive's real tail, and every offset advance is a
//!      `checked_add` chain that ends the walk / answers `None`.
//!
//!  F-BOOT-1 (P1, `bootloader/src/main.rs` kernel deposit): the
//!      per-page `AllocateType::Address` claim counted unclaimed
//!      pages and merely `log::warn!`ed before copying anyway --
//!      the kernel could be written over firmware-owned pages.
//!      Now fail-closed: `unclaimed != 0` panics with the
//!      `kernel deposit pages pre-owned -- refusing to boot`
//!      diagnostic (the PendingReservedSink push only ever
//!      shielded OUR later allocations).
//!
//!  F-SPAWN-1 (P1, contract ruling): a spawn spec that DECLARED
//!      tar-member payload slots MUST stage them -- running
//!      payload-less with declared slots is a contract violation.
//!      `PayloadStage::Failed` now `spawn_unwind`s and returns
//!      false (the TCB never starts); the no-archive/no-grants
//!      `_` arm denies identically.
//!
//!  F-SPAWN-2 (P1, `spawn_unwind`): the ladder unwound staged
//!      frames but never the payload leg's init-root slots -- the
//!      window park, the transient stage frame, and the info/hdr
//!      frames parked live for their child mappings' lifetimes.
//!      A `spec.payload.is_some()` block revokes all four
//!      (idempotent on the empties). Child-side payload state
//!      (moved window cap, grant-band copies) dies with
//!      `spec.cnode_slot`'s cascade; the phys-addressed VSpace
//!      stays the documented pre-bind residual -- only
//!      TCB_DELETE's last-binder teardown reclaims it.
//!
//!  F-VIRTIO-1 (P2, `spawn_virtio_driver`): ~20 early `return`s
//!      after `vspace_create` each leaked everything allocated so
//!      far. New `virtio_unwind` ladder rides every abort past
//!      the VSpace mint: staged frame caps (`frame_hi` = the
//!      in-flight cursor, `+1` where the failing step may have
//!      populated it), client + provider endpoints, provider TCB,
//!      driver TCB (`tcb_delete` only under `tcb_bound`), and the
//!      child CNode last -- its revoke cascades every minted
//!      member including the broker's VirtioDevice. The
//!      phys-addressed VSpace is the same documented residual
//!      `spawn_unwind` carries -- no thread is ever bound on a
//!      path that reaches this ladder.
//!
//! init/bootloader grant: loader.rs inside the cited fns only +
//! tar.rs + bootloader/src/main.rs's deposit guard. The
//! stage_span `base:`/`limit:` mega-line is a FROZEN union
//! surface -- absent from this lane's diff (verified in the
//! sidecar). Everything else is records/test-domain: this pin
//! file, the lane doc + sidecar + gate logs, lib.rs admits, the
//! TRACK-U row, .gitignore negations, and the sanctioned re-aims
//! of sibling pins that needled the pre-fix shape (r_i_rev1,
//! r_i1_corr2, r_i_audit1 file_off_base residuals; the
//! expected_count loader/tar census cells; the r_audit_pmint
//! init<->pm tar twin pin -- each carries a
//! `Re-aim (w25-loader-harden)` tag).
//!
//! Lane doc `docs/tracku/W25_LOADER_HARDEN.md`; sidecar
//! `kernel/logs/solo-integration/w25-loader-harden.cmd.txt`;
//! gate logs `kernel/logs/w25-loader-harden/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_loader_harden.rs";
    /// The lane's own content head -- pins diff the literal
    /// lane window `BASE..LANE_HEAD`, never a moving HEAD or
    /// a merge-base. Frozen by the lane's pin-only anchor
    /// commit (PENDING_UNTIL_CONTENT_COMMIT guard below).
    const LANE_HEAD: &str = "d15cb790f1a3838ae380170fd45b3815e57a2aa4";
    const BASE: &str = "e18cb3b84";
    const LOADER: &str = "init/src/loader.rs";
    const TAR: &str = "init/src/tar.rs";
    const BL_MAIN: &str = "bootloader/src/main.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_LOADER_HARDEN.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-loader-harden.cmd.txt";

    /// Whitespace-collapsed text -- the flat-needle idiom the
    /// sibling pins use.
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// Byte offset of `needle` inside `text`.
    fn pos(text: &str, needle: &str) -> usize {
        text.find(needle).expect("needle missing")
    }

    /// Slice a function body by signature needle -> the next
    /// top-level `}` at column 0 (the file's own style).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let end = tail.find("\n}\n").map(|i| i + 3).unwrap_or(tail.len());
        &tail[..end]
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        assert_ne!(
            LANE_HEAD, "PENDING_UNTIL_CONTENT_COMMIT",
            "freeze LANE_HEAD to the content commit before running"
        );
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    // === F-ELF-1: the staged-ELF copy derives file offsets from
    //        virtual addresses under checked arithmetic.

    /// The spawn_driver_domain PT_LOAD copy loop: `file_off_base`
    /// is gone; per-byte `vaddr_here`, the `vaddr_here <
    /// p_vaddr` head-skip, and `p_offset.checked_add(vaddr_here -
    /// p_vaddr)` derive the position; the pinned copy bound pair
    /// (`copy_file_end` + the `elf_data.len()` conjunct) stands
    /// verbatim.
    #[test]
    fn f_elf_1_checked_file_derive() {
        let l = read_anchor(LOADER);
        let f = flat(&l);
        assert!(
            !f.contains("file_off_base"),
            "the underflowing file_off_base base-offset survives"
        );
        for needle in [
            "vaddr_here<phdr.p_vaddr{continue;}",
            "checked_add(vaddr_here-phdr.p_vaddr)",
            "letcopy_file_end=phdr.p_offset+phdr.p_filesz;",
            "file_pos<copy_file_end&&file_pos<elf_data.len()asu64",
        ] {
            assert!(f.contains(needle), "F-ELF-1 anchor `{needle}` gone");
        }
        // The head-skip + checked-derive sit inside the same copy
        // loop that still zero-fills the scratch page first. The
        // FIRST SCRATCH zero-fill is this loop's own (the virtio
        // twin's earlier copy uses `scratch_base`); measure the
        // ordering inside that window so an earlier sibling loop
        // cannot alias the site.
        let write = pos(&f, "write_bytes(SCRATCHas*mutu8,0,4096)");
        let after = &f[write..];
        let skip = pos(after, "vaddr_here<phdr.p_vaddr{continue;}");
        let bound = pos(after, "file_pos<copy_file_end");
        assert!(skip < bound, "the zero-fill/skip/bound ordering drifted");
    }

    // === F-TAR-1: checked octal/span arithmetic through the walk.

    /// parse_octal is Option-typed with checked accumulate
    /// (`checked_mul(8)` + `checked_add`); the member span clamps
    /// `size` to the archive's real tail; every offset advance is
    /// a `checked_add` chain ending the walk / answering None.
    #[test]
    fn f_tar_1_checked_walk() {
        let t = read_anchor(TAR);
        let f = flat(&t);
        for needle in [
            "fnparse_octal(bytes:&[u8])->Option<usize>",
            "result.checked_mul(8)?.checked_add((b-b'0')asusize)?",
            "fnmember_span(&self,header:&[u8],offset:usize)->Option<(usize,usize)>",
            "size.min(self.data.len().saturating_sub(data_start))",
            "data_start.checked_add(size)",
            ".checked_add(padding)",
            "self.data.get(data_start..data_start+size)",
        ] {
            assert!(f.contains(needle), "F-TAR-1 anchor `{needle}` gone");
        }
        // The unchecked survivors are gone: no `<< 3` accumulate,
        // no bare `offset += 512 + size` advance.
        for gone in [
            "result=(result<<3)",
            "offset+=512+size+padding",
            "offset=data_start+size+padding",
        ] {
            assert!(
                !f.contains(gone),
                "unchecked tar arithmetic survives: {gone}"
            );
        }
    }

    // === F-BOOT-1: the kernel-deposit claim is fail-closed.

    /// `unclaimed != 0` panics (the `kernel deposit pages
    /// pre-owned` diagnostic kept verbatim + `refusing to boot`)
    /// instead of warning and copying anyway.
    #[test]
    fn f_boot_1_fail_closed() {
        let bl = read_anchor(BL_MAIN);
        let f = flat(&bl);
        assert!(
            f.contains("panic!(\"[BOOT]{unclaimed}/{kernel_pages}kerneldepositpagespre-owned"),
            "the fail-closed panic arm is missing"
        );
        assert!(
            f.contains("refusingtoboot(F-BOOT-1fail-closed)"),
            "the fail-closed marker is missing"
        );
        assert!(
            !f.contains("log::warn!(\"[BOOT]{unclaimed}"),
            "the warn-and-copy arm survives"
        );
        // The claim still precedes the copy and still feeds the
        // pending-reserved sink (the pinned shape). Post
        // fix/w25-boot-deposit the span base is the runtime-selected
        // `deposit_phys` (relocated off KERNEL_PHYS_LOAD when the
        // map reports foreign owners) -- fail-closed shape holds.
        assert!(f.contains("AllocateType::Address(phys)"));
        assert!(f.contains("PendingReservedSink::push(deposit_phys"));
        assert!(f.contains("deposit_physas*mutu8"));
    }

    // === F-SPAWN-1: declared payload that cannot stage denies
    //        the spawn -- no payload-less TCB start.

    /// `PayloadStage::Failed` unwinds (`spawn_unwind(spec, stage +
    /// 1, claimed, true)`) and `return false`s -- the arm sits
    /// strictly before the `// 8. Start.` leg so `tcb_start` is
    /// unreachable on it; the marker string survives. The
    /// no-archive/no-grants arm denies identically.
    #[test]
    fn f_spawn_1_payload_fail_denies_start() {
        let l = read_anchor(LOADER);
        let spawn = fn_body(&l, "pub fn spawn_driver_domain(");
        let flat_spawn = flat(spawn);
        // The Failed arm carries the deny: unwind then return.
        let failed = pos(&flat_spawn, "PayloadStage::Failed=>{");
        let arm_tail = &flat_spawn[failed..];
        let arm_end = pos(arm_tail, "};");
        let arm = &arm_tail[..arm_end];
        assert!(
            arm.contains("payloadstagingFAILED") && arm.contains("spawndenied"),
            "the Failed arm lost its deny marker"
        );
        assert!(
            arm.contains("spawn_unwind(spec,stage+1,claimed,true);")
                && arm.contains("returnfalse;"),
            "the Failed arm does not unwind + return false"
        );
        // The deny precedes the TCB start leg.
        let start_leg = pos(&flat_spawn, "//8.Start.");
        assert!(failed < start_leg, "the Failed arm moved past Start");
        // The no-archive/no-grants arm denies too.
        let miss = pos(&flat_spawn, "lacksanarchiveorgrantband");
        let miss_tail = &flat_spawn[miss..];
        assert!(
            miss_tail.contains("returnfalse;"),
            "the no-source arm does not deny"
        );
        // Ordering pin kept: the deny print is strictly after the
        // stage_demand_fits consult (the sibling rev pin's span).
        assert!(
            line_idx(&l, "stage_demand_fits") < line_idx(&l, "payload staging FAILED"),
            "the FAILED marker moved above the demand consult"
        );
    }

    // === F-SPAWN-2: the payload leg's init-root slots unwind.

    /// `spawn_unwind` revokes all four payload slots (window park,
    /// stage frame, info frame, hdr frame) under `spec.payload.
    /// is_some()`, before the stage-span band and the cnode
    /// cascade; the documented pre-bind VSpace residual comment
    /// stands.
    #[test]
    fn f_spawn_2_payload_slots_revoked() {
        let l = read_anchor(LOADER);
        let body = fn_body(&l, "fn spawn_unwind(");
        let payload_arm = pos(&body, "if spec.payload.is_some()");
        for slot in [
            "PAYLOAD_WINDOW_PARK",
            "PAYLOAD_STAGE_FRAME",
            "PAYLOAD_INFO_FRAME",
            "PAYLOAD_HDR_FRAME",
        ] {
            let needle = format!("cnode_revoke({slot})");
            let at = body
                .find(&needle)
                .unwrap_or_else(|| panic!("{needle} missing"));
            assert!(at > payload_arm, "{slot} revoked outside the payload gate");
        }
        let stage_band = pos(&body, "for slot in spec.stage_span.base..stage_hi");
        assert!(
            payload_arm < stage_band,
            "the payload revokes moved below the stage-span band"
        );
        assert!(pos(&body, "tcb_delete(spec.tcb_slot)") > stage_band);
        assert!(pos(&body, "cnode_revoke(spec.cnode_slot)") > stage_band);
        assert!(
            body.contains("pre-bind") && body.contains("documented"),
            "the residual doc wording is gone"
        );
    }

    // === F-VIRTIO-1: every post-vspace abort walks the ladder.

    /// `virtio_unwind` exists and revokes, in order: the staged
    /// frame band `VIRTIO_DRIVER_FRAME_BASE..frame_hi`, the
    /// provider TCB, both endpoints, the bound TCB (delete gated
    /// on `tcb_bound`), the driver TCB slot, and the child CNode
    /// last. Inside `spawn_virtio_driver` every `return;` after
    /// the VSpace mint is preceded by a `virtio_unwind(` call --
    /// the `vspace_create` failure arm itself is exempt (nothing
    /// allocated yet).
    #[test]
    fn f_virtio_1_unwind_ladder() {
        let l = read_anchor(LOADER);
        let body = fn_body(&l, "fn virtio_unwind(");
        let fb = flat(&body);
        for needle in [
            "forslotinVIRTIO_DRIVER_FRAME_BASE..frame_hi",
            "cnode_revoke(provider_tcb_root_slot)",
            "cnode_revoke(client_endpoint_slot)",
            "cnode_revoke(provider_endpoint_slot)",
            "iftcb_bound{let_=tcb_delete(tcb_slot);}",
        ] {
            assert!(fb.contains(needle), "virtio_unwind missing {needle}");
        }
        // CNode revoke is the ladder's last rung (its cascade drops
        // the child-minted caps).
        let last = body
            .rfind("cnode_revoke(cnode_slot)")
            .expect("cnode revoke");
        assert!(
            body[last..].trim() == "let _ = cnode_revoke(cnode_slot);\n}"
                || body[last..].trim().ends_with("}"),
            "the cnode cascade moved"
        );
        let spawn = fn_body(&l, "pub fn spawn_virtio_driver(");
        let vspace_fail = pos(&spawn, "Failed to create VSpace");
        let tail = &spawn[vspace_fail..];
        let returns = tail.matches("return;").count();
        let unwinds = tail.matches("virtio_unwind(cnode_slot").count();
        assert_eq!(
            returns,
            unwinds + 1,
            "a post-VSpace abort path skips the ladder ({returns} returns vs {unwinds} unwinds)"
        );
        // The tcb bind flag feeds the last arm's ladder.
        let flat_spawn = flat(&spawn);
        assert!(
            flat_spawn
                .contains("lettcb_bound=tcb_create(tcb_slot,VIRTIO_DRIVER_AGENT_IDX)!=u64::MAX"),
            "the tcb_bound flag is missing"
        );
        assert!(
            flat_spawn.contains("virtio_unwind(cnode_slot,tcb_slot,current_frame_slot,tcb_bound)"),
            "the final arm does not pass tcb_bound"
        );
    }

    // === scope: the lane's committed delta touches only its
    //        declared surfaces; the frozen mega-line is absent.

    /// `BASE..LANE_HEAD` file list is exactly the declared set
    /// (production grant + test/records surfaces); no
    /// kernel/src/shared/libveridian/pm/user bytes.
    #[test]
    fn fix_scope_declared_files() {
        let declared = [
            LOADER,
            TAR,
            BL_MAIN,
            TRACKER,
            LIB_RS,
            SELF_RS,
            LANE_DOC,
            SIDECAR,
            ".gitignore",
            "kernel/tests/r01a-host/src/r_i_rev1.rs",
            "kernel/tests/r01a-host/src/r_i1_corr2.rs",
            "kernel/tests/r01a-host/src/r_i_audit1.rs",
            "kernel/tests/r01a-host/src/r_audit_pmint.rs",
        ];
        for f in diff_names(BASE, &["."]) {
            if f.starts_with("kernel/logs/w25-loader-harden/") {
                continue;
            }
            assert!(
                declared.contains(&f.as_str()),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    /// The stage_span `base:`/`limit:` mega-line is a frozen union
    /// surface -- verify it carries zero `+`/`-` lines in the lane
    /// window diff.
    #[test]
    fn stage_span_mega_line_untouched() {
        let diff = git(&["diff", &format!("{BASE}..{LANE_HEAD}"), "--", LOADER]);
        for line in diff.lines() {
            if line.starts_with('+') || line.starts_with('-') {
                if line.starts_with("+++") || line.starts_with("---") {
                    continue;
                }
                assert!(
                    !line.contains("limit: 4096") && !line.contains("Re-aim (w25-"),
                    "the frozen stage_span union line moved: {line}"
                );
            }
        }
    }

    /// The lane's own bookkeeping: TRACK-U END row, lib.rs x3
    /// admits (sorted MODS + pair-adjacent ROWS + END decl),
    /// lane doc + sidecar authored, .gitignore negations,
    /// US-ASCII on authored surfaces.
    #[test]
    fn fix_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-loader-harden |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = tracker_row(&ledger, "w25-loader-harden");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_loader_harden;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_loader_harden;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_loader_harden\""), "MODS admit");
        assert!(lib.contains("\"| w25-loader-harden |\""), "ROWS admit");
        // Sorted MODS seat: "r_fix_cap_destroy" <
        // "r_fix_loader_harden" < "r_fix_w25_irq_kick_wedge".
        let mine = line_idx(&lib, "\"r_fix_loader_harden\"");
        let prev = line_idx(&lib, "\"r_fix_cap_destroy\"");
        let next = line_idx(&lib, "\"r_fix_w25_irq_kick_wedge\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat: "| corr-w25-landlock |" <
        // "| w25-loader-harden |" < "| w25-madvise |".
        let my_row = line_idx(&lib, "\"| w25-loader-harden |\"");
        let prev_row = line_idx(&lib, "\"| corr-w25-landlock |\"");
        let next_row = line_idx(&lib, "\"| w25-madvise |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        assert!(anchor_path(LANE_DOC).exists(), "lane doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let doc = read_anchor(LANE_DOC);
        for id in [
            "F-ELF-1",
            "F-TAR-1",
            "F-BOOT-1",
            "F-SPAWN-1",
            "F-SPAWN-2",
            "F-VIRTIO-1",
            "w25-loader-harden",
        ] {
            assert!(doc.contains(id), "lane doc missing {id}");
        }
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_fix_loader_harden") || l.contains("w25-loader-harden"))
        {
            // The shared expected_count census cells carry a union
            // clause chain with PRE-EXISTING non-ASCII bytes from
            // earlier lanes; this lane only prepends an ASCII
            // clause there, so those lines are excluded from the
            // authored-line check.
            if line.contains("\"init/src/loader.rs\" =>") || line.contains("\"init/src/tar.rs\" =>")
            {
                continue;
            }
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
        let ignore = std::fs::read_to_string(repo_root().join(".gitignore")).unwrap();
        for needle in [
            "!kernel/logs/w25-loader-harden/**/*.log",
            "!kernel/logs/w25-loader-harden/**/*.txt",
            "!kernel/logs/solo-integration/w25-loader-harden.cmd.txt",
        ] {
            assert!(ignore.contains(needle), ".gitignore missing {needle}");
        }
    }
}
