//! Lane 8 Wave-47 census pins (base b7e0cbf0c, wave46 F1 landed):
//! PRE-write-door baseline truth for the guest shell dispatch in
//! `init/src/main.rs` (`execute_command`) and the help lines in
//! `init/src/shell_filecmds.rs`. Today the dispatch chain is, in
//! index order: help, echo-prefix (`echo `), echo, mem, ps, cap,
//! ls (exact-or-prefix compound), cat (exact-or-prefix compound),
//! else (Unknown command). `HELP_LS`/`HELP_CAT` are each defined
//! once in shell_filecmds.rs and used twice in main.rs (one
//! `.as_ptr()`, one `.len()`), inside the help arm only. No
//! `write` verb, `HELP_WRITE`, `parse_write`, or `run_write`
//! exists in either file today (the quoted-verb needles cannot
//! false-positive on the `write_*` helper names). These baselines
//! flip when the write arm lands (see per-test FLIP notes).
//! Test-only: QEMU absent, TESTED only, never BOOTED.

use crate::source_pins;

fn window<'a>(src: &'a str, start_anchor: &str, end_anchor: &str) -> &'a str {
    let start = src.find(start_anchor).expect("window start anchor");
    let end = src[start..]
        .find(end_anchor)
        .unwrap_or_else(|| panic!("window end anchor"))
        + start;
    &src[start..end]
}

fn count(src: &str, needle: &str) -> usize {
    src.matches(needle).count()
}

fn idx(src: &str, needle: &str) -> usize {
    src.find(needle)
        .unwrap_or_else(|| panic!("anchor must exist"))
}

const EXECUTE_COMMAND: &str = "fn execute_command(";
const SHELL_MAIN: &str = "fn shell_main()";
const HELP_ARM: &str = "raw_eq(cmd_ptr, cmd_len, &raw const *b\"help\" as *const u8, 4)";
const ECHO_PREFIX_ARM: &str =
    "raw_starts_with(cmd_ptr, cmd_len, &raw const *b\"echo \" as *const u8, 5)";
const ECHO_ARM: &str = "raw_eq(cmd_ptr, cmd_len, &raw const *b\"echo\" as *const u8, 4)";
const MEM_ARM: &str = "raw_eq(cmd_ptr, cmd_len, &raw const *b\"mem\" as *const u8, 3)";
const PS_ARM: &str = "raw_eq(cmd_ptr, cmd_len, &raw const *b\"ps\" as *const u8, 2)";
const CAP_ARM: &str = "raw_eq(cmd_ptr, cmd_len, &raw const *b\"cap\" as *const u8, 3)";
const LS_EQ_ARM: &str = "raw_eq(cmd_ptr, cmd_len, &raw const *b\"ls\" as *const u8, 2)";
const LS_PREFIX_ARM: &str =
    "raw_starts_with(cmd_ptr, cmd_len, &raw const *b\"ls \" as *const u8, 3)";
const CAT_EQ_ARM: &str = "raw_eq(cmd_ptr, cmd_len, &raw const *b\"cat\" as *const u8, 3)";
const CAT_PREFIX_ARM: &str =
    "raw_starts_with(cmd_ptr, cmd_len, &raw const *b\"cat \" as *const u8, 4)";
// Final else only: the exact head keeps the echo arm's inline
// `if cmd_len >= 5 { .. } else { 0 }` out of this needle.
const ELSE_UNKNOWN_ARM: &str = concat!(
    "    } else {\n",
    "        shell_write_str(\n",
    "            shell_shmem,\n",
    "            &raw const *b\"Unknown command:"
);
const HELP_LS_NAME: &str = "HELP_LS";
const HELP_CAT_NAME: &str = "HELP_CAT";
const HELP_LS_PTR: &str = "shell_filecmds::HELP_LS.as_ptr()";
const HELP_LS_LEN: &str = "shell_filecmds::HELP_LS.len()";
const HELP_CAT_PTR: &str = "shell_filecmds::HELP_CAT.as_ptr()";
const HELP_CAT_LEN: &str = "shell_filecmds::HELP_CAT.len()";
const HELP_LS_DEF: &str =
    "pub const HELP_LS: &[u8] = b\"  ls [path]     List directory entries (VFS conditional)\\r\\n\";";
const HELP_CAT_DEF: &str =
    "pub const HELP_CAT: &[u8] = b\"  cat <path>    Show file contents (VFS conditional)\\r\\n\";";

// ---------------------------------------------------------------------
// (1) execute_command dispatch arm order in the execute_command
// window (execute_command .. shell_main): help, echo-prefix,
// echo, mem, ps, cap, ls, cat, else -- strictly by index. Each
// exact arm needle is x1 in the window and x1 file-wide in
// main.rs. FLIP on the write arm: the strict total order gains
// the write arm between its neighbours (the existing relative
// order of the nine current arms should otherwise hold), and
// any x1 count whose needle the new arm reuses.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave47_census_execute_command_arm_order_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let exec = window(&main, EXECUTE_COMMAND, SHELL_MAIN);
    assert_eq!(
        count(&exec, EXECUTE_COMMAND),
        1,
        "execute_command definition census in window"
    );
    assert_eq!(
        count(&main, EXECUTE_COMMAND),
        1,
        "execute_command definition census file-wide in main"
    );
    for (label, needle) in [
        ("help", HELP_ARM),
        ("echo-prefix", ECHO_PREFIX_ARM),
        ("echo", ECHO_ARM),
        ("mem", MEM_ARM),
        ("ps", PS_ARM),
        ("cap", CAP_ARM),
        ("ls-exact", LS_EQ_ARM),
        ("ls-prefix", LS_PREFIX_ARM),
        ("cat-exact", CAT_EQ_ARM),
        ("cat-prefix", CAT_PREFIX_ARM),
        ("else-unknown", ELSE_UNKNOWN_ARM),
    ] {
        assert_eq!(
            count(&exec, needle),
            1,
            "{label} arm census in execute_command window"
        );
        assert_eq!(
            count(&main, needle),
            1,
            "{label} arm census file-wide in main"
        );
    }
    // Total order by index: help < echo-prefix < echo < mem <
    // ps < cap < ls (exact then prefix) < cat (exact then
    // prefix) < else-unknown.
    let order = [
        HELP_ARM,
        ECHO_PREFIX_ARM,
        ECHO_ARM,
        MEM_ARM,
        PS_ARM,
        CAP_ARM,
        LS_EQ_ARM,
        LS_PREFIX_ARM,
        CAT_EQ_ARM,
        CAT_PREFIX_ARM,
        ELSE_UNKNOWN_ARM,
    ];
    for pair in order.windows(2) {
        assert!(
            idx(&exec, pair[0]) < idx(&exec, pair[1]),
            "arm order: {} before {}",
            &pair[0][..pair[0].len().min(48)],
            &pair[1][..pair[1].len().min(48)]
        );
    }
}

// ---------------------------------------------------------------------
// (2) HELP census: HELP_LS/HELP_CAT defined x1 each in
// shell_filecmds.rs (name x1 each there), used x2 each in
// main.rs (one .as_ptr() + one .len() each, window and
// file-wide alike), in the help arm, LS before CAT, ptr before
// its len. FLIP on the write arm/help door: a HELP_WRITE line
// and its ptr+len pair, and any x2 count if the help block is
// restructured.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave47_census_help_ls_cat_ptr_len_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let shell = source_pins::read_anchor("init/src/shell_filecmds.rs");
    let exec = window(&main, EXECUTE_COMMAND, SHELL_MAIN);
    assert_eq!(
        count(&shell, HELP_LS_DEF),
        1,
        "HELP_LS definition line census in shell_filecmds"
    );
    assert_eq!(
        count(&shell, HELP_CAT_DEF),
        1,
        "HELP_CAT definition line census in shell_filecmds"
    );
    assert_eq!(
        count(&shell, HELP_LS_NAME),
        1,
        "HELP_LS name census in shell_filecmds"
    );
    assert_eq!(
        count(&shell, HELP_CAT_NAME),
        1,
        "HELP_CAT name census in shell_filecmds"
    );
    assert_eq!(
        count(&main, HELP_LS_NAME),
        2,
        "HELP_LS name census file-wide in main (ptr+len)"
    );
    assert_eq!(
        count(&main, HELP_CAT_NAME),
        2,
        "HELP_CAT name census file-wide in main (ptr+len)"
    );
    assert_eq!(
        count(&exec, HELP_LS_NAME),
        2,
        "HELP_LS name census in execute_command window (ptr+len)"
    );
    assert_eq!(
        count(&exec, HELP_CAT_NAME),
        2,
        "HELP_CAT name census in execute_command window (ptr+len)"
    );
    for (label, needle) in [
        ("HELP_LS.as_ptr()", HELP_LS_PTR),
        ("HELP_LS.len()", HELP_LS_LEN),
        ("HELP_CAT.as_ptr()", HELP_CAT_PTR),
        ("HELP_CAT.len()", HELP_CAT_LEN),
    ] {
        assert_eq!(
            count(&exec, needle),
            1,
            "{label} census in execute_command window"
        );
        assert_eq!(count(&main, needle), 1, "{label} census file-wide in main");
        assert_eq!(count(&shell, needle), 0, "{label} census in shell_filecmds");
    }
    // Inside the help arm only: help < LS ptr < LS len < CAT
    // ptr < CAT len < echo-prefix arm.
    assert!(
        idx(&exec, HELP_ARM) < idx(&exec, HELP_LS_PTR),
        "order: help arm before HELP_LS ptr"
    );
    assert!(
        idx(&exec, HELP_LS_PTR) < idx(&exec, HELP_LS_LEN),
        "order: HELP_LS ptr before HELP_LS len"
    );
    assert!(
        idx(&exec, HELP_LS_LEN) < idx(&exec, HELP_CAT_PTR),
        "order: HELP_LS len before HELP_CAT ptr"
    );
    assert!(
        idx(&exec, HELP_CAT_PTR) < idx(&exec, HELP_CAT_LEN),
        "order: HELP_CAT ptr before HELP_CAT len"
    );
    assert!(
        idx(&exec, HELP_CAT_LEN) < idx(&exec, ECHO_PREFIX_ARM),
        "order: HELP_CAT len before echo-prefix arm"
    );
}

// ---------------------------------------------------------------------
// (3) Write verb absent today: no quoted `write`/`write ` verb,
// no HELP_WRITE, no parse_write/run_write in the
// execute_command window, file-wide in main.rs, or in
// shell_filecmds.rs. (write_conditional/write_error helpers
// exist; the quoted needles keep this honest.) FLIP on the
// write door: every x0 here for the spelling the door lands.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave47_census_write_verb_absent_pin() {
    let main = source_pins::read_anchor("init/src/main.rs");
    let shell = source_pins::read_anchor("init/src/shell_filecmds.rs");
    let exec = window(&main, EXECUTE_COMMAND, SHELL_MAIN);
    for (label, needle) in [
        ("quoted write verb", "b\"write\""),
        ("quoted write-prefix verb", "b\"write \""),
        ("HELP_WRITE", "HELP_WRITE"),
        ("parse_write", "parse_write"),
        ("run_write", "run_write"),
    ] {
        assert_eq!(
            count(&exec, needle),
            0,
            "{label} census in execute_command window (PRE-write-door)"
        );
        assert_eq!(
            count(&main, needle),
            0,
            "{label} census file-wide in main (PRE-write-door)"
        );
        assert_eq!(
            count(&shell, needle),
            0,
            "{label} census in shell_filecmds (PRE-write-door)"
        );
    }
}
