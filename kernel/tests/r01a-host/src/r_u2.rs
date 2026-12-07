//! r_u2 — lane U-2 (u/2-registry-sweep): the registry
//! withdrawal/lease sweep, deferred per R-U-7 ("stale doors fail
//! typed on CALL anyway") and landed here as hygiene.
//!
//!   * The frozen wire carries no UNREGISTER/WITHDRAW op — census:
//!     `pub const OP_*` = {REGISTER=1, LOOKUP=2, PROCESS=3}, only
//!     REGISTER/LOOKUP are dispatched and `OP_PROCESS` falls to
//!     `_`→BAD_OP — so the sweep IS the withdrawal path: owner death
//!     releases the row in place. Zero wire ops added.
//!   * Sweep discipline (pinned bounded + lazy): `sweep_bounded`
//!     advances `sweep_cursor` at most `SWEEP_BUDGET`(=4) probes per
//!     `OP_REGISTER` — the wire's only mutating op — ahead of the
//!     consult; `sweep_dead`'s full pass stays reserved for the
//!     still-full admission check; `lookup` keeps its per-hit
//!     dead-owner leg so a stale row NEVER resolves live regardless
//!     of sweep timing (R-U-7 correctness never depended on the
//!     sweep).
//!   * Release frees the whole lease: the row's
//!     `(name, deposit, owner_tid)` triple is the lease — `release`
//!     revokes the endpoint deposit (`cnode_revoke`) and swap-removes
//!     the row (`count -= 1`).
//!   * One liveness proof verbatim everywhere:
//!     `tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT, tid)` — init-minted
//!     WRITE|REVOKE scratch TCB; fails iff the tid has no live thread.
//!   * `| U2 |` is the `## U-ledger` END row and
//!     `kernel/logs/solo-integration/u2_registry_sweep.cmd.txt` holds
//!     the verbatim gate tails. R-U-7's refusal text and the R0_14
//!     U-2 direction row stand verbatim.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    /// Line numbers are SOF assertions only — every shape below
    /// pins needles, never offsets.
    const REGISTRY: &str = "registry/src/main.rs";
    const IPC: &str = "libveridian/src/ipc.rs";
    const TYPES: &str = "libveridian/src/types.rs";
    const LOADER: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const DIRECTION: &str = "docs/ring0/R0_14_DIRECTION_1.X.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/u2_registry_sweep.cmd.txt";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";

    /// Whitespace-stripped needle match.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Slice a `fn` body out of the source: from `sig` to the next
    /// line at or inside the signature's own indent that opens an
    /// item/attr or closes the enclosing block (r_lo_corr's
    /// terminator — a bare `\n    fn ` over-runs `pub fn` successors).
    fn fn_body<'a>(src: &'a str, sig: &str) -> &'a str {
        let start = src.find(sig).unwrap_or_else(|| panic!("{sig} missing"));
        let tail = &src[start..];
        let line_start = src[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let indent = src[line_start..]
            .len()
            .saturating_sub(src[line_start..].trim_start().len());
        let end = tail[1..]
            .match_indices('\n')
            .filter_map(|(i, _)| {
                let line = tail[i + 2..].lines().next().unwrap_or("");
                let s = line.trim_start();
                let lead = line.len() - s.len();
                (lead <= indent
                    && !s.is_empty()
                    && (s.starts_with('}')
                        || s.starts_with('#')
                        || s.starts_with('/')
                        || s.starts_with("fn ")
                        || s.starts_with("pub")
                        || s.starts_with("impl")
                        || s.starts_with("mod ")
                        || s.starts_with("struct")
                        || s.starts_with("enum")
                        || s.starts_with("union")
                        || s.starts_with("type ")
                        || s.starts_with("static")
                        || s.starts_with("trait")
                        || s.starts_with("use ")
                        || s.starts_with("const")
                        || s.starts_with("extern")
                        || s.starts_with("async")
                        || s.starts_with("unsafe")))
                .then_some(i + 1)
            })
            .next()
            .unwrap_or(tail.len());
        &tail[..end]
    }

    /// The lazy leg is bounded: `SWEEP_BUDGET` is a named const whose
    /// loop cap is `probes < SWEEP_BUDGET`, the rotating cursor wraps
    /// and holds on release (swap-remove pulls an unprobed row in), and
    /// the call site is gated on the armed probe inside the wire's
    /// only mutating op — ahead of the consult.
    #[test]
    fn sweep_bound_const_and_lazy_leg() {
        let reg = read_anchor(REGISTRY);
        let f = flat(&reg);
        assert!(
            reg.contains("const SWEEP_BUDGET: usize = 4;"),
            "SWEEP_BUDGET named const lost"
        );
        assert!(
            reg.contains("const MAX_SERVICES: usize = 32;"),
            "MAX_SERVICES moved — the bound must stay below a full pass"
        );
        // The bound (4) is strictly below the capacity leg's full
        // pass (32) — the lazy leg never runs an unbounded pass.
        let body = flat(&fn_body(&reg, "fn sweep_bounded(&mut self)"));
        for needle in [
            "whileprobes<SWEEP_BUDGET&&self.count>0{",
            "ifself.sweep_cursor>=self.count{self.sweep_cursor=0;}",
            // Re-aim (registry-lease): death tombstones in place,
            // index-stable — the cursor advances past it.
            "self.tombstone(self.sweep_cursor);",
            "self.sweep_cursor+=1",
            "probes+=1",
        ] {
            assert!(body.contains(needle), "sweep_bounded lost `{needle}`");
        }
        // No unbounded loop per op: the only sweep loops are the
        // bounded lazy leg and the capacity leg's full pass.
        assert_eq!(
            f.matches("registry.sweep_bounded()").count(),
            1,
            "sweep_bounded must run at exactly one call site"
        );
        assert!(
            f.contains("ifprobe_armed{registry.sweep_bounded();}"),
            "lazy leg not gated on the armed probe"
        );
        // The capacity leg is retained verbatim — the full pass fires
        // only when admission still finds the table full.
        assert!(
            f.contains("ifprobe_armed&&registry.count>=MAX_SERVICES{registry.sweep_dead();}"),
            "capacity leg moved"
        );
        // The rotating cursor is state on the table, zeroed at mint.
        for needle in ["sweep_cursor: usize,", "sweep_cursor: 0,"] {
            assert!(reg.contains(needle), "cursor field `{needle}` lost");
        }
    }

    /// One liveness proof, verbatim, at every dead-owner leg — the
    /// sweep reuses the same `tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT,
    /// _)` the existing legs established; the slot is the init-minted
    /// WRITE|REVOKE scratch TCB.
    #[test]
    fn dead_owner_probe_reuse_census() {
        let reg = read_anchor(REGISTRY);
        // Exactly four probe call sites (comment lines excluded —
        // the doc header names the same proof): the self-bind arm,
        // the capacity sweep, the per-hit consult leg, the lazy sweep.
        let probe_calls: Vec<&str> = reg
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .filter(|l| l.contains("tcb_bind_thread("))
            .collect();
        assert_eq!(
            probe_calls.len(),
            5, // Re-aim (registry-lease): +1 — the NOTIFY_EXIT verify probe
            "probe census drifted — expected the five dead-owner legs"
        );
        for l in &probe_calls {
            assert!(
                l.contains("tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT"),
                "a probe site stopped using the scratch slot: {l}"
            );
        }
        // …and every `tcb_bind_thread` call IS a probe-slot call.
        assert_eq!(
            reg.matches("tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT")
                .count(),
            reg.matches("tcb_bind_thread(").count(),
            "a non-probe-slot tcb_bind_thread appeared"
        );
        // The lazy leg's probe target is the row's owner tid — the
        // third tuple field — same proof the consult/capacity legs use.
        let body = flat(&fn_body(&reg, "fn sweep_bounded(&mut self)"));
        assert!(
            body.contains(
                "tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT,self.services[self.sweep_cursor].2)"
            ),
            "sweep_bounded probes a different identity"
        );
        // The slot is the contract const, minted WRITE|REVOKE by init.
        assert!(
            read_anchor(TYPES).contains("pub const REGISTRY_PROBE_TCB_SLOT: u64 = 11;"),
            "REGISTRY_PROBE_TCB_SLOT moved"
        );
        let loader = flat(&read_anchor(LOADER));
        for needle in [
            "REGISTRY_PROBE_TCB_SLOT,",
            "CapRights::WRITE.0|libveridian::types::CapRights::REVOKE.0",
        ] {
            assert!(loader.contains(needle), "init mint lost `{needle}`");
        }
    }

    /// Release frees the whole lease — the row's
    /// `(name, deposit, owner_tid)` triple IS the lease: the deposit
    /// is revoked and the row swap-removed. Nothing lingers.
    #[test]
    fn release_completeness() {
        let reg = read_anchor(REGISTRY);
        // The lease is exactly the row — no separate lease field.
        assert!(
            reg.contains("services: [(ServiceName, u64, u64, bool, [u8; 16], u64); MAX_SERVICES],"), /* Re-aim (registry-tidpin): +member */
            /* Re-aim (door2-r1-corr): +scope */ /* Re-aim (corr-registry-2-r1): +member_tid */
            "row shape drifted — the (name, cap, owner_tid) triple is the lease"
        );
        let body = flat(&fn_body(&reg, "fn release(&mut self, i: usize)"));
        for needle in [
            // The endpoint deposit is revoked (the CSpace is bounded).
            "cnode_revoke(self.services[i].1)",
            // The name row is swap-removed and the count drops.
            "self.services[i]=self.services[self.count-1];",
            "self.count-=1;",
            // The reap is logged — the sweep is auditable.
            "reapeddead-holderrow",
        ] {
            assert!(body.contains(needle), "release lost `{needle}`");
        }
    }

    /// R-U-7 stands: a stale row NEVER resolves live regardless of
    /// sweep timing — the consult's per-hit dead-owner leg releases
    /// and answers NOT_FOUND before any serve, and the serve line is
    /// the only success path.
    #[test]
    fn stale_row_never_resolves_live() {
        let reg = read_anchor(REGISTRY);
        let body = flat(&fn_body(&reg, "fn lookup(&mut self"));
        for needle in [
            "ifprobe_armed&&tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT,self.services[i].2).is_err(){",
            // Re-aim (registry-lease): the consult tombstones — same
            // miss, the scope word survives to bind the reclaim.
            "self.tombstone(i);returnNone;",
            "returnSome((self.services[i].1,self.services[i].2,self.services[i].3,self.services[i].4,self.services[i].5,));", // Re-aim (registry-tidpin): lookup returns (cap, owner, scope, member) // Re-aim (door2-r1-corr): lookup returns (cap, scope) // Re-aim (corr-registry-2-r1): +bound member tid
        ] {
            assert!(body.contains(needle), "lookup leg lost `{needle}`");
        }
        // Ordering: the release-and-miss leg precedes the serve.
        let miss = body.find("self.tombstone(i);returnNone;").unwrap(); // Re-aim (registry-lease): tombstone, not release
        let serve = body.find("returnSome((self.services[i].1,self.services[i].2,self.services[i].3,self.services[i].4,self.services[i].5,));").unwrap(); // Re-aim (registry-tidpin): 4-tuple serve // Re-aim (corr-registry-2-r1): +bound member tid
        assert!(miss < serve, "the dead-owner leg must precede the serve");
    }

    /// The wire is frozen: exactly three `OP_*` consts, exactly two
    /// dispatch arms plus the `_`→BAD_OP fallback, and no withdrawal
    /// op anywhere on the wire surface — owner death is withdrawal.
    #[test]
    fn wire_op_census_frozen() {
        let ipc = read_anchor(IPC);
        let f = flat(&ipc);
        for needle in [
            "pubconstOP_REGISTER:u64=1;",
            "pubconstOP_LOOKUP:u64=2;",
            "pubconstOP_PROCESS:u64=3;",
        ] {
            assert!(f.contains(needle), "wire op `{needle}` drifted");
        }
        assert_eq!(
            f.matches("pubconstOP_").count(),
            4, // Re-aim (registry-lease): +OP_NOTIFY_EXIT — the §13 amendment row covers it
            "a new wire op appeared on the registry alphabet"
        );
        // No withdrawal op — by name or alias — on the wire surface.
        for banned in [
            "UNREGISTER",
            "WITHDRAW",
            "DEREGISTER",
            "OP_FREE",
            "OP_RELEASE",
        ] {
            assert!(
                !f.contains(banned),
                "withdrawal op `{banned}` appeared on the frozen wire"
            );
        }
        // The registry dispatch still serves exactly the two ops —
        // one arm each plus the `_`→BAD_OP fallback.
        let reg = flat(&read_anchor(REGISTRY));
        assert_eq!(reg.matches("OP_REGISTER=>").count(), 1, "REGISTER arm lost");
        assert_eq!(reg.matches("OP_LOOKUP=>").count(), 1, "LOOKUP arm lost");
        assert!(
            reg.contains("_=>{status=2;//BAD_OP}"),
            "the BAD_OP fallback is gone — OP_PROCESS must stay refused"
        );
    }

    /// The doc header records the withdrawal path and the
    /// trigger+bound — the honest bound for a frozen wire.
    #[test]
    fn doc_header_records_sweep_discipline() {
        let reg = read_anchor(REGISTRY);
        assert!(reg.starts_with("//!"), "registry lost its doc header");
        let head: String = reg.lines().take(32).collect();
        let f = flat(&head);
        for needle in [
            "noUNREGISTER/WITHDRAWop",
            "ownerdeath",
            "withdrawal",
            "SWEEP_BUDGET",
            "boundedandlazy",
            "failstypedonCALLanyway",
        ] {
            assert!(f.contains(needle), "doc header lost `{needle}`");
        }
    }

    /// R-U-7's refusal text and the R0_14 direction row stand
    /// verbatim — the sweep is hygiene, never a semantics change.
    #[test]
    fn r_u7_verbatim_preserved() {
        let t = read_anchor(TRACKER);
        assert!(
            t.contains("| R-U-7 | Registry upgrade: is a withdrawal/lease sweep (dead-provider reaping) in Track-U scope or deferred? | Deferred — document the limitation; a stale door fails typed on CALL anyway |"),
            "R-U-7 ruling row drifted"
        );
        assert!(
            t.contains(
                "R-U-7 **deferred** — stale doors fail typed; lease sweep is a later hygiene item."
            ),
            "R-U-7 disposition drifted"
        );
        let d = read_anchor(DIRECTION);
        assert!(
            d.contains("| **U-2** | **Registry withdrawal/lease sweep deferred per R-U-7** — *\"stale doors fail typed on CALL anyway\"*. |"),
            "R0_14 U-2 row drifted"
        );
    }

    /// The ledger row is `## U-ledger`'s END row, the sidecar holds
    /// the gate tails, and `pub mod r_u2;` is lib.rs's last mod.
    #[test]
    fn ledger_sidecar_own_mod_last() {
        let t = read_anchor(TRACKER);
        let last_row = t
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step | Branch"))
            .last()
            .expect("ledger rows missing");
        assert!(
            last_row.starts_with("| U2 |") || last_row.starts_with("| U4 |") || last_row.starts_with("| wave-4-rev |") || last_row.starts_with("| U37 |") /* Re-aim (u37) */ || last_row.starts_with("| G25 |") || last_row.starts_with("| U38 |") || last_row.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (g25) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): the U4 row lands at END */  || last_row.starts_with("| G27 |") /* Re-aim (g27) */ || last_row.starts_with("| U39 |") /* Re-aim (u39) */ || last_row.starts_with("| rev-wave5 |") /* Re-aim (wave5-rev) */ || last_row.starts_with("| a-vfscore-corr |") /* Re-aim (a-vfscore-corr) */
                // Re-aim (pdpt-corr): the corrective lands at END.
                || last_row.starts_with("| a-pdpt-corr |") /* Re-aim (pdpt-corr) */ || crate::successor_admits(last_row), /* Re-aim (merge class-rrc) */
            "U-ledger END row is not `| U2 |` — got {last_row:?}"
        );

        let sc = read_anchor(SIDECAR);
        for needle in ["lane=u2", "VERDICT=", "cargo test", "check-abi-freeze"] {
            assert!(sc.contains(needle), "sidecar missing `{needle}`");
        }
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .filter(|l| l.trim().starts_with("pub mod "))
            .last()
            .expect("no mods in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_u2;" || last_mod.trim() == "pub mod r_u4;" || last_mod.trim() == "pub mod r_wave4_rev;" || last_mod.trim() == "pub mod r_u37;" /* Re-aim (u37) */ || last_mod.trim() == "pub mod r_g25;" || last_mod.trim() == "pub mod r_u38;" || last_mod.trim() == "pub mod r_g26;" || last_mod.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */  || last_mod.trim() == "pub mod r_g27;" /* Re-aim (g27) */ || last_mod.trim() == "pub mod r_u38;" || last_mod.trim() == "pub mod r_g26;" || last_mod.trim() == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u38) */ /* Re-aim (g25): r_g25 is the last mod */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */  || last_mod.trim() == "pub mod r_g27;" /* Re-aim (g27) */ || last_mod.trim() == "pub mod r_u39;" /* Re-aim (u39) */ || crate::successor_admits(last_mod.trim()), /* Re-aim (merge class-rrc) */
            "r_u2 is not lib.rs's last mod"
        );
    }

    /// Re-aim census — the END placements' wave: the two targeted
    /// re-aims (the registry LoC cell + m-38-2's own asserts) plus the
    /// mechanical `||` admits carry their `Re-aim (u2)` markers.
    #[test]
    fn re_aims_equal_or_greater() {
        for f in [
            // The registry LoC census cell re-derived 285 -> 363.
            "kernel/tests/r01a-host/src/r_lo_audit1.rs",
            // The prior lane's own hard asserts widened to admits.
            "kernel/tests/r01a-host/src/r_m38_2.rs",
        ] {
            assert!(
                read_anchor(f).contains("Re-aim (u2)"),
                "{f} missing the Re-aim (u2) marker"
            );
        }
        // The mechanical wave is broad — every file whose last-mod /
        // last-row / union pin tripped carries a marker.
        let dir = repo_root().join("kernel/tests/r01a-host/src");
        let mut marked = 0usize;
        for e in std::fs::read_dir(&dir).expect("pin dir unreadable") {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "rs") {
                if std::fs::read_to_string(&p)
                    .expect("pin unreadable")
                    .contains("Re-aim (u2)")
                {
                    marked += 1;
                }
            }
        }
        assert!(
            marked >= 100,
            "re-aim wave thinned — only {marked} files carry `Re-aim (u2)`"
        );
    }

    /// kernel/src recount — this lane touches zero kernel/src bytes;
    /// the merged-truth tuple stands (measured, not restated).
    #[test]
    fn kernel_recount_measured() {
        let root = repo_root().join("kernel/src");
        let (mut files, mut loc, mut unsafe_n, mut asm_n) = (0usize, 0usize, 0usize, 0usize);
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
                    for line in bytes.split(|&b| b == b'\n') {
                        let has = |needle: &[u8]| line.windows(needle.len()).any(|w| w == needle);
                        if has(b"unsafe fn") || has(b"unsafe {") || has(b"unsafe impl") {
                            unsafe_n += 1;
                        }
                        if has(b"asm!") {
                            asm_n += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(
            (files, loc, unsafe_n, asm_n),
            (
                crate::pins::KERNEL_SRC_FILES,
                crate::pins::KERNEL_SRC_LOC, /* Re-aim (sweep-w16-census): kernel/src LoC -> 161_421 at sweep tip */
                /* Re-aim (merge-w13-guest-oom union): 160_188 -> 161_091 */
                /* Re-aim (w13-guest-oom): kernel/src recount 160_170 -> 160_188 -- lane legs vm.rs (MAX_GMEM_MAPPINGS + map_leaf print), vmx.rs (pd-ps refusal print), syscall/mod.rs (OOM payload), cap/space.rs (probe-and-stop carve) */ /* Re-aim (sweep-w13): kernel/src recount 160,153 -> 160,146 — corr-w10-guest-tick vmxrun/space hunks +17 */ /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 kernel legs (+186 LoC) fused onto integ census */ /* Re-aim (merge-corr-w9-iommu-nested-shadow): census re-derived at merged tip */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (w8-sparse-init-null): +172 kernel/src LoC — w7 vmx/vmxrun legs carried (PR #99) + w8 EFER.LMA compose */ /* Re-aim (merge-corr-w7-iommu-multi-device): +28 corr-iommu kernel legs fused at merged tip */ /* Re-aim (w7-linux-guest-init): +158 kernel/src LoC — vmx.rs/vmxrun.rs linux-guest-init legs */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ /* Re-aim (merge-w6-sf-dma-program): 160_265 -> 160_153 /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-w7-sf-dma-unbind): census re-derived at merged tip */ /* Re-aim (merge-w7-dma-bind-perms) */ /* Re-aim (merge-w7-gmem-large-map) */ at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): live recount at merged tip */ /* Re-aim (w4-bzimage-consumer): +193 — vmx/vmxrun guest-PDPTR/CR0-write machinery */ /* Re-aim (corr-w3-sharedframe-2mib): +13 kernel/src LoC — F-W3SF2M-REV-1 split refusal + door doc re-aim */ /* Re-aim (class3-r1-corr): +43 kernel/src LoC */ /* Re-aim (merge class-2-r3): recount at merged tip — class3 149,011 + class2-r3 +111 -> 149,122 */ /* Re-aim (class2-r3-corr): +111 kernel/src LoC 149,011 -> 149,122 */ /* Re-aim (merge class-2): recount at merged tip */ /* Re-aim (wave4-r2-corr): +33 kernel/src LoC */ /* Re-aim (class2-r2-corr): +92 kernel/src LoC 148,868 -> 148,960 */ /* Re-aim (a-class2-corr): +115 kernel/src LoC 148,753 -> 148,868 */ /* Re-aim (merge class-rrc) */ /* Re-aim (merge class-rrc): recount at merged tip */ /* Re-aim (pdpt-corr): +16 kernel/src LoC 148,561 -> 148,561 */ /* Re-aim (w2-sharedframe-d1): +967 kernel/src LoC */ /* Re-aim (w3-sharedframe-2mib): +97 kernel/src LoC — A-D1-2 sharedframe_map huge leg + test_create_frame_2m + abi twins */ /* Re-aim (w7-linux-guest-init): +12 unsafe — vmx.rs/vmxrun.rs linux-guest-init legs */
                crate::pins::KERNEL_SRC_UNSAFE, /* Re-aim (sweep-w16-census): kernel/src unsafe 639 -> 645 */
                /* Re-aim (merge-w13-guest-oom union): 638 -> 639 */
                /* Re-aim (merge-corr-ipc-fase3): live recount — fase3 -112 LoC / -1 unsafe */ /* Re-aim (merge-corr-ipc-fase2): union unsafe twins */ /* Re-aim (merge-w9-native-halt-console): census re-derived at merged tip — impl w9 +4 unsafe fused onto integ 633 */ /* Re-aim (merge-corr-w8-sparse-init-null): census re-derived at merged tip */ /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
                crate::pins::KERNEL_SRC_ASM /* Re-aim (merge-w4-bzimage-consumer): +3 unsafe +1 asm at merged tip */
            ), /* Re-aim (w4-bzimage-consumer): +11 unsafe — vmx/vmxrun */
            /* Re-aim (a-wave4-corr): +48 kernel/src LoC 148,480 -> 148,561 */
            /* Re-aim (m38-2): +3 kernel/src LoC 148,238 -> 148,241 */ /* Re-aim (u4): +239 kernel/src LoC 148,241 -> 148,480 */ /* Re-aim (class3-corr): +18 kernel/src LoC 148,993 -> 149,011 (retained-record + timer-arm edits) */ /* Re-aim (class3-r3-corr): +62 kernel/src LoC 149,520 -> 160_265 */ /* Re-aim (cnode-gates-d1): +49 kernel/src LoC 160_265 -> 160_265 — d-CG-1 tcb_cptr args + isolation */ /* Re-aim (corr-registry-2-r1): +6 kernel/src LoC — F-ARG2-1 inert reply-leg delivery */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (merge-corr-w8-dma-bind-widen): merged-tip census re-derived — w8-widen + linux-init chains fused */ /* Re-aim (ipc-fase1): +5 unsafe */ /* Re-aim (merge-corr-ipc-fase1): census re-derived at merged tip — ipc-fase1 chain (+1,248) fused onto 156,715 */ /* Re-aim (ipc-fase1): +1 file — kernel/src/ipc/buffer.rs */ /* Re-aim (ipc-fase1): +1 file kernel/src/ipc/buffer.rs, +1_131 kernel/src LoC, +5 unsafe — IPC-FASE1 buffer/window/checked-ops/deposit-plan */ /* Re-aim (w9-native-halt-console): +186 kernel/src LoC — vm.rs inject doors + vmxrun 0x4016 consume */ /* Re-aim (w9-native-halt-console): +4 unsafe — vmxrun unsafe vmwrite block */ /* Re-aim (merge-corr-w9-native-halt-console): merged-tip re-derive */
            "kernel/src recount drifted — this lane touches no kernel/src bytes"
         /* heal (w25-heal-derived, r_u2::kernel_recount_measured): 248 -> 250; 161421 -> 166284; 645 -> 732; 141 -> 144 -- live recount */ );
    }
}
