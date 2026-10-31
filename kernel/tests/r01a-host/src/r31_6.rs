//! Phase 31.6 (p31/6-blkamend): the A-31-BLK additive `v1.1` amendment
//! of the D3 provider wire contract — RATIFIED text inside
//! `shared/src/d3_contract.rs` (DQ-31-7: consts + doc text co-located,
//! no second doc to drift); the architect flipped PROPOSED→RATIFIED at
//! merge per the 30.4 VBRIDGE pattern. The block appends `D3_OP_CLOSE` to the closed
//! provider op space (F-30-05-4), makes the pull-cursor lifetime
//! normative (F-30-05-2: arms on a `D3_OP_CHUNK` reply, lapses on
//! DONE/ERR/CLOSE or any non-NEXT op), and names device faults per-op —
//! never session-poisoning — the semantic the 31.7 `used_idx` corrective
//! is judged against.
//!
//! Pins (plan 31.6 evidence row — "+H pins on the text↔consts
//! coherence"):
//!
//! * **Appended, never renumbered** — every v1 decl is flat-identical
//!   (the r28_2 frozen list) and the mounted consts assert the v1
//!   values at compile time; `D3_OP_CLOSE == 0x39` extends the
//!   provider band contiguously, the vfs band untouched.
//! * **Doc↔consts bijection total over the extended set** — every
//!   `D3_*` token the doc text names resolves to a `pub const` in the
//!   file (no phantom ops), and every declared `D3_*` const carries a
//!   `///` doc block; the amendment names `D3_OP_CLOSE` in both
//!   surfaces.
//! * **ERR shape unchanged** — the refusal space stays the single
//!   `D3_OP_ERR` word at 0x37; no new `*ERR*` const exists.
//! * **Amendment shape** — the block is present, marked RATIFIED
//!   (flipped at the 31.6 merge), and names both findings it disposes.
//! * **v1 text byte-stable** — the v1 module doc survives verbatim and
//!   the contract still cites no `D3_VFS_WRITE`.

#[cfg(test)]
mod tests {
    use crate::d3_contract as d3;
    use crate::source_pins::read_anchor;
    use std::collections::BTreeSet;

    const D3_CONTRACT: &str = "shared/src/d3_contract.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// `D3_*` token collector (r30_4's `tokens_prefixed` shape): every
    /// `D3_`-prefixed UPPER_SNAKE token appearing in `src`.
    fn d3_tokens(src: &str) -> BTreeSet<String> {
        let b = src.as_bytes();
        let p = b"D3_";
        let mut out = BTreeSet::new();
        let mut i = 0;
        while i + p.len() <= b.len() {
            if &b[i..i + p.len()] == p {
                let start = i;
                i += p.len();
                while i < b.len()
                    && (b[i].is_ascii_uppercase() || b[i].is_ascii_digit() || b[i] == b'_')
                {
                    i += 1;
                }
                out.insert(src[start..i].to_string());
            } else {
                i += 1;
            }
        }
        out
    }

    /// Declared `pub const D3_*` names, in source order.
    fn d3_consts(src: &str) -> Vec<String> {
        let mut out = Vec::new();
        for line in src.lines() {
            let t = line.trim_start();
            if let Some(rest) = t.strip_prefix("pub const ") {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '_')
                    .collect();
                if name.starts_with("D3_") {
                    out.push(name);
                }
            }
        }
        out
    }

    // ── Appended, never renumbered ─────────────────────────────────

    /// Every v1 declaration survives byte-identical (flat form — the
    /// r28_2 frozen-contract pin shape) and the appended op is exactly
    /// `0x39`: the closed provider band stays contiguous `0x30..=0x39`,
    /// the v1 vfs band untouched `0x40..=0x43` (A-U6-VFS then extends
    /// it additively at `0x44..=0x49` — recorded values, v1 rows never
    /// re-speced).
    #[test]
    fn v1_op_codes_byte_stable_close_appended() {
        let d3src = flat(&read_anchor(D3_CONTRACT));
        for decl in [
            "pubconstD3_OP_HELLO:u64=0x30;",
            "pubconstD3_OP_LOAD_RANGE:u64=0x31;",
            "pubconstD3_OP_CHUNK:u64=0x32;",
            "pubconstD3_OP_STORE_CHUNK:u64=0x33;",
            "pubconstD3_OP_STORE_RANGE:u64=0x34;",
            "pubconstD3_OP_DONE:u64=0x35;",
            "pubconstD3_OP_ACK:u64=0x36;",
            "pubconstD3_OP_ERR:u64=0x37;",
            "pubconstD3_OP_NEXT:u64=0x38;",
            "pubconstD3_VFS_HELLO:u64=0x40;",
            "pubconstD3_VFS_OPEN:u64=0x41;",
            "pubconstD3_VFS_READ:u64=0x42;",
            "pubconstD3_VFS_CLOSE:u64=0x43;",
            "pubconstD3_CHUNK_DATA_WORDS:usize=6;",
        ] {
            assert!(d3src.contains(decl), "d3_contract.rs renumbered: {decl}");
        }
        assert!(
            d3src.contains("pubconstD3_OP_CLOSE:u64=0x39;"),
            "D3_OP_CLOSE must append at 0x39 — the next free slot in the provider band"
        );
        // A-U6-VFS: the v2 ops are additive at their recorded values.
        for decl in [
            "pubconstD3_VFS_LS:u64=0x44;",
            "pubconstD3_VFS_STAT:u64=0x45;",
            "pubconstD3_VFS_SEEK:u64=0x46;",
            "pubconstD3_VFS_CREATE:u64=0x47;",
            "pubconstD3_VFS_WRITE:u64=0x48;",
            "pubconstD3_VFS_DELETE:u64=0x49;",
        ] {
            assert!(d3src.contains(decl), "v2 ops drifted: {decl}");
        }
    }

    /// Compile-time value pins on the mounted module: the v1 values are
    /// the frozen set, the append lands at 0x39, every op code is
    /// distinct, and the two bands are each contiguous.
    #[test]
    fn const_values_frozen_and_close_value() {
        assert_eq!(d3::D3_OP_HELLO, 0x30);
        assert_eq!(d3::D3_OP_LOAD_RANGE, 0x31);
        assert_eq!(d3::D3_OP_CHUNK, 0x32);
        assert_eq!(d3::D3_OP_STORE_CHUNK, 0x33);
        assert_eq!(d3::D3_OP_STORE_RANGE, 0x34);
        assert_eq!(d3::D3_OP_DONE, 0x35);
        assert_eq!(d3::D3_OP_ACK, 0x36);
        assert_eq!(d3::D3_OP_ERR, 0x37);
        assert_eq!(d3::D3_OP_NEXT, 0x38);
        assert_eq!(d3::D3_OP_CLOSE, 0x39);
        assert_eq!(d3::D3_VFS_HELLO, 0x40);
        assert_eq!(d3::D3_VFS_OPEN, 0x41);
        assert_eq!(d3::D3_VFS_READ, 0x42);
        assert_eq!(d3::D3_VFS_CLOSE, 0x43);
        assert_eq!(d3::D3_CHUNK_DATA_WORDS, 6);
        assert_eq!(d3::D3_CHUNK_BYTES, 48);
        // The provider band is exactly 0x30..=0x39 with no collisions.
        let provider = [
            d3::D3_OP_HELLO,
            d3::D3_OP_LOAD_RANGE,
            d3::D3_OP_CHUNK,
            d3::D3_OP_STORE_CHUNK,
            d3::D3_OP_STORE_RANGE,
            d3::D3_OP_DONE,
            d3::D3_OP_ACK,
            d3::D3_OP_ERR,
            d3::D3_OP_NEXT,
            d3::D3_OP_CLOSE,
        ];
        let set: BTreeSet<u64> = provider.iter().copied().collect();
        assert_eq!(set.len(), provider.len(), "provider op codes collide");
        assert_eq!(
            set.iter().copied().collect::<Vec<_>>(),
            (0x30..=0x39).collect::<Vec<_>>(),
            "provider band must be the closed contiguous space 0x30..=0x39"
        );
        // The vfs band stayed exactly where v1 put it.
        let vfs: BTreeSet<u64> = [
            d3::D3_VFS_HELLO,
            d3::D3_VFS_OPEN,
            d3::D3_VFS_READ,
            d3::D3_VFS_CLOSE,
        ]
        .iter()
        .copied()
        .collect();
        assert_eq!(
            vfs.iter().copied().collect::<Vec<_>>(),
            (0x40..=0x43).collect::<Vec<_>>()
        );
    }

    // ── Doc↔consts bijection over the extended set ─────────────────

    /// Every `D3_*` token the doc comments cite resolves to a `pub
    /// const` in this file (no phantom ops — the r29_1/r30_4 rule), and
    /// every declared `D3_*` const carries a `///` doc block directly
    /// above it. Over the extended v1+v1.1 set the correspondence stays
    /// total: the amendment's appended op is named in both surfaces.
    #[test]
    fn doc_consts_bijection_total_over_extended_set() {
        let src = read_anchor(D3_CONTRACT);
        let consts: BTreeSet<String> = d3_consts(&src).into_iter().collect();
        let mut doc_tokens = BTreeSet::new();
        for line in src.lines() {
            let t = line.trim_start();
            if t.starts_with("//!") || t.starts_with("///") {
                doc_tokens.extend(d3_tokens(t));
            }
        }
        for tok in &doc_tokens {
            assert!(
                consts.contains(tok),
                "doc text names {tok} but no `pub const {tok}` exists — phantom op"
            );
        }
        let lines: Vec<&str> = src.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            let t = line.trim_start();
            if t.starts_with("pub const D3_") {
                assert!(
                    i > 0 && lines[i - 1].trim_start().starts_with("///"),
                    "{t} lacks its `///` doc block"
                );
            }
        }
        // The extension itself: `D3_OP_CLOSE` is specified in doc text
        // AND declared — the bijection covers the appended row.
        assert!(doc_tokens.contains("D3_OP_CLOSE"));
        assert!(consts.contains("D3_OP_CLOSE"));
    }

    // ── ERR shape unchanged ────────────────────────────────────────

    /// The refusal space stays closed and single-worded: `D3_OP_ERR` at
    /// 0x37 is the only `D3_OP_*`-family ERR const, and the `D3_OP_*`
    /// surface is exactly the enumerated set — the A-31-BLK amendment
    /// added a request op, never a new refusal shape. Amended by
    /// A-U6-VFS: v2 adds the `D3_VFS_ERR_*` coded-payload family — the
    /// closed 12-code alphabet riding `D3_OP_ERR | code << 32`, so the
    /// wire refusal shape itself is unchanged.
    #[test]
    fn err_shape_unchanged() {
        let src = read_anchor(D3_CONTRACT);
        assert_eq!(d3::D3_OP_ERR, 0x37);
        let consts = d3_consts(&src);
        for name in &consts {
            assert_eq!(
                name.contains("ERR"),
                name == "D3_OP_ERR" || name.starts_with("D3_VFS_ERR_"),
                "new ERR-family const crept in: {name}"
            );
        }
        // The v2 coded family is itself the closed set.
        let expected_vfs: BTreeSet<&str> = [
            "D3_VFS_ERR_MALFORMED",
            "D3_VFS_ERR_UNKNOWN_OP",
            "D3_VFS_ERR_NO_SESSION",
            "D3_VFS_ERR_SESSIONS_FULL",
            "D3_VFS_ERR_NOT_FOUND",
            "D3_VFS_ERR_BAD_HANDLE",
            "D3_VFS_ERR_NO_SPACE",
            "D3_VFS_ERR_READ_ONLY",
            "D3_VFS_ERR_TOO_MANY_FILES",
            "D3_VFS_ERR_TOO_MANY_FDS",
            "D3_VFS_ERR_FILE_TOO_LARGE",
            "D3_VFS_ERR_IO",
            "D3_VFS_ERR_PERMISSION", /* Re-aim (tmpfs-exec): A-13-AM amend mints the refusal */
        ]
        .into_iter()
        .collect();
        let found_vfs: BTreeSet<&str> = consts
            .iter()
            .filter(|n| n.starts_with("D3_VFS_ERR_"))
            .map(String::as_str)
            .collect();
        assert_eq!(found_vfs, expected_vfs, "the D3_VFS_ERR_* space is not the closed set");
        let expected: BTreeSet<&str> = [
            "D3_OP_HELLO",
            "D3_OP_LOAD_RANGE",
            "D3_OP_CHUNK",
            "D3_OP_STORE_CHUNK",
            "D3_OP_STORE_RANGE",
            "D3_OP_DONE",
            "D3_OP_ACK",
            "D3_OP_ERR",
            "D3_OP_NEXT",
            "D3_OP_CLOSE",
        ]
        .into_iter()
        .collect();
        let found: BTreeSet<&str> = consts
            .iter()
            .filter(|n| n.starts_with("D3_OP_"))
            .map(String::as_str)
            .collect();
        assert_eq!(found, expected, "the D3_OP_* space is not the closed set");
    }

    // ── Amendment block shape ──────────────────────────────────────

    /// The v1.1 block is present in the module doc and carries its
    /// RATIFIED status line (the architect flips PROPOSED→RATIFIED at
    /// the merge — the 30.4 VBRIDGE precedent); the block names the
    /// findings it disposes plus the normative mechanisms — lapse
    /// triggers, idempotent teardown, per-op device-fault.
    #[test]
    fn amendment_block_present_and_ratified() {
        let src = read_anchor(D3_CONTRACT);
        for needle in [
            "A-31-BLK",
            "v1.1",
            "RATIFIED —",
            "architect-signed at merge",
            "F-30-05-2",
            "F-30-05-4",
            "F-30-05-1",
            "D3_OP_CLOSE",
            "session_tid",
            "idempotent",
            "busy",
            "no-hello",
            "device-io",
            "PollTimeout",
            "BadUsedGeometry",
            "BlockStatus",
            "session-poisoning",
        ] {
            assert!(src.contains(needle), "amendment text missing: {needle}");
        }
        // The lapse triggers are all named: DONE at cursor end, any
        // non-NEXT op, ERR, CLOSE.
        for needle in ["lapses", "D3_OP_DONE", "D3_OP_ERR", "abandon"] {
            assert!(src.contains(needle), "cursor-lifetime text missing: {needle}");
        }
    }

    /// v1 text stays byte-stable: the original module doc paragraph
    /// survives verbatim ahead of the amendment block, and the v1
    /// per-const docs that double as wire spec (`D3_OP_NEXT`'s pull
    /// paragraph) are untouched.
    #[test]
    fn v1_module_doc_byte_stable() {
        let src = read_anchor(D3_CONTRACT);
        for needle in [
            "Single source of truth for the ops exchanged between",
            "never a raw buffer",
            "one virtio-blk request",
            "bounded 8-word register chunks",
            "27.5: stream-pull op for reply-bound transports",
            "arms a per-word pull",
        ] {
            assert!(src.contains(needle), "v1 module doc drifted: {needle}");
        }
    }
}
