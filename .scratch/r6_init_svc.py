import io

p = 'init/src/main.rs'
s = io.open(p, encoding='utf-8').read()

# ── 1. pair unpack: force flag at word1 bit63 ────────────────────────
old = """/// `cp`/`mv` request decode: word1 packs `src_len | dst_len<<32` and
/// words[2..8) carry the flat `src ++ dst` byte region — the same
/// 48-byte name+payload shape SPAWN_OP_VFS_WRITE uses, so the bound
/// (src+dst <= 48) and the malformed-packing checks mirror it
/// exactly. Returns the two spans' lengths (0 on a reject).
fn spawn_unpack_vfs_pair(out: &RecvOutput, flat: &mut [u8; 48]) -> (usize, usize) {
    let src_len = (out.words[1] & 0xFFFF_FFFF) as usize;
    let dst_len = (out.words[1] >> 32) as usize;
    if src_len == 0 || dst_len == 0 || src_len + dst_len > 48 {
        print("[spawn-srv] vfs pair: malformed name packing\\n");
        return (0, 0);
    }"""
assert s.count(old) == 1, s.count(old)
new = """/// `cp`/`mv` request decode: word1 packs `src_len | dst_len<<32` and
/// words[2..8) carry the flat `src ++ dst` byte region — the same
/// 48-byte name+payload shape SPAWN_OP_VFS_WRITE uses, so the bound
/// (src+dst <= 48) and the malformed-packing checks mirror it
/// exactly. Word1 bit63 is the FORCE flag (`cp -f`): both length
/// fields stay below 2^31 by construction, so the sign bit rides
/// free — `mv` ignores it (rename-over is its always-on semantics).
/// Returns `(src_len, dst_len, force)` — (0,0,false) on a reject.
fn spawn_unpack_vfs_pair(out: &RecvOutput, flat: &mut [u8; 48]) -> (usize, usize, bool) {
    let src_len = (out.words[1] & 0xFFFF_FFFF) as usize;
    let dst_len = ((out.words[1] >> 32) & 0x7FFF_FFFF) as usize;
    let force = (out.words[1] >> 63) != 0;
    if src_len == 0 || dst_len == 0 || src_len + dst_len > 48 {
        print("[spawn-srv] vfs pair: malformed name packing\\n");
        return (0, 0, false);
    }"""
s = s.replace(old, new)

old = """    if !vfs_pair_name_legal(&flat[..src_len])
        || !vfs_pair_name_legal(&flat[src_len..src_len + dst_len])
    {
        print("[spawn-srv] vfs pair: illegal name bytes\\n");
        return (0, 0);
    }
    (src_len, dst_len)
}"""
assert s.count(old) == 1, s.count(old)
new = """    if !vfs_pair_name_legal(&flat[..src_len])
        || !vfs_pair_name_legal(&flat[src_len..src_len + dst_len])
    {
        print("[spawn-srv] vfs pair: illegal name bytes\\n");
        return (0, 0, false);
    }
    (src_len, dst_len, force)
}"""
s = s.replace(old, new)

# ── 2. spawn_op_vfs_copy — force overwrite path ──────────────────────
old = """fn spawn_op_vfs_copy(out: &RecvOutput) -> u64 {
    let mut flat = [0u8; 48];
    let (src_len, dst_len) = spawn_unpack_vfs_pair(out, &mut flat);"""
assert s.count(old) == 1, s.count(old)
new = """fn spawn_op_vfs_copy(out: &RecvOutput) -> u64 {
    let mut flat = [0u8; 48];
    let (src_len, dst_len, force) = spawn_unpack_vfs_pair(out, &mut flat);"""
s = s.replace(old, new)

old = """    let (dtag, _, _) = vfs_stat(ep, &dst_nw);
    if dtag == d3::D3_VFS_STAT {
        print("[spawn-srv] vfs copy: destination exists\\n");
        return SPAWN_REPLY_VFS_EXISTS;
    }
    if dtag != d3::D3_OP_ERR {
        vfs_drop();
        return SPAWN_REPLY_VFS_UNAVAILABLE;
    }"""
assert s.count(old) == 1, s.count(old)
new = """    let (dtag, _, dwritable) = vfs_stat(ep, &dst_nw);
    if dtag == d3::D3_VFS_STAT && !force {
        print("[spawn-srv] vfs copy: destination exists\\n");
        return SPAWN_REPLY_VFS_EXISTS;
    }
    if dtag != d3::D3_VFS_STAT && dtag != d3::D3_OP_ERR {
        vfs_drop();
        return SPAWN_REPLY_VFS_UNAVAILABLE;
    }
    let overwrite = dtag == d3::D3_VFS_STAT;
    if overwrite && dwritable == 0 {
        // `cp -f` onto a read-only dst: the rewrite needs the
        // entry's mask bit exactly like a write does.
        print("[spawn-srv] vfs copy: destination is read-only\\n");
        return SPAWN_REPLY_VFS_READONLY;
    }"""
s = s.replace(old, new)

old = """    // Destination: CREATE declared to the source length, then WRITE
    // the staged source bytes at offset 0 — a minted entry carries a
    // zero-filled extent, so a partial-failure dst is honest zeroes,
    // never stale bytes.
    let cmsg = ["""
assert s.count(old) == 1, s.count(old)
new = """    if overwrite {
        // `cp -f`: the dst entry already exists — the
        // D3_VFS_TRUNCATE commit resizes it to the source's length
        // (shrink-first ordering) and lands the staged bytes at
        // offset 0 in ONE commit, so a refused commit never touches
        // the destination and a landed one is byte-exact.
        if !vfs_stream_stage(ep, &buf[..have]) {
            vfs_drop();
            return SPAWN_REPLY_VFS_UNAVAILABLE;
        }
        let tmsg = [
            d3::D3_VFS_TRUNCATE,
            dst_nw[0],
            dst_nw[1],
            dst_nw[2],
            dst_nw[3],
            have as u64,
        ];
        if vfs_svc_send(ep, &tmsg) != 0 {
            vfs_drop();
            return SPAWN_REPLY_VFS_UNAVAILABLE;
        }
        let mut rx = RecvOutput::new();
        let w0 = vfs_svc_recv(&mut rx);
        if w0 == d3::D3_VFS_TRUNCATE {
            print("[spawn-srv] vfs copy: overwrite committed\\n");
            return SPAWN_REPLY_OK;
        }
        if w0 == d3::D3_OP_ERR {
            print("[spawn-srv] vfs copy: overwrite commit refused\\n");
            return SPAWN_REPLY_VFS_ERR;
        }
        vfs_drop();
        return SPAWN_REPLY_VFS_UNAVAILABLE;
    }
    // Destination: CREATE declared to the source length, then WRITE
    // the staged source bytes at offset 0 — a minted entry carries a
    // zero-filled extent, so a partial-failure dst is honest zeroes,
    // never stale bytes.
    let cmsg = ["""
s = s.replace(old, new)

# copy doc comment refresh
old = """/// `cp SRC DST`: a CLIENT-side composition over the stock wire ops —
/// STAT the source (miss -> NOT_FOUND, over the stage bound ->
/// TOO_BIG), refuse an existing destination outright (VFS_EXISTS —
/// the flat layout has no truncate, so an in-place overwrite could
/// keep stale tail bytes; refusing is the byte-honest answer), then
/// OPEN/READ the source end-to-end into VFS_IO_BUF, CREATE the
/// destination at the source's declared length, and WRITE the staged
/// bytes back. The dst extent is real tail allocation — a copy
/// legitimately consumes space (unlike rename, which consumes none).
/// A mid-flight failure can leave a minted-but-zero-filled dst
/// entry: declared length committed, payload refused — `ls`/`stat`
/// report it honestly, `rm` removes it."""
assert s.count(old) == 1, s.count(old)
new = """/// `cp SRC DST` / `cp -f SRC DST`: a CLIENT-side composition over
/// the stock wire ops — STAT the source (miss -> NOT_FOUND, over
/// the stage bound -> TOO_BIG), then OPEN/READ it end-to-end into
/// VFS_IO_BUF. A missing destination mints at the source's declared
/// length (CREATE) and takes the staged bytes through the WRITE
/// stream; an existing destination refuses outright unless the
/// request's FORCE bit is set (`cp -f`), in which case the
/// D3_VFS_TRUNCATE commit resizes the entry to the source's length
/// and lands the bytes at offset 0 — a real overwrite, no stale
/// tail, and one commit so a refused op never touches the dst.
/// A fresh dst's extent is real tail allocation — a copy
/// legitimately consumes space (unlike rename, which consumes
/// none); an overwrite abandons the replaced extent's surplus
/// sectors inside the high-water (the layout's free-map-less
/// accounting — `df` reports it honestly). A mid-flight failure on
/// the create path can leave a minted-but-zero-filled dst entry:
/// declared length committed, payload refused — `ls`/`stat` report
/// it honestly, `rm` removes it."""
s = s.replace(old, new)

# ── 3. spawn_op_vfs_rename — REPLACE flag word + disambiguation ─────
old = """fn spawn_op_vfs_rename(out: &RecvOutput) -> u64 {
    let mut flat = [0u8; 48];
    let (src_len, dst_len) = spawn_unpack_vfs_pair(out, &mut flat);"""
assert s.count(old) == 1, s.count(old)
new = """fn spawn_op_vfs_rename(out: &RecvOutput) -> u64 {
    let mut flat = [0u8; 48];
    let (src_len, dst_len, _force) = spawn_unpack_vfs_pair(out, &mut flat);"""
s = s.replace(old, new)

old = """    let cmsg = [
        d3::D3_VFS_RENAME,
        src_nw[0],
        src_nw[1],
        src_nw[2],
        src_nw[3],
        dst_len as u64,
    ];"""
assert s.count(old) == 1, s.count(old)
new = """    // `mv` is POSIX rename-over by definition — the REPLACE flag at
    // word6 makes an existing destination a one-sector atomic
    // remove+rename instead of the create-uniqueness refusal.
    let cmsg = [
        d3::D3_VFS_RENAME,
        src_nw[0],
        src_nw[1],
        src_nw[2],
        src_nw[3],
        dst_len as u64,
        d3::D3_VFS_RENAME_REPLACE,
    ];"""
s = s.replace(old, new)

old = """    if w0 == d3::D3_OP_ERR {
        // Post-facto attribution: a source miss answers NOT_FOUND,
        // an existing destination answers VFS_EXISTS — both probed
        // AFTER the refusal so the verdict reports committed state.
        let (stag, _, _) = vfs_stat(ep, &src_nw);
        if stag == d3::D3_OP_ERR {
            return SPAWN_REPLY_NOT_FOUND;
        }
        if stag != d3::D3_VFS_STAT {
            vfs_drop();
            return SPAWN_REPLY_VFS_UNAVAILABLE;
        }
        let (dtag, _, _) = vfs_stat(ep, &dst_nw);
        if dtag == d3::D3_VFS_STAT {
            return SPAWN_REPLY_VFS_EXISTS;
        }
        if dtag == d3::D3_OP_ERR {
            return SPAWN_REPLY_VFS_ERR;
        }
        vfs_drop();
        return SPAWN_REPLY_VFS_UNAVAILABLE;
    }
    vfs_drop();
    SPAWN_REPLY_VFS_UNAVAILABLE
}"""
assert s.count(old) == 1, s.count(old)
new = """    if w0 == d3::D3_OP_ERR {
        // Post-facto attribution: a source miss answers NOT_FOUND.
        // An existing destination is no longer a refusal class —
        // REPLACE landed it — so a commit ERR with the source still
        // resolving is the busy-dst/bad-name/device catch-all.
        let (stag, _, _) = vfs_stat(ep, &src_nw);
        if stag == d3::D3_OP_ERR {
            return SPAWN_REPLY_NOT_FOUND;
        }
        if stag != d3::D3_VFS_STAT {
            vfs_drop();
            return SPAWN_REPLY_VFS_UNAVAILABLE;
        }
        return SPAWN_REPLY_VFS_ERR;
    }
    vfs_drop();
    SPAWN_REPLY_VFS_UNAVAILABLE
}"""
s = s.replace(old, new)

# rename doc comment refresh
old = """/// `mv SRC DST`: the D3_VFS_RENAME commit — a pure metadata op on the
/// mounted layout (the entry's inline name field is rewritten in the
/// candidate superblock, persisted through the provider BEFORE the
/// live table commits). The destination name rides the WCHUNK stage —
/// the APPEND commit's operand shape — because two names can never
/// fit one 8-word message. No extent moves: `df`'s tail high-water
/// and the image's allocated bytes are identical before and after,
/// and a live handle keeps its stable slot index. Refusals map
/// post-facto exactly like delete's: STAT the source (miss ->
/// NOT_FOUND) then the destination (hit -> VFS_EXISTS) — every
/// other ERR is the honest VFS_ERR catch-all."""
assert s.count(old) == 1, s.count(old)
new = """/// `mv SRC DST`: the D3_VFS_RENAME commit — a pure metadata op on the
/// mounted layout (the entry's inline name field is rewritten in the
/// candidate superblock, persisted through the provider BEFORE the
/// live table commits). The destination name rides the WCHUNK stage —
/// the APPEND commit's operand shape — because two names can never
/// fit one 8-word message. The commit always carries the REPLACE
/// flag: `mv` is rename-over by definition, so an existing
/// destination is removed and the source renamed inside ONE
/// persisted superblock — atomic at the sector-write granularity,
/// no delete+create window (the removed entry's extent is
/// abandoned — the layout carries no free-space map). No extent
/// moves on the source side: `df`'s tail high-water and the image's
/// allocated bytes are identical before and after, and a live
/// handle keeps its stable slot index. Refusals map post-facto:
/// STAT the source (miss -> NOT_FOUND); every other ERR is the
/// honest VFS_ERR catch-all (a busy dst handle, a device refusal)."""
s = s.replace(old, new)

# ── 4. spawn_op_vfs_write — existing entry -> TRUNCATE commit ───────
old = """    let (tag, declared, writable) = vfs_stat(ep, &nw);
    let mut created = false;
    if tag == d3::D3_VFS_STAT {
        if writable == 0 {
            print("[spawn-srv] vfs write: entry is read-only\\n");
            return SPAWN_REPLY_VFS_READONLY;
        }
        if payload_len as u64 > declared {
            print("[spawn-srv] vfs write: payload over declared ceiling\\n");
            return SPAWN_REPLY_VFS_CEILING;
        }
    } else if tag == d3::D3_OP_ERR {"""
assert s.count(old) == 1, s.count(old)
new = """    let (tag, _declared, writable) = vfs_stat(ep, &nw);
    let mut created = false;
    if tag == d3::D3_VFS_STAT {
        if writable == 0 {
            print("[spawn-srv] vfs write: entry is read-only\\n");
            return SPAWN_REPLY_VFS_READONLY;
        }
        // Lane-02 r6: a write on an existing entry is a REAL
        // overwrite — the D3_VFS_TRUNCATE commit resizes the entry to
        // the payload length (shrink first, then the WRITE path's
        // span writer lands the staged bytes at offset 0), so a
        // shorter payload can never leave a stale tail and a longer
        // one grows inside the append feasibility gates. The old
        // `payload > declared` ceiling is gone: the declared length
        // is the RESULT of the op now, not a bound on it.
        if !vfs_stream_stage(ep, payload) {
            vfs_drop();
            return SPAWN_REPLY_VFS_UNAVAILABLE;
        }
        let tmsg = [
            d3::D3_VFS_TRUNCATE,
            nw[0],
            nw[1],
            nw[2],
            nw[3],
            payload_len as u64,
        ];
        if vfs_svc_send(ep, &tmsg) != 0 {
            vfs_drop();
            return SPAWN_REPLY_VFS_UNAVAILABLE;
        }
        let mut rx = RecvOutput::new();
        let w0 = vfs_svc_recv(&mut rx);
        if w0 == d3::D3_VFS_TRUNCATE {
            print("[spawn-srv] vfs rewrite committed\\n");
            return SPAWN_REPLY_OK;
        }
        if w0 == d3::D3_OP_ERR {
            // Preflight already separated read-only; a commit ERR is
            // a grow-feasibility (tail collision / device extent) or
            // device refusal the transport alone can see.
            print("[spawn-srv] vfs rewrite: commit refused\\n");
            return SPAWN_REPLY_VFS_ERR;
        }
        vfs_drop();
        return SPAWN_REPLY_VFS_UNAVAILABLE;
    } else if tag == d3::D3_OP_ERR {"""
s = s.replace(old, new)

# write doc comment refresh
old = """/// `write NAME <data>`: offset-0 rewrite through the WCHUNK stream +
/// D3_VFS_WRITE commit. VRD1FS is fixed-length: a payload may be at
/// most the entry's declared length, there is no append or truncate,
/// and bytes past `payload_len` keep their previous content. A name
/// miss auto-creates the entry declared to the payload length so
/// `write` alone produces a readable file; `touch NAME <bytes>` is
/// the explicit way to reserve a larger ceiling."""
assert s.count(old) == 1, s.count(old)
new = """/// `write NAME <data>`: a REAL rewrite — on an existing entry the
/// WCHUNK stream + D3_VFS_TRUNCATE commit resizes the declared
/// length to the payload and lands the bytes at offset 0 (the old
/// fixed-length offset-0 write's stale-tail gap is closed). A name
/// miss auto-creates the entry declared to the payload length so
/// `write` alone produces a readable file; `touch NAME <bytes>`
/// still mints a pre-sized entry."""
s = s.replace(old, new)

# ── 5. op-constant comment refresh (write + copy descriptors) ───────
old = """/// `write NAME <data>`: offset-0 rewrite — words[1] packs
/// name_len|payload_len<<32 and words[2..8) carry name bytes then
/// payload bytes (≤48 total). A miss auto-creates the entry declared
/// to the payload length so `write` alone grows the file's content.
const SPAWN_OP_VFS_WRITE: u64 = 11;"""
assert s.count(old) == 1, s.count(old)
new = """/// `write NAME <data>`: truncate+write on an existing entry (the
/// D3_VFS_TRUNCATE commit), auto-create on a miss — words[1] packs
/// name_len|payload_len<<32 and words[2..8) carry name bytes then
/// payload bytes (≤48 total).
const SPAWN_OP_VFS_WRITE: u64 = 11;"""
s = s.replace(old, new)

old = """/// `cp SRC DST`: client-side copy over the stock wire ops — word1
/// packs `src_len | dst_len<<32`, words[2..8) carry the flat
/// `src ++ dst` byte region (the SPAWN_OP_VFS_WRITE name+payload
/// shape; src+dst <= 48 B). The svc reads the source end-to-end
/// through OPEN/READ/CLOSE into VFS_IO_BUF, mints DST at the source's
/// declared length (CREATE), then streams the bytes back through
/// WCHUNK/WRITE — a real dst extent, byte-exact. An existing dst name
/// refuses VFS_EXISTS (the flat layout's create uniqueness — cp never
/// silently overwrites; there is no truncate to make overwrite
/// byte-honest anyway).
const SPAWN_OP_VFS_COPY: u64 = 16;"""
assert s.count(old) == 1, s.count(old)
new = """/// `cp SRC DST` / `cp -f SRC DST`: client-side copy over the stock
/// wire ops — word1 packs `src_len | dst_len<<32` with the FORCE bit
/// at bit63, words[2..8) carry the flat `src ++ dst` byte region (the
/// SPAWN_OP_VFS_WRITE name+payload shape; src+dst <= 48 B). The svc
/// reads the source end-to-end through OPEN/READ/CLOSE into
/// VFS_IO_BUF, mints a missing DST at the source's declared length
/// (CREATE), then streams the bytes back through WCHUNK/WRITE — a
/// real dst extent, byte-exact. An existing dst refuses VFS_EXISTS
/// without force (the flat layout's create uniqueness — cp never
/// silently overwrites); `cp -f` overwrites through the
/// D3_VFS_TRUNCATE commit, byte-exact in one op.
const SPAWN_OP_VFS_COPY: u64 = 16;"""
s = s.replace(old, new)

io.open(p, 'w', encoding='utf-8', newline='').write(s)
print('init svc ok')
