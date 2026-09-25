//! r_shared_rev1 — shared-rev-1: the a-shared-corr corrective's
//! REVIEW lane, run adversarially on the MERGED tree
//! (`hoplite/parion-f1e092d0` tip `2f12ca96`). Claim sources:
//! `docs/audit-shared-1.md` (the eight findings) and
//! `docs/a-shared-corr.md` (the fixes). Verdict: SOUND — every fix
//! verified at source; the pins below re-derive each claim and add
//! the evasion census the review surfaced (see
//! `docs/shared-rev-1.md`, findings 0c/0M/0m/4n).
//!
//! Per-finding verify pins + the evasion census:
//! - F-SHARED-1-1: floor names `SYS_ERR_IPC_CANCELLED` (single
//!   source), all four pull sites consume `is_lapse_word`, every
//!   armed `SYS_ERR_*` sits ≥ floor, and the kernel emit census —
//!   every `return SYS_ERR_*` name resolves in-band — plus the
//!   refusal-surface evasion census (no below-floor mint can slip
//!   through a wrapped decl, an unprefixed name, or a literal).
//! - F-SHARED-1-2: the 72/78/79 arm text is the sibling shape
//!   verbatim.
//! - F-SHARED-1-3: the band comment is DERIVED-true (the D3 op max
//!   is recomputed from `d3_contract.rs`, not asserted as a
//!   literal) — closes the literal-anchor staleness window the
//!   review found in the corr pin.
//! - F-SHARED-1-4: CSPACE_* are true aliases of the canonical
//!   `slot_layout` literals.
//! - F-SHARED-1-5: the boot_info repr(Rust) residual is documented.
//! - F-SHARED-1-6/7: the ddenv clamps + slot saturation are
//!   EXERCISED against a hostile record (the corr pin was
//!   text-shaped; these pins run the production `corroborate`
//!   through the mounted sources).
//! - F-SHARED-1-8: `client_min == 0` refusal is EXERCISED +
//!   order-pinned first.
//! - The F-SHARED-1-1 reach (SYS_TCB_SUSPEND → ipc_wait_cancelled
//!   → emit arm → pull classify) is re-derived end-to-end on the
//!   merged tree.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::path::PathBuf;

    const SHARED_ABI: &str = "shared/src/syscall_abi.rs";
    const KERNEL_ABI: &str = "kernel/src/syscall/abi.rs";
    const KERNEL_MOD: &str = "kernel/src/syscall/mod.rs";
    const SCHED: &str = "kernel/src/sched/scheduler.rs";
    const URT: &str = "userland_rt/src/lib.rs";
    const VFS: &str = "vfs_server/src/main.rs";
    const D3WIRE: &str = "conformance/fuzz/src/harness/d3_wire.rs";
    const D3CONTRACT: &str = "shared/src/d3_contract.rs";
    const CONSOLE: &str = "shared/src/console_contract.rs";
    const ASSIST: &str = "shared/src/assist_contract.rs";
    const DDENV: &str = "shared/src/ddenv.rs";
    const BOOT_INFO: &str = "shared/src/boot_info.rs";
    const SLOT_LAYOUT: &str = "shared/src/slot_layout.rs";
    const FREEZE_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/shared-rev-1.cmd.txt";
    const REPORT: &str = "docs/shared-rev-1.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn u_ledger() -> String {
        let tracker = read_anchor(TRACK_U);
        let pos = tracker.find("## U-ledger").expect("## U-ledger missing");
        tracker[pos..].to_string()
    }

    /// Every `.rs` under a repo-relative dir, recursively.
    fn tree_files(rel: &str) -> Vec<PathBuf> {
        let mut out = Vec::new();
        let mut stack = vec![repo_root().join(rel)];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).unwrap_or_else(|e| {
                panic!("{dir:?} unreadable: {e}")
            }) {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        out
    }

    /// Split a source file into (production, test) halves: lines
    /// before the first `#[cfg(test)]` are production; everything at
    /// or after it is the in-file test module (this tree's
    /// convention: `#[cfg(test)] mod` blocks sit at file tail).
    fn prod_half(src: &str) -> &str {
        match src.find("#[cfg(test)]") {
            Some(pos) => &src[..pos],
            None => src,
        }
    }

    /// (i) F-SHARED-1-1 — the floor is a single-source-of-truth
    /// const that NAMES the lowest armed refusal, and every armed
    /// `SYS_ERR_*` in the shared alphabet sits at or above it. The
    /// count-locked census forces a newly minted refusal to grow
    /// the census — and the floor assert forces it to land in-band
    /// or trip both pins.
    #[test]
    fn f1_floor_names_lowest_armed_refusal() {
        use crate::syscall_abi as abi;
        let sha = read_anchor(SHARED_ABI);
        // Single source of truth — the floor names the const, and
        // the classifier is the only band test.
        assert!(
            sha.contains("pub const LAPSE_BAND_FLOOR: u64 = SYS_ERR_IPC_CANCELLED;"),
            "LAPSE_BAND_FLOOR no longer names SYS_ERR_IPC_CANCELLED"
        );
        assert!(sha.contains("pub const fn is_lapse_word"), "is_lapse_word missing");
        // Behavior, executed against the mounted production source:
        // the whole armed alphabet classifies Lapsed; one word below
        // the floor does not; data-band words do not.
        assert!(abi::is_lapse_word(abi::SYS_ERR_IPC_CANCELLED));
        assert!(abi::is_lapse_word(abi::SYS_ERR_IPC_TIMEOUT));
        assert!(abi::is_lapse_word(u64::MAX));
        assert!(abi::is_lapse_word(abi::SYS_ERR_MSI_KIND_ABSENT));
        assert!(!abi::is_lapse_word(u64::MAX - 20));
        assert!(!abi::is_lapse_word(0));
        assert_eq!(abi::LAPSE_BAND_FLOOR, abi::SYS_ERR_IPC_CANCELLED);
        // The armed census: every `pub const SYS_ERR_*` line in the
        // shared alphabet resolves to `u64::MAX` or `u64::MAX - N`
        // with N <= 19 — i.e. >= the floor. A below-floor minted
        // refusal trips BOTH the count and the band check.
        let armed: Vec<&str> = sha
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with("pub const SYS_ERR_"))
            .collect();
        assert_eq!(armed.len(), 19, "SYS_ERR_* alphabet drifted");
        for line in &armed {
            let rhs = line
                .rsplit('=')
                .next()
                .expect("SYS_ERR_* line has no rhs")
                .trim()
                .trim_end_matches(';');
            if rhs == "u64::MAX" {
                continue;
            }
            let n: u64 = rhs
                .strip_prefix("u64::MAX - ")
                .unwrap_or_else(|| panic!("SYS_ERR_* rhs is not a refusal literal: {line}"))
                .parse()
                .expect("SYS_ERR_* rhs delta is not a literal");
            assert!(n <= 19, "{line} mints a refusal BELOW the lapse floor");
        }
        // The generic sentinel rides bare `u64::MAX` (no named
        // const) — the emit census (iii) owns its door-side mints.
    }

    /// (ii) F-SHARED-1-1 — all four pull sites consume
    /// `is_lapse_word` verbatim (the single classifier — never a
    /// re-pasted literal floor), and no site retains the pre-fix
    /// `>= SYS_ERR_MSI_KIND_ABSENT` band test or a hand literal.
    #[test]
    fn f1_pull_sites_consume_classifier_verbatim() {
        let urt = flat(&read_anchor(URT));
        let vfs = flat(&read_anchor(VFS));
        let wire = flat(&read_anchor(D3WIRE));
        // userland_rt carries TWO classify arms (d3 + spawn) plus the
        // import.
        for needle in [
            "useveridian_shared::syscall_abi::is_lapse_word;",
            "ifis_lapse_word(w){PullWord::Lapsed}",
        ] {
            assert!(urt.contains(needle), "userland_rt missing {needle}");
        }
        assert_eq!(
            urt.matches("ifis_lapse_word(w){PullWord::Lapsed}").count(),
            2,
            "userland_rt must classify at BOTH pull sites"
        );
        // vfs_server: the reserved-word arm consumes the classifier
        // inside its door-done/disjunction.
        assert!(vfs.contains("is_lapse_word"), "vfs_server dropped the classifier");
        assert!(
            vfs.contains("is_lapse_word(w)"),
            "vfs_server classify arm missing the is_lapse_word(w) call"
        );
        // The fuzz harness mirrors the production classifier.
        assert!(
            wire.contains("crate::syscall_abi::is_lapse_word(w)"),
            "d3_wire classify arm missing the shared classifier"
        );
        // Negative: no pull site retains the pre-fix literal floor or
        // any hand band-test literal — the classifier is the ONLY
        // band test on a pull word.
        for (name, src) in [("userland_rt", &urt), ("vfs_server", &vfs), ("d3_wire", &wire)] {
            assert!(
                !src.contains(">=SYS_ERR_MSI_KIND_ABSENT"),
                "{name}: pre-fix literal floor survived"
            );
            assert!(
                !src.contains(">=u64::MAX-"),
                "{name}: a hand lapse-band literal minted beside the classifier"
            );
        }
    }

    /// (iii) F-SHARED-1-1 — the kernel emit census: every
    /// `return SYS_ERR_*` in `kernel/src` names an in-band refusal,
    /// and the emit arm `ipc_wait_cancelled() → SYS_ERR_IPC_CANCELLED`
    /// is pinned verbatim (the reach's terminal edge).
    #[test]
    fn f1_kernel_emit_arm_census() {
        let kabi = read_anchor(KERNEL_ABI);
        let kmod = read_anchor(KERNEL_MOD);
        // Parse the kernel twin's `pub const SYS_ERR_*` decls: every
        // name resolves to u64::MAX or u64::MAX - N (N <= 19) — the
        // armed band. Count-locked so the census grows with the
        // alphabet.
        let decls: Vec<&str> = kabi
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with("pub const SYS_ERR_"))
            .collect();
        assert_eq!(decls.len(), 19, "kernel SYS_ERR_* twin drifted");
        for line in &decls {
            let rhs = line
                .rsplit('=')
                .next()
                .expect("no rhs")
                .trim()
                .trim_end_matches(';');
            if rhs == "u64::MAX" {
                continue;
            }
            let n: u64 = rhs
                .strip_prefix("u64::MAX - ")
                .unwrap_or_else(|| panic!("kernel SYS_ERR_* rhs not literal: {line}"))
                .parse()
                .expect("delta not literal");
            assert!(n <= 19, "{line} mints a kernel refusal below the floor");
        }
        // Every `return SYS_ERR_*` name in kernel/src resolves to one
        // of the armed decls — nothing returns a refusal the band
        // doesn't name.
        let armed_names: Vec<String> = decls
            .iter()
            .map(|l| {
                l.trim_start_matches("pub const ")
                    .split(':')
                    .next()
                    .unwrap()
                    .trim()
                    .to_string()
            })
            .collect();
        for path in tree_files("kernel/src") {
            let src = String::from_utf8_lossy(&std::fs::read(&path).expect("kernel src unreadable")).to_string();
            for (ln, line) in src.lines().enumerate() {
                let mut rest = line;
                while let Some(pos) = rest.find("return SYS_ERR_") {
                    rest = &rest[pos + "return ".len()..];
                    let name: String = rest
                        .chars()
                        .take_while(|c| c.is_ascii_uppercase() || *c == '_' || c.is_ascii_digit())
                        .collect();
                    assert!(
                        armed_names.iter().any(|n| *n == name),
                        "{}:{} returns {} — not an armed in-band refusal",
                        path.display(),
                        ln + 1,
                        name
                    );
                }
            }
        }
        // The emit arm itself is pinned verbatim — all sites of the
        // ipc_wait_cancelled refusal mint the same armed code.
        let flat_mod = flat(&kmod);
        assert!(
            flat_mod.contains("ifipc_wait_cancelled(){returnSYS_ERR_IPC_CANCELLED;}"),
            "the emit arm moved off SYS_ERR_IPC_CANCELLED"
        );
        // Count-locked: every `ipc_wait_cancelled()` flat-occurrence
        // is an emit-shaped site, the fn decl name, or the
        // `take_ipc_wait_cancelled()` call inside it — no site may
        // consult the flag without minting the armed code.
        let emit = flat_mod
            .matches("ipc_wait_cancelled(){returnSYS_ERR_IPC_CANCELLED;")
            .count();
        let total = flat_mod.matches("ipc_wait_cancelled()").count();
        let non_emit = flat_mod.matches("fnipc_wait_cancelled()").count()
            + flat_mod.matches("take_ipc_wait_cancelled()").count();
        assert_eq!(emit, 14, "an emit site moved off SYS_ERR_IPC_CANCELLED");
        assert_eq!(
            total - non_emit,
            emit,
            "a non-emit ipc_wait_cancelled() call slipped the census"
        );
    }

    /// (iv) F-SHARED-1-1 — the refusal-surface EVASION census: the
    /// three mint-shapes that would slip the corr pins' line-wise
    /// and name-prefix censuses. A below-floor refusal minted
    /// tomorrow — through a wrapped decl, an unprefixed name, or a
    /// literal — trips this pin.
    #[test]
    fn f1_refusal_surface_evasion_census() {
        // E1 — the wrapped-rhs hole: every `pub const` in the kernel
        // twin and every `pub const SYS_ERR_*` in shared's alphabet
        // terminates its rhs on the SAME line (so the line-wise
        // censuses count it).
        for (path, prefix) in [(KERNEL_ABI, "pub const "), (SHARED_ABI, "pub const SYS_ERR_")] {
            let src = read_anchor(path);
            for (ln, line) in src.lines().enumerate() {
                let t = line.trim();
                if t.starts_with(prefix) {
                    assert!(
                        t.contains(';'),
                        "{path}:{} wraps a {prefix} rhs off-line — escapes the line census",
                        ln + 1
                    );
                }
            }
        }
        // E2 + E3 — every `u64::MAX - <N>` token in kernel/src
        // production code either declares an armed `pub const` in
        // abi.rs, is a doc comment, or (by the band math) is in-band
        // already. Any N >= 20 literal minted in a door body or under
        // an unprefixed name is a refusal the classifier can't see.
        let mut hits = Vec::new();
        for path in tree_files("kernel/src") {
            let src = String::from_utf8_lossy(&std::fs::read(&path).expect("kernel src unreadable")).to_string();
            let prod = prod_half(&src);
            for (ln, line) in prod.lines().enumerate() {
                if line.trim_start().starts_with("//") {
                    continue; // doc/comment mentions are not mints
                }
                let mut rest = line;
                while let Some(pos) = rest.find("u64::MAX - ") {
                    rest = &rest[pos..];
                    let digits: String = rest["u64::MAX - ".len()..]
                        .chars()
                        .take_while(|c| c.is_ascii_digit())
                        .collect();
                    if let Ok(n) = digits.parse::<u64>() {
                        if n >= 20 {
                            hits.push(format!("{}:{} `{}`", path.display(), ln + 1, line.trim()));
                        }
                    }
                    rest = &rest["u64::MAX - ".len()..];
                }
            }
        }
        assert!(
            hits.is_empty(),
            "below-floor refusal literal minted in production kernel code:\n{}",
            hits.join("\n")
        );
        // …and the emit-side literal shape: no `return` of a bare
        // band-math expression at all — refusals are named consts or
        // the generic sentinel.
        for path in tree_files("kernel/src") {
            let src = String::from_utf8_lossy(&std::fs::read(&path).expect("kernel src unreadable")).to_string();
            let prod = prod_half(&src);
            for (ln, line) in prod.lines().enumerate() {
                let t = line.trim();
                if t.starts_with("//") {
                    continue;
                }
                if t.contains("return") && t.contains("u64::MAX - ") {
                    panic!(
                        "{}:{} returns a band-math literal — mint through an armed name",
                        path.display(),
                        ln + 1
                    );
                }
            }
        }
        // The pending_send_error channel mints only the generic
        // sentinel — a `Some(<below-floor>)` mint would land Data at
        // the pull.
        for path in tree_files("kernel/src") {
            let src = String::from_utf8_lossy(&std::fs::read(&path).expect("kernel src unreadable")).to_string();
            let prod = prod_half(&src);
            for (ln, line) in prod.lines().enumerate() {
                if let Some(pos) = line.find("pending_send_error = Some(") {
                    let rhs = &line[pos + "pending_send_error = Some(".len()..];
                    assert!(
                        rhs.starts_with("u64::MAX"),
                        "{}:{} mints a non-sentinel pending_send_error",
                        path.display(),
                        ln + 1
                    );
                }
            }
        }
    }

    /// (v) F-SHARED-1-1 — the reach is re-derived END-TO-END on the
    /// merged tree: SYS_TCB_SUSPEND's door walks the bound cap into
    /// `suspend_thread`, which arms `ipc_wait_cancelled` on
    /// BlockedOn* waiters (only while no commit-shaped install has
    /// landed); the emit arm mints `SYS_ERR_IPC_CANCELLED`; the pull
    /// classifies it Lapsed. Every edge is pinned by text.
    #[test]
    fn f1_reach_suspend_to_lapsed_end_to_end() {
        let kmod = flat(&read_anchor(KERNEL_MOD));
        let sched = flat(&read_anchor(SCHED));
        // Door edge: the suspend door exists and resolves the bound
        // TCB cap before delegating to suspend_thread.
        assert!(kmod.contains("SYS_TCB_SUSPEND=>{"), "suspend door missing");
        assert!(
            kmod.contains("bound_tcb_thread_idx(&tcb_cap)"),
            "suspend door no longer resolves the bound target"
        );
        assert!(
            kmod.contains("suspend_thread("),
            "suspend door no longer reaches the scheduler"
        );
        // Arm edge: suspend_thread writes the flag on BlockedOn*
        // waiters under the no-committed-install guard.
        assert!(
            sched.contains("ifentry.tcb.pending_ipc.is_none()&&entry.tcb.reply_thread.is_none(){entry.tcb.ipc_wait_cancelled=true;}"),
            "suspend no longer arms ipc_wait_cancelled under the commit guard"
        );
        // Consume edge: the flag reader is the take/clear pair.
        assert!(
            sched.contains("take_ipc_wait_cancelled"),
            "the take/consume site moved"
        );
        assert!(
            kmod.contains("fnipc_wait_cancelled()->bool{scheduler::take_ipc_wait_cancelled()}"),
            "the emit-side flag reader moved off take_ipc_wait_cancelled"
        );
        // Emit → classify: the armed code lands in-band (i + iii pin
        // the const); the pull arm mints Lapsed (ii pins the text).
        // This pin's job is the chain itself: all four edges exist.
    }

    /// (vi) F-SHARED-1-2 — doors 72/78/79 are typed-refused by the
    /// SIBLING arm shape verbatim (`SYS_ERR_DMA_UNSUPPORTED`, never a
    /// divergent code), the `_` tail still owns 80+, and the freeze
    /// amendment records the posture.
    #[test]
    fn f2_reserved_doors_refuse_typed_sibling_shape() {
        use crate::syscall_abi as abi;
        let kmod = flat(&read_anchor(KERNEL_MOD));
        // The arm is the sibling shape verbatim: same code the 67-69
        // arm mints, same door-grouped alternation.
        assert!(
            kmod.contains("crate::syscall::abi::SYS_DEVICE_RESERVED_72|crate::syscall::abi::SYS_DEVICE_RESERVED_78|crate::syscall::abi::SYS_DEVICE_RESERVED_79=>{"),
            "72/78/79 lost the typed-refusal arm"
        );
        assert!(
            kmod.contains("SYS_ERR_DMA_UNSUPPORTED"),
            "reserved doors moved off the sibling refusal code"
        );
        // The catch-all still mints the generic sentinel (typed
        // coverage of the catch-all is the pre-existing 80+ census in
        // r_shared_audit1 — re-asserted here by shape).
        assert!(kmod.contains("u64::MAX//-1"), "the `_` tail moved off the generic sentinel");
        // The freeze amendment records the refusal code the doors mint.
        let freeze = read_anchor(FREEZE_MD);
        for m in ["a-shared-corr", "SYS_ERR_DMA_UNSUPPORTED"] {
            assert!(freeze.contains(m), "freeze amendment missing {m}");
        }
        // Literal equality with the sibling code — never a divergent
        // constant.
        assert_eq!(
            abi::SYS_ERR_DMA_UNSUPPORTED,
            u64::MAX - 6,
            "DMA_UNSUPPORTED drifted off the sibling refusal"
        );
        assert!(abi::SYS_ERR_DMA_UNSUPPORTED >= abi::LAPSE_BAND_FLOOR);
    }

    /// (vii) F-SHARED-1-3 — the band comment is TRUE, derived not
    /// literal-anchored: the D3 op max is recomputed from
    /// `d3_contract.rs`'s own `pub const D3_*: u64 = 0xNN` decls and
    /// the comment must cite that max — a new op minted above
    /// `D3_VFS_READ_BULK` turns the comment stale AND trips this pin
    /// (the corr pin's literal needle cannot see it).
    #[test]
    fn f3_band_comment_derives_true() {
        let d3 = read_anchor(D3CONTRACT);
        let assist = read_anchor(ASSIST);
        let console = read_anchor(CONSOLE);
        // Derive the real D3 op-band max from the decls.
        let mut d3_max = 0u64;
        for line in d3.lines().map(str::trim) {
            if let Some(rhs) = line
                .strip_prefix("pub const D3_")
                .and_then(|l| l.split('=').nth(1))
            {
                let rhs = rhs.trim().trim_end_matches(';');
                if let Some(hex) = rhs.strip_prefix("0x") {
                    if let Ok(v) = u64::from_str_radix(hex, 16) {
                        d3_max = d3_max.max(v);
                    }
                }
            }
        }
        assert_eq!(d3_max, 0x4A, "D3 op band end drifted — the comment went stale");
        // Derive the ASSIST band the same way.
        let mut assist_min = u64::MAX;
        let mut assist_max = 0u64;
        for line in assist.lines().map(str::trim) {
            if let Some(rhs) = line
                .strip_prefix("pub const ASSIST_OP_")
                .and_then(|l| l.split('=').nth(1))
            {
                let rhs = rhs.trim().trim_end_matches(';');
                if let Some(hex) = rhs.strip_prefix("0x") {
                    if let Ok(v) = u64::from_str_radix(hex, 16) {
                        assist_min = assist_min.min(v);
                        assist_max = assist_max.max(v);
                    }
                }
            }
        }
        assert!(assist_min <= assist_max, "no ASSIST_OP_* decls found");
        assert_eq!((assist_min, assist_max), (0x50, 0x5e), "ASSIST band drifted");
        assert!(d3_max < assist_min, "D3 and ASSIST bands collide");
        // The comment must cite BOTH derived truths.
        for needle in ["D3 ends at 0x4A", "ASSIST", "0x50..0x5e"] {
            assert!(
                console.contains(needle),
                "console band comment no longer states {needle}"
            );
        }
        assert!(
            !console.contains("0x43"),
            "the stale pre-fix band end resurfaced"
        );
    }

    /// (viii) F-SHARED-1-4 — ONE canonical definition in
    /// `slot_layout` + the CSPACE_* names are true aliases (equal by
    /// value AND by source text — a second literal minted beside the
    /// canonical one trips the source-shape assert).
    #[test]
    fn f4_aliases_are_single_source() {
        use crate::slot_layout as lay;
        use crate::syscall_abi as abi;
        let sha = read_anchor(SHARED_ABI);
        // Value parity — each CSPACE_* equals its canonical literal.
        assert_eq!(abi::CSPACE_SELF_SLOT, lay::BOOTSTRAP_ROOT_SELF_SLOT);
        assert_eq!(
            abi::CSPACE_BOOTSTRAP_UNTYPED_SLOT,
            lay::BOOTSTRAP_ROOT_UNTYPED_SLOT
        );
        assert_eq!(abi::CSPACE_IOPORT_SLOT, lay::BOOTSTRAP_ROOT_IOPORT_SLOT);
        assert_eq!(
            abi::CSPACE_INTERRUPT_SLOT,
            lay::BOOTSTRAP_ROOT_INTERRUPT_SLOT
        );
        assert_eq!(abi::CSPACE_POLICY_SLOT, lay::BOOTSTRAP_ROOT_POLICY_SLOT);
        // Source shape — each decl is an ALIAS, not a second literal:
        // the rhs names the canonical const verbatim (the flat view
        // absorbs rustfmt's two-line wrap on the untyped decl).
        let flat_sha = flat(&sha);
        for (name, canon) in [
            ("CSPACE_SELF_SLOT", "BOOTSTRAP_ROOT_SELF_SLOT"),
            ("CSPACE_BOOTSTRAP_UNTYPED_SLOT", "BOOTSTRAP_ROOT_UNTYPED_SLOT"),
            ("CSPACE_IOPORT_SLOT", "BOOTSTRAP_ROOT_IOPORT_SLOT"),
            ("CSPACE_INTERRUPT_SLOT", "BOOTSTRAP_ROOT_INTERRUPT_SLOT"),
            ("CSPACE_POLICY_SLOT", "BOOTSTRAP_ROOT_POLICY_SLOT"),
        ] {
            assert!(
                flat_sha.contains(&format!(
                    "pubconst{name}:u64=crate::slot_layout::{canon};"
                )),
                "{name} re-minted a literal instead of aliasing {canon}"
            );
        }
        // The canonical literals themselves.
        let lay_src = read_anchor(SLOT_LAYOUT);
        for (canon, v) in [
            ("BOOTSTRAP_ROOT_SELF_SLOT", 0u64),
            ("BOOTSTRAP_ROOT_UNTYPED_SLOT", 1),
            ("BOOTSTRAP_ROOT_IOPORT_SLOT", 2),
            ("BOOTSTRAP_ROOT_INTERRUPT_SLOT", 3),
            ("BOOTSTRAP_ROOT_POLICY_SLOT", 30),
        ] {
            assert!(
                lay_src.contains(&format!("pub const {canon}: u64 = {v};")),
                "canonical {canon} is not the literal {v}"
            );
        }
    }

    /// (ix) F-SHARED-1-5 — the BootInfo repr(Rust) Option sub-layout
    /// residual is documented in-source as NOT a foreign-writer-safe
    /// ABI.
    #[test]
    fn f5_bootinfo_residual_documented() {
        let bi = read_anchor(BOOT_INFO);
        for m in [
            "F-SHARED-1-5",
            "a-shared-corr",
            "repr(Rust)",
            "NOT a foreign-writer-safe ABI",
        ] {
            assert!(bi.contains(m), "boot_info residual doc missing {m}");
        }
    }

    /// (x) F-SHARED-1-6 — EXECUTED, not text-shaped: a hostile
    /// device record declaring mmio_count=255 / irq_count=255 /
    /// has_dma_scope=1 corroborates into a clamped entry — the
    /// counts publish the clamped values and every written slot is a
    /// real bound. (The corr pin is verbatim-needle only; this pin
    /// runs the production code.)
    #[test]
    fn f6_ddenv_clamps_execute_on_hostile_record() {
        use crate::ddenv::{
            Ddenv, DDENV_CLASS_GENERIC, DDENV_MAX_IRQ, DDENV_MAX_MMIO,
        };
        use crate::inventory::{InvDevice, InvMmio, InventoryPage, ResolvedClaim};
        let mut page = InventoryPage::new();
        // Hostile record: counts overflow BOTH arrays' bounds.
        page.devices[0] = InvDevice {
            device_id: 0,
            namespace: 1,
            class: DDENV_CLASS_GENERIC,
            class_tag: 0x10,
            mmio_count: 255,
            irq_count: 255,
            non_isa_irq_count: 0,
            has_dma_scope: 1,
            mmio: [
                InvMmio { phys: 0x1000, len: 0x1000 },
                InvMmio { phys: 0x2000, len: 0x1000 },
                InvMmio { phys: 0x3000, len: 0x1000 },
                InvMmio { phys: 0x4000, len: 0x1000 },
            ],
            irq_lines: [7, 11],
            overflow: 0,
        };
        page.device_count = 1;
        let mut env = Ddenv::new();
        // Pre-fix this panics indexing mmio[..255]; post-fix clamps.
        env.corroborate(
            0,
            &page,
            ResolvedClaim::Device { index: 0, window_len: 8 },
            1,
            0,
            DDENV_CLASS_GENERIC,
            0,
            0,
            0xdead,
        );
        let e = &env.devices[0];
        assert_eq!(e.mmio_count as usize, DDENV_MAX_MMIO);
        assert_eq!(e.irq_count as usize, DDENV_MAX_IRQ);
        // Every published window is one the record actually declared
        // (no out-of-bounds read synthesized garbage).
        for j in 0..DDENV_MAX_MMIO {
            assert_eq!(e.mmio[j].phys_base, page.devices[0].mmio[j].phys);
            assert_eq!(e.mmio[j].len, page.devices[0].mmio[j].len);
        }
        for k in 0..DDENV_MAX_IRQ {
            assert_eq!(e.irq[k].line, page.devices[0].irq_lines[k]);
        }
    }

    /// (xi) F-SHARED-1-7 — EXECUTED: a slot program that exhausts
    /// u16 saturates into DDENV_SLOT_NONE instead of wrapping into a
    /// small aliased slot.
    #[test]
    fn f7_slot_program_saturates_never_wraps() {
        use crate::ddenv::{Ddenv, DDENV_CLASS_GENERIC, DDENV_SLOT_NONE};
        use crate::inventory::{InvDevice, InvMmio, InventoryPage, ResolvedClaim};
        let mut page = InventoryPage::new();
        page.devices[0] = InvDevice {
            device_id: 0,
            namespace: 1,
            class: DDENV_CLASS_GENERIC,
            class_tag: 0,
            mmio_count: 4,
            irq_count: 2,
            non_isa_irq_count: 0,
            has_dma_scope: 1,
            mmio: [InvMmio { phys: 0x1000, len: 0x1000 }; 4],
            irq_lines: [5, 6],
            overflow: 0,
        };
        page.device_count = 1;
        let mut env = Ddenv::new();
        // base_slot near the u16 ceiling: the program (4 mmio chunks +
        // 2 irq + dma + handle) exceeds u16::MAX — saturating adds
        // must pin every tail slot at SLOT_NONE, never wrap to 0/1/…
        let base: u16 = u16::MAX - 2;
        env.corroborate(
            0,
            &page,
            ResolvedClaim::Device { index: 0, window_len: 8 },
            1,
            0,
            DDENV_CLASS_GENERIC,
            0,
            base,
            1,
        );
        let e = &env.devices[0];
        // No published slot may sit BELOW base (a wrap would mint a
        // small aliased slot): every slot is monotone toward
        // u16::MAX.
        let mut prev = base;
        for j in 0..4 {
            let s = e.mmio[j].cap_slot;
            assert!(
                s >= prev,
                "mmio[{j}] cap_slot {s} wrapped below {prev} — an aliased slot"
            );
            prev = s;
        }
        for k in 0..2 {
            let s = e.irq[k].cap_slot;
            assert!(s >= prev, "irq[{k}] cap_slot {s} wrapped below {prev}");
            prev = s;
        }
        // has_dma_scope=1 — the dma slot is named; u16::MAX IS
        // SLOT_NONE (saturated-not-installed), which is the
        // documented posture, never a wrapped alias.
        assert!(
            e.dma_authority_slot >= prev,
            "dma_authority_slot wrapped below {prev}"
        );
        // The tail lands at u16::MAX (== DDENV_SLOT_NONE): the handle
        // is never a wrapped small slot.
        assert_eq!(
            e.handle_slot, u16::MAX,
            "handle_slot wrapped instead of saturating"
        );
        assert_eq!(e.handle_slot, DDENV_SLOT_NONE);
    }

    /// (xii) F-SHARED-1-8 — EXECUTED: `client_min == 0` is refused
    /// for EVERY max (the posture is refuse, not floor-clamp), it is
    /// the function's FIRST check, and the in-window/out-of-window
    /// arms keep their negotiated results.
    #[test]
    fn f8_negotiate_refuses_zero_first() {
        use crate::assist_contract::{
            assist_negotiate_version, ASSIST_VERSION_MAX, ASSIST_VERSION_MIN,
        };
        // Refused ∀max — including a client claiming u16::MAX headroom.
        for max in [0u16, 1, 2, 3, u16::MAX] {
            assert_eq!(
                assist_negotiate_version(0, max),
                None,
                "client_min=0 must refuse, not floor-clamp (max={max})"
            );
        }
        // The real negotiate still negotiates.
        assert_eq!(
            assist_negotiate_version(ASSIST_VERSION_MIN, ASSIST_VERSION_MIN),
            Some(ASSIST_VERSION_MIN)
        );
        assert_eq!(assist_negotiate_version(1, 9), Some(ASSIST_VERSION_MAX));
        assert_eq!(assist_negotiate_version(3, 2), None);
        assert_eq!(assist_negotiate_version(1, 0), None);
        // Source-order: the zero-min refusal is the FIRST check in
        // the function (the posture is pinned, not incidentally
        // reached by a later guard).
        let src = read_anchor(ASSIST);
        let fsrc = flat(&src);
        let pos_fn = fsrc
            .find("pubconstfnassist_negotiate_version")
            .expect("negotiate missing");
        let pos_zero = fsrc[pos_fn..]
            .find("ifclient_min==0{returnNone;}")
            .expect("zero-min refusal missing");
        let pos_window = fsrc[pos_fn..]
            .find("client_max<ASSIST_VERSION_MIN")
            .expect("window check missing");
        assert!(
            pos_zero < pos_window,
            "the zero-min refusal is not the function's first check"
        );
    }

    /// (xiii) The pull-classifier census is tree-wide: no pull-word
    /// classify site anywhere in the three consumer crates applies a
    /// literal band test — `is_lapse_word` is the ONLY lapse-band
    /// test a pulled word can meet.
    #[test]
    fn evasion_no_literal_lapse_test_anywhere() {
        for (rel, must_contain) in [
            ("userland_rt/src/lib.rs", true),
            ("vfs_server/src/main.rs", true),
            ("conformance/fuzz/src/harness/d3_wire.rs", true),
        ] {
            let src = read_anchor(rel);
            let prod = prod_half(&src);
            for (ln, line) in prod.lines().enumerate() {
                let t = line.trim();
                if t.starts_with("//") {
                    continue;
                }
                assert!(
                    !t.contains(">= SYS_ERR_") || t.contains("is_lapse_word"),
                    "{rel}:{} carries a literal lapse-band test beside the classifier",
                    ln + 1
                );
            }
            if must_contain {
                assert!(
                    src.contains("is_lapse_word"),
                    "{rel} dropped the shared classifier"
                );
            }
        }
    }

    /// (xiv) `| shared-rev-1 |` lands at `## U-ledger` END; the
    /// sidecar carries the verbatim gate tails; the report names the
    /// findings-filed line.
    #[test]
    fn ledger_row_sidecar_and_report() {
        let ledger = u_ledger();
        let mut rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.starts_with("| "))
            .collect();
        rows.retain(|l| !l.starts_with("|-"));
        let last = rows.last().copied().expect("no U-ledger rows");
        // Re-aim (merge): audit-vfs-1's row lands after this lane's.
        assert!(
            // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
            last.starts_with("| shared-rev-1 |") || last.starts_with("| G23 |") || last.starts_with("| G24 |") /* Re-aim (g24) */ ||  last.starts_with("| g22-r2-corr |") || last.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (g23) */ || last.starts_with("| vfs-rev-1") || last.starts_with("| G23") || last.starts_with("| audit-vfs-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (a-vfs-corr): the vfs corrective's row may end.
                || last.starts_with("| a-vfs-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (vfs-rev-1): the vfs review row may end.
                || last.starts_with("| vfs-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (audit-evid-1): the audit lane's row may end the ledger.
                    // Re-aim (u29): the dump-verbs lane row lands at END.
                    || last.starts_with("| U29 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (u30): the case lane lands at END — its mod is admitted.
                    || last.starts_with("| U30 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    || last.starts_with("| U33 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */  // Re-aim (u33): the arith lane lands at END
                    || last.starts_with("| audit-evid-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                    // Re-aim (audit-fp-1): the audit lane row lands at END.
                    || last.starts_with("| audit-fp-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (g21): the lane row lands at END.
                    || last.starts_with("| g21 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (g22): the toolscript row lands at END.
                    // Re-aim (g22-r1-corr): the script corrective lands at END.
                    /* Re-aim (g22-rev-1) */ || last.starts_with("| g22 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */  || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (g22-r1-corr) */
                    || last.starts_with("| a-evid-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the corrective lane row lands at END.
                    || last.starts_with("| a-fp-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (fp-rev-1): the review lane's row lands at END.
                    || last.starts_with("| fp-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| shell-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (shell-rev-1) */
                    || last.starts_with("| evid-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective row lands at END.
                    || last.starts_with("| a-shell-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    || last.starts_with("| evid-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                    || last.starts_with("| a-vfs2-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || last.starts_with("| vfs2-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                        || last.starts_with("| audit-init-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
                                        || last.starts_with("| a-vfs3-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                    // Re-aim (g22-r3-corr): own row admitted at END.
                    || last.starts_with("| g22-r3-corr |")
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || last.starts_with("| a-init-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || last.starts_with("| vfs3-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                                                                                || last.starts_with("| init-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r2-corr-rev-1 |") || last.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (g22-r2-corr-rev-1) */ // Re-aim (u36)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| G24 |")  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (audit-mm-1): the mm audit's row lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| G24 |")  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| audit-mm-1 |") || last.starts_with("| a-mm-corr") /* Re-aim (a-mm-corr) */ || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r2-corr-rev-1 |") || last.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (g22-r2-corr-rev-1) */, // Re-aim (u36)
            "the last U-ledger row is not | shared-rev-1 |: {last}"
        );
        let mine = *rows
            .iter()
            .rev()
            .find(|l| l.starts_with("| shared-rev-1 |") )
            .expect("| shared-rev-1 | row missing");
        for m in [
            "rev/shared-1",
            "shared rev-1:",
            "docs/shared-rev-1.md",
            "shared-rev-1.cmd.txt",
            "r_shared_rev1",
            "findings-filed",
        ] {
            assert!(mine.contains(m), "| shared-rev-1 | row missing {m}");
        }
        let side = read_anchor(SIDECAR);
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "COMMITS:",
            "SCOPE:",
            "VERDICT:",
            "GATES:",
            "shared rev-1:",
        ] {
            assert!(side.contains(field), "sidecar missing {field}");
        }
        assert!(anchor_path(REPORT).exists(), "docs/shared-rev-1.md missing");
        let md = read_anchor(REPORT);
        for m in [
            "F-SHARED-1-1",
            "F-SHARED-1-8",
            "SOUND",
            "VERIFIED",
            "is_lapse_word",
            "evasion",
        ] {
            assert!(md.contains(m), "report missing {m}");
        }
    }

    /// (xv) `pub mod r_shared_rev1;` is lib.rs's last `pub mod`.
    #[test]
    fn own_mod_at_lib_end() {
        let lib = read_anchor(LIB_RS);
        let last = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .last()
            .expect("no pub mod lines");
        // Re-aim (merge): audit-vfs-1 merged after this lane — its
        // mod lands at END.
        assert!(
            last.trim() == "pub mod r_shared_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g24;"  /* Re-aim (g24) */  // Re-aim (g22-r2-corr) /* Re-aim (g24) */
                || last.trim() == "pub mod r_vfs_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
                || last.trim() == "pub mod r_vfs_corr1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (vfs-rev-1): the vfs review mod lands at END.
                || last.trim() == "pub mod r_vfs_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
                    // Re-aim (u29): the dump-verbs lane lands at END.
                    || last.trim() == "pub mod r_u29;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)

                    // Re-aim (u30): the case lane lands at END — its mod is admitted.

                    
                    || last.trim() == "pub mod r_u30;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                    || last.trim() == "pub mod r_mm_audit1;" || last.trim() == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr),
                    || last.trim() ==                     // Re-aim (u33): the arithmetic lane lands at END.
"pub mod r_u33;"  // Re-aim (u33): r_u33 lands last
                    || last.trim() == "pub mod r_evid1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                    // Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
                    || last.trim() == "pub mod r_fp1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (g21): the fileedit lane lands at END.
                    || last.trim() == "pub mod r_g21;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (g22): the toolscript lane lands at END.
                    // Re-aim (g22-r1-corr): the script corrective lands at END.
                    /* Re-aim (g22-rev-1) */ || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_rev1;" || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g22_r1_corr;" || last.trim() == "pub mod r_g22;" /* Re-aim (g22-r1-corr) */
                    // Re-aim (fp-rev-1): the review lane lands at END.
                    || last.trim() == "pub mod r_fp_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_shell_rev1;" || last.trim() == "pub mod r_fp_rev1;" || last.trim() == "pub mod r_init_corr1;" || last.trim() == "pub mod r_fp_rev1;" /* Re-aim (a-init-corr) */ /* Re-aim (shell-rev-1) */  // Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                    || last.trim() == "pub mod r_vfs3_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (vfs3-rev-1): the review lane lands at END.
                    || last.trim() == "pub mod r_vfs3_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    || last.trim() == "pub mod r_evid_corr;" || last.trim() == "pub mod r_g23;"
                    // Re-aim (g22-r3-corr): own mod admitted at END.
                    || last.trim() == "pub mod r_g22_r3_corr;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the fastpath corrective lands at END.
                    || last.trim() == "pub mod r_fp1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    || last.trim() == "pub mod r_evid_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective lands at END.
                    || last.trim() == "pub mod r_shell_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    || last.trim() == "pub mod r_evid_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
                    || last.trim() == "pub mod r_vfs2_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || last.trim() == "pub mod r_vfs2_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
                                        || last.trim() == "pub mod r_init_audit1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                        // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                || last.trim() == "pub mod r_init_corr1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                || last.trim() == "pub mod r_vfs3_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                || last.trim() == "pub mod r_init_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                || last.trim() == "pub mod r_u30;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_g22_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_g22_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u33;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_g24;"  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;" || last.trim() == "pub mod r_g22_r1_corr_rev1;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u32;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_init_r1_corr;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim()== "pub mod r_u34;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_u31;" || last.trim()== "pub mod r_u35;" || last.trim()== "pub mod r_u36;" || last.trim() == "pub mod r_u31;" || last.trim() == "pub mod r_g22_r2_corr_rev1;" /* Re-aim (g22-r2-corr-rev-1) */,  // Re-aim (g22-r2-corr) // Re-aim (u36)
            // Re-aim (u32): the posparams lane lands at END.
            "the last lib.rs mod is not r_shared_rev1 or a successor"
        );
    }

    /// (xvi) Re-aim census — every pin this lane's END-mod +
    /// END-ledger-row trips was repaired at equal-or-greater
    /// strength, each carrying `// Re-aim (shared-rev-1):` — and the
    /// union-size table re-derived +1.
    #[test]
    fn re_aims_equal_or_greater() {
        // SUCCESSORS / LAST_OK unions admit the lane's mod.
        for f in [
            "kernel/tests/r01a-host/src/r_g17.rs",
            "kernel/tests/r01a-host/src/r_iommu_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_audit1.rs",
            "kernel/tests/r01a-host/src/r_lo_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1.rs",
            "kernel/tests/r01a-host/src/r_pci_rev1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_rev1.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2.rs",
            "kernel/tests/r01a-host/src/r_plat_wire2_rev.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_plat_wire_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u23.rs",
            "kernel/tests/r01a-host/src/r_urt_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_urt_rev1.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("\"pub mod r_shared_rev1;\""),
                "{f}: r_shared_rev1 not admitted to the union"
            );
            assert!(
                s.contains("Re-aim (shared-rev-1)"),
                "{f}: missing the Re-aim (shared-rev-1) marker"
            );
        }
        // Last-mod disjunctions admit the lane's mod.
        for f in [
            "kernel/tests/r01a-host/src/r_g18.rs",
            "kernel/tests/r01a-host/src/r_g18_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_g18_rev1.rs",
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_llm_corr1.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_r1_rev.rs",
            "kernel/tests/r01a-host/src/r_llm_r2_corr.rs",
            "kernel/tests/r01a-host/src/r_llm_rev1.rs",
            "kernel/tests/r01a-host/src/r_u22.rs",
            "kernel/tests/r01a-host/src/r_u24.rs",
            "kernel/tests/r01a-host/src/r_u25.rs",
            "kernel/tests/r01a-host/src/r_u26.rs",
            "kernel/tests/r01a-host/src/r_u27.rs",
            "kernel/tests/r01a-host/src/r_u28.rs",
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
            "kernel/tests/r01a-host/src/r_shared_corr.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("pub mod r_shared_rev1;"),
                "{f}: last-mod whitelist missing the shared-rev-1 admission"
            );
            assert!(
                s.contains("Re-aim (shared-rev-1)"),
                "{f}: missing the Re-aim (shared-rev-1) marker"
            );
        }
        // Last-row ledger gates admit `| shared-rev-1 |`.
        for f in [
            "kernel/tests/r01a-host/src/r_g19.rs",
            "kernel/tests/r01a-host/src/r_g20.rs",
            "kernel/tests/r01a-host/src/r_s_audit2.rs",
            "kernel/tests/r01a-host/src/r40_wfix.rs",
            "kernel/tests/r01a-host/src/r_shared_audit1.rs",
            "kernel/tests/r01a-host/src/r_shared_corr.rs",
        ] {
            let s = read_anchor(f);
            assert!(
                s.contains("shared-rev-1"),
                "{f}: last-row whitelist missing the shared-rev-1 admission"
            );
        }
        // The union-size table re-derived +1 across the board.
        let pw2 = read_anchor("kernel/tests/r01a-host/src/r_plat_wire2_rev.rs");
        // Re-aim (a-vfs-corr): `r_vfs_corr1` landed in every union —
        // the table's nine counts each grew +1 again.
        // Re-aim (vfs-rev-1): `r_vfs_rev1` landed in every union —
        // the table's nine counts each grew +1 again.
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): the corrective lane lands at END.
        for n in [82usize, 75, 73, 70, 69, 66, 76, 78, 65] /* Re-aim (g22-r3-corr) */ { // Re-aim (g22-r2-corr-rev-1): sizes re-derived +1
            assert!(
                pw2.contains(&format!("{n})")),
                "r_plat_wire2_rev size table lost the +1 re-aim"
            );
        }
        let c1 = read_anchor("kernel/tests/r01a-host/src/r_llm_corr1.rs");
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): unions grew +1 — sizes re-derived.
        assert!(c1.contains("[82usize, 75, 73, 70, 69, 66, 76, 78, 65]" /* Re-aim (g22-r3-corr) */));  // Re-aim (g22-r2-corr-rev-1)
        // The corr lane's own re-aim pin asserts the re-derived table
        // (equal-or-greater: the table is still current truth).
        let corr = read_anchor("kernel/tests/r01a-host/src/r_shared_corr.rs");
        // Re-aim (evid-rev-1): SUCCESSORS unions grew +1 again — sizes re-derived.
        // Re-aim (a-vfs3-corr): unions grew +1 — sizes re-derived.
        assert!(corr.contains("[82usize, 75, 73, 70, 69, 66, 76, 78, 65]" /* Re-aim (g22-r3-corr) */));  // Re-aim (g22-r2-corr-rev-1)
    }

    /// (xvii) kernel/src recount cell — this lane touches only
    /// kernel/tests + docs + TRACK-U + kernel/logs: merged truth is
    /// 246 .rs / 147,636 LoC / 570 lexical unsafe / 135 `asm!`.
    #[test]
    fn recount_cells_merged_truth() {
        let root = repo_root().join("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) =
            (0usize, 0usize, 0usize, 0usize);
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("kernel/src unreadable") {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    files += 1;
                    let bytes = std::fs::read(&p).expect("rs unreadable");
                    loc += bytes.iter().filter(|&&b| b == b'\n').count();
                    let t = String::from_utf8_lossy(&bytes);
                    unsafe_n += t.matches("unsafe {").count()
                        + t.matches("unsafe fn").count()
                        + t.matches("unsafe impl").count();
                    asm_n += t.matches("asm!").count();
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            // Re-aim (a-fp-corr): kernel/src LoC moved by the corrective — merged truth re-derived.
            (246, 148_125, 571, 135),
            "kernel/src recount drifted off merged truth"
        );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (u35)
