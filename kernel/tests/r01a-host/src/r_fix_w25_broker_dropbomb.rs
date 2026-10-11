//! KERNEL-FIX LANE -- `w25-broker-dropbomb` (branched off
//! `origin/wave1/integration` tip `1f5e79d42`): closes audit
//! finding F-PU-5 (P2) -- `DeviceBroker::revoke_device` dropped
//! the armed `DropBomb` session guard on TWO error arms, so an
//! early return panicked instead of returning the error.
//!
//! F-PU-5 (P2) -- `revoke_device` took the armed session by
//! value, then propagated `self.find_index(session.id)?` and
//! `self.attachment_epoch[index].checked_add(1).ok_or(..)?`
//! WITHOUT defusing `session.bomb`: an armed DropBomb drop
//! panics ("DriverSession dropped without being revoked"), so a
//! fallible lookup or a u64 epoch overflow became a kernel panic
//! instead of `Err(UnknownDevice)` / `Err(DeviceCapacityExceeded)`.
//! Architect ruling (2026-10-08, F-SYS2-4 precedent):
//! panic-on-error-arm is a defect regardless of reachability.
//! FIX: both arms now run `session.bomb.defuse()` before
//! `return Err(..)` -- the same disarm idiom the
//! InvalidStateTransition / ResourceGrantMismatch arms already
//! carried -- and return the real error unswallowed. Enumerated
//! early returns between the armed move-in and the commit
//! defuse: (1) find_index Err arm, (2) not-Bound/Active arm,
//! (3) generation-mismatch arm, (4) epoch-overflow arm. All
//! four disarm-first; zero `?` survive in the fn; the commit
//! tail `defuse(); drop(session); Ok(())` is unchanged. The
//! DropBomb API itself is untouched -- `defuse()` was already
//! the documented disarm protocol (session.rs:38-43).
//! `release_provisioned` / `retire_session` / `bind_driver` are
//! audited clean: unconditional defuse, `if let` shape, and a
//! session that rides the error tuple respectively.
//!
//! Evidence: `kernel/logs/w25-broker-dropbomb/` (own-pins log +
//! paired-suite head tail + gate receipts). Lane doc
//! `docs/tracku/FIX_W25_BROKER_DROPBOMB.md`; sidecar
//! `kernel/logs/solo-integration/w25-broker-dropbomb.cmd.txt`.

#[cfg(test)]
mod tests {
    use std::process::Command;
    use std::sync::OnceLock;

    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_fix_w25_broker_dropbomb.rs";
    /// The lane's own records head -- pins diff the literal lane
    /// window `BASE..LANE_HEAD`, never a moving HEAD.
    const LANE_HEAD: &str = "7ed8010fa";
    const BASE: &str = "1f5e79d42";
    const LANE: &str = "w25-broker-dropbomb";
    const BROKER_RS: &str = "kernel/src/platform/broker/broker.rs";
    const SESSION_RS: &str = "kernel/src/platform/broker/session.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/FIX_W25_BROKER_DROPBOMB.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-broker-dropbomb.cmd.txt";
    const AUDIT: &str = "docs/tracku/AUDIT_FINDINGS.md";

    /// Whitespace-collapsed text -- the flat-needle idiom the
    /// sibling pins use on kernel/src.
    fn flat(s: &str) -> String {
        s.split_whitespace().collect()
    }

    /// `code` with `//` line comments stripped (a needle scan
    /// must not trip on prose the author wrote -- the F-PU-5
    /// comment itself names `?`).
    fn code_only(code: &str) -> String {
        code.lines()
            .map(|l| l.split("//").next().unwrap())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Byte offset of `needle` in `text`.
    fn pos(text: &str, needle: &str) -> usize {
        text.find(needle)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// First line carrying `needle` (1-based).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// `(start, end)` line numbers of the window opening at the
    /// line carrying `open` .. the line before the line carrying
    /// `next` -- the sibling-window idiom.
    fn fn_window(text: &str, open: &str, next: &str) -> (usize, usize) {
        let start = line_idx(text, open);
        let end = line_idx(text, next);
        assert!(start < end, "window inverted: {open} .. {next}");
        (start, end)
    }

    /// The raw (unstripped) text of the window.
    fn window_text(text: &str, open: &str, next: &str) -> String {
        let (start, end) = fn_window(text, open, next);
        text.lines()
            .skip(start - 1)
            .take(end - start)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The `revoke_device` body, raw (signature through `Ok(())`).
    fn revoke_raw() -> String {
        let src = read_anchor(BROKER_RS);
        window_text(&src, "pub fn revoke_device<", "/// F-11: abort path")
    }

    /// The `revoke_device` body as flat code (comments stripped).
    fn revoke_code() -> String {
        flat(&code_only(&revoke_raw()))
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

    /// `git diff --name-only BASE..LANE_HEAD -- <paths>` -- the
    /// lane window is literal, per contract.
    fn diff_names(paths: &[&str]) -> Vec<String> {
        let range = format!("{BASE}..{LANE_HEAD}");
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

    // === (a) the find_index error arm disarms BEFORE returning.

    /// The `find_index` lookup is matched (not `?`-propagated);
    /// its Err arm runs `session.bomb.defuse()` then returns the
    /// lookup's OWN error `e` unswallowed -- the F-PU-5 arm the
    /// finding names.
    #[test]
    fn fix_pu5_find_index_arm_disarms() {
        let code = revoke_code();
        assert!(
            code.contains(
                "letindex=matchself.find_index(session.id){Ok(index)=>index,Err(e)=>{session.bomb.defuse();returnErr(e);}};"
            ),
            "the find_index arm is not defuse-then-return shaped"
        );
        assert!(
            !code.contains("find_index(session.id)?"),
            "a bare `?` propagation survives on find_index"
        );
        // The lookup's own error is returned -- not remapped to a
        // named variant, not swallowed.
        assert!(
            code.contains("Err(e)=>{session.bomb.defuse();returnErr(e);}"),
            "the find_index arm no longer returns the real error"
        );
    }

    // === (b) every other early-return arm disarms -- or is
    //        proven not to exist. Enumeration between the armed
    //        move-in and the commit defuse: find_index arm,
    //        not-Bound/Active arm, generation-mismatch arm,
    //        epoch-overflow arm -- exactly four `return`s.

    /// The epoch-overflow arm (`checked_add(1)` -> DeviceCapacityExceeded)
    /// is the SECOND un-defused `?` arm F-PU-5 carried; it now
    /// disarms before returning.
    #[test]
    fn fix_pu5_epoch_arm_disarms() {
        let code = revoke_code();
        // Re-aim (corr-w25-platform): F-PLT-3 made the bump
        // fallible-first -- `next_epoch` binds before any field
        // commit; the `None` arm still disarms before returning.
        assert!(
            code.contains(
                "letnext_epoch=matchself.attachment_epoch[index].checked_add(1){Some(epoch)=>epoch,None=>{session.bomb.defuse();returnErr(BrokerError::DeviceCapacityExceeded);}};"
            ),
            "the epoch-overflow arm is not defuse-then-return shaped"
        );
        assert!(
            !code.contains("ok_or(BrokerError::DeviceCapacityExceeded)?"),
            "the epoch arm still propagates by `?`"
        );
    }

    /// Enumeration: revoke_device's code carries EXACTLY four
    /// `return` sites, every one immediately preceded by
    /// `session.bomb.defuse();`, and zero `?` operators anywhere
    /// in the body -- no fifth early-return arm can hide, and no
    /// propagation arm survives. The commit tail (defuse, drop,
    /// `Ok(())`) is unchanged and the lifecycle is not
    /// restructured (no `mem::forget` leak path).
    #[test]
    fn fix_pu5_every_early_return_disarms() {
        let code = revoke_code();
        assert_eq!(
            code.matches("return").count(),
            4,
            "early-return census drifted -- re-enumerate revoke_device"
        );
        assert_eq!(
            code.matches("session.bomb.defuse();return").count(),
            4,
            "an early return is not disarm-first"
        );
        assert_eq!(
            code.matches("session.bomb.defuse()").count(),
            5,
            "defuse census drifted (4 error arms + 1 commit)"
        );
        assert!(
            !code.contains('?'),
            "a `?` propagation survives in revoke_device"
        );
        assert!(
            code.contains("session.bomb.defuse();drop(session);Ok(())"),
            "the commit tail (defuse + drop + Ok) changed"
        );
        assert!(
            !code.contains("mem::forget"),
            "the session lifecycle was restructured (forget = leak)"
        );
        // The two pre-existing disarmed arms keep their shape.
        for arm in [
            "session.bomb.defuse();returnErr(BrokerError::InvalidStateTransition);",
            "session.bomb.defuse();returnErr(BrokerError::ResourceGrantMismatch);",
        ] {
            assert!(code.contains(arm), "existing disarm arm lost: {arm}");
        }
    }

    /// Sibling session consumers audited: `release_provisioned`
    /// defuses unconditionally before drop, `retire_session` the
    /// same, `bind_driver`'s error arms RETURN the session in the
    /// error tuple while its Ok arm moves the armed bomb forward
    /// inside `session.transition(driver)` (the field carry is
    /// session.rs's `bomb: self.bomb`), and the activate pair
    /// rebuild with the field literal `bomb: session.bomb,`.
    /// No other armed-drop error arm exists in broker.rs.
    ///
    /// Re-aim (corr-w25-broker-dropbomb, F-BDB-REV-1): the bind
    /// window is split at `pub fn activate_device<` -- the old
    /// `pub fn bind_driver<` .. `/// F-11: revocation applies`
    /// window spanned all three fns, so the `bomb:session.bomb,`
    /// needle fired only at the activate rebuild sites (:506,
    /// :545) while the assert named bind_driver's own carry.
    /// bind_driver's own window now needles its true carry
    /// `Ok(session.transition(driver))` (and both Err-arm tuple
    /// returns -- the InvalidStateTransition arm the review noted
    /// was never asserted); the activate pair's window owns the
    /// field-literal count.
    #[test]
    fn fix_pu5_sibling_consumers_clean() {
        let src = read_anchor(BROKER_RS);
        let rel = window_text(
            &src,
            "pub fn release_provisioned<",
            "/// F-11: consume a session",
        );
        let relc = flat(&code_only(&rel));
        assert!(
            relc.contains("session.bomb.defuse();drop(session);"),
            "release_provisioned lost its unconditional defuse"
        );
        assert!(
            relc.contains("ifletOk(index)=self.find_index(session.id)"),
            "release_provisioned no longer if-let-shapes the lookup"
        );
        let ret = window_text(&src, "fn retire_session<", "pub fn bootstrap_devices<");
        let retc = flat(&code_only(&ret));
        assert!(
            retc.contains("session.bomb.defuse();drop(session);"),
            "retire_session lost its unconditional defuse"
        );
        // bind_driver's OWN body (window closed at
        // activate_device): both error arms return the armed
        // session by value, and the Ok arm moves it forward inside
        // `session.transition(driver)` -- the armed bomb MOVES
        // through the bind transition (never dropped, never
        // re-armed); disarm-on-error stays applied because every
        // error path returns the session live in the tuple.
        let bind = window_text(&src, "pub fn bind_driver<", "pub fn activate_device<");
        let bindc = flat(&code_only(&bind));
        assert!(
            bindc.contains("Err(e)=>returnErr((e,session))"),
            "bind_driver no longer returns the session on lookup Err"
        );
        assert!(
            bindc.contains("Err((BrokerError::InvalidStateTransition,session))"),
            "bind_driver's Provisioned gate no longer returns the session"
        );
        assert!(
            bindc.contains("Ok(session.transition(driver))"),
            "bind_driver no longer moves the armed bomb forward via transition"
        );
        assert_eq!(
            bindc.matches("bomb:session.bomb,").count(),
            0,
            "premise drifted: bind_driver grew its own field literal"
        );
        // The activate pair's own window carries the field-carry
        // shape the old over-wide window measured: the
        // `bomb: session.bomb,` literal lands exactly at their two
        // rebuild sites (:506/:545).
        let act = window_text(
            &src,
            "pub fn activate_device<",
            "/// F-11: revocation applies",
        );
        let actc = flat(&code_only(&act));
        assert_eq!(
            actc.matches("bomb:session.bomb,").count(),
            2,
            "activate pair no longer carries the armed bomb forward"
        );
    }

    /// The DropBomb API was NOT extended or restructured:
    /// `defuse()` / `armed()` / Drop-panics-while-armed is the
    /// documented protocol the fix rides, and session.rs's lane
    /// window is empty (the disarm method already existed).
    #[test]
    fn fix_pu5_disarm_protocol_unchanged() {
        let src = read_anchor(SESSION_RS);
        let code = flat(&code_only(&src));
        assert!(
            code.contains("pub(super)fndefuse(&mutself){self.armed=false;}"),
            "the defuse() disarm protocol changed"
        );
        assert!(
            code.contains("ifself.armed{panic!("),
            "the armed-drop panic contract changed"
        );
        assert_ne!(LANE_HEAD, "TBD-UNSET", "freeze LANE_HEAD after C2");
        let sess = diff_names(&[SESSION_RS]);
        assert!(
            sess.is_empty(),
            "session.rs was edited -- the API needed no new method"
        );
    }

    // === (c) green-merge evidence constants + the splice drive:
    //        the post-fix revoke_device text is compiled VERBATIM
    //        into a stub harness and every arm is driven -- an
    //        armed drop panics the drive, so a reintroduced `?`
    //        fails here even though it would still compile.

    /// BASE is the integration tip the lane branched from and
    /// LANE_HEAD the lane's own head; `git merge-base` proves the
    /// ancestry (LANE_HEAD descends from BASE).
    #[test]
    fn fix_pu5_green_merge_evidence() {
        assert_ne!(LANE_HEAD, "TBD-UNSET", "freeze LANE_HEAD after C2");
        assert_ne!(BASE, "TBD-UNSET", "BASE unset");
        let base_full = git(&["rev-parse", BASE]);
        let head_full = git(&["rev-parse", LANE_HEAD]);
        assert!(
            base_full.trim().starts_with(BASE) && head_full.trim().starts_with(LANE_HEAD),
            "evidence constants do not resolve to commits"
        );
        let mb = git(&["merge-base", BASE, LANE_HEAD]);
        assert!(
            mb.trim().starts_with(BASE),
            "LANE_HEAD does not descend from the integration tip"
        );
    }

    /// Compile + run the spliced revoke_device; stdout of the
    /// drive. The splice is the post-fix fn text verbatim -- the
    /// only edits are harness-side stubs.
    fn revoke_drive() -> &'static str {
        static OUT: OnceLock<String> = OnceLock::new();
        OUT.get_or_init(|| {
            let fntext = revoke_raw();
            // Splice-time contract: the production text still
            // carries both disarm arms the drive proves out.
            for a in [
                "session.bomb.defuse();\n                return Err(e);",
                "session.bomb.defuse();\n                return Err(BrokerError::DeviceCapacityExceeded);",
            ] {
                assert!(
                    fntext.contains(a),
                    "revoke_device no longer carries `{a}` -- re-aim the splice"
                );
            }
            let dir = repo_root().join("target/fix-w25-broker-dropbomb-host");
            std::fs::create_dir_all(&dir).unwrap();
            let src_path = dir.join("revoke.rs");
            let bin_path = dir.join("revoke");
            std::fs::write(&src_path, harness_source(&fntext)).unwrap();
            let build = Command::new("rustc")
                .arg("--edition")
                .arg("2021")
                .arg("-O")
                .arg("-o")
                .arg(&bin_path)
                .arg(&src_path)
                .env("RUSTUP_TOOLCHAIN", "nightly-2026-09-02")
                .output()
                .unwrap();
            assert!(
                build.status.success(),
                "spliced revoke_device failed to compile: {}",
                String::from_utf8_lossy(&build.stderr)
            );
            let run = Command::new(&bin_path).output().unwrap();
            // An armed DropBomb drop panics the drive -- a
            // reintroduced un-defused arm lands here.
            assert!(
                run.status.success(),
                "the revoke drive panicked: {}",
                String::from_utf8_lossy(&run.stderr)
            );
            String::from_utf8(run.stdout).unwrap()
        })
    }

    /// The compilable harness: stub broker/session/bomb with the
    /// same names and field shapes the spliced fn touches, a
    /// scripted find_index, a defuse counter (positive proof the
    /// disarm ran, not merely that no panic surfaced), then the
    /// spliced fn verbatim and the five-arm scenario drive.
    fn harness_source(fntext: &str) -> String {
        let mut s = String::from(
            r#"use std::marker::PhantomData;
use std::sync::atomic::{AtomicUsize, Ordering};

static DEFUSES: AtomicUsize = AtomicUsize::new(0);

type DeviceId = u64;

#[derive(Clone, Copy, Debug, PartialEq)]
enum DeviceLifecycle {
    Provisioned,
    Bound,
    Active,
    Revoked,
    Failed,
    Unprovisioned,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum BrokerError {
    UnknownDevice,
    InvalidStateTransition,
    ResourceGrantMismatch,
    DeviceCapacityExceeded,
}

struct DropBomb {
    armed: bool,
}
impl DropBomb {
    fn armed() -> Self {
        Self { armed: true }
    }
    fn defuse(&mut self) {
        self.armed = false;
        DEFUSES.fetch_add(1, Ordering::SeqCst);
    }
}
impl Drop for DropBomb {
    fn drop(&mut self) {
        if self.armed {
            panic!("DriverSession dropped without being revoked by the broker (lifecycle leak)");
        }
    }
}

struct DriverSession<const MAX_RANGES: usize, S, D> {
    id: DeviceId,
    generation: u64,
    bomb: DropBomb,
    _m: PhantomData<(S, D)>,
}
impl<const MAX_RANGES: usize, S, D> DriverSession<MAX_RANGES, S, D> {
    fn new(id: DeviceId, generation: u64) -> Self {
        Self {
            id,
            generation,
            bomb: DropBomb::armed(),
            _m: PhantomData,
        }
    }
}

const MAX_ISSUED_MMIO: usize = 64;

struct DeviceBroker {
    find: Result<usize, BrokerError>,
    states: [DeviceLifecycle; 512],
    generations: [u64; 512],
    issued_dma: [bool; 512],
    issued_irq: [bool; 512],
    attachment_issued: [bool; 512],
    attachment_domain: [Option<u64>; 512],
    attachment_epoch: [u64; 512],
    issued_mmio: [(Option<DeviceId>, u64, u64); MAX_ISSUED_MMIO],
    issued_mmio_count: usize,
}

impl DeviceBroker {
    fn find_index(&self, _id: DeviceId) -> Result<usize, BrokerError> {
        self.find
    }

"#,
        );
        s.push_str(fntext);
        s.push_str(
            r#"
}

fn broker(find: Result<usize, BrokerError>) -> DeviceBroker {
    DeviceBroker {
        find,
        states: [DeviceLifecycle::Provisioned; 512],
        generations: [0; 512],
        issued_dma: [false; 512],
        issued_irq: [false; 512],
        attachment_issued: [false; 512],
        attachment_domain: [None; 512],
        attachment_epoch: [0; 512],
        issued_mmio: [(None, 0, 0); MAX_ISSUED_MMIO],
        issued_mmio_count: 0,
    }
}

fn defuses() -> usize {
    DEFUSES.load(Ordering::SeqCst)
}

fn main() {
    // Arm (a): find_index Err -- the F-PU-5 defect site.
    let d = defuses();
    let mut b = broker(Err(BrokerError::UnknownDevice));
    let r = b.revoke_device(DriverSession::<4, (), ()>::new(9, 0));
    assert!(matches!(r, Err(BrokerError::UnknownDevice)), "{r:?}");
    assert_eq!(defuses(), d + 1, "find_index arm returned armed");
    println!("a:find_index_err returned real error, disarmed");

    // Arm (b): not Bound/Active.
    let d = defuses();
    let mut b = broker(Ok(3));
    let r = b.revoke_device(DriverSession::<4, (), ()>::new(9, 0));
    assert!(matches!(r, Err(BrokerError::InvalidStateTransition)), "{r:?}");
    assert_eq!(defuses(), d + 1, "state-gate arm returned armed");
    println!("b:state_gate disarmed");

    // Arm (c): generation mismatch on a Bound device.
    let d = defuses();
    let mut b = broker(Ok(3));
    b.states[3] = DeviceLifecycle::Bound;
    b.generations[3] = 7;
    let r = b.revoke_device(DriverSession::<4, (), ()>::new(9, 0));
    assert!(matches!(r, Err(BrokerError::ResourceGrantMismatch)), "{r:?}");
    assert_eq!(defuses(), d + 1, "generation arm returned armed");
    println!("c:gen_mismatch disarmed");

    // Arm (d): epoch overflow (u64::MAX) on a Bound+matching device.
    let d = defuses();
    let mut b = broker(Ok(3));
    b.states[3] = DeviceLifecycle::Bound;
    b.attachment_epoch[3] = u64::MAX;
    let r = b.revoke_device(DriverSession::<4, (), ()>::new(9, 0));
    assert!(matches!(r, Err(BrokerError::DeviceCapacityExceeded)), "{r:?}");
    assert_eq!(defuses(), d + 1, "epoch arm returned armed");
    println!("d:epoch_overflow disarmed");

    // Commit arm: happy path revokes, sweeps the session's MMIO
    // grant, bumps the epoch, defuses once, drops clean.
    let d = defuses();
    let mut b = broker(Ok(3));
    b.states[3] = DeviceLifecycle::Bound;
    b.issued_mmio[0] = (Some(9), 0x1000, 4);
    b.issued_mmio[1] = (Some(11), 0x2000, 8);
    b.issued_mmio_count = 2;
    let r = b.revoke_device(DriverSession::<4, (), ()>::new(9, 0));
    assert!(matches!(r, Ok(())), "{r:?}");
    assert_eq!(defuses(), d + 1, "commit path dropped armed");
    assert_eq!(b.states[3], DeviceLifecycle::Revoked);
    assert_eq!(b.attachment_epoch[3], 1);
    assert_eq!(b.issued_mmio_count, 1, "foreign grant must survive");
    assert_eq!(b.issued_mmio[0], (Some(11), 0x2000, 8));
    println!("e:revoke_ok state=Revoked epoch=1 mmio_swept");

    println!("ALL_DROPBOMB_ARMS_DISARMED defuses={}", defuses());
}
"#,
        );
        s
    }

    /// The spliced production fn drives all five arms without an
    /// armed drop: four error returns (each counted defuse) and
    /// the commit path (state flips, epoch bumps, foreign MMIO
    /// grant survives, own grant swept).
    #[test]
    fn fix_pu5_spliced_revoke_drives() {
        let out = revoke_drive();
        for mark in [
            "a:find_index_err",
            "b:state_gate",
            "c:gen_mismatch",
            "d:epoch_overflow",
            "e:revoke_ok",
            "ALL_DROPBOMB_ARMS_DISARMED defuses=5",
        ] {
            assert!(out.contains(mark), "drive output missing {mark}:\n{out}");
        }
    }

    // === Findings + bookkeeping: the ledger, the tracker row,
    //        the sorted admits, the doc, and the grant scope.

    /// The audit ledger names F-PU-5 -> w25-broker-dropbomb with
    /// the ruling recorded; the lane doc dispositions the finding;
    /// TRACK-U lands the lane row.
    #[test]
    fn fix_findings_verbatim() {
        let audit = read_anchor(AUDIT);
        let row = audit
            .lines()
            .find(|l| l.starts_with("| F-PU-5 |"))
            .unwrap_or_else(|| panic!("F-PU-5 row missing"));
        assert!(
            row.contains("w25-broker-dropbomb"),
            "F-PU-5 row lost the lane"
        );
        assert!(row.contains("broker.rs"), "F-PU-5 row lost the site");
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("F-PU-5"), "lane doc lost F-PU-5");
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-broker-dropbomb |"))
            .unwrap_or_else(|| panic!("TRACK-U lost the lane row"));
        assert!(
            row.contains("feat/w25-broker-dropbomb"),
            "row lost the branch"
        );
        assert!(row.contains("F-PU-5"), "row lost the finding");
    }

    /// kernel/src delta == the grant file alone (session.rs needed
    /// no new API; kernel/src/syscall/ door code untouched).
    #[test]
    fn fix_scope_grant_confined() {
        assert_ne!(LANE_HEAD, "TBD-UNSET", "freeze LANE_HEAD after C2");
        let src = diff_names(&["kernel/src"]);
        assert_eq!(
            src,
            vec![BROKER_RS.to_string()],
            "kernel/src touched outside the grant: {src:?}"
        );
    }

    /// The declared file set inside the lane window: the grant
    /// file + pin + lib.rs + tracker + doc + ledger + .gitignore
    /// only -- sidecar + evidence land above LANE_HEAD by
    /// convention.
    #[test]
    fn fix_declared_files_only() {
        assert_ne!(LANE_HEAD, "TBD-UNSET", "freeze LANE_HEAD after C2");
        let all = diff_names(&["."]);
        let allowed = |p: &str| {
            p == BROKER_RS
                || p == SESSION_RS
                || p == SELF_RS
                || p == LIB_RS
                || p == TRACKER
                || p == LANE_DOC
                || p == SIDECAR
                || p == AUDIT
                || p == ".gitignore"
                || p.starts_with("kernel/tests/r01a-host/src/")
                || p.starts_with("kernel/logs/w25-broker-dropbomb/")
        };
        for p in &all {
            assert!(allowed(p), "undeclared lane file: {p}");
        }
    }

    /// lib.rs admits (sorted MODS + sorted ROWS + END decl with
    /// the successor_admits hatch), the TRACK-U END row,
    /// doc/sidecar presence, and US-ASCII on every authored
    /// surface.
    #[test]
    fn fix_bookkeeping() {
        assert_ne!(LANE_HEAD, "TBD-UNSET", "freeze LANE_HEAD after C2");
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| w25-broker-dropbomb |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let my_row = ledger
            .lines()
            .find(|l| l.starts_with("| w25-broker-dropbomb |"))
            .unwrap_or("");
        assert!(!my_row.is_empty(), "TRACK-U lane row missing");
        assert!(my_row.is_ascii(), "the lane row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_fix_w25_broker_dropbomb;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_fix_w25_broker_dropbomb;"),
            "lane decl absent"
        );
        assert!(lib.contains("\"r_fix_w25_broker_dropbomb\""), "MODS admit");
        assert!(lib.contains("\"| w25-broker-dropbomb |\""), "ROWS admit");
        // Sorted MODS seat: "r_fix_vfs_mock" <
        // "r_fix_w25_broker_dropbomb" < "r_fp1".
        let mine = line_idx(&lib, "\"r_fix_w25_broker_dropbomb\"");
        let prev = line_idx(&lib, "\"r_fix_vfs_mock\"");
        let next = line_idx(&lib, "\"r_fp1\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Sorted ROWS seat: "| w25-bpf-corr |" <
        // "| w25-broker-dropbomb |" < "| w25-cachestat |".
        let my_row = line_idx(&lib, "\"| w25-broker-dropbomb |\"");
        let prev_row = line_idx(&lib, "\"| w25-bpf-corr |\"");
        let next_row = line_idx(&lib, "\"| w25-cachestat |\"");
        assert!(
            prev_row < my_row && my_row < next_row,
            "ROWS insert not sorted"
        );
        for p in [LANE_DOC, SIDECAR] {
            assert!(anchor_path(p).exists(), "{p} missing");
        }
        let doc = read_anchor(LANE_DOC);
        for id in ["F-PU-5", LANE] {
            assert!(doc.contains(id), "lane doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane authored.
        for path in [SELF_RS, LANE_DOC, SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_fix_w25_broker_dropbomb") || l.contains(LANE))
        {
            assert!(line.is_ascii(), "non-ASCII lane line in lib.rs");
        }
    }
}
