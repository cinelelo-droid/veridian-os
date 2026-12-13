//! Lane 8 Wave-30 (fresh verification of integrated tip "912014c44"):
//! adversarial pins for five items. (1) OFT check_admission versus
//! allocate: fresh mirrors of both bodies over a capacity, occupancy
//! and counter grid; the pre-check refuses exactly the cases the
//! post-driver allocate refuses with the same typed error, except
//! the zero-counter free-slot cell (InternalError pre-driver versus
//! InvalidInput post-driver through the handler INVALID conversion).
//! (2) Shown-token extraction versus split_args: mirrors of both
//! tokenizers over edge lines, second-token equality grounded in the
//! real parse_ls and parse_cat, shown extraction source-pinned at
//! count 2. (3) Range-cap preflight: distinct-releasable mirror
//! against Phase-3 collection conditions over a generated grid with
//! duplicates and outside-tree alias rows. (4) Boot-params spot
//! recount: offset constants parsed from source against an
//! independent protocol table, one synthetic page byte rows checked
//! with literal offsets. (5) Detach census recount: func-clear and
//! ping-None production sites in vb_decide.rs, exported and
//! export_id standing fields untouched by the detach arm.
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

fn idx(src: &str, needle: &str) -> usize {
    src.find(needle)
        .unwrap_or_else(|| panic!("anchor {needle:?} must exist"))
}

// ---------------------------------------------------------------------
// (1) OFT check_admission versus allocate. check_admission order:
// slot (all occupied) TooManyOpenFilesGlobal, then zero counter
// InternalError, then checked counter InternalError. allocate
// order: slot position TooManyOpenFilesGlobal, then handle minted
// from the raw counter, then checked counter InternalError. So the
// zero counter with a free slot allocates an INVALID handle (post-
// driver the handler converts it to InvalidInput), while the
// pre-check refuses it InternalError before any driver mutation.
// Full-plus-zero and full-plus-MAX stay TooMany in both bodies
// (slot first in both). The adjacent prepare_allocation body keeps
// the opposite precedence (zero before slot); pinned as census.
// ---------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Admit {
    Ok,
    TooMany,
    Internal,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum AllocOutcome {
    OkValid,
    OkInvalid,
    TooMany,
    Internal,
}

fn check_mirror(cap: usize, occ: usize, next: u64) -> Admit {
    if occ >= cap {
        return Admit::TooMany;
    }
    if next == 0 {
        return Admit::Internal;
    }
    if next.checked_add(1).is_none() {
        return Admit::Internal;
    }
    Admit::Ok
}

fn allocate_mirror(cap: usize, occ: usize, next: u64) -> AllocOutcome {
    if occ >= cap {
        return AllocOutcome::TooMany;
    }
    if next.checked_add(1).is_none() {
        return AllocOutcome::Internal;
    }
    if next == 0 {
        return AllocOutcome::OkInvalid;
    }
    AllocOutcome::OkValid
}

fn alloc_name(outcome: AllocOutcome) -> &'static str {
    match outcome {
        AllocOutcome::OkValid => "Ok",
        AllocOutcome::OkInvalid => "InvalidInput",
        AllocOutcome::TooMany => "TooManyOpenFilesGlobal",
        AllocOutcome::Internal => "InternalError",
    }
}

fn check_name(outcome: Admit) -> &'static str {
    match outcome {
        Admit::Ok => "Ok",
        Admit::TooMany => "TooManyOpenFilesGlobal",
        Admit::Internal => "InternalError",
    }
}

#[test]
fn lane8_wave30_oft_admission_vs_allocate_pin() {
    let max = u64::MAX;
    let (mut cells, mut divergences, mut same_too_many, mut same_internal, mut same_ok) =
        (0u32, 0u32, 0u32, 0u32, 0u32);
    for cap in [0usize, 1, 3] {
        for occ in 0..=cap {
            for next in [0u64, 1, 2, max - 1, max] {
                cells += 1;
                let check = check_mirror(cap, occ, next);
                let alloc = allocate_mirror(cap, occ, next);
                let (check_s, alloc_s) = (check_name(check), alloc_name(alloc));
                if check_s != alloc_s {
                    divergences += 1;
                    assert_eq!(
                        next, 0,
                        "divergence only at zero counter (cap {cap} occ {occ})"
                    );
                    assert!(
                        occ < cap,
                        "divergence only with a free slot (cap {cap} occ {occ})"
                    );
                    assert_eq!(check, Admit::Internal, "zero pre-check is InternalError");
                    assert_eq!(alloc, AllocOutcome::OkInvalid, "zero allocate is OkInvalid");
                } else {
                    match check {
                        Admit::TooMany => {
                            same_too_many += 1;
                            assert_eq!(occ, cap, "TooMany agreement is the full table");
                        }
                        Admit::Internal => {
                            same_internal += 1;
                            assert_eq!(next, max, "Internal agreement is the exhausted counter");
                            assert!(occ < cap, "Internal agreement needs a free slot");
                        }
                        Admit::Ok => {
                            same_ok += 1;
                            assert!(occ < cap && next != 0 && next != max, "Ok agreement cell");
                        }
                    }
                }
            }
        }
    }
    assert_eq!(cells, 35, "grid cell census");
    assert_eq!(divergences, 4, "zero free-slot divergence recount");
    assert_eq!(same_too_many, 15, "full-table TooMany agreement recount");
    assert_eq!(
        same_internal, 4,
        "exhausted-counter Internal agreement recount"
    );
    assert_eq!(same_ok, 12, "admitted agreement recount");

    // Named precedence rows: slot first in both bodies, so a full
    // table refuses TooMany even at counter 0 or MAX.
    for next in [0u64, 1, max] {
        assert_eq!(
            check_mirror(2, 2, next),
            Admit::TooMany,
            "check slot-first row"
        );
        assert_eq!(
            allocate_mirror(2, 2, next),
            AllocOutcome::TooMany,
            "allocate slot-first row"
        );
    }
    assert_eq!(
        check_mirror(2, 0, 0),
        Admit::Internal,
        "zero free slot pre-check"
    );
    assert_eq!(
        allocate_mirror(2, 0, 0),
        AllocOutcome::OkInvalid,
        "zero free slot allocate"
    );
    assert_eq!(
        check_mirror(2, 0, max),
        Admit::Internal,
        "MAX free slot pre-check"
    );
    assert_eq!(
        allocate_mirror(2, 0, max),
        AllocOutcome::Internal,
        "MAX free slot allocate"
    );

    let server = source_pins::read_anchor("crates/veridian-vfs-core/src/server.rs");

    let check = window(
        &server,
        "fn check_admission(&self) -> VfsResult<()> {",
        "fn prepare_allocation(&self) -> VfsResult<PreparedOftAllocation> {",
    );
    assert!(
        idx(&check, "self.entries.iter().all(|e| e.is_some())")
            < idx(&check, "if self.next_handle == 0")
            && idx(&check, "if self.next_handle == 0") < idx(&check, ".checked_add(1)"),
        "check_admission order slot, zero, checked"
    );
    assert_eq!(
        count(&check, "VfsError::TooManyOpenFilesGlobal"),
        1,
        "check TooMany census"
    );
    assert_eq!(
        count(&check, "VfsError::InternalError"),
        2,
        "check Internal census (zero plus checked)"
    );

    let prep_start = find_after(
        &server,
        idx(&server, "fn check_admission"),
        "fn prepare_allocation(&self) -> VfsResult<PreparedOftAllocation> {",
    );
    let prep_end = find_after(&server, prep_start, "fn commit_prepared_allocation(");
    let prep = &server[prep_start..prep_end];
    assert!(
        idx(&prep, "if self.next_handle == 0") < idx(&prep, ".position(|e| e.is_none())")
            && idx(&prep, ".position(|e| e.is_none())") < idx(&prep, ".checked_add(1)"),
        "prepare_allocation order zero, slot, checked (adjacent body census)"
    );
    assert_eq!(
        count(&prep, "VfsError::TooManyOpenFilesGlobal"),
        1,
        "prepare TooMany census"
    );
    assert_eq!(
        count(&prep, "VfsError::InternalError"),
        2,
        "prepare Internal census"
    );

    let alloc_start = find_after(&server, prep_end, "pub fn allocate(");
    let alloc_end = find_after(&server, alloc_start, "pub fn get(&self, handle: VfsHandle)");
    let alloc = &server[alloc_start..alloc_end];
    assert!(
        idx(&alloc, ".position(|e| e.is_none())") < idx(&alloc, "VfsHandle::new(self.next_handle)")
            && idx(&alloc, "VfsHandle::new(self.next_handle)") < idx(&alloc, ".checked_add(1)"),
        "allocate order slot, handle mint, checked"
    );
    assert_eq!(
        count(&alloc, "VfsError::TooManyOpenFilesGlobal"),
        1,
        "allocate TooMany census"
    );
    assert_eq!(
        count(&alloc, "VfsError::InternalError"),
        1,
        "allocate Internal census (checked only)"
    );
    assert_eq!(
        count(&alloc, "self.entries[idx] = Some(OpenFileEntry {"),
        1,
        "allocate install census"
    );
    assert_eq!(
        count(&alloc, "next_handle == 0"),
        0,
        "allocate carries no zero refusal (handler converts)"
    );

    assert_eq!(
        count(&server, "self.open_files.check_admission()"),
        2,
        "pre-check call census"
    );

    let open = window(&server, "pub fn handle_open(", "pub fn handle_close(");
    assert!(
        idx(&open, "self.open_files.check_admission()") < idx(&open, "driver.open(")
            && idx(&open, "driver.open(") < idx(&open, "self.open_files.allocate(")
            && idx(&open, "self.open_files.allocate(") < idx(&open, "VfsHandle::INVALID")
            && idx(&open, "VfsHandle::INVALID") < idx(&open, "VfsError::InvalidInput"),
        "open handler order pre-check, driver, allocate, INVALID conversion"
    );
    assert_eq!(
        count(&open, "self.open_files.check_admission()"),
        1,
        "open pre-check census"
    );
    assert_eq!(
        count(&open, "VfsError::InvalidInput"),
        1,
        "open INVALID conversion census"
    );

    let create = window(&server, "pub fn handle_create(", "pub fn handle_mkdir(");
    assert!(
        idx(&create, "self.open_files.check_admission()") < idx(&create, "driver.create(")
            && idx(&create, "driver.create(") < idx(&create, "self.open_files.allocate(")
            && idx(&create, "self.open_files.allocate(") < idx(&create, "VfsHandle::INVALID")
            && idx(&create, "VfsHandle::INVALID") < idx(&create, "VfsError::InvalidInput"),
        "create handler order pre-check, driver, allocate, INVALID conversion"
    );
    assert_eq!(
        count(&create, "self.open_files.check_admission()"),
        1,
        "create pre-check census"
    );
    assert_eq!(
        count(&create, "VfsError::InvalidInput"),
        1,
        "create INVALID conversion census"
    );
    assert_eq!(
        count(&server, "never emit a success reply carrying"),
        1,
        "wave-10 INVALID note census"
    );
}

// ---------------------------------------------------------------------
// (2) Shown token versus split_args. The guest shown extraction in
// init main.rs (ls and cat arms) and split_args in
// shell_filecmds.rs share the first two tokens of the same
// space-split with empty tokens filtered out; split_args adds a
// third-token Usage refusal. Tabs are not separators in either.
// Mirrors are grounded against the real parse_ls and parse_cat:
// an Ok argument equals the mirror second token, and every Err is
// predicted by verb mismatch, third token, or cat missing path.
// ---------------------------------------------------------------------

fn tokens_mirror(line: &[u8]) -> (Vec<&[u8]>, bool) {
    let toks: Vec<&[u8]> = line
        .split(|&b| b == b' ')
        .filter(|t| !t.is_empty())
        .collect();
    let third = toks.len() > 2;
    (toks, third)
}

fn shown_mirror(line: &[u8]) -> &[u8] {
    let mut parts = line.split(|&b| b == b' ').filter(|t| !t.is_empty());
    parts.next();
    parts.next().unwrap_or(b"")
}

fn second_mirror(line: &[u8]) -> Option<&[u8]> {
    let mut parts = line.split(|&b| b == b' ').filter(|t| !t.is_empty());
    parts.next();
    parts.next()
}

#[test]
fn lane8_wave30_shown_token_vs_split_args_pin() {
    use crate::init_shell_filecmds::{parse_cat, parse_ls, FileCmdError};

    let rows: &[(&[u8], &[u8], Option<&[u8]>, bool)] = &[
        (b"", b"", None, false),
        (b"   ", b"", None, false),
        (b"ls", b"", None, false),
        (b"cat", b"", None, false),
        (b"ls /", b"/", Some(b"/"), false),
        (b"cat /init", b"/init", Some(b"/init"), false),
        (b"ls  /x", b"/x", Some(b"/x"), false),
        (b"  ls /x", b"/x", Some(b"/x"), false),
        (b"ls /x  ", b"/x", Some(b"/x"), false),
        (b"ls /x ", b"/x", Some(b"/x"), false),
        (b"ls\t/x", b"", None, false),
        (b"cat\t/init", b"", None, false),
        (b"ls \t/x", b"\t/x", Some(b"\t/x"), false),
        (b"ls /a /b", b"/a", Some(b"/a"), true),
        (b"cat  ", b"", None, false),
        (b"ls ", b"", None, false),
        (b"  cat  /a  /b ", b"/a", Some(b"/a"), true),
        (b"cat /a\tb", b"/a\tb", Some(b"/a\tb"), false),
    ];
    assert!(rows.len() >= 17, "edge row census");
    for &(line, want_shown, want_second, want_third) in rows {
        assert_eq!(shown_mirror(line), want_shown, "shown row for {line:?}");
        assert_eq!(
            second_mirror(line),
            want_second,
            "split second row for {line:?}"
        );
        let (toks, third) = tokens_mirror(line);
        assert_eq!(third, want_third, "third-token row for {line:?}");
        assert_eq!(
            toks.get(1).copied(),
            want_second,
            "token list second for {line:?}"
        );
        assert_eq!(
            shown_mirror(line),
            want_second.unwrap_or(b""),
            "shown equals split second token for {line:?}"
        );
        // Grounding in the real parsers, for ls and cat shapes.
        let verb = toks.first().copied().unwrap_or(b"");
        if verb == b"ls" {
            match parse_ls(line) {
                Ok(path) => {
                    if want_second.is_none() {
                        assert_eq!(path, b"/", "bare ls parses to root for {line:?}");
                    } else {
                        assert_eq!(
                            path,
                            want_second.unwrap(),
                            "real ls arg equals shown for {line:?}"
                        );
                    }
                    assert!(!third, "real ls Ok has no third token for {line:?}");
                }
                Err(e) => {
                    // Wave47 lane1 control-byte rule: split_args
                    // third-token Usage wins first; else a
                    // control-bearing path refuses InvalidPath.
                    let control_path = want_second
                        .is_some_and(|p| p.iter().any(|&b| b < 0x20));
                    let want_err = if !third && control_path {
                        FileCmdError::InvalidPath
                    } else {
                        FileCmdError::Usage
                    };
                    assert_eq!(e, want_err, "real ls refusal kind for {line:?}");
                    assert!(
                        third || control_path || verb != b"ls",
                        "real ls refusal predicted for {line:?}"
                    );
                }
            }
        }
        if verb == b"cat" {
            match parse_cat(line) {
                Ok(path) => {
                    assert_eq!(
                        path,
                        want_second.unwrap(),
                        "real cat arg equals shown for {line:?}"
                    );
                    assert!(!third, "real cat Ok has no third token for {line:?}");
                }
                Err(e) => {
                    if third {
                        assert_eq!(
                            e,
                            FileCmdError::Usage,
                            "real cat third-token refusal for {line:?}"
                        );
                    } else if want_second
                        .is_some_and(|p| p.iter().any(|&b| b < 0x20))
                    {
                        // Wave47 lane1: control-bearing cat path.
                        assert_eq!(
                            e,
                            FileCmdError::InvalidPath,
                            "real cat control-path refusal for {line:?}"
                        );
                    } else {
                        assert_eq!(
                            e,
                            FileCmdError::MissingPath,
                            "real cat missing-arg refusal for {line:?}"
                        );
                        assert!(
                            want_second.is_none(),
                            "cat MissingPath has no second token for {line:?}"
                        );
                    }
                }
            }
        }
    }

    // Exhaustive sweep over a small alphabet (letters, space, tab),
    // every line up to length 5: shown always equals the split
    // second token, and the third-token flag matches the token list.
    let alphabet: [u8; 4] = [b'l', b's', b' ', b'\t'];
    let (mut swept, mut with_third, mut with_second) = (0u32, 0u32, 0u32);
    for len in 0..=5u32 {
        let total = 4u32.pow(len);
        for code in 0..total {
            let mut line = [0u8; 5];
            let mut n = code;
            for slot in line.iter_mut().take(len as usize) {
                *slot = alphabet[(n % 4) as usize];
                n /= 4;
            }
            let line = &line[..len as usize];
            let (toks, third) = tokens_mirror(line);
            assert_eq!(
                shown_mirror(line),
                second_mirror(line).unwrap_or(b""),
                "sweep shown for {line:?}"
            );
            assert_eq!(third, toks.len() > 2, "sweep third flag for {line:?}");
            swept += 1;
            if third {
                with_third += 1;
            }
            if toks.len() > 1 {
                with_second += 1;
            }
        }
    }
    assert_eq!(swept, 1365, "sweep census 4^0 through 4^5");
    assert!(with_third > 0, "sweep reaches third-token lines");
    assert!(with_second > 0, "sweep reaches second-token lines");

    // Source census: the shown extraction block appears exactly
    // twice in init main.rs (ls arm and cat arm), and the shared
    // split line appears once in each tokenizer body.
    let main_rs = source_pins::read_anchor("init/src/main.rs");
    let split_line = "let mut parts = line.split(|&b| b == b' ').filter(|t| !t.is_empty());";
    assert_eq!(
        count(&main_rs, "let shown: &[u8] = {"),
        2,
        "shown extraction census"
    );
    assert_eq!(count(&main_rs, split_line), 2, "shown split line census");
    assert_eq!(
        count(&main_rs, "parts.next().unwrap_or(b\"\")"),
        2,
        "shown second-token census"
    );
    let filecmds = source_pins::read_anchor("init/src/shell_filecmds.rs");
    assert_eq!(
        count(&filecmds, split_line),
        1,
        "split_args split line census"
    );
    assert_eq!(
        count(&filecmds, "parts.next().unwrap_or(b\"\")"),
        1,
        "split_args verb census"
    );
    assert_eq!(
        count(&filecmds, "if parts.next().is_some()"),
        1,
        "split_args third-token census"
    );
}

// ---------------------------------------------------------------------
// (3) Range-cap preflight versus Phase-3 collection. Preflight
// mirror: distinct Untyped candidates (first occurrence wins),
// registry extent present, no outside-tree alias row of the same
// type and id. Phase-3 mirror: every candidate in order, skip when
// post-clear referenced (only outside-tree rows survive Phase-2
// clearing of tree slots), push when the extent is still present,
// clearing the extent on push so a duplicate pushes zero times.
// The generated grid carries duplicate candidates, missing extents,
// same-type outside aliases, different-type aliases, and in-tree
// alias rows (cleared post-Phase-2, ignored pre-clear).
// ---------------------------------------------------------------------

const TY_UNTYPED: u8 = 0;
const TY_FRAME: u8 = 1;
const TY_ENDPOINT: u8 = 2;

#[derive(Clone, Copy)]
struct Cand {
    ty: u8,
    id: u64,
}

#[derive(Clone, Copy)]
struct AliasRow {
    cnode: u64,
    ty: u8,
    id: u64,
}

fn outside_referenced(tree: &[u64], rows: &[AliasRow], ty: u8, id: u64) -> bool {
    rows.iter()
        .any(|r| !tree.contains(&r.cnode) && r.ty == ty && r.id == id)
}

fn preflight_mirror(
    cands: &[Cand],
    extent_present: &[bool],
    rows: &[AliasRow],
    tree: &[u64],
) -> usize {
    let mut range_count = 0usize;
    for (index, cand) in cands.iter().enumerate() {
        if cand.ty != TY_UNTYPED {
            continue;
        }
        if cands[..index]
            .iter()
            .any(|seen| seen.ty == TY_UNTYPED && seen.id == cand.id)
        {
            continue;
        }
        if !extent_present[(cand.id - 1) as usize] {
            continue;
        }
        if outside_referenced(tree, rows, cand.ty, cand.id) {
            continue;
        }
        range_count += 1;
    }
    range_count
}

fn phase3_mirror(
    cands: &[Cand],
    extent_present: &[bool],
    rows: &[AliasRow],
    tree: &[u64],
) -> usize {
    let mut extent = extent_present.to_vec();
    let mut pushes = 0usize;
    for cand in cands {
        if cand.ty != TY_UNTYPED {
            continue;
        }
        if outside_referenced(tree, rows, cand.ty, cand.id) {
            continue;
        }
        if extent[(cand.id - 1) as usize] {
            pushes += 1;
            extent[(cand.id - 1) as usize] = false;
        }
    }
    pushes
}

fn u(id: u64) -> Cand {
    Cand { ty: TY_UNTYPED, id }
}

#[test]
fn lane8_wave30_range_cap_preflight_vs_phase3_pin() {
    let tree = [10u64, 11];

    // Named rows with hand counts.
    let cases: &[(&[Cand], [bool; 4], &[AliasRow], usize)] = &[
        (&[u(1), u(1), u(2)], [true, true, false, false], &[], 2),
        (
            &[
                Cand {
                    ty: TY_FRAME,
                    id: 1,
                },
                u(1),
            ],
            [true, false, false, false],
            &[],
            1,
        ),
        (&[u(1), u(1)], [false, false, false, false], &[], 0),
        (
            &[u(1)],
            [true, false, false, false],
            &[AliasRow {
                cnode: 12,
                ty: TY_UNTYPED,
                id: 1,
            }],
            0,
        ),
        (
            &[u(1)],
            [true, false, false, false],
            &[AliasRow {
                cnode: 12,
                ty: TY_FRAME,
                id: 1,
            }],
            1,
        ),
        (
            &[u(1)],
            [true, false, false, false],
            &[AliasRow {
                cnode: 10,
                ty: TY_UNTYPED,
                id: 1,
            }],
            1,
        ),
        (
            &[u(1), u(2)],
            [true, true, false, false],
            &[AliasRow {
                cnode: 99,
                ty: TY_UNTYPED,
                id: 7,
            }],
            2,
        ),
        (
            &[u(2), u(1), u(2), u(1)],
            [true, true, false, false],
            &[AliasRow {
                cnode: 13,
                ty: TY_ENDPOINT,
                id: 2,
            }],
            2,
        ),
    ];
    for (cands, extent, rows, want) in cases {
        assert_eq!(
            preflight_mirror(cands, extent, rows, &tree),
            *want,
            "named preflight row"
        );
        assert_eq!(
            phase3_mirror(cands, extent, rows, &tree),
            *want,
            "named phase3 row"
        );
    }

    // Cap boundary rows: 64 distinct releasable ranges pass both
    // mirrors at the cap; 65 refuse in preflight and the 65th push
    // is where Phase 3 would overflow its collector.
    for (n_ids, want_preflight, fits) in [(64usize, 64usize, true), (65usize, 65usize, false)] {
        let cands: Vec<Cand> = (1..=n_ids as u64).map(u).collect();
        let extent: Vec<bool> = vec![true; n_ids];
        let pre = preflight_mirror(&cands, &extent, &[], &tree);
        let pushes = phase3_mirror(&cands, &extent, &[], &tree);
        assert_eq!(pre, want_preflight, "cap row preflight count {n_ids}");
        assert_eq!(pushes, want_preflight, "cap row phase3 pushes {n_ids}");
        assert_eq!(pre <= 64, fits, "cap row preflight verdict {n_ids}");
        assert_eq!(pushes <= 64, fits, "cap row phase3 fit verdict {n_ids}");
    }

    // Generated grid with a fixed xorshift seed. Categories are
    // counted so a vacuous grid (or a grid that never reaches a
    // shape) fails instead of passing silently.
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut next_rand = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let (mut scenarios, mut cat_dup, mut cat_missing, mut cat_outside, mut cat_tree_alias) =
        (0u32, 0u32, 0u32, 0u32, 0u32);
    let (mut cat_frame_first, mut cat_pushes, mut total_pushes) = (0u32, 0u32, 0u32);
    for _ in 0..3000 {
        let n_cands = (next_rand() % 9) as usize;
        let mut cands = Vec::new();
        for _ in 0..n_cands {
            cands.push(Cand {
                ty: (next_rand() % 3) as u8,
                id: next_rand() % 4 + 1,
            });
        }
        let extent: Vec<bool> = (0..4).map(|_| next_rand() % 3 != 0).collect();
        let n_rows = (next_rand() % 5) as usize;
        let mut rows = Vec::new();
        for _ in 0..n_rows {
            rows.push(AliasRow {
                cnode: [10u64, 11, 12, 13][(next_rand() % 4) as usize],
                ty: (next_rand() % 3) as u8,
                id: next_rand() % 4 + 1,
            });
        }
        let pre = preflight_mirror(&cands, &extent, &rows, &tree);
        let pushes = phase3_mirror(&cands, &extent, &rows, &tree);
        assert_eq!(pre, pushes, "preflight equals phase3 on generated scenario");
        scenarios += 1;
        total_pushes += pushes as u32;
        if pushes > 0 {
            cat_pushes += 1;
        }
        let mut seen_untyped: Vec<u64> = Vec::new();
        for cand in &cands {
            if cand.ty == TY_UNTYPED {
                if seen_untyped.contains(&cand.id) {
                    cat_dup += 1;
                }
                seen_untyped.push(cand.id);
                if !extent[(cand.id - 1) as usize] {
                    cat_missing += 1;
                }
                if rows
                    .iter()
                    .any(|r| !tree.contains(&r.cnode) && r.ty == TY_UNTYPED && r.id == cand.id)
                {
                    cat_outside += 1;
                }
                if rows
                    .iter()
                    .any(|r| tree.contains(&r.cnode) && r.ty == TY_UNTYPED && r.id == cand.id)
                {
                    cat_tree_alias += 1;
                }
            }
        }
        if cands.iter().any(|c| c.ty == TY_FRAME) && cands.iter().any(|c| c.ty == TY_UNTYPED) {
            cat_frame_first += 1;
        }
    }
    assert_eq!(scenarios, 3000, "generated scenario census");
    assert!(cat_dup > 50, "grid reaches duplicate untyped candidates");
    assert!(cat_missing > 50, "grid reaches missing extents");
    assert!(cat_outside > 50, "grid reaches outside-tree alias rows");
    assert!(cat_tree_alias > 50, "grid reaches in-tree alias rows");
    assert!(
        cat_frame_first > 100,
        "grid mixes frame and untyped candidates"
    );
    assert!(cat_pushes > 500, "grid reaches releasable ranges");
    assert!(total_pushes > 500, "grid push total is material");

    // Source census in space.rs: collector cap, preflight order,
    // Phase-3 push order, and the reference scans each body uses.
    let space = source_pins::read_anchor("kernel/src/cap/space.rs");
    assert_eq!(
        count(&space, "const MAX_DESTROY_UNTYPED_RANGES: usize = 64;"),
        1,
        "cap const census"
    );
    assert_eq!(
        count(&space, "MAX_DESTROY_UNTYPED_RANGES"),
        3,
        "cap uses census (def, preflight, Vec)"
    );
    assert_eq!(
        count(&space, "untyped range overflow"),
        2,
        "overflow refusal census (preflight plus push)"
    );

    let pre = window(
        &space,
        "// Preflight BEFORE any mutation (wave-30 proc29):",
        "// Phase 2: revoke CDT nodes + clear slots",
    );
    assert!(
        idx(&pre, "if candidates[..index]") < idx(&pre, "space.untyped(obj_id).is_none()")
            && idx(&pre, "space.untyped(obj_id).is_none()")
                < idx(
                    &pre,
                    "space.referenced_outside_tree(&tree, cap_type, obj_id)"
                )
            && idx(
                &pre,
                "space.referenced_outside_tree(&tree, cap_type, obj_id)"
            ) < idx(&pre, "range_count += 1;")
            && idx(&pre, "range_count += 1;")
                < idx(&pre, "if range_count > MAX_DESTROY_UNTYPED_RANGES"),
        "preflight order dedup, extent, outside reference, count, cap"
    );
    assert_eq!(
        count(&pre, "range_count += 1;"),
        1,
        "preflight increment census"
    );
    assert_eq!(
        count(&pre, "return Err(\"untyped range overflow\");"),
        1,
        "preflight refusal census"
    );

    let phase3_start = idx(
        &space,
        "// Phase 3: free unreferenced objects, untypeds first",
    );
    let phase3_end = find_after(
        &space,
        phase3_start,
        "space.cnodes[(obj_id - 1) as usize] = None;",
    );
    let phase3 = &space[phase3_start..phase3_end];
    assert!(
        idx(&phase3, "space.object_referenced(cap_type, obj_id)")
            < idx(&phase3, "let extent = space")
            && idx(&phase3, "let extent = space") < idx(&phase3, ".push((base.as_u64(), len))")
            && idx(&phase3, ".push((base.as_u64(), len))")
                < idx(&phase3, "space.untypeds[(obj_id - 1) as usize] = None;"),
        "phase3 order referenced check, extent copy, push, registry clear"
    );
    assert_eq!(
        count(&phase3, ".push((base.as_u64(), len))"),
        1,
        "phase3 range push census"
    );
    assert!(
        idx(&space, "// Preflight BEFORE any mutation (wave-30 proc29):") < phase3_start,
        "preflight precedes phase 3"
    );
    assert_eq!(
        count(&space, "space.object_referenced(cap_type, obj_id)"),
        2,
        "object_referenced call census in destroy"
    );
    assert_eq!(
        count(
            &space,
            "space.referenced_outside_tree(&tree, cap_type, obj_id)"
        ),
        1,
        "outside-tree call census"
    );
    assert_eq!(count(&space, "fn referenced_outside_tree(&self, tree: &[u64], cap_type: CapType, obj_id: u64) -> bool"), 1, "outside-tree definition census");
    assert_eq!(
        count(
            &space,
            "fn object_referenced(&self, cap_type: CapType, obj_id: u64) -> bool"
        ),
        1,
        "object_referenced definition census"
    );
}

// ---------------------------------------------------------------------
// (4) Boot-params spot recount. Offset constants are parsed out of
// the linux_boot.rs source text and compared against an independent
// protocol table (setup_sects 0x01f1, boot_flag 0x01fe, header
// magic 0x0202, version 0x0206, cmd_line_ptr 0x0228, cmdline_size
// 0x0238) and against the compiled constants. One synthetic page
// is then built with literal offsets only (copy window, stamps),
// populated through the real populate helper, and its byte rows
// checked literally, including cmdline_size counting the NUL.
// ---------------------------------------------------------------------

fn parse_hex_const(src: &str, name: &str) -> u64 {
    let anchor = format!("pub const {name}: usize = 0x");
    let start = idx(src, &anchor) + anchor.len();
    let rest = &src[start..];
    let hex: String = rest.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    assert!(!hex.is_empty(), "hex value for {name}");
    u64::from_str_radix(&hex, 16).expect("hex const parses")
}

fn read_u32_le_at(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn read_u16_le_at(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

#[test]
fn lane8_wave30_boot_params_offset_recount_pin() {
    use crate::linux_boot::{
        populate_linux_boot_params_fields, BzImageHeader, LinuxBootParamsFields, BZ_BOOT_FLAG_OFF,
        BZ_CMDLINE_SIZE_OFF, BZ_CMD_LINE_PTR_OFF, BZ_HEADER_MAGIC_OFF, BZ_SETUP_SECTS_OFF,
        BZ_VERSION_OFF, MOCK_BZIMAGE,
    };

    let linux_boot = source_pins::read_anchor("kernel/src/arch/x86_64/linux_boot.rs");
    let table: [(&str, u64, usize); 6] = [
        ("BZ_SETUP_SECTS_OFF", 0x01f1, BZ_SETUP_SECTS_OFF),
        ("BZ_BOOT_FLAG_OFF", 0x01fe, BZ_BOOT_FLAG_OFF),
        ("BZ_HEADER_MAGIC_OFF", 0x0202, BZ_HEADER_MAGIC_OFF),
        ("BZ_VERSION_OFF", 0x0206, BZ_VERSION_OFF),
        ("BZ_CMD_LINE_PTR_OFF", 0x0228, BZ_CMD_LINE_PTR_OFF),
        ("BZ_CMDLINE_SIZE_OFF", 0x0238, BZ_CMDLINE_SIZE_OFF),
    ];
    for (name, want, compiled) in table {
        assert_eq!(
            parse_hex_const(&linux_boot, name),
            want,
            "source offset for {name}"
        );
        assert_eq!(compiled as u64, want, "compiled offset for {name}");
    }

    let header = BzImageHeader::parse(&MOCK_BZIMAGE).expect("mock image must parse");
    let build_page = |cmdline: &[u8], cmdline_gpa: u64| -> [u8; 4096] {
        let mut page = [0u8; 4096];
        let setup_end = core::cmp::min(0x0290usize, MOCK_BZIMAGE.len());
        page[0x01f1..setup_end].copy_from_slice(&MOCK_BZIMAGE[0x01f1..setup_end]);
        page[0x01fe] = 0x55;
        page[0x01ff] = 0xaa;
        page[0x0202..0x0206].copy_from_slice(b"HdrS");
        page[0x0210] = 0xff;
        page[0x0211] |= 0x80;
        page[0x0214..0x0218].copy_from_slice(&0x0100_0000u32.to_le_bytes());
        page[0x0224..0x0226].copy_from_slice(&0xe000u16.to_le_bytes());
        populate_linux_boot_params_fields(
            &mut page,
            &header,
            &LinuxBootParamsFields {
                cmdline_gpa,
                cmdline_len: cmdline.len() as u64,
                initramfs_gpa: None,
                initramfs_len: 0,
            },
        )
        .expect("mock protocol must populate");
        page
    };

    for (cmdline, gpa) in [
        (b"x\0".as_slice(), 0x0009_8000u64),
        (b"console=ttyS0 quiet\0".as_slice(), 0x0030_0000u64),
    ] {
        assert_eq!(
            cmdline[cmdline.len() - 1],
            0,
            "synthetic cmdline is NUL terminated"
        );
        assert!(
            !cmdline[..cmdline.len() - 1].contains(&0),
            "synthetic cmdline has no interior NUL"
        );
        let page = build_page(cmdline, gpa);

        // Boot flag row: bytes 55 aa at 0x01fe, u16 reads 0xaa55.
        // The two bytes before it and after it stay verbatim file
        // bytes from the copy window (0x01f1..0x0290).
        assert_eq!(page[0x01fe], 0x55, "boot_flag low stamp byte");
        assert_eq!(page[0x01ff], 0xaa, "boot_flag high stamp byte");
        assert_eq!(read_u16_le_at(&page, 0x01fe), 0xaa55, "boot_flag u16 row");
        assert_eq!(
            page[0x01fd], MOCK_BZIMAGE[0x01fd],
            "byte before boot_flag is verbatim"
        );
        assert_eq!(
            &page[0x0200..0x0202],
            &MOCK_BZIMAGE[0x0200..0x0202],
            "gap after boot_flag is verbatim"
        );
        assert_eq!(
            page[0x01f1], MOCK_BZIMAGE[0x01f1],
            "setup_sects byte is verbatim"
        );

        // Header magic row: H d r S byte by byte at 0x0202.
        assert_eq!(page[0x0202], b'H', "magic byte 0");
        assert_eq!(page[0x0203], b'd', "magic byte 1");
        assert_eq!(page[0x0204], b'r', "magic byte 2");
        assert_eq!(page[0x0205], b'S', "magic byte 3");
        assert_eq!(
            &page[0x0206..0x0208],
            &MOCK_BZIMAGE[0x0206..0x0208],
            "version bytes are verbatim"
        );

        // Cmdline pointer and size rows. Size counts the NUL: it
        // equals the full slice length, never the text length.
        assert_eq!(
            &page[0x0228..0x022c],
            &(gpa as u32).to_le_bytes(),
            "cmd_line_ptr row bytes"
        );
        assert_eq!(
            read_u32_le_at(&page, 0x0228) as u64,
            gpa,
            "cmd_line_ptr row value"
        );
        assert_eq!(
            &page[0x0238..0x023c],
            &(cmdline.len() as u32).to_le_bytes(),
            "cmdline_size row bytes include NUL"
        );
        assert_eq!(
            read_u32_le_at(&page, 0x0238) as usize,
            cmdline.len(),
            "cmdline_size value"
        );
        assert_ne!(
            read_u32_le_at(&page, 0x0238) as usize,
            cmdline.len() - 1,
            "cmdline_size is not the text length without NUL"
        );
        assert_eq!(
            &page[0x0234..0x0238],
            &MOCK_BZIMAGE[0x0234..0x0238],
            "bytes before cmdline_size are verbatim"
        );
        assert_eq!(
            &page[0x023c..0x0240],
            &MOCK_BZIMAGE[0x023c..0x0240],
            "bytes after cmdline_size are verbatim"
        );
    }

    // Source census: writer stamps in vmx.rs, field writes in the
    // shared populate helper, each exactly once.
    let vmx = source_pins::read_anchor("kernel/src/arch/x86_64/vmx.rs");
    assert_eq!(
        count(&vmx, "page[BZ_BOOT_FLAG_OFF] = 0x55;"),
        1,
        "boot_flag low stamp census"
    );
    assert_eq!(
        count(&vmx, "page[BZ_BOOT_FLAG_OFF + 1] = 0xaa;"),
        1,
        "boot_flag high stamp census"
    );
    assert_eq!(
        count(
            &vmx,
            "page[BZ_HEADER_MAGIC_OFF..BZ_HEADER_MAGIC_OFF + 4].copy_from_slice(b\"HdrS\");"
        ),
        1,
        "header magic stamp census"
    );
    let writer = window(
        &vmx,
        "fn write_linux_boot_params(",
        "struct LinuxPayloadRange {",
    );
    assert!(
        idx(&writer, "page[BZ_BOOT_FLAG_OFF] = 0x55;") < idx(&writer, "copy_from_slice(b\"HdrS\")")
            && idx(&writer, "copy_from_slice(b\"HdrS\")")
                < idx(&writer, "populate_linux_boot_params_fields("),
        "writer order boot_flag, magic, populate"
    );
    assert_eq!(
        count(
            &linux_boot,
            "write_u32_le(page, BZ_CMDLINE_SIZE_OFF, fields.cmdline_len as u32);"
        ),
        1,
        "cmdline_size write census"
    );
    assert_eq!(
        count(
            &linux_boot,
            "write_u32_le(page, BZ_CMD_LINE_PTR_OFF, fields.cmdline_gpa as u32);"
        ),
        1,
        "cmd_line_ptr write census"
    );
}

// ---------------------------------------------------------------------
// (5) Detach census recount in vb_decide.rs, production region only
// (before the first cfg(test) marker). Func table clearing happens
// at three sites (Bye, Detach pair, ByeAck confirm); ping-None
// assignment happens at seven sites (three session-method resets,
// Bye, Detach pair, matched Pong, ByeAck confirm). The detach arm
// clears attached and attach_acknowledged, forgets FUNC and ping,
// and writes neither exported nor export_id nor tagged: both
// standing fields survive a detach untouched.
// ---------------------------------------------------------------------

#[test]
fn lane8_wave30_detach_clear_census_pin() {
    let src = source_pins::read_anchor("shared/src/vb_decide.rs");
    let prod_end = idx(&src, "#[cfg(test)]");
    let prod = &src[..prod_end];

    assert_eq!(
        count(prod, "session.func_correlation.clear();"),
        3,
        "func clear census (Bye, Detach, ByeAck)"
    );
    assert_eq!(
        count(prod, "self.func_correlation.clear();"),
        0,
        "no self func clear form"
    );
    assert_eq!(
        count(prod, "func_correlation.clear()"),
        3,
        "func clear total census"
    );
    assert_eq!(
        count(prod, "fn clear(&mut self)"),
        1,
        "func clear definition census"
    );

    assert_eq!(
        count(prod, "session.ping_outstanding = None;"),
        4,
        "session ping-None census (Bye, Detach, Pong, ByeAck)"
    );
    assert_eq!(
        count(prod, "self.ping_outstanding = None;"),
        3,
        "self ping-None census (hello accept, hello refuse, close)"
    );
    assert_eq!(
        count(prod, "ping_outstanding = None;"),
        7,
        "ping-None assignment total census"
    );
    assert_eq!(
        count(prod, "ping_outstanding: None,"),
        1,
        "ping init census"
    );

    assert_eq!(
        count(prod, "self.func_correlation = VbFuncCorrelation::EMPTY;"),
        3,
        "func EMPTY reset census"
    );
    assert_eq!(
        count(prod, "self.sub_state = VbReadySubState::EMPTY;"),
        3,
        "self sub-state EMPTY census"
    );
    assert_eq!(
        count(prod, "session.sub_state = VbReadySubState::EMPTY;"),
        2,
        "session sub-state EMPTY census (Bye, ByeAck)"
    );
    assert_eq!(
        count(prod, "sub_state = VbReadySubState::EMPTY;"),
        5,
        "sub-state EMPTY total census"
    );

    assert_eq!(
        count(prod, "session.sub_state.exported = true;"),
        1,
        "exported set-true census"
    );
    assert_eq!(
        count(prod, "session.sub_state.exported = false;"),
        0,
        "no exported clear assignment"
    );
    assert_eq!(
        count(
            prod,
            "session.sub_state.export_id = session.next_export_id;"
        ),
        1,
        "export_id mint census"
    );
    assert_eq!(
        count(prod, "session.sub_state.export_id = 0"),
        0,
        "no export_id zero assignment"
    );
    assert_eq!(count(prod, "exported: false,"), 1, "EMPTY exported census");
    assert_eq!(count(prod, "export_id: 0,"), 1, "EMPTY export_id census");
    assert_eq!(
        count(prod, "pub exported: bool,"),
        1,
        "exported field census"
    );
    assert_eq!(
        count(prod, "pub export_id: u64,"),
        1,
        "export_id field census"
    );

    let detach = window(
        prod,
        "VbDispatchOp::Detach | VbDispatchOp::DetachAck => {",
        "VbDispatchOp::FuncReq { request_id } => {",
    );
    assert!(
        idx(&detach, "session.sub_state.attached = false;")
            < idx(&detach, "session.sub_state.attach_acknowledged = false;")
            && idx(&detach, "session.sub_state.attach_acknowledged = false;")
                < idx(&detach, "session.func_correlation.clear();")
            && idx(&detach, "session.func_correlation.clear();")
                < idx(&detach, "session.ping_outstanding = None;"),
        "detach arm order attached, ack, func clear, ping clear"
    );
    assert_eq!(
        count(&detach, "session.sub_state.attached = false;"),
        1,
        "detach attached clear census"
    );
    assert_eq!(
        count(&detach, "session.sub_state.attach_acknowledged = false;"),
        1,
        "detach ack clear census"
    );
    assert_eq!(
        count(&detach, "session.func_correlation.clear();"),
        1,
        "detach func clear census"
    );
    assert_eq!(
        count(&detach, "session.ping_outstanding = None;"),
        1,
        "detach ping clear census"
    );
    assert_eq!(
        count(&detach, "sub_state.exported ="),
        0,
        "detach leaves exported standing"
    );
    assert_eq!(
        count(&detach, "sub_state.export_id ="),
        0,
        "detach leaves export_id standing"
    );
    assert_eq!(
        count(&detach, "sub_state.tagged ="),
        0,
        "detach leaves tagged standing"
    );
}
