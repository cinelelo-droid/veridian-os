//! e2e-shell-lifecycle — Native Alpha functional lane: stress the
//! interactive shell + process lifecycle HARDER than the scripted
//! QUICKSTART smoke, heal the real usability defects it surfaces.
//! Lane branched off `wave1-integration` tip `4c6f8e7aa` (the
//! dispatch's pinned base).
//!
//! What the pins prove without booting:
//!
//!   * the shared confirmed-dead oracle exists and is wired:
//!     `libveridian::ipc::OP_PROBE_DEATH` is the registry op that
//!     answers status 0 iff the tid in `words[1]` is proven dead via
//!     the registry's own init-minted `tcb_bind_thread` probe — the
//!     same oracle `OP_NOTIFY_EXIT` uses — and it is gated to
//!     badge-0 callers that own at least one registry row (the
//!     published lease-holding services), refusing `0`/`TOMBSTONE_TID`
//!     with BAD_REQUEST and everything else with NOTIFY_DENIED /
//!     LEASE_OWNER_LIVE (fail-closed: a live or unprovable target
//!     keeps the lease);
//!   * pm's spawn door reclaims the single-requester epoch of a DEAD
//!     holder at `SPAWN_OP_HELLO`: on `bound_tid != 0 && bound_tid !=
//!     sender` the door probes the registry and, only on proven-dead,
//!     clears `bound_tid`/`bound_name` + lapses `pull`/`stage` with
//!     the `[SPAWN] pm epoch reclaimed dead-tid=` wire literal —
//!     the `SPAWN_ERR_BUSY` leg still refuses a LIVE foreign holder;
//!   * vfs + tmpfs sweep their D3 session tables at the `HELLO` admission
//!     edge: on the `Err(_)` leg of `sess.bind` they probe every bound
//!     holder and reap proven-dead ones — `sess.release` + per-fd
//!     `client.close` (vfs) resp. `TFDS[i][h] = None` (tmpfs) +
//!     `SESS_STAGE[i].fill(0)` + the `[VFS] session reaped tid=` /
//!     `[TMPFS] session reaped tid=` wire literals — then retry the
//!     bind once, keeping `sessions-full` for a genuinely full live
//!     table;
//!   * the session script `tools/run-e2e-shell-lifecycle.sh` exists,
//!     is executable, gates every injected command on `[SHELL] cmd=`
//!     markers (never wall-clock), and carries the stress legs:
//!     repeated `run bye` spawn/exit cycles, concurrent `run hello`
//!     bands, a full 4-band house + `pool-exhausted` admission +
//!     recovery, live+dead fs holder mix (`filereader` + `fsbind` x3)
//!     driving the session reaps, `too-many-files` on the ninth tmpfs
//!     entry, typed refusals, a four-dispatch burst line, the dead-pm-
//!     epoch leg (`pmprobe` exits holding the epoch), and
//!     `quit` -> `[SHELL] parked`;
//!   * the records set is complete: this pin + the lane doc +
//!     TRACK-U END row + lib.rs x3 seats + the .gitignore negations +
//!     a non-empty sidecar naming the verbatim gate lines.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, assert_exec_bit, read_anchor};
    use crate::successor_admits;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_e2e_shell_lifecycle.rs";
    const LANE_FORK: &str = "4c6f8e7aa";
    const LANE_HEAD: &str = "419d9e498";
    const IPC_RS: &str = "libveridian/src/ipc.rs";
    const REGISTRY_RS: &str = "registry/src/main.rs";
    const PM_DOOR_RS: &str = "pm/src/spawn_door.rs";
    const VFS_RS: &str = "vfs_server/src/main.rs";
    const TMPFS_RS: &str = "tmpfs/src/main.rs";
    const SCRIPT: &str = "tools/run-e2e-shell-lifecycle.sh";
    const SHELL_RS: &str = "shell/src/main.rs";
    const GAUNTLET_RS: &str = "bootcheck/src/gauntlet.rs";
    const CAP_SPACE_RS: &str = "kernel/src/cap/space.rs";
    const CONSOLE_RS: &str = "console/src/main.rs";
    const DOC: &str = "docs/tracku/E2E_SHELL_LIFECYCLE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/e2e-shell-lifecycle.cmd.txt";
    const EVID_DIR: &str = "kernel/logs/e2e-shell-lifecycle";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const MARK: &str = "e2e-shell-lifecycle";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn assert_in_order(body: &str, order: &[&str]) {
        let mut pos = 0usize;
        for token in order {
            let found = body[pos..]
                .find(token)
                .unwrap_or_else(|| panic!("{token} missing after offset {pos}"));
            pos += found + token.len();
        }
    }

    #[test]
    fn oracle_op_and_gate() {
        let ipc = read_anchor(IPC_RS);
        assert!(ipc.contains("pub const OP_PROBE_DEATH: u64 = 5;"));
        let registry = flat(&read_anchor(REGISTRY_RS));
        assert_in_order(
            &registry,
            &[
                "OP_PROBE_DEATH=>{",
                "out.badge!=0{",
                "status=9;", // NOTIFY_DENIED — badged callers hold no probe authority
                "caller_owns_row(out.sender_tid)",
                "letdead_tid=msg.words[1];",
                "dead_tid==0||dead_tid==TOMBSTONE_TID",
                "status=2;", // BAD_REQUEST
                "tcb_bind_thread(REGISTRY_PROBE_TCB_SLOT,dead_tid).is_ok()",
                "status=7;", // LEASE_OWNER_LIVE
                "status=0;", // proven dead
            ],
        );
        assert!(registry.contains("fncaller_owns_row(&self,tid:u64)->bool"));
    }

    #[test]
    fn pm_epoch_reclaim_leg() {
        let door = flat(&read_anchor(PM_DOOR_RS));
        assert!(door.contains("OP_PROBE_DEATH"));
        assert!(door.contains("fnregistry_probe_dead(tid:u64)->bool"));
        assert_in_order(
            &door,
            &[
                "bound_tid!=0",
                "bound_tid!=sender",
                "registry_probe_dead(bound_tid)",
                "[SPAWN]pmepochreclaimeddead-tid=",
                "bound_tid=0;",
                "bound_name=None;",
                "pull.lapse();",
                "stage.lapse();",
            ],
        );
        // The busy leg still refuses a live foreign holder.
        assert!(door.contains("SPAWN_ERR_BUSY"));
    }

    #[test]
    fn d3_session_reap_legs() {
        let vfs = flat(&read_anchor(VFS_RS));
        assert!(vfs.contains("fnregistry_probe_dead(tid:u64)->bool"));
        assert_in_order(
            &vfs,
            &[
                "sess.bound_tid(i)",
                "registry_probe_dead(dead_tid)",
                "sess.release(i)",
                "client.close(FileDescriptor::new(",
                "SESS_STAGE))[i].fill(0)",
                "[VFS]sessionreapedtid=",
                "sessions-full",
            ],
        );
        let tmpfs = flat(&read_anchor(TMPFS_RS));
        assert!(tmpfs.contains("fnregistry_probe_dead(tid:u64)->bool"));
        assert_in_order(
            &tmpfs,
            &[
                "sess.bound_tid(i)",
                "registry_probe_dead(dead_tid)",
                "sess.release(i)",
                "tfds[i][h]=None",
                "SESS_STAGE))[i].fill(0)",
                "[TMPFS]sessionreapedtid=",
                "sessions-full",
            ],
        );
    }

    #[test]
    fn gauntlet_owned_window_leg() {
        // F-E2E-SH-3: the Part-4 leg moved to bootcheck — a domain
        // whose scratch inventory is zeroed and whose root carries no
        // SystemManager profile. The claimed arm is unreachable; the
        // contract-correct verdict is the ownership gate's fail-closed
        // refusal, and the leg must assert it rather than demand the
        // mint it can never perform.
        let gauntlet = flat(&read_anchor(GAUNTLET_RS));
        assert_in_order(
            &gauntlet,
            &[
                "letmutrecord_claimed=false;",
                "record_claimed=true;",
                "if!record_claimed{",
                "unowneddeclared-windowretypeminted",
                "declared-deviceretyperefusedwithoutownership",
            ],
        );
        // The kernel-side gate that produces the refusal.
        let space = flat(&read_anchor(CAP_SPACE_RS));
        assert!(space.contains("IoMemretypeoveradeclareddevicewindowrequiresownership"));
    }

    #[test]
    fn console_read_drain_leg() {
        // F-E2E-SH-4: a swallowed IRQ-4 edge (or no IRQ at all) leaves
        // the byte FIFO-resident — the READ arm drains hardware on
        // every ring miss before answering NONE, so input can never be
        // lost to an IRQ delivery failure. (Site healed convergently:
        // upstream F-E2E-VFS-1 landed the same drain arm; the merged
        // shape is asserted here.)
        let console = flat(&read_anchor(CONSOLE_RS));
        assert_in_order(
            &console,
            &[
                "CONSOLE_OP_READ=>matchrx_pop(){",
                "Some(byte)=>cc::console_reply(cc::CONSOLE_OP_BYTE,byteasu32),",
                "None=>matchuart_drain_rx(){",
                "0=>cc::console_reply(cc::CONSOLE_OP_NONE,0)",
            ],
        );
    }

    #[test]
    fn ctrl_l_redraws_caller_prompt() {
        // Lane 1 (shell-ux): `con_read_line` is shared by five
        // readers with DIFFERENT prompts (top REPL `veridian> `,
        // `edit` sub-REPL `ed> ` + prompt-less input mode, `read
        // [-p ...]`, tool-confirm `confirm? [y/n] `). Its `^L` arm
        // used to hard-code `PROMPT`, redrawing `veridian> ` over
        // every sub-REPL. The redraw now writes the caller-armed
        // `LINE_PROMPT_PTR/LEN`; every call site arms its own
        // prompt first. The `con_read_line` signature is untouched
        // (frozen pins assert it verbatim).
        let shell = read_anchor(SHELL_RS);
        let f = flat(&shell);
        assert!(f.contains("fncon_read_line(con:u64,buf:&mut[u8])->usize"));
        assert!(f.contains("staticmutLINE_PROMPT_PTR"));
        assert!(f.contains("fnarm_line_prompt(p:&[u8])"));
        for arm in [
            "arm_line_prompt(PROMPT)",
            "arm_line_prompt(EDIT_PROMPT)",
            "arm_line_prompt(b\"\")",
            "arm_line_prompt(b\"confirm?[y/n]\")",
            "arm_line_prompt(matchprompt{Some(p)=>p.as_bytes(),None=>b\"\",})",
        ] {
            assert!(f.contains(arm), "shell missing caller arm `{arm}`");
        }
        let start = shell.find("0x0c =>").expect("^L arm gone");
        let end = shell[start..]
            .find("0x1b =>")
            .map(|i| start + i)
            .expect("^L arm terminator gone");
        let redraw = &shell[start..end];
        assert!(
            redraw.contains("LINE_PROMPT_PTR"),
            "^L arm no longer redraws the caller prompt"
        );
        assert!(
            !redraw.contains("con_write(con, PROMPT)"),
            "^L arm still hard-codes PROMPT"
        );
    }

    #[test]
    fn session_script_legs() {
        let script = read_anchor(SCRIPT);
        // Every send is marker-gated, never wall-clock.
        assert!(script.contains("[SHELL] cmd="));
        assert!(script.contains("gate_marker"));
        for leg in [
            "run bye",
            "run hello",
            "run bench",
            "run filereader",
            "run fsbind",
            "run pmprobe",
            "pool-exhausted",
            "sessions-full",
            "too-many-files",
            "E2E-BURST-OK",
            "[SHELL] parked",
            "session reaped",
            "epoch reclaimed",
        ] {
            assert!(script.contains(leg), "script missing leg literal {leg}");
        }
        assert_exec_bit(&anchor_path(SCRIPT), "e2e-shell-lifecycle runner");
    }

    #[test]
    fn records_set() {
        // Pin + doc + tracker END row + lib.rs x3 + .gitignore
        // negations + non-empty sidecar.
        assert!(read_anchor(DOC).contains("e2e-shell-lifecycle"));
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("pub mod r_e2e_shell_lifecycle;"));
        assert!(lib.contains("\"r_e2e_shell_lifecycle\""));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| e2e-shell-lifecycle |"));
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/e2e-shell-lifecycle/**"));
        assert!(gi.contains("!kernel/logs/solo-integration/e2e-shell-lifecycle.cmd.txt"));
        let sidecar = read_anchor(SIDECAR);
        assert!(sidecar.contains(MARK));
        // Ledger: only real-hit defects minted, all MERGED.
        let ledger = read_anchor(LEDGER);
        assert!(ledger.contains("F-E2E-SH-"));
        for row in ledger.lines().filter(|l| l.contains("F-E2E-SH-")) {
            if row.starts_with('|') {
                assert!(row.contains("MERGED"), "ledger row not merged: {row}");
            }
        }
        // Evidence dir non-empty.
        let n = std::fs::read_dir(anchor_path(EVID_DIR))
            .expect("evidence dir")
            .count();
        assert!(n > 0, "evidence dir empty");
        assert!(successor_admits("| e2e-shell-lifecycle |"));
        assert!(successor_admits("pub mod r_e2e_shell_lifecycle;"));
    }
}
