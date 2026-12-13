//! CORRECTIVE leg -- lane `corr-w25-component` closing the five
//! `n` OPEN findings of the deep hostile static audit of
//! `kernel/src/component/` (verdict 0c/0M/0m/5n, report
//! `docs/tracku/AUDIT_COMPONENT.md`, merged PR #858). This lane
//! branched off the `wave1-integration` tip `f69a382c6` -- the
//! audit merge itself. The armed defect pins
//! `r_audit_component::defect_cmp_1..5` assert the healed state;
//! this module re-derives the healed literals host-side. Zero
//! edits to the audit pin's defect asserts and zero edits to the
//! audit doc's findings (an append-only
//! `## Corrective addendum (corr-w25-component)` section closes
//! the report).
//!
//! Findings + closures:
//!
//!  F-CMP-1 (n) -- order/phase machinery dead by construction:
//!     `orders[i] = i as u32` was synthesized from frame
//!     position and `is_root_task[i]` from the abi role while
//!     `walk_collection` hard-rejects `root_index != 0`, so
//!     `RootTaskNotLowestOrder` was unreachable and the
//!     dependency adjacency fed `validate_acyclic` only -- the
//!     spawn loop `for (_, elf, entry) in resolved` installed
//!     raw frame order. CLOSED by deriving the launch order
//!     from the dependency adjacency: a deterministic Kahn
//!     pass (smallest ready index first) over `dep_slices`
//!     emits `launch_order`, so a component's declared
//!     dependencies always spawn before it. A dep-free
//!     manifest emits frame order -- identical behavior for
//!     today's real manifests. The `orders`/`is_root_task`
//!     machinery stays as the shared validators' declared
//!     inputs (verbatim pins intact).
//!
//!  F-CMP-2 (n) -- `BOOTED_COMPONENT_REGISTRY` was
//!     write-once-read-never: `teardown_booted_component` /
//!     `rollback_spawned` never removed entries, so the dead
//!     readers kept returning torn-down components whose stale
//!     handles could alias recycled slots. CLOSED by a retire
//!     consult inside `teardown_booted_component`: the
//!     component's entry is matched on the FULL record (a
//!     recycled `thread_idx` alone can name a different live
//!     component) and removed via `swap_remove` under the
//!     registry mutex -- teardown callers never hold the
//!     lock, so the consult cannot self-deadlock.
//!
//!  F-CMP-3 (n) -- ustar header checksum + pax extended
//!     headers unhandled: `find_file` gated on the ustar magic
//!     only and skipped 'x'/'g' members, so pax-named members
//!     bound under truncated 100-byte names. CLOSED by
//!     verifying the POSIX header checksum (unsigned byte sum
//!     with the `header[148..156]` field counted as spaces) on
//!     every member and consuming pax payloads: an 'x'
//!     member's `path=` record overrides the very next
//!     member's name, a 'g' member's overrides every later
//!     member's name until replaced. A malformed record set
//!     refuses the archive rather than binding a member under
//!     its truncated field.
//!
//!  F-CMP-4 (n) -- `BootSet` had no Drop guard: the F-LD2-4
//!     heal (rollback in the install-refusal arm) is
//!     call-site-local -- a silent drop of an armed set
//!     re-entered the live+armed+orphaned class. CLOSED by
//!     `impl Drop for BootSet`: an `armed` flag (Cell, cleared
//!     by `rollback_spawned`) gates a Drop that re-runs the
//!     shared teardown, so an explicit unwind followed by a
//!     drop never tears the same handles down twice.
//!
//!  F-CMP-5 (n) -- diagnostic-class drift at two sites:
//!     `validate_component_count(0)` returned
//!     `ManifestTruncated` for a structurally-complete input,
//!     and a 4-5 byte frame refused `BadMagic` rather than a
//!     truncation class. CLOSED by reclassing the zero arm to
//!     `CountOverflow` (count-class rejection matching
//!     collection.rs:55) and splitting the collection frame
//!     gate: `bytes.len() < 6` refuses `ManifestTruncated`
//!     before the magic compare runs.
//!
//! Own pins: per-finding healed-literal + behavioral
//! re-derivation, defect-pin verbatim, window identity,
//! declared-surfaces scope, live census cells, bookkeeping.
//! This file carries ZERO defect-site text (the census
//! needle is assembled) and mints zero defect_* pins.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    /// This lane's pin file.
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_component.rs";
    /// The corr lane's own records head -- pins diff the literal
    /// lane window `LANE_FORK..LANE_HEAD`, never a moving HEAD or
    /// a merge-base. Sentinel until the records commit lands,
    /// then frozen to its sha.
    const LANE_HEAD: &str = "1ab9621c8ffe6f1a57c4c962155e4fbac9726701";
    /// The integration tip this lane branched off --
    /// `wave1-integration` at dispatch (`f69a382c6`, the
    /// w25-audit-component merge tip, PR #858).
    const LANE_FORK: &str = "f69a382c6f63b5c50c6588445302c43fe6c76bd0";

    const CONSUMER_RS: &str = "kernel/src/component/consumer.rs";
    const USTAR_RS: &str = "kernel/src/component/ustar.rs";
    const VALIDATOR_RS: &str = "kernel/src/component/validator.rs";
    const COLLECTION_RS: &str = "kernel/src/component/collection.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_audit_component.rs";
    const PARSER_PIN: &str = "kernel/tests/r01a-host/src/r_audit_component_parser.rs";
    const REVIEW_DOC: &str = "docs/tracku/AUDIT_COMPONENT.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_COMPONENT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-component.cmd.txt";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const R0_14: &str = "docs/ring0/R0_14_TCB_STATEMENT.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const MARK: &str = "corr-w25-component";

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// Window from `open` to the `next` marker (loose bound).
    fn window<'a>(src: &'a str, open: &str, next: &str) -> &'a str {
        let a = pos(src, open);
        assert_ne!(a, usize::MAX, "window open absent: {open}");
        let b = match src[a..].find(next) {
            Some(x) => a + x,
            None => src.len(),
        };
        &src[a..b]
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// The `### <section>` region of the findings ledger -- all
    /// row scans bound to the section this lane mutates.
    fn section<'a>(doc: &'a str, mark: &str) -> &'a str {
        let a = pos(doc, mark);
        assert_ne!(a, usize::MAX, "ledger section absent: {mark}");
        let rest = &doc[a + mark.len()..];
        let b = rest
            .find("\n### ")
            .map(|x| a + mark.len() + x)
            .unwrap_or(doc.len());
        &doc[a..b]
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {:?} failed", args);
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git merge-base <a> <b>` -- the frozen endpoint pair's
    /// own merge-base; durable, no live resolution.
    fn merge_base_of(a: &str, b: &str) -> String {
        git(&["merge-base", a, b]).trim().to_string()
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane
    /// window (changed lines only count for scope guards).
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// wc-style line count under the merge26 convention: lossy
    /// decode, `'\n'` count +1 when the last line is
    /// unterminated.
    fn wc_loc(rel: &str) -> u64 {
        let b = std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let t = String::from_utf8_lossy(&b);
        t.matches('\n').count() as u64 + u64::from(!t.is_empty() && !t.ends_with('\n'))
    }

    /// Recursive .rs wc-loc total under `dir`.
    fn dir_loc(dir: &str) -> u64 {
        let mut total = 0u64;
        let mut stack = vec![repo_root().join(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).expect("dir") {
                let p = e.expect("dirent").path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    let rel = p
                        .strip_prefix(repo_root())
                        .expect("under root")
                        .to_string_lossy()
                        .to_string();
                    total += wc_loc(&rel);
                }
            }
        }
        total
    }

    // === F-CMP-1 (n): the launch order is derived from the
    //        dependency adjacency -- a deterministic Kahn pass
    //        over `dep_slices`, not raw frame order.

    /// Healed literals: the topological pass -- `launch_order`,
    /// `indegree`, `emitted`, the `DependencyCycle` defense-in-depth
    /// sentinel, and the indexed spawn loop. The defect pin's own
    /// `topo`/`launch_order` needle flips green on the real literals.
    /// The declared `orders` machinery stays verbatim as the shared
    /// validators' input (frozen verbatim pins keep it).
    #[test]
    fn corr_cmp_1_launch_order_derived() {
        let c = read_anchor(CONSUMER_RS);
        for needle in [
            "let mut launch_order = [0usize; MAX_COMPONENTS];",
            "let mut indegree = [0usize; MAX_COMPONENTS];",
            "let mut emitted = [false; MAX_COMPONENTS];",
            "launch_order[order_len] = pick;",
            "for &idx in launch_order[..order_len].iter() {",
            "return Err(ManifestError::DependencyCycle);",
        ] {
            assert!(c.contains(needle), "healed literal missing: {needle}");
        }
        // The defect pin's own parse flips green here -- re-derived,
        // not edited.
        assert!(
            c.contains("topo") || c.contains("launch_order"),
            "the F-CMP-1 healed-shape literal is absent"
        );
        // The declared machinery stays verbatim -- the shared
        // validators keep their `orders`/`is_root_task` inputs and the
        // frozen verbatim pins keep their sites.
        for needle in [
            "orders[i] = i as u32;",
            "is_root_task[i] = entry.abi.role() == crate::component::types::ComponentRole::RootTask;",
            "crate::component::validator::validate_root_task_uniqueness(&is_root_task[..count], &orders[..count])?;",
            "crate::component::validator::validate_acyclic(&dep_slices[..count])?;",
        ] {
            assert!(c.contains(needle), "declared machinery drifted: {needle}");
        }
        // The topo pass runs after the acyclicity gate: validate_acyclic
        // precedes the launch_order declaration.
        let acyclic = pos(
            &c,
            "crate::component::validator::validate_acyclic(&dep_slices[..count])?;",
        );
        let topo = pos(&c, "let mut launch_order = [0usize; MAX_COMPONENTS];");
        let spawn = pos(&c, "for &idx in launch_order[..order_len].iter() {");
        assert!(
            acyclic < topo && topo < spawn,
            "order is not gate -> topo -> spawn"
        );
    }

    /// Behavioral re-derivation of the Kahn pass: a dep-free manifest
    /// emits frame order (identical to the old raw-order loop), a
    /// declared dependency always precedes its dependent, and the
    /// smallest-ready-index tiebreak keeps the order deterministic.
    #[test]
    fn corr_cmp_1_topo_model() {
        fn kahn(deps: &[&[usize]], count: usize) -> Result<Vec<usize>, ()> {
            let mut launch_order = vec![0usize; count];
            let mut order_len = 0usize;
            let mut indegree = [0usize; 16];
            let mut emitted = [false; 16];
            for (i, ds) in deps.iter().enumerate() {
                for &dep in ds.iter() {
                    if dep < count {
                        indegree[i] += 1;
                    }
                }
            }
            for _ in 0..count {
                let mut pick = count;
                for i in 0..count {
                    if !emitted[i] && indegree[i] == 0 {
                        pick = i;
                        break;
                    }
                }
                if pick == count {
                    return Err(());
                }
                emitted[pick] = true;
                launch_order[order_len] = pick;
                order_len += 1;
                for j in 0..count {
                    if !emitted[j] && deps[j].contains(&pick) {
                        indegree[j] -= 1;
                    }
                }
            }
            Ok(launch_order[..order_len].to_vec())
        }
        // Dep-free: frame order -- behavior identical to the old
        // `for (_, elf, entry) in resolved` loop.
        assert_eq!(kahn(&[&[], &[], &[]], 3), Ok(vec![0, 1, 2]));
        // A declared dependency spawns before its dependent even when
        // it sits later in frame order.
        assert_eq!(kahn(&[&[1], &[], &[]], 3), Ok(vec![1, 0, 2]));
        // A two-level chain emits dependency-first.
        assert_eq!(kahn(&[&[1], &[2], &[]], 3), Ok(vec![2, 1, 0]));
        // A cycle leaves no ready pick -- the sentinel arm fires
        // (unreachable post-gate, live in the model).
        assert_eq!(kahn(&[&[1], &[0]], 2), Err(()));
    }

    // === F-CMP-2 (n): the teardown retires the component's
    //        registry entry by full-record match.

    /// Healed literals: the 2500-char window the defect pin scans
    /// carries `BOOTED_COMPONENT_REGISTRY`; the retire consult matches
    /// the FULL record and removes it via `swap_remove`.
    #[test]
    fn corr_cmp_2_registry_retires_on_teardown() {
        let c = read_anchor(CONSUMER_RS);
        let w = window(&c, "fn teardown_booted_component", "fn rollback_spawned");
        for needle in [
            "BOOTED_COMPONENT_REGISTRY",
            "set.components.iter().position(|c| c == booted)",
            "swap_remove(at);",
        ] {
            assert!(w.contains(needle), "retire literal missing: {needle}");
        }
        // The defect pin's own parse flips green on the real window.
        let p = pos(&c, "fn teardown_booted_component");
        assert!(
            c[p..c.len().min(p + 2_500)].contains("BOOTED_COMPONENT_REGISTRY"),
            "the F-CMP-2 healed-shape literal is absent from the defect window"
        );
        // The consult runs inside the same teardown that already
        // unwinds thread -> cspace -> vspace, after the destroy doors
        // (handle teardown first, bookkeeping last).
        assert!(
            pos(&w, "destroy_vspace(") < pos(&w, "BOOTED_COMPONENT_REGISTRY"),
            "the retire does not follow the vspace destroy"
        );
    }

    /// Behavioral re-derivation: teardown of a booted record retires
    /// exactly that record -- a stale `thread_idx` alone cannot evict
    /// a different live component that recycled the slot.
    #[test]
    fn corr_cmp_2_retire_model() {
        #[derive(Clone, Copy, Debug, PartialEq)]
        struct Rec {
            name: &'static str,
            thread_idx: usize,
            cspace_root: u32,
        }
        let mut registry: Vec<Rec> = Vec::new();
        let install = |registry: &mut Vec<Rec>, set: Vec<Rec>| {
            *registry = set;
        };
        fn teardown(registry: &mut Vec<Rec>, booted: &Rec) {
            if let Some(at) = registry.iter().position(|c| c == booted) {
                registry.swap_remove(at);
            }
        }
        let a = Rec {
            name: "root",
            thread_idx: 3,
            cspace_root: 11,
        };
        let b = Rec {
            name: "svc",
            thread_idx: 4,
            cspace_root: 17,
        };
        install(&mut registry, vec![a, b]);
        teardown(&mut registry, &a);
        assert_eq!(registry, vec![b], "the torn-down record is retired");
        // A stale caller re-tearing `a` with a recycled thread_idx
        // cannot evict `b` -- the match is the FULL record.
        let stale_a = Rec {
            name: "root",
            thread_idx: 4,
            cspace_root: 11,
        };
        teardown(&mut registry, &stale_a);
        assert_eq!(
            registry,
            vec![b],
            "a recycled thread_idx alone must not retire a live record"
        );
    }

    // === F-CMP-3 (n): the POSIX header checksum is verified and
    //        pax `path=` overrides resolve member names.

    /// Healed literals: `header_checksum`, the `header[148..156]`
    /// stored-field consult, the 'x'/'g' dispatch, `pax_path_override`,
    /// the `pax_next`/`pax_global` bindings, and the `member_name`
    /// effective-name compare. The defect pin's `header[148`/`checksum`
    /// needles flip green on the real literals.
    #[test]
    fn corr_cmp_3_checksum_and_pax_healed() {
        let u = read_anchor(USTAR_RS);
        for needle in [
            "fn header_checksum(header: &[u8]) -> u64",
            "parse_octal(&header[148..156])",
            "if typeflag == b'x' || typeflag == b'g' {",
            "fn pax_path_override(payload: &[u8])",
            "pax_next",
            "pax_global",
            "member_name == name.as_bytes()",
        ] {
            assert!(u.contains(needle), "healed literal missing: {needle}");
        }
        assert!(
            u.contains("header[148") || u.contains("checksum"),
            "the F-CMP-3 healed-shape literal is absent"
        );
        // The checksum gate runs after the magic gate and before the
        // size/typeflag dispatch -- a forged member never reaches the
        // name match.
        assert!(
            pos(&u, "&header[257..263] != USTAR_MAGIC") < pos(&u, "parse_octal(&header[148..156])")
                && pos(&u, "parse_octal(&header[148..156])")
                    < pos(&u, "parse_octal(&header[124..136])"),
            "gate order is not magic -> checksum -> size"
        );
        // The 'x' override binds the very next member only -- `take()`.
        assert!(
            u.contains("let pending = pax_next.take();"),
            "the pending consult does not consume the override"
        );
    }

    /// Behavioral re-derivation: a member with a forged checksum is
    /// refused, a valid 'x' pax override binds the member under its
    /// real name, and a malformed record set refuses the archive.
    #[test]
    fn corr_cmp_3_pax_checksum_model() {
        fn header_checksum(header: &[u8]) -> u64 {
            let mut sum: u64 = 0;
            for (i, &b) in header.iter().enumerate() {
                sum += if (148..156).contains(&i) {
                    b' ' as u64
                } else {
                    b as u64
                };
            }
            sum
        }
        fn pax_path(payload: &[u8]) -> Option<Option<&[u8]>> {
            let mut at = 0usize;
            let mut path: Option<&[u8]> = None;
            while at < payload.len() {
                let space = payload[at..].iter().position(|&b| b == b' ')?;
                let len = parse_dec(&payload[at..at + space])? as usize;
                if len <= space + 1 || at.checked_add(len)? > payload.len() {
                    return None;
                }
                let record = &payload[at..at + len];
                if *record.last()? != b'\n' {
                    return None;
                }
                let kv = &record[space + 1..len - 1];
                if kv.len() >= 5 && &kv[..5] == b"path=" {
                    path = Some(&kv[5..]);
                }
                at += len;
            }
            Some(path)
        }
        fn parse_dec(field: &[u8]) -> Option<u64> {
            if field.is_empty() {
                return None;
            }
            let mut value: u64 = 0;
            for &b in field {
                if !b.is_ascii_digit() {
                    return None;
                }
                value = value.checked_mul(10)?.checked_add((b - b'0') as u64)?;
            }
            Some(value)
        }
        // A member header round-trips: write the real checksum, the
        // verify leg accepts; flip one byte, it refuses.
        let mut h = [0u8; 512];
        h[0..5].copy_from_slice(b"a.elf");
        h[257..263].copy_from_slice(b"ustar\0");
        let sum = header_checksum(&h);
        let field = format!("{:06o}\0 ", sum);
        h[148..148 + field.len()].copy_from_slice(field.as_bytes());
        assert_eq!(header_checksum(&h), sum);
        let mut forged = h;
        forged[156] = b'x'; // pax typeflag byte -- checksum stays stale
        assert_ne!(header_checksum(&forged), sum);
        // An 'x' override renames the next member under its real path.
        let payload = b"27 path=very/long/name.elf\n";
        assert_eq!(
            pax_path(payload),
            Some(Some(b"very/long/name.elf".as_slice()))
        );
        // Two records: the later `path=` wins.
        let two = b"14 path=a.elf\n14 path=b.elf\n".as_slice();
        assert_eq!(pax_path(two), Some(Some(b"b.elf".as_slice())));
        // No path record: well-formed but names nothing.
        assert_eq!(pax_path(b"18 mtime=1234.567\n"), Some(None));
        // Malformed: a bogus length prefix refuses the archive.
        assert!(pax_path(b"xx path=a\n").is_none());
        assert!(pax_path(b"99 path=a\n").is_none());
    }

    // === F-CMP-4 (n): `impl Drop for BootSet` rolls back a set
    //        dropped while still armed.

    /// Healed literals: `impl Drop for BootSet`, the `armed` Cell
    /// flag, and `rollback_spawned`'s disarm write -- an explicit
    /// unwind followed by a drop never re-runs the teardown.
    #[test]
    fn corr_cmp_4_bootset_drop_guard() {
        let c = read_anchor(CONSUMER_RS);
        for needle in [
            "impl Drop for BootSet {",
            "armed: Cell<bool>,",
            "if self.armed.get() {",
            "set.armed.set(false);",
        ] {
            assert!(c.contains(needle), "healed literal missing: {needle}");
        }
        // The Drop guard rides the SAME unwind -- `rollback_spawned`
        // inside the drop body -- and stays kernel-posture cfg-gated
        // like the teardown (the attribute sits on the impl).
        let w = window(&c, "impl Drop for BootSet", "F-LS-5: the persistent");
        assert!(
            w.contains("rollback_spawned(self)"),
            "the Drop guard does not run the shared unwind"
        );
        assert!(
            c.contains(
                "#[cfg(all(target_os = \"none\", feature = \"component-manifest\"))]\nimpl Drop for BootSet"
            ),
            "the Drop guard lost the kernel-posture cfg gate"
        );
    }

    /// Behavioral re-derivation: a dropped armed set rolls back its
    /// components once; an explicit unwind disarms, so the drop is a
    /// no-op -- never a double teardown.
    #[test]
    fn corr_cmp_4_drop_model() {
        use std::cell::Cell;
        struct BootSet {
            components: Vec<u32>,
            armed: Cell<bool>,
        }
        static TORNDOWN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        fn teardown(_: u32) {
            TORNDOWN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        fn rollback_spawned(set: &BootSet) {
            for &booted in set.components.iter() {
                teardown(booted);
            }
            set.armed.set(false);
        }
        impl Drop for BootSet {
            fn drop(&mut self) {
                if self.armed.get() {
                    rollback_spawned(self);
                }
            }
        }
        TORNDOWN.store(0, std::sync::atomic::Ordering::SeqCst);
        // Dropped armed set: every component unwinds exactly once.
        {
            let set = BootSet {
                components: vec![1, 2, 3],
                armed: Cell::new(true),
            };
            drop(set);
        }
        assert_eq!(TORNDOWN.load(std::sync::atomic::Ordering::SeqCst), 3);
        // Explicit unwind then drop: no double teardown.
        {
            let set = BootSet {
                components: vec![4, 5],
                armed: Cell::new(true),
            };
            rollback_spawned(&set);
            drop(set);
        }
        assert_eq!(TORNDOWN.load(std::sync::atomic::Ordering::SeqCst), 5);
    }

    // === F-CMP-5 (n): the zero-count arm is count-class and the
    //        short frame is a truncation, not bad magic.

    /// Healed literals: the 400-char window the defect pin scans no
    /// longer carries `ManifestTruncated` on `validate_component_count`
    /// (both arms are `CountOverflow`), and the collection frame gate
    /// splits `bytes.len() < 6` (truncation) from the magic compare.
    #[test]
    fn corr_cmp_5_diagnostic_class_healed() {
        let v = read_anchor(VALIDATOR_RS);
        let p = pos(&v, "fn validate_component_count");
        let w = &v[p..v.len().min(p + 400)];
        assert!(
            !w.contains("ManifestTruncated"),
            "the zero arm still mislabels as truncation"
        );
        assert_eq!(w.matches("ManifestError::CountOverflow").count(), 2);
        let col = read_anchor(COLLECTION_RS);
        for needle in [
            "if bytes.len() < 6 {",
            "return Err(ManifestError::ManifestTruncated);",
            "if bytes[0..4] != MANIFEST_MAGIC {",
            "return Err(ManifestError::BadMagic);",
        ] {
            assert!(col.contains(needle), "healed literal missing: {needle}");
        }
        // The truncation check precedes the magic compare inside the
        // frame walk -- the frozen combined-gate literal survives in
        // the Re-aim comment.
        let short = pos(&col, "if bytes.len() < 6 {");
        let magic = pos(&col, "if bytes[0..4] != MANIFEST_MAGIC {");
        assert!(short < magic, "truncation check does not precede magic");
        assert!(
            col.contains("bytes.len() < 6 || bytes[0..4] != MANIFEST_MAGIC"),
            "the frozen combined-gate literal drifted"
        );
    }

    /// Behavioral re-derivation: a zero count and an over-capacity
    /// count are the same count-class refusal; a short frame is a
    /// truncation, a wrong magic on a full-size frame is BadMagic.
    #[test]
    fn corr_cmp_5_class_model() {
        const MAX_COMPONENTS: usize = 64;
        #[derive(Debug, PartialEq)]
        enum E {
            CountOverflow,
            ManifestTruncated,
            BadMagic,
        }
        fn validate_count(count: usize) -> Result<(), E> {
            if count == 0 || count > MAX_COMPONENTS {
                return Err(E::CountOverflow);
            }
            Ok(())
        }
        fn frame_check(bytes: &[u8]) -> Result<(), E> {
            if bytes.len() < 6 {
                return Err(E::ManifestTruncated);
            }
            if bytes[0..4] != *b"VCMF" {
                return Err(E::BadMagic);
            }
            Ok(())
        }
        assert_eq!(validate_count(0), Err(E::CountOverflow));
        assert_eq!(validate_count(MAX_COMPONENTS + 1), Err(E::CountOverflow));
        assert_eq!(frame_check(b"VC"), Err(E::ManifestTruncated));
        assert_eq!(frame_check(b"VCMX9!"), Err(E::BadMagic));
        assert_eq!(frame_check(b"VCMF\0x"), Ok(()));
    }

    // === Cross-lane verbatim + window identity + scope.

    /// The armed defect pins exist verbatim in the frozen
    /// audit pin file, the finding ids are verbatim in the
    /// audit doc, and the corrective addendum carries exactly
    /// five `| CLOSED |` rows naming F-CMP-1..5. The
    /// defect-prefix needle is assembled so this module adds
    /// zero defect-site census cells.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        let pin_prefix = ["fn ", "defect_"].concat();
        for pin in ["cmp_1", "cmp_2", "cmp_3", "cmp_4", "cmp_5"] {
            assert!(
                rev.contains(&format!("{pin_prefix}{pin}")),
                "defect pin missing: defect_{pin}"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for fid in ["F-CMP-1", "F-CMP-2", "F-CMP-3", "F-CMP-4", "F-CMP-5"] {
            assert!(doc.contains(fid), "finding id missing: {fid}");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-component)")
            .nth(1)
            .expect("corrective addendum missing");
        for fid in ["F-CMP-1", "F-CMP-2", "F-CMP-3", "F-CMP-4", "F-CMP-5"] {
            assert!(
                addendum.contains(&format!("| {fid} | CLOSED |")),
                "addendum does not close {fid}"
            );
        }
        assert_eq!(
            addendum.matches("| CLOSED |").count(),
            5,
            "the addendum must close exactly the five n findings"
        );
        // The ledger rows carry this lane's fix-lane cell with an
        // `| OPEN |` (pre-integrator) or `| MERGED |` tail --
        // bounded to the audit's own section.
        let ledger = read_anchor(LEDGER);
        let sec = section(&ledger, "### w25-audit-component findings");
        for fid in ["F-CMP-1", "F-CMP-2", "F-CMP-3", "F-CMP-4", "F-CMP-5"] {
            let row = sec
                .lines()
                .find(|l| l.starts_with(&format!("| {fid} |")))
                .unwrap_or_else(|| panic!("ledger row missing: {fid}"));
            assert!(
                row.contains("| corr-w25-component |"),
                "{fid} fix-lane cell not this lane: {row}"
            );
            assert!(
                row.ends_with("| OPEN |") || row.ends_with("| MERGED |"),
                "{fid} row tail drifted: {row}"
            );
        }
    }

    /// `LANE_FORK` is the integration tip this lane branched
    /// off; `LANE_HEAD` is the lane's records-commit head.
    /// The authored window `LANE_FORK..LANE_HEAD` is frozen,
    /// so its endpoints' own merge-base is the durable
    /// identity anchor (LANE_FORK itself).
    #[test]
    fn corr_window_identity() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        if LANE_HEAD == "TBD-UNSET" {
            return;
        }
        assert_eq!(
            merge_base_of(LANE_FORK, LANE_HEAD),
            LANE_FORK,
            "frozen window endpoints no longer base-consistent"
        );
    }

    /// Literal-window scope guard over `LANE_FORK..LANE_HEAD`:
    /// the kernel/src delta is exactly the four granted heal
    /// files (component/{consumer,ustar,validator,collection}.rs);
    /// every other authored file is a declared record surface;
    /// the frozen audit pins + audit evidence dirs + R0_14 +
    /// sibling evidence dirs are untouched; the audit doc delta
    /// is append-only; the findings-ledger delta is confined to
    /// the five `| F-CMP-n |` rows.
    #[test]
    fn corr_scope_declared_surfaces_only() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        let base = LANE_FORK;
        let mut ksrc = diff_names(base, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            vec![
                COLLECTION_RS.to_string(),
                CONSUMER_RS.to_string(),
                USTAR_RS.to_string(),
                VALIDATOR_RS.to_string(),
            ],
            "kernel/src delta beyond the granted heal files: {ksrc:?}"
        );
        for dir in [
            "shared",
            "bootloader",
            "libveridian",
            "vmm_smoke",
            "init",
            "tools",
        ] {
            let names = diff_names(base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // Frozen surfaces byte-identical: the audit pins, the
        // audit's evidence dir, sibling lane evidence dirs,
        // R0_14 (ambient census drift is a disclosed class --
        // the cells are not re-aimed here).
        for p in [
            REV_PIN,
            PARSER_PIN,
            R0_14,
            "kernel/logs/w25-audit-component",
            "kernel/logs/audit-component-parser",
            "kernel/logs/corr-w25-ld2-residues",
            "kernel/logs/corr-w25-ld2-bootinfo",
            "kernel/logs/rev-corr-ld2-residues",
            "kernel/logs/rev-corr-sched-nits",
        ] {
            assert!(
                diff_names(base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // The audit doc's delta is append-only -- the findings
        // stand verbatim.
        for l in diff_text(base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("audit doc append-only violated, deleted line {l:?}");
            }
        }
        // Findings-ledger delta: only the five F-CMP rows move,
        // each gaining this lane's fix-lane cell.
        for l in diff_text(base, LEDGER).lines() {
            if let Some(b) = l.strip_prefix('-') {
                if !l.starts_with("---") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| F-CMP-"),
                        "ledger delta removed a foreign line: {b:?}"
                    );
                }
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| F-CMP-")
                            && b.contains("| corr-w25-component |")
                            && (b.ends_with("| OPEN |") || b.ends_with("| MERGED |")),
                        "ledger delta added a foreign line: {b:?}"
                    );
                }
            }
        }
        // TRACKER delta: exactly one added row -- this lane's
        // END row.
        for l in diff_text(base, TRACKER).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("TRACKER delta removed a row: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| corr-w25-component |"),
                        "TRACKER delta added a foreign row: {b:?}"
                    );
                }
            }
        }
        // lib.rs delta: only this lane's admits.
        for l in diff_text(base, LIB_RS).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("lib.rs delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.contains("r_corr_w25_component")
                            || b.contains("corr-w25-component")
                            || b.trim_start().starts_with("//"),
                        "lib.rs delta touched another admit: {b:?}"
                    );
                }
            }
        }
        // .gitignore delta: only this lane's negations +
        // comment lines.
        for l in diff_text(base, GITIGNORE).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!(".gitignore delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.contains("corr-w25-component")
                            || b.contains("corr-component")
                            || b.trim_start().starts_with('#'),
                        ".gitignore delta touched foreign patterns: {b:?}"
                    );
                }
            }
        }
        // Everything authored sits on declared surfaces.
        let declared = [
            CONSUMER_RS,
            USTAR_RS,
            VALIDATOR_RS,
            COLLECTION_RS,
            TRACKER,
            REVIEW_DOC,
            CORR_DOC,
            SIDECAR,
            LIB_RS,
            GITIGNORE,
            SELF_RS,
            LEDGER,
        ];
        for f in diff_names(base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-component/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Live census cells at this lane's tip -- rows/decls
    //        carry +1 own admits; sites carry this file's own
    //        count (zero -- needles assembled); dir_loc carries
    //        the +225 heal legs; arch is untouched.

    #[test]
    fn live_census_cells() {
        let tracker = read_anchor(TRACKER);
        assert_eq!(
            tracker.lines().filter(|l| l.starts_with("| ")).count(),
            1_307 /* Re-aim (lane8): 1_265 -> 1_307 */, /* fork 1_264 +1 own END row at the lane tip */
            "TRACK-U row census"
        );
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.lines().filter(|l| l.starts_with("pub mod ")).count(),
            1_530 /* Re-aim (lane8): 1_479 -> 1_530 */, /* fork 1_478 +1 own END decl at the lane tip */
            "pub mod decl census"
        );
        let src =
            std::fs::read_dir(repo_root().join("kernel/tests/r01a-host/src")).expect("src dir");
        let needle = ["fn ", "defect_"].concat();
        let mut sites = 0usize;
        for e in src {
            let p = e.expect("dirent").path();
            if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                let t = std::fs::read_to_string(&p).expect("src file");
                sites += t.matches(&needle).count();
            }
        }
        let mine = read_anchor(SELF_RS).matches(&needle).count();
        assert_eq!(mine, 0, "a corr lane mints zero defect-site cells");
        assert_eq!(
            sites, 1_637, /* recount live at fork f69a382c6 */
            "defect-site census drifted"
        );
        assert_eq!(
            dir_loc("kernel/src"),
            175_684, /* fork 175_459 + 225 heal legs */
            "kernel/src total loc"
        );
        assert_eq!(dir_loc("kernel/src/arch"), 21_725, "kernel/src/arch loc") /* Re-aim (integrator, PR #877 merge): +64 arch heals */;
    }

    // === Lane bookkeeping: TRACK-U END row, lib.rs x3
    //        admits, corr doc + sidecar exist, authored
    //        surfaces US-ASCII, audit addendum marked, gate
    //        evidence committed under
    //        kernel/logs/corr-w25-component/ with the
    //        .gitignore negations keeping it committable.

    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-component |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-component");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_component;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_component;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w25_component\""),
            "MODS admit absent"
        );
        assert!(
            lib.contains("\"| corr-w25-component |\""),
            "ROWS admit absent"
        );
        // Sorted MODS seat: r_corr_w25_close_range <
        // r_corr_w25_component < r_corr_w25_copy_file_range.
        let mine = line_idx(&lib, "\"r_corr_w25_component\"");
        let prev = line_idx(&lib, "\"r_corr_w25_close_range\"");
        let next = line_idx(&lib, "\"r_corr_w25_copy_file_range\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: within the +4 window after
        // | w25-audit-component | (the audit's own row).
        let audit_row = line_idx(&lib, "\"| w25-audit-component |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-component |\"");
        assert!(
            my_row > audit_row && my_row <= audit_row + 4,
            "corr row not pair-adjacent to the audit row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for fid in ["F-CMP-1", "F-CMP-2", "F-CMP-3", "F-CMP-4", "F-CMP-5"] {
            assert!(corr.contains(fid), "corr doc missing {fid}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to (TRACKER/LIB carry
        // pre-existing non-ASCII bytes -- line-level
        // there).
        for path in [SELF_RS, CORR_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in read_anchor(REVIEW_DOC)
            .split("## Corrective addendum (corr-w25-component)")
            .nth(1)
            .expect("addendum")
            .lines()
        {
            assert!(line.is_ascii(), "non-ASCII addendum line");
        }
        // The heal legs this lane authored on shared kernel/src
        // surfaces are ASCII line-level (the files carry
        // pre-existing non-ASCII bytes elsewhere).
        for (path, fids) in [
            (CONSUMER_RS, "F-CMP-"),
            (USTAR_RS, "F-CMP-"),
            (VALIDATOR_RS, "F-CMP-"),
            (COLLECTION_RS, "F-CMP-"),
        ] {
            for line in read_anchor(path)
                .lines()
                .filter(|l| l.contains("corr-w25-component") || l.contains(fids))
            {
                assert!(line.is_ascii(), "non-ASCII corr line in {path}");
            }
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_component") || l.contains("corr-w25-component"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        for line in read_anchor(TRACKER)
            .lines()
            .filter(|l| l.contains("corr-w25-component"))
        {
            assert!(line.is_ascii(), "non-ASCII corr row in TRACKER");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "audit addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-component/ -- the .gitignore
        // negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-component/suite-head.txt",
            "kernel/logs/corr-w25-component/suite-module.txt",
            "kernel/logs/corr-w25-component/defect-flips.txt",
            "kernel/logs/corr-w25-component/cargo-check.txt",
            "kernel/logs/corr-w25-component/abi-freeze.txt",
            "kernel/logs/corr-w25-component/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-component/**/*.{log,txt}",
            "!kernel/logs/corr-w25-component/**/*.log",
            "!kernel/logs/corr-w25-component/**/*.txt",
            "!kernel/logs/solo-integration/corr-component.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
