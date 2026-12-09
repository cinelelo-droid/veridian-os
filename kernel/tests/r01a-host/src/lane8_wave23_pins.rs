//! Lane 8 Wave-23 (fresh verification of integrated tip `c80d67fe9`,
//! wave range `468cfdbdf..c80d67fe9`): adversarial pins for the four
//! falsification items — (1) SYS_CALL fastpath Err-arm
//! `drop(receiver_lock)` before `ep.push_recv(receiver_idx)`
//! (sec21): no receiver state used after the drop on that arm, and
//! `receiver_idx` cannot be slot-reused/minted into a wrong-receiver
//! requeue inside the drop..push window because CAP_SPACE and the
//! current CPU queue stay held across it (delete phase 3 erase needs
//! both; a phase-1 dying stamp alone is refused by `push_recv`'s own
//! lock-side dying guard). Practically-unreachable Err arm agreed
//! (wave-21/22): `begin_switch_out` errs only when the caller is
//! neither Running nor the blocked target, or not active on this
//! CPU — the running caller is Running+active by construction.
//! (2) fs_mock `name_as_bytes -> Option` (Lane 2): caller component
//! up to 255 vs stored max 64 cannot `Some(short)` false-match a
//! longer query (full-slice equality), and `get(..len)` for len at
//! most 64 on `[u8; 64]` storage never panics; oversized stored
//! `name_len` sweep is typed miss/refusal at every read surface.
//! Downward-corrupt `name_len` prefix alias is characterized
//! honestly (inside the `get_node_mut` holder's threat model).
//! (3) FACS (Lane 4): GPA chain re-evaluated from the `linux_boot.rs`
//! constant expressions themselves (not the imported values alone):
//! ascending, pairwise disjoint incl. 36-byte FACS at `0xE0208`
//! inside the BIOS window; whole-table sums 0 mod 256; FADT[36..40]
//! stamps the FACS GPA with checksum byte 100; RSDT/XSDT entries are
//! exactly {FADT, MADT} and never contain the FACS GPA. The same
//! recompute was run as an independent python probe (constants
//! parsed from source) — values cited in the wave-23 verify doc.
//! (4) Detach-forgets (Lane 5 architect decision): behavioral
//! wedge-vs-fresh demonstration — detach without response, reattach,
//! same id fresh-accepts under wave-23 semantics, where the
//! pre-wave-23 survival rule (sole per-entry removal = `FuncResp`)
//! wedged the id (and, repeated, the whole 8-entry table) as
//! `DuplicateRequest`/`InflightFull` forever short of BYE/close.
//! Test-only: no production code changed. QEMU absent: TESTED only.

use crate::source_pins;

fn find_after(src: &str, from: usize, needle: &str) -> usize {
    src[from..]
        .find(needle)
        .unwrap_or_else(|| panic!("anchor {needle:?} must exist after offset {from}"))
        + from
}

fn window<'a>(src: &'a str, start_anchor: &str, end_anchor: &str) -> &'a str {
    let start = src.find(start_anchor).expect("window start anchor");
    let end = find_after(src, start, end_anchor);
    &src[start..end]
}

fn count(src: &str, needle: &str) -> usize {
    src.matches(needle).count()
}

// ---------------------------------------------------------------------
// (1) push_recv Err-arm drop: no post-drop receiver use; slot reuse
//     inside drop..push window excluded by held CAP_SPACE + queue
// ---------------------------------------------------------------------

/// The SYS_CALL Err arm drops `receiver_lock` before the blocking
/// `ep.push_recv(receiver_idx)` (its own `THREADS[receiver_idx].lock()`
/// would self-deadlock on the held guard — sec21). Between the drop
/// and the push nothing touches receiver state (`receiver_entry` /
/// `receiver_identity` / `rx_frame` tokens absent; the borrow ends at
/// the drop, so any later use would not compile). Wrong-receiver
/// requeue falsification: the window is bracketed by locks never
/// released on this arm — the CAP_SPACE guard (endpoint `ep` itself
/// lives under it) and the current-CPU `CORE_QUEUES` lock `q` taken
/// before the pop. A competing delete of the receiver can only reach
/// phase 1 (dying stamp under the receiver slot lock) inside the
/// window: phase 2 needs CAP_SPACE, phase 3 (slot erase, after which
/// a fresh generation could be minted) needs CORE_QUEUES[assigned]
/// — and the arm's own gate proved `assigned == current` on the
/// running CPU whose queue `q` is held here. A dying-stamped (or
/// erased-to-`None`) slot is refused by `push_recv`'s lock-side
/// guard (next pin), so the requeue can never land on a wrong
/// occupant. Residual hardening note (not a defect at this tip):
/// `push_recv` revalidates dying/`None` but carries no generation —
/// its safety here rests on this held-lock exclusion, exactly as
/// the REPLY_RECV arm's drops do.
#[test]
fn lane8_wave23_push_recv_err_arm_drop_no_post_drop_use_pin() {
    let arch = source_pins::read_anchor("kernel/src/arch/x86_64/syscall.rs");
    let call = window(
        &arch,
        "pub extern \"C\" fn try_fastpath_lookup",
        "} else if frame.rax == 34 {",
    );
    let begin_at = call
        .find("scheduler::begin_switch_out_locked(")
        .expect("SYS_CALL begin-switch");
    let cap_at = call.find("CAP_SPACE.try_lock()").expect("CAP_SPACE guard");
    let queue_at = call
        .find("CORE_QUEUES[cpu as usize].try_lock()")
        .expect("current-CPU queue lock q");
    let assigned_at = call
        .find("receiver_entry.tcb.assigned_cpu != current_entry.tcb.assigned_cpu")
        .expect("same-CPU assigned gate");
    let drop_at = find_after(call, begin_at, "drop(receiver_lock);");
    let push_at = find_after(call, drop_at, "ep.push_recv(receiver_idx);");
    assert!(
        cap_at < queue_at && queue_at < begin_at && begin_at < drop_at && drop_at < push_at,
        "order: CAP_SPACE + queue held, begin-switch, drop receiver guard, push_recv"
    );
    assert!(
        assigned_at < begin_at,
        "assigned==current gate precedes the switch attempt"
    );
    let between = &call[drop_at..push_at];
    for tok in ["receiver_entry", "receiver_identity", "rx_frame", "peer"] {
        assert!(
            !between.contains(tok),
            "no receiver state touched after drop(receiver_lock): {tok} found in {between:?}"
        );
    }
    assert_eq!(
        count(call, "ep.push_recv(receiver_idx);"),
        1,
        "exactly one receiver requeue site in the SYS_CALL arm"
    );
    assert!(
        !call.contains("drop(cap_space)"),
        "CAP_SPACE guard never dropped on the CALL arm: endpoint exclusion spans the window"
    );
    assert!(
        !call[queue_at..push_at].contains("drop(q)"),
        "current-CPU queue lock q held across drop..push: delete phase-3 erase excluded"
    );
}

/// Callee side of the same window: `push_recv` blocking-locks the
/// pushed slot FIRST and refuses a dying/`None` occupant before any
/// queue linking — so a phase-1 dying stamp racing the drop window
/// degrades to a tolerated absence (receiver simply not requeued;
/// the slowpath retry re-derives from `BlockedOnReceive` state),
/// never a wrong-receiver enqueue. And `begin_switch_out`'s Err
/// contract is exactly the two guards cited: NotRunning (state is
/// neither Running nor the target's blocked state) / WrongCpu
/// (active_on_cpu != this CPU) — neither reachable for the caller
/// the fastpath just locked as the running thread on this CPU,
/// which is why the Err arm, though now deadlock-free, stays
/// practically unreachable (wave-21/22 grading stands).
#[test]
fn lane8_wave23_push_recv_callee_dying_guard_and_begin_switch_err_pin() {
    let ep = source_pins::read_anchor("kernel/src/ipc/endpoint.rs");
    let push = window(&ep, "pub fn push_recv(", "pub fn pop_recv(");
    let lock_at = push
        .find("THREADS[thread_idx].lock()")
        .expect("pushed-slot lock");
    let dying_at = push.find("if entry.tcb.dying").expect("T2 dying guard");
    let tail_at = push
        .find("self.recv_tail = Some(thread_idx);")
        .expect("queue link");
    let head_at = push
        .find("self.recv_head = Some(thread_idx);")
        .expect("queue head link");
    assert!(
        lock_at < dying_at && dying_at < tail_at && dying_at < head_at,
        "push_recv revalidates dying/None under the pushed slot's own lock before linking"
    );
    let life = source_pins::read_anchor("kernel/src/sched/lifetime.rs");
    let begin = window(
        &life,
        "pub fn begin_switch_out(",
        "pub fn note_pending_wake(",
    );
    let not_running = begin
        .find("return Err(LifecycleError::NotRunning)")
        .expect("NotRunning guard");
    let wrong_cpu = begin
        .find("return Err(LifecycleError::WrongCpu)")
        .expect("WrongCpu guard");
    assert!(
        not_running < wrong_cpu,
        "begin_switch_out Err = NotRunning then WrongCpu (both unreachable for the running caller)"
    );
}

// ---------------------------------------------------------------------
// (2) name_as_bytes Option: long caller query never false-matches;
//     oversized stored len sweep never panics (behavioral, public API)
// ---------------------------------------------------------------------

fn np23(path: &str) -> veridian_vfs_proto::NormalizedPath {
    veridian_vfs_proto::normalize_path_bytes(path.as_bytes()).unwrap()
}

fn fs23_with(
    name: &str,
) -> (
    veridian_vfs_proto::InMemoryMockFs,
    veridian_vfs_proto::MockNodeId,
) {
    use veridian_vfs_proto::security::{SYSTEM_GROUP_ID, SYSTEM_PRINCIPAL_ID};
    use veridian_vfs_proto::{FileMode, InMemoryMockFs};
    let mut fs = InMemoryMockFs::new();
    let id = fs
        .create_file(
            &np23(&format!("/{name}")),
            FileMode::new_regular(0o644),
            b"",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
    (fs, id)
}

/// Stored names are capped at 64 bytes but a caller component may be
/// up to `VFS_MAX_COMPONENT_LEN` (255). `find_child` compares the
/// full slices (`Some(stored) == Some(query)`), so a longer query
/// whose prefix equals the whole stored name must miss — no
/// truncate-alias in either direction — while the exact stored name
/// still resolves (control), and a 65-byte query over a 64-byte
/// stored name misses too.
#[test]
fn lane8_wave23_fs_mock_long_query_no_false_match_pin() {
    use veridian_vfs_proto::VfsError;
    let (fs, id) = fs23_with("child");
    assert_eq!(
        fs.lookup(&np23("/child")).unwrap(),
        id,
        "control: exact name resolves"
    );
    let long255 = format!("child{}", "x".repeat(250));
    assert_eq!(long255.len(), 255, "max caller component (path.rs 255 cap)");
    assert_eq!(
        fs.lookup(&np23(&format!("/{long255}"))),
        Err(VfsError::NotFound),
        "255-byte query with 5-byte stored prefix never Some(short)-matches"
    );
    assert!(!fs.exists(&np23(&format!("/{long255}"))));
    let name64 = "a".repeat(64);
    let (fs64, id64) = fs23_with(&name64);
    assert_eq!(
        fs64.lookup(&np23(&format!("/{name64}"))).unwrap(),
        id64,
        "control: exactly-64 stored name resolves at len == storage"
    );
    assert_eq!(
        fs64.lookup(&np23(&format!("/{name64}a"))),
        Err(VfsError::NotFound),
        "65-byte query over 64-byte stored name misses (no truncation)"
    );
}

/// Oversized stored `name_len` sweep through the public mutator:
/// 65 (one past `[u8; 64]`), 1000, and `u16::MAX` are each a typed
/// `NotFound` miss at `lookup`/`exists`/`lookup_authorized` and a
/// typed `InvalidInput` refusal at `read_dir_entry` — never a panic
/// (`slice.get(..len)` returns `None` past the storage; the dirent
/// bound equals the storage bound 64, so its refusal precedes its
/// slice at every oversized value, not just 65).
#[test]
fn lane8_wave23_fs_mock_oversized_sweep_no_panic_pin() {
    use veridian_vfs_proto::security::{
        VfsCredentials, VfsRights, SYSTEM_GROUP_ID, SYSTEM_PRINCIPAL_ID,
    };
    use veridian_vfs_proto::{MockNodeId, VfsError};
    for corrupt in [65u16, 1000, u16::MAX] {
        let (mut fs, id) = fs23_with("child");
        fs.get_node_mut(id).unwrap().name_len = corrupt;
        assert_eq!(
            fs.lookup(&np23("/child")),
            Err(VfsError::NotFound),
            "stored len {corrupt}: lookup typed miss, never panic"
        );
        assert!(
            !fs.exists(&np23("/child")),
            "stored len {corrupt}: exists false"
        );
        assert_eq!(
            fs.lookup_authorized(
                &np23("/child"),
                &VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
            ),
            Err(VfsError::NotFound),
            "stored len {corrupt}: lookup_authorized typed miss"
        );
        assert_eq!(
            fs.read_dir_entry(MockNodeId::new(1), 0),
            Err(VfsError::InvalidInput),
            "stored len {corrupt}: read_dir_entry typed refusal (bound 64 == storage)"
        );
    }
}

/// Honest residuum (characterization, LOW): corrupting `name_len`
/// DOWNWARD makes the node answer to its prefix — `/abc` resolves a
/// stored `abcdef` whose len was cut to 3. The wave-23 fix scopes
/// to oversized lengths (panic + truncate-alias on the stored side);
/// a downward cut aliases by construction of `get(..len)`. This is
/// not a privilege boundary: the same public `get_node_mut` holder
/// can rewrite the name bytes outright or rename the node, so the
/// mutator is already fully trusted with the node's identity. Pinned
/// so the residuum is on record, not silently assumed away.
#[test]
fn lane8_wave23_fs_mock_downward_len_alias_characterization_pin() {
    let (mut fs, id) = fs23_with("abcdef");
    fs.get_node_mut(id).unwrap().name_len = 3;
    assert_eq!(
        fs.lookup(&np23("/abc")).unwrap(),
        id,
        "residuum: downward-corrupt len aliases the 3-byte prefix (mut-holder threat model)"
    );
    assert!(
        fs.lookup(&np23("/abcdef")).is_err(),
        "full original name no longer resolves after the downward cut"
    );
}

// ---------------------------------------------------------------------
// (3) FACS independent recompute: chain from source expressions,
//     disjointness, checksum sums, FADT stamp, root-table exclusion
// ---------------------------------------------------------------------

fn const_expr<'a>(src: &'a str, name: &str) -> &'a str {
    let at = src
        .find(&format!("pub const {name}:"))
        .unwrap_or_else(|| panic!("const {name} must exist"));
    let eq = find_after(src, at, "=");
    let end = find_after(src, eq, ";");
    src[eq + 1..end].trim()
}

fn eval_gpa(src: &str, name: &str, vals: &[(String, u64)]) -> u64 {
    let expr: String = const_expr(src, name).replace('_', "");
    // Hex literals lost their underscores above; identifiers keep theirs
    // only if not hex — recover by re-reading: underscores were stripped
    // from the whole expression, so match values by stripped key too.
    if let Some((prev, delta)) = expr.split_once('+') {
        let base = vals
            .iter()
            .find(|(k, _)| k.replace('_', "") == prev.trim())
            .unwrap_or_else(|| panic!("{name}: prev {prev:?} evaluated first"))
            .1;
        let d: u64 = delta.trim().parse().expect("decimal chain delta");
        base + d
    } else if let Ok(v) = u64::from_str_radix(expr.trim().strip_prefix("0x").unwrap_or(&expr), 16) {
        v
    } else {
        vals.iter()
            .find(|(k, _)| k.replace('_', "") == expr.trim())
            .unwrap_or_else(|| panic!("{name}: alias {expr:?} evaluated"))
            .1
    }
}

/// Independent recompute (mirrors the wave-23 python probe run
/// separately over the same source): the GPA chain is re-evaluated
/// from the constant *expressions* in `linux_boot.rs` and checked
/// against the imported constants, so a drifted imported value
/// cannot pass by construction. Ranges must ascend without overlap
/// (FACS 36B at `0xE0208` included) inside the BIOS window; the
/// built tables must sum to 0 mod 256 with FADT checksum byte 100
/// and `FADT[36..40] == 0xE0208`; RSDT/XSDT entry sets are exactly
/// {FADT GPA, MADT GPA} — the FACS GPA appears in neither root.
#[test]
fn lane8_wave23_facs_gpa_chain_independent_recompute_pin() {
    use crate::linux_boot::{
        build_linux_guest_facs, build_linux_guest_fadt, build_linux_guest_rsdt,
        build_linux_guest_xsdt, LINUX_GUEST_BIOS_WINDOW_END, LINUX_GUEST_BIOS_WINDOW_START,
        LINUX_GUEST_DSDT_GPA, LINUX_GUEST_DSDT_LEN, LINUX_GUEST_FACS_GPA, LINUX_GUEST_FACS_LEN,
        LINUX_GUEST_FADT_GPA, LINUX_GUEST_FADT_LEN, LINUX_GUEST_MADT_GPA, LINUX_GUEST_MADT_LEN,
        LINUX_GUEST_RSDP_GPA, LINUX_GUEST_RSDP_LEN, LINUX_GUEST_RSDT_GPA, LINUX_GUEST_RSDT_LEN,
        LINUX_GUEST_XSDT_GPA, LINUX_GUEST_XSDT_LEN,
    };
    let src = source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs");
    let order: [(&str, u64); 9] = [
        (
            "LINUX_GUEST_BIOS_WINDOW_START",
            LINUX_GUEST_BIOS_WINDOW_START,
        ),
        ("LINUX_GUEST_RSDP_GPA", LINUX_GUEST_RSDP_GPA),
        ("LINUX_GUEST_RSDT_GPA", LINUX_GUEST_RSDT_GPA),
        ("LINUX_GUEST_FADT_GPA", LINUX_GUEST_FADT_GPA),
        ("LINUX_GUEST_MADT_GPA", LINUX_GUEST_MADT_GPA),
        ("LINUX_GUEST_XSDT_GPA", LINUX_GUEST_XSDT_GPA),
        ("LINUX_GUEST_DSDT_GPA", LINUX_GUEST_DSDT_GPA),
        ("LINUX_GUEST_FACS_GPA", LINUX_GUEST_FACS_GPA),
        ("LINUX_GUEST_BIOS_WINDOW_END", LINUX_GUEST_BIOS_WINDOW_END),
    ];
    let mut vals: Vec<(String, u64)> = Vec::new();
    for (name, imported) in order {
        let evaluated = eval_gpa(&src, name, &vals);
        assert_eq!(
            evaluated, imported,
            "{name}: source expression re-evaluates to the constant"
        );
        vals.push((name.to_string(), evaluated));
    }
    let len_of = |name: &str| -> u64 {
        const_expr(&src, name)
            .replace('_', "")
            .parse()
            .unwrap_or_else(|_| panic!("{name} decimal len"))
    };
    let ranges: [(&str, u64, u64); 7] = [
        ("RSDP", LINUX_GUEST_RSDP_GPA, len_of("LINUX_GUEST_RSDP_LEN")),
        ("RSDT", LINUX_GUEST_RSDT_GPA, len_of("LINUX_GUEST_RSDT_LEN")),
        ("FADT", LINUX_GUEST_FADT_GPA, len_of("LINUX_GUEST_FADT_LEN")),
        ("MADT", LINUX_GUEST_MADT_GPA, len_of("LINUX_GUEST_MADT_LEN")),
        ("XSDT", LINUX_GUEST_XSDT_GPA, len_of("LINUX_GUEST_XSDT_LEN")),
        ("DSDT", LINUX_GUEST_DSDT_GPA, len_of("LINUX_GUEST_DSDT_LEN")),
        ("FACS", LINUX_GUEST_FACS_GPA, len_of("LINUX_GUEST_FACS_LEN")),
    ];
    assert_eq!(
        ranges[6],
        ("FACS", 0xE0208, 36),
        "FACS slot: 36B at 0xE0208"
    );
    assert_eq!(
        (
            LINUX_GUEST_RSDP_LEN,
            LINUX_GUEST_RSDT_LEN,
            LINUX_GUEST_FADT_LEN,
            LINUX_GUEST_MADT_LEN,
            LINUX_GUEST_XSDT_LEN,
            LINUX_GUEST_DSDT_LEN,
            LINUX_GUEST_FACS_LEN
        ),
        (36, 44, 220, 52, 52, 65, 36),
        "imported lens match the source literals"
    );
    for (i, (nm, gpa, len)) in ranges.iter().enumerate() {
        assert!(
            *gpa >= LINUX_GUEST_BIOS_WINDOW_START && gpa + len <= LINUX_GUEST_BIOS_WINDOW_END,
            "{nm} inside BIOS window"
        );
        if i > 0 {
            let (pnm, pgpa, plen) = ranges[i - 1];
            assert!(
                pgpa + plen <= *gpa,
                "{pnm}..{nm} disjoint (no overlap incl. FACS)"
            );
        }
    }
    let sum0 = |t: &[u8]| t.iter().fold(0u8, |a, b| a.wrapping_add(*b)) == 0;
    let facs = build_linux_guest_facs();
    assert!(
        sum0(&facs),
        "FACS whole-table sum 0 mod 256 (adjuster at offset 9)"
    );
    assert_eq!(
        facs[9], 0x69,
        "FACS offset 9 solves to 0x69 (HW signature 0x00006956)"
    );
    assert_eq!(u32::from_le_bytes(facs[4..8].try_into().unwrap()), 36);
    assert!(
        facs[12..].iter().all(|&b| b == 0),
        "FACS waking/global/flags tail all zero"
    );
    let fadt = build_linux_guest_fadt();
    assert!(sum0(&fadt), "FADT whole-table sum 0 mod 256");
    assert_eq!(
        fadt[9], 100,
        "FADT checksum byte 100 with FACS+DSDT stamps (independent recompute)"
    );
    assert_eq!(
        u32::from_le_bytes(fadt[36..40].try_into().unwrap()) as u64,
        LINUX_GUEST_FACS_GPA,
        "FADT[36..40] FIRMWARE_CTRL == FACS GPA 0xE0208"
    );
    assert_eq!(
        u32::from_le_bytes(fadt[40..44].try_into().unwrap()) as u64,
        LINUX_GUEST_DSDT_GPA
    );
    let rsdt = build_linux_guest_rsdt();
    let xsdt = build_linux_guest_xsdt();
    assert!(sum0(&rsdt) && sum0(&xsdt), "RSDT/XSDT sums 0 mod 256");
    let r_entries = [
        u32::from_le_bytes(rsdt[36..40].try_into().unwrap()) as u64,
        u32::from_le_bytes(rsdt[40..44].try_into().unwrap()) as u64,
    ];
    let x_entries = [
        u64::from_le_bytes(xsdt[36..44].try_into().unwrap()),
        u64::from_le_bytes(xsdt[44..52].try_into().unwrap()),
    ];
    assert_eq!(r_entries, [LINUX_GUEST_FADT_GPA, LINUX_GUEST_MADT_GPA]);
    assert_eq!(x_entries, r_entries, "XSDT mirrors RSDT entry set");
    assert!(
        !r_entries.contains(&LINUX_GUEST_FACS_GPA) && !x_entries.contains(&LINUX_GUEST_FACS_GPA),
        "FACS GPA in neither RSDT nor XSDT (FADT FIRMWARE_CTRL is the only channel)"
    );
}

// ---------------------------------------------------------------------
// (4) Detach-forgets stress: survival wedges, wave-23 forgets fresh
// ---------------------------------------------------------------------

fn vb_ready23() -> crate::vb_decide::VbSession {
    use crate::vb_decide::{VbHello, VbHelloNegotiated, VbSession, VbSessionEvent};
    let mut session = VbSession::new();
    assert_eq!(
        session.on_hello(VbHello::new(1, 1, u32::MAX)),
        VbSessionEvent::HelloAccepted(VbHelloNegotiated {
            version: 1,
            features: 0,
        })
    );
    session
}

/// Wedge-vs-fresh through production `dispatch`. Wave-13/14
/// survival semantics (entry stands across Detach; sole per-entry
/// removal is a completing `FuncResp`) wedge as follows: detach
/// without a response, peer abandons the in-flight request on the
/// closed attachment, re-`AttachAck`, re-issue the same id —
/// `DuplicateRequest` forever (no future `FuncResp` can ever arrive
/// for the abandoned id), and the ping slot likewise until BYE.
/// Wave-23 forgets both at the detach pair: the late response
/// refuses `UnknownRequest{code 9}` with zero mutation (snapshot
/// compared), and after a fresh `AttachAck` on the standing export
/// the same id and ping tag are fresh-accepted. Grading the
/// architect decision: correct — detach is "close one attachment",
/// so correlations minted under it die with it, exactly like BYE;
/// survival kept completing requests whose attachment was gone and
/// leaked the slot when the peer (correctly) never answered.
#[test]
fn lane8_wave23_detach_forgets_fresh_accept_pin() {
    use crate::vb_decide::{
        dispatch, VbDispatchError, VbDispatchEvent, VbDispatchOp, VbFuncCorrelation,
        VbHelloNegotiated, VbPingOutstanding,
    };
    let granted = VbHelloNegotiated {
        version: 1,
        features: 0,
    };
    assert_eq!(crate::vbridge_contract::VB_ERR_REQ_UNKNOWN, 9);
    assert_eq!(crate::vbridge_contract::VB_ERR_BAD_STATE, 5);
    let mut s = vb_ready23();
    let _ = dispatch(&mut s, VbDispatchOp::Export);
    let _ = dispatch(&mut s, VbDispatchOp::AttachAck);
    assert_eq!(
        dispatch(&mut s, VbDispatchOp::FuncReq { request_id: 7 }),
        Ok(VbDispatchEvent::Accepted {
            op: VbDispatchOp::FuncReq { request_id: 7 },
            negotiated: granted,
        })
    );
    let _ = dispatch(&mut s, VbDispatchOp::Ping { tag: 3, nonce: 4 });
    assert!(
        s.is_func_request_outstanding(7)
            && s.outstanding_ping() == Some(VbPingOutstanding { tag: 3, nonce: 4 })
    );
    // Detach WITHOUT any response: the wedge setup.
    assert_eq!(
        dispatch(&mut s, VbDispatchOp::Detach),
        Ok(VbDispatchEvent::Accepted {
            op: VbDispatchOp::Detach,
            negotiated: granted,
        })
    );
    assert!(
        !s.is_func_request_outstanding(7),
        "detach forgets the FUNC entry"
    );
    assert_eq!(s.func_correlation(), VbFuncCorrelation::EMPTY);
    assert_eq!(s.outstanding_ping(), None, "detach forgets the ping slot");
    // Late responses refuse unknown-request, mutating nothing.
    let snap = (
        s.ready_sub_state(),
        s.func_correlation(),
        s.outstanding_ping(),
    );
    assert_eq!(
        dispatch(&mut s, VbDispatchOp::FuncResp { request_id: 7 }),
        Err(VbDispatchError::UnknownRequest {
            request_id: 7,
            code: crate::vbridge_contract::VB_ERR_REQ_UNKNOWN,
        }),
        "late FuncResp for a forgotten id refuses code 9"
    );
    assert_eq!(
        dispatch(&mut s, VbDispatchOp::Pong { tag: 3, nonce: 4 }),
        Err(VbDispatchError::UnknownRequest {
            request_id: 3,
            code: crate::vbridge_contract::VB_ERR_REQ_UNKNOWN,
        }),
        "late Pong for a forgotten ping refuses code 9"
    );
    assert_eq!(
        (
            s.ready_sub_state(),
            s.func_correlation(),
            s.outstanding_ping()
        ),
        snap,
        "refused late responses mutate nothing (snapshot zero-mutation)"
    );
    // Re-attach on the standing export: same id + tag fresh-accept.
    // (Under survival this exact pair refused DuplicateRequest.)
    let _ = dispatch(&mut s, VbDispatchOp::AttachAck);
    assert_eq!(
        dispatch(&mut s, VbDispatchOp::FuncReq { request_id: 7 }),
        Ok(VbDispatchEvent::Accepted {
            op: VbDispatchOp::FuncReq { request_id: 7 },
            negotiated: granted,
        }),
        "same id fresh-accepts after re-AttachAck (no wedge)"
    );
    assert_eq!(
        dispatch(&mut s, VbDispatchOp::Ping { tag: 3, nonce: 4 }),
        Ok(VbDispatchEvent::Accepted {
            op: VbDispatchOp::Ping { tag: 3, nonce: 4 },
            negotiated: granted,
        }),
        "same ping tag fresh-accepts after re-AttachAck"
    );
    // Corner: the forget is unconditional in Ready — even a detach
    // with nothing attached/exported clears a recorded ping.
    let mut bare = vb_ready23();
    let _ = dispatch(&mut bare, VbDispatchOp::Ping { tag: 9, nonce: 1 });
    assert!(bare.outstanding_ping().is_some());
    let _ = dispatch(&mut bare, VbDispatchOp::DetachAck);
    assert_eq!(
        bare.outstanding_ping(),
        None,
        "unattached DetachAck also forgets the ping"
    );
}

/// Leak stress + the survival census that proves the wedge is
/// structural, not hypothetical. Behaviorally: ten
/// attach→request→detach (no response) cycles on the SAME id all
/// accept under wave-23; inside one attachment the table still caps
/// at 8 (`InflightFull` code 10 on the 9th). Under survival each
/// cycle would leak one slot: cycle 2 re-issue = `DuplicateRequest`,
/// cycles with fresh ids fill 8 slots then `InflightFull` forever —
/// short of BYE/`close`, the only other clear sites. Census pin:
/// exactly one `func_correlation.remove(` (the `FuncResp` arm) and
/// exactly three `func_correlation.clear()` in `dispatch` (BYE,
/// Detach/DetachAck wave-23, BYE_ACK) plus the `EMPTY` assignment in
/// `close()` — so pre-wave-23, a detached entry had no removal path
/// except a peer response the closed attachment may never produce.
#[test]
fn lane8_wave23_detach_leak_stress_no_wedge_pin() {
    use crate::vb_decide::{dispatch, VbDispatchError, VbDispatchOp};
    let mut s = vb_ready23();
    let _ = dispatch(&mut s, VbDispatchOp::Export);
    for cycle in 0..10 {
        let _ = dispatch(&mut s, VbDispatchOp::AttachAck);
        assert!(
            dispatch(&mut s, VbDispatchOp::FuncReq { request_id: 7 }).is_ok(),
            "cycle {cycle}: same id re-issues after detach (survival wedged here)"
        );
        let _ = dispatch(&mut s, VbDispatchOp::Detach);
        assert!(
            !s.is_func_request_outstanding(7),
            "cycle {cycle}: forgotten at detach"
        );
    }
    // One-attachment capacity is unchanged: 8 outstanding, 9th full.
    let _ = dispatch(&mut s, VbDispatchOp::AttachAck);
    for id in 1..=8u32 {
        assert!(dispatch(&mut s, VbDispatchOp::FuncReq { request_id: id }).is_ok());
    }
    assert_eq!(
        dispatch(&mut s, VbDispatchOp::FuncReq { request_id: 9 }),
        Err(VbDispatchError::InflightFull {
            request_id: 9,
            code: crate::vbridge_contract::VB_ERR_INFLIGHT_FULL,
        }),
        "9th outstanding in one attachment refuses InflightFull (cap 8 intact)"
    );
    assert_eq!(crate::vbridge_contract::VB_ERR_INFLIGHT_FULL, 10);
    let vb = source_pins::read_anchor("shared/src/vb_decide.rs");
    assert_eq!(
        count(&vb, ".remove(request_id)"),
        1,
        "sole per-entry FUNC removal is the FuncResp arm (survival wedge root)"
    );
    assert_eq!(
        count(&vb, "session.func_correlation.clear();"),
        3,
        "clear sites: BYE dispatch, Detach/DetachAck (wave-23), BYE_ACK (+ EMPTY in close())"
    );
    assert!(
        vb.contains("self.func_correlation = VbFuncCorrelation::EMPTY;"),
        "close() is the remaining whole-table clear"
    );
}
