//! ASSIST v1 — the assistant service wire contract (Track G3).
//!
//! Standalone contract — versioning, sessions, a typed ERR taxonomy, and
//! the pull-stream shape that carries generated text. Modeled on D3
//! (`d3_contract.rs`, incl. the A-31-BLK amendments) for the door
//! discipline and on VB1 (`vbridge_contract.rs`) for the versioning
//! discipline; ASSIST is its own alphabet — it shares D3's transport
//! truths but none of its constants.
//!
//! Transport truths (frozen hardware rules of this kernel family — the
//! same ones D3 is built on):
//!
//!   * A request is one SYS_CALL of up to `ASSIST_REQUEST_WORDS` (8)
//!     words; word 0 is the op. Replies are exactly ONE word — the
//!     SYS_REPLY_RECV ABI refuses multi-word replies fail-closed. Bulk
//!     data therefore moves on the *pull* side: a reply arms a cursor
//!     and `ASSIST_OP_NEXT` pulls one payload word per call.
//!   * The door delivers the sender's tid as request word `out[0]` of
//!     the kernel's envelope; protocol words follow. On wire this file
//!     deals only in protocol words (`w[0]` = op); the tid is named
//!     `sender_tid` and is taken from the envelope.
//!   * Cap-bearing ops: HELLO carries a cap transfer — the client
//!     deposits its own write-target endpoint so `ASSIST_OP_SESSION`
//!     can reply directly to it (D3 HELLO's deposit rule, verbatim).
//!
//! ── Reply alphabet ────────────────────────────────────────────────
//!
//! Every reply is one word `class | payload<<32`. Payload classes:
//!
//!   * `ASSIST_OP_SESSION`  payload = session id (u32). The session id
//!     is the wire handle the client presents as `w[1]` on every
//!     session op; ownership is also bound to the HELLOing tid, so a
//!     sid used by a foreign tid is `BUSY`, never usable.
//!   * `ASSIST_OP_TOKEN`    payload = staged byte length of the
//!     generated output; arms the output pull cursor.
//!   * `ASSIST_OP_DONE`     pull exhausted (or zero-length output).
//!   * `ASSIST_OP_ACK`      affirmative on ops without payload.
//!   * `ASSIST_OP_ERR`      payload = `ASSIST_ERR_*` reason code.
//!   * `ASSIST_OP_WORD`     one staged output word (raw value — the
//!     low `ASSIST_WORD_BYTES` bytes are data; tail padding is 0).
//!
//! A request `w[0]` naming a reply-alphabet value is `ERR UNKNOWN_OP`.
//!
//! ── Sessions (DQ-AI-4) ────────────────────────────────────────────
//!
//! A session is a server-side object keyed by a minted sid and owned
//! by exactly one caller tid — the client holds only the handle;
//! state (prompt stage, KV window, pull cursor, armed output) lives
//! in the domain. `ASSIST_MAX_SESSIONS` bounds the live table; at
//! capacity HELLO evicts the least-recently-touched live session
//! ("epoch-lapse") — an evicted sid is indistinguishable from a
//! closed one (`ERR BAD_SID`), and eviction never blocks a legal
//! HELLO.
//!
//! The sid is a slot|epoch pair, not a bare ordinal (U-5 — the
//! in-epoch twin hazard): its low `ASSIST_SID_SLOT_BITS` bits carry
//! `slot + 1` (the +1 keeps sid 0 unmintable — 0 stays the "no
//! session" sentinel every tid-zeroed lineage already means) and the
//! remaining high bits carry the slot's mint epoch — bumped on every
//! HELLO install into that slot, starting at 0. Resolution indexes
//! the slot directly and compares the full sid word: a stale sid — a
//! closed or evicted epoch on a slot since re-minted — lands on the
//! same slot but fails the epoch compare, so the re-minted twin is
//! never addressable through it within the epoch horizon — the
//! bounded wrap below; past it the sid MAY collide (the bound
//! a-wave4-corr/n-WAVE4-2 records verbatim) — and a forged
//! `slot|epoch` guess is `ERR BAD_SID` like any other miss. The
//! epoch field wraps at `ASSIST_SID_EPOCH_MASK` — never within
//! 2^24 mints of a slot; past that wrap the sid MAY collide — the
//! recorded bound (16,777,216 — the same bounded-wrap posture the
//! bare counter had at u32).
//!
//! Epoch rules (cloned from D3, re-keyed per session):
//!
//!   * Any op carrying a sid that does not resolve to a live session
//!     → `ERR BAD_SID` (this is the D3 "no-hello" refusal — the sid
//!     *is* the binding evidence).
//!   * An op whose sid resolves but whose `sender_tid` ≠ the owner →
//!     `ERR BUSY` (D3's foreign-tid refusal).
//!   * Re-HELLO by a tid that already owns a live session returns
//!     `SESSION` with the same sid (idempotent under resend; no new
//!     session is minted).
//!   * `CLOSE` ends the session epoch: pull lapses, stage and KV are
//!     dropped, the slot frees. Idempotent — closing a dead sid is
//!     `ACK`. Closing a foreign sid is `BUSY`.
//!   * `RESET` clears prompt stage, KV, and any armed pull while
//!     keeping sid and owner — a fresh conversation on the same
//!     handle. Idempotent `ACK`.
//!   * `ABORT` lapses the armed pull and drops staged output; the
//!     session and its KV survive. Idempotent `ACK`.
//!
//! ── Prompt intake (bounded inline + staged splice) ────────────────
//!
//!   * `PROMPT` carries up to `ASSIST_INLINE_BYTES` (40) prompt bytes
//!     inline. `w[2] = byte_len | max_new<<32`.
//!   * Longer prompts splice through `PROMPT_CHUNK` — same 40-byte
//!     splice shape (`w[2]=byte_off`, `w[3..8]` payload) into the
//!     session's prompt stage (`ASSIST_MAX_PROMPT_BYTES` bound,
//!     `byte_off + 40 ≤ bound`; overlapping splices are legal, last
//!     write wins — D3's torn-store rule). `PROMPT_COMMIT` (`w[2] =
//!     total_len | max_new<<32`) runs generation over the staged
//!     bytes. `PROMPT` itself first truncates the stage to the inline
//!     payload, so inline and chunked shapes never interleave.
//!     `PROMPT_COMMIT`'s `total_len` must also satisfy staged-byte
//!     fidelity: it may never exceed the highest byte a
//!     PROMPT/CHUNK actually staged — an over-promised commit is
//!     `ERR MALFORMED` (the M-G-1 sweep's staged-byte bound).
//!   * `max_new ∈ 1..=ASSIST_MAX_NEW_TOKENS`; `byte_len`/`total_len`
//!     must be non-zero and in bounds — violations are `ERR
//!     OVERSIZE`/`MALFORMED`, never clamped.
//!
//! ── Output pull (the TOKEN stream) ────────────────────────────────
//!
//! A successful PROMPT/PROMPT_COMMIT generates up to `max_new` tokens,
//! detokenizes into the session's output stage, and replies `TOKEN |
//! len<<32` with the pull cursor armed at 0. `NEXT` returns
//! `WORD`=staged data one word per call; `cursor ≥ len` replies
//! `DONE`. Zero-length output replies `DONE` directly (nothing arms).
//!
//! `WORD` replies are payload-opaque: inside the armed length a
//! staged word that happens to equal `DONE` or an `ERR` word is
//! data, never a status — readers bound the pull by `TOKEN`'s len
//! and classify only the terminal reply (the DONE-tail rule, m-G-5).
//!
//! The pull cursor lapses exactly when D3's does (A-31-BLK):
//! `DONE`-at-end reply, any `ERR` reply to a session-carrying op
//! that reaches the session's OWNER — a foreign-tid refusal
//! (`ERR BUSY`) is evaluated before lapse, so a foreign probe can
//! never tear down a live cursor — (an ERR to `HELLO` or to an op
//! that never resolved a session touches no cursor — there is none
//! to lapse), any non-`NEXT` op on that session,
//! `ABORT`/`RESET`/`CLOSE`, or session end. `NEXT` on a
//! session with nothing armed → `ERR BAD_STATE`. NEXT's `w[1]` names
//! the session — each live session owns its cursor independently.
//!
//! ── ERR taxonomy (closed space) ───────────────────────────────────
//!
//! `ASSIST_ERR_*` is a closed set (`ASSIST_ERR_COUNT`); implementations
//! never invent codes. All refusals are exactly one word. Engine and
//! backend faults are typed (`FAULT`, `CONTEXT_FULL`) and never poison
//! the session — A-31-BLK's device-fault rule, re-read for inference.
//!
//! ── Versioning ────────────────────────────────────────────────────
//!
//! `ASSIST_VERSION = 2` is the pinned version; the server window is
//! `[1, 2]`. HELLO `w[1]` = client's `ver_min | ver_max<<32` window;
//! overlap with the server's window negotiates per
//! `assist_negotiate_version` (max-of-intersection, VB1 rule). No
//! overlap → `ERR UNSUPPORTED_VERSION`. `w[2]` offers a features mask;
//! v1 defines no features (`ASSIST_FEATURES_V1 = 0`) — the negotiated
//! mask under VB1's AND rule is always 0, so the SESSION reply
//! carries only the sid. A future version that needs a
//! negotiated-version reply adds it to the v2 alphabet rather than
//! overloading this payload — the field is frozen as sid.
//!
//! ── The v2 amendment (Track G.9 — contract-internal extension) ────
//!
//! Same amendment convention D3's own v1.1 used: every existing op's
//! wire shape is frozen; new ops append past the reply alphabet, and
//! a v1-negotiated epoch refuses them `unsupported-version`. This is
//! a domain wire addition, not an ABI row.
//!
//! **Conversation state (v2).** A v2 session carries a bounded
//! turn history — role-tagged `(user, assistant)` text pairs stored
//! domain-side, ChatML-shaped when the loaded model is a
//! merge-table/BPE codec (the `<|im_start|>`/`<|im_end|>` splice
//! table) and prose-spliced under SPM. On a v2 session, `PROMPT` /
//! `PROMPT_COMMIT` text is the *user turn*: the domain renders the
//! surviving history plus the new turn into one decode splice — the
//! oldest whole turns evict when the splice would exceed the KV
//! context window (`RingKvCache.capacity_tokens`, the grant-derived
//! `ctx_cap` the model load prints) — eviction is always whole-turn,
//! never mid-token. The model's emitted answer appends to history.
//! `RESET` clears history with the KV. A v1 session keeps the v1
//! paper semantics verbatim — a bare prompt splice, no history.
//!
//! **HELLO `w[3]` flags word (v2).** Reserved zero in v1; a v1-
//! negotiated epoch refuses a nonzero flags word `malformed` (same
//! reserved-word rule as the sid field's high half). Under v2 the
//! defined bit is `ASSIST_FLAG_RESUME` (bit 0): mint the session
//! with the persisted transcript reloaded — an absent transcript
//! mints an empty history; a malformed one is a typed `malformed`
//! refusal (the file is untrusted input — every parsed length is
//! bound-checked before use); a persistence-backend failure is
//! `fault`. Unknown flag bits are `malformed` — the flag alphabet
//! is closed.
//!
//! **`SAVE` (v2, op 0x5e).** `w[1]=sid`. The session's transcript
//! (magic `ASCR`, a format byte, the packed turn pairs,
//! `ASSIST_MAX_TRANSCRIPT_BYTES`-bounded) is written through the
//! provider's declared persistence path — the tmpfs domain's
//! ordinary D3 write ops, never a kernel door. Replies `ACK |
//! bytes<<32`; a transcript over the file bound is `oversize`, a
//! backend failure `fault`, and on a v1-negotiated epoch the op
//! itself is `unsupported-version`. Session end (CLOSE, epoch-lapse
//! eviction) auto-persists any nonempty v2 history on the same path.
//!
//! **Transcript namespace (per-session, M-G2-1).** A persisted
//! transcript lives at `assist_history_<sid>` on tmpfs — the file
//! name carries the session that produced it, so two sessions'
//! transcripts can never collide and no shared last-writer-wins
//! file exists. RESUME exposes no file-naming surface: the domain
//! resolves the calling principal's own most-recently-persisted
//! sid from its owner lineage (written only when a persist
//! commits), so a session can never name — and so never load —
//! another session's transcript; the wrong sid's file is
//! unaddressable by construction. A principal with no persisted
//! epoch mints empty (`XSCR_RESUME none`); a dead epoch's autosave
//! writes only its own sid's file, so epoch end can never regress
//! another session's committed transcript.
//!
//! **Transcript namespace bound (M-G3-1).** Persisted epochs are
//! retained ring-bounded: `MAX_HISTORY_FILES` live
//! `assist_history_<sid>` files at a time (4 — against tmpfs's own
//! 8-file table, leaving headroom for foreign clients verbatim). A
//! persist for a sid outside the ring first reclaims the oldest
//! own-namespace file (`D3_VFS_DELETE` before `CREATE`, logged
//! `XSCR_RECLAIM`) — the domain's lineage ring, written only on
//! committed persists, is the age order. A gapped lineage — a
//! recorded file already gone (a foreign DELETE; the no-ACL bound
//! is recorded below) — refuses the SAVE typed
//! (`XSCR_SAVE_REFUSED cause=lineage-gap`) and drops the dead
//! entry, so the next save heals on the true oldest; a reclaim that
//! faults provider-side is `cause=reclaim`. The bound is
//! per-prefix only: foreign tmpfs files are never reclaim
//! candidates, and a namespace full of foreign files makes CREATE
//! itself answer the provider's typed `too-many-files` — still a
//! typed `fault` on the wire. So the assistant can never exhaust
//! tmpfs for the rest of the boot — reclaim-or-refuse, never
//! silent — at the price of an honest RESUME window: only the last
//! `MAX_HISTORY_FILES` persisted sids stay resumable, and a
//! reclaimed lineage head degrades its principal's next RESUME to
//! `XSCR_RESUME none`.
//!
//! **Persisted-artifact provenance (m-G3-5).** The G-corr-2 record
//! named the no-ACL bound on tmpfs; its *forgery* consequence —
//! a foreign writer minting a well-formed `ASCR` at
//! `assist_history_<victim sid>` — is now closed inside the wire's
//! existing ops: each committed persist records a provenance tag —
//! a mix over the sid and the file's canonical bytes — in the
//! domain's own lineage ring (never on the wire, and never in the
//! file: the storage has no authenticated field to carry it).
//! RESUME re-derives the tag from the read-back bytes and refuses
//! `XSCR_RESUME_REFUSED cause=forgery` (typed `malformed` on the
//! wire) on any file the ring cannot witness — foreign well-formed
//! files and stale/renamed writes included. The boundary stands
//! where it was named: isolation of persisted artifacts, not
//! isolation of principals. Recorded residual: the tag is a public
//! 64-bit mix with no key — a forger who can craft a collision
//! still defeats it; it is a provenance witness, not a MAC (the
//! wire carries no secret to MAC with).
//!
//! `w[4..8]` on HELLO remain reserved-zero (a nonzero reserved word
//! is `malformed`, the same shape rule).
//!
//! ── Track G.11 (client-executed tool-use) ────────────────────────
//!
//! Tool-use is a CLIENT-side convention, not a wire feature: the
//! model's emitted text may carry a `[[tool:..]]` tag which the
//! *calling client* parses and executes through its own vfs/
//! registry/pm doors, splicing the result back as an ordinary
//! `t\n`-prefixed PROMPT turn. The wire gains zero new ops — the
//! splice is opaque prompt bytes and the u-role record carries it
//! verbatim on every negotiated epoch, so no v3 amendment exists.
//! The convention's grammar, budget, and bounds live in
//! `assist_toolcall.rs`; this file's alphabet, windows, and bounds
//! are unchanged.
//!
//! ── Track G.12 (the one bounded write arm) ───────────────────────
//!
//! G.12 grows the client-side alphabet by exactly one write verb:
//! `[[tool:write|assist_mem_<slug>|<text>]]` — the assistant's
//! persistent memory, a bounded tmpfs namespace. It is the SAME
//! client-side convention: the calling client executes CREATE+WRITE
//! through its own tmpfs door (the surface the shell `write`
//! command already uses), and the `t\n` u-record carries call and
//! result — `ok <n>` or `refused <reason>` — as opaque prompt bytes
//! verbatim. The wire still gains zero new ops: no ASSIST op exists
//! for it, the claims-free domain (R-AI-4) is byte-identical, and
//! this file's alphabet, windows, and bounds are unchanged. The
//! bounds are named constants in `assist_toolcall.rs` — the slug
//! grammar (`assist_mem_` + [a-z0-9_]{1,16}), the ≤768-byte text,
//! and `MEM_FILES_MAX=2` against tmpfs's 8-file table (≤4
//! transcripts + ≤2 memory + ≥2 headroom — the M-G3-1 invariant
//! generalized: the assistant never starves tmpfs). Recall needs no
//! new verb — `cat`/`ls` already surface the namespace.

// ── Wire geometry ───────────────────────────────────────────────────

/// Request size: one SYS_CALL message (8 words). w[0] = op.
pub const ASSIST_REQUEST_WORDS: usize = 8;
/// Reply size: SYS_REPLY_RECV carries exactly one word.
pub const ASSIST_REPLY_WORDS: usize = 1;
/// Bytes per payload word.
pub const ASSIST_WORD_BYTES: usize = 8;
/// Payload words carried by a splice/inline op (w[3..8]).
pub const ASSIST_CHUNK_WORDS: usize = 5;
/// Bytes per inline prompt / chunk splice.
pub const ASSIST_CHUNK_BYTES: usize = ASSIST_CHUNK_WORDS * ASSIST_WORD_BYTES;

/// Session table bound — a domain never holds more live sessions;
/// HELLO at capacity evicts the least-recently-touched live session.
pub const ASSIST_MAX_SESSIONS: u32 = 4;
/// U-5 epoch tag — the sid's low bits carry the slot key `slot + 1`
/// (0 is never minted); the high bits carry the slot's mint epoch.
pub const ASSIST_SID_SLOT_BITS: u32 = 8;
/// Mask over the sid's slot-key field.
pub const ASSIST_SID_SLOT_MASK: u32 = (1 << ASSIST_SID_SLOT_BITS) - 1;
/// Shift of the sid's per-slot mint-epoch field.
pub const ASSIST_SID_EPOCH_SHIFT: u32 = ASSIST_SID_SLOT_BITS;
/// Mask over the sid's mint-epoch field (wraps to 0 past it).
pub const ASSIST_SID_EPOCH_MASK: u32 = u32::MAX >> ASSIST_SID_SLOT_BITS;
/// Prompt stage bound (bytes). `PROMPT_COMMIT` `total_len` and every
/// `PROMPT_CHUNK` `byte_off + 40` must satisfy this.
pub const ASSIST_MAX_PROMPT_BYTES: u32 = 1024;
/// Output stage bound (bytes); staged output never exceeds this —
/// generation truncates rather than overflow, and `TOKEN`'s length
/// payload is always `<= ASSIST_MAX_OUT_BYTES`.
pub const ASSIST_MAX_OUT_BYTES: u32 = 2048;
/// Bound on `max_new` per generate.
pub const ASSIST_MAX_NEW_TOKENS: u32 = 256;

/// Contract version this module pins.
pub const ASSIST_VERSION: u16 = 2;
/// Version window this build serves (inclusive both ends).
pub const ASSIST_VERSION_MIN: u16 = 1;
pub const ASSIST_VERSION_MAX: u16 = 2;
/// Features defined in v1: none — mask exists for forward shape only.
pub const ASSIST_FEATURES_V1: u32 = 0;

/// HELLO `w[3]` flags word, v2 bit 0: mint the session with the
/// persisted transcript reloaded (bounded, malformed-file → typed
/// `malformed` refusal). The flag alphabet is closed — any other bit
/// is `malformed`.
pub const ASSIST_FLAG_RESUME: u64 = 1 << 0;
/// The closed HELLO flags alphabet — v2 knows only RESUME.
pub const ASSIST_FLAGS_KNOWN: u64 = ASSIST_FLAG_RESUME;

/// Bound on the serialized transcript a session persists — the
/// tmpfs provider's own per-file bound (8 KiB), declared here so the
/// SAVE payload stays honest: a transcript over this bound is
/// `oversize`, never silently truncated.
pub const ASSIST_MAX_TRANSCRIPT_BYTES: u32 = 8192;

// ── Op alphabet (request ops; reply-only alphabet follows) ──────────
//
// Band `0x50..` — D3's alphabet ends at 0x43, VB lives in its own
// u16 space; 0x50 is the next free door-alphabet band.

/// Bind a session. `w[1]=ver_min|ver_max<<32`, `w[2]=features` +
/// cap transfer (client reply-door deposit — D3 HELLO's rule).
/// Reply `SESSION|sid<<32` / `ERR`.
pub const ASSIST_OP_HELLO: u64 = 0x50;

/// Inline prompt (≤ ASSIST_CHUNK_BYTES) + generate.
/// `w[1]=sid`, `w[2]=byte_len|max_new<<32`, `w[3..8]` = prompt bytes
/// (little-endian per word, low byte first; bytes past byte_len are
/// ignored, must fit the message). Reply `TOKEN|len<<32` / `DONE` /
/// `ERR`; arms the output pull.
pub const ASSIST_OP_PROMPT: u64 = 0x51;

/// Splice 40B into the session's prompt stage.
/// `w[1]=sid`, `w[2]=byte_off`, `w[3..8]` = 40 payload bytes.
/// Reply `ACK` / `ERR`.
pub const ASSIST_OP_PROMPT_CHUNK: u64 = 0x52;

/// Generate over the staged prompt. `w[1]=sid`,
/// `w[2]=total_len|max_new<<32`. Reply like PROMPT.
pub const ASSIST_OP_PROMPT_COMMIT: u64 = 0x53;

/// Pull one output word on a session. `w[1]=sid`.
/// Reply `WORD`(raw staged word) / `DONE` / `ERR`.
pub const ASSIST_OP_NEXT: u64 = 0x54;

/// Drop the armed pull + staged output; session survives. `w[1]=sid`.
/// Reply `ACK`.
pub const ASSIST_OP_ABORT: u64 = 0x55;

/// Clear stage + KV + pull; sid and owner persist. `w[1]=sid`.
/// Reply `ACK`.
pub const ASSIST_OP_RESET: u64 = 0x56;

/// End the session epoch. `w[1]=sid`. Reply `ACK` — idempotent;
/// foreign-owner sid → `ERR BUSY`.
pub const ASSIST_OP_CLOSE: u64 = 0x57;

/// Persist the session's transcript. `w[1]=sid` (same shape/rule
/// cells as every sid op). v2 only — a v1-negotiated epoch refuses
/// it `unsupported-version`. Reply `ACK | transcript_bytes<<32` —
/// the transcript is bounded by `ASSIST_MAX_TRANSCRIPT_BYTES`; an
/// over-bound history is `oversize`, a persistence-backend failure
/// `fault`.
pub const ASSIST_OP_SAVE: u64 = 0x5e;

/// Reply only: pull cursor exhausted / zero-length output.
pub const ASSIST_OP_DONE: u64 = 0x58;
/// Reply only: affirmative without payload.
pub const ASSIST_OP_ACK: u64 = 0x59;
/// Reply only: `payload` = minted session id.
pub const ASSIST_OP_SESSION: u64 = 0x5a;
/// Reply only: `payload` = staged output byte length; arms pull.
pub const ASSIST_OP_TOKEN: u64 = 0x5b;
/// Reply only: `payload` = `ASSIST_ERR_*` reason.
pub const ASSIST_OP_ERR: u64 = 0x5c;
/// Reply only: one staged output word — a raw payload value, not a
/// `class|payload` word (the low 8 bytes are stage data).
pub const ASSIST_OP_WORD: u64 = 0x5d;

/// Every v1 request-side op, in wire order. Frozen — the v2
/// amendment never rewrites v1's alphabet.
pub const ASSIST_REQUEST_OPS_V1: [u64; 8] = [
    ASSIST_OP_HELLO,
    ASSIST_OP_PROMPT,
    ASSIST_OP_PROMPT_CHUNK,
    ASSIST_OP_PROMPT_COMMIT,
    ASSIST_OP_NEXT,
    ASSIST_OP_ABORT,
    ASSIST_OP_RESET,
    ASSIST_OP_CLOSE,
];

/// The v2 request-op extension — appended past the reply alphabet
/// per the amendment rule. A v1-negotiated epoch refuses these
/// `unsupported-version`, not `unknown-op`: the code point is
/// allocated, the negotiated epoch is the gate.
pub const ASSIST_REQUEST_OPS_V2: [u64; 1] = [ASSIST_OP_SAVE];

/// Reply-alphabet ops — never legal as a request `w[0]`.
pub const ASSIST_REPLY_OPS_V1: [u64; 6] = [
    ASSIST_OP_DONE,
    ASSIST_OP_ACK,
    ASSIST_OP_SESSION,
    ASSIST_OP_TOKEN,
    ASSIST_OP_ERR,
    ASSIST_OP_WORD,
];

// ── ERR taxonomy (closed) ───────────────────────────────────────────

/// Request word shape violated: HELLO with `ver_min > ver_max` (an
/// empty window), or a session op whose `w[1]` sid field carries
/// nonzero high-32 bits — shape errors detected before any semantic
/// check.
pub const ASSIST_ERR_MALFORMED: u32 = 1;
/// HELLO window does not overlap the server's version window.
pub const ASSIST_ERR_UNSUPPORTED_VERSION: u32 = 2;
/// `w[0]` is not in the request alphabet (incl. reply-alphabet ops).
pub const ASSIST_ERR_UNKNOWN_OP: u32 = 3;
/// sid does not resolve to a live session (never minted, closed, or
/// epoch-lapsed by eviction).
pub const ASSIST_ERR_BAD_SID: u32 = 4;
/// sid resolves but is owned by a different `sender_tid`.
pub const ASSIST_ERR_BUSY: u32 = 5;
/// Reserved: HELLO eviction means capacity never refuses a legal
/// HELLO — kept so a future non-evicting provider can name it.
pub const ASSIST_ERR_SESSION_LIMIT: u32 = 6;
/// A length/offset/count field exceeds its declared bound.
pub const ASSIST_ERR_OVERSIZE: u32 = 7;
/// Op is legal-shaped but not legal in the session's state (NEXT
/// with nothing armed, COMMIT with an empty stage, zero-length
/// inline prompt).
pub const ASSIST_ERR_BAD_STATE: u32 = 8;
/// Engine/backend fault — typed and non-poisoning (the session and
/// epoch survive; nothing is armed).
pub const ASSIST_ERR_FAULT: u32 = 9;
/// Generation ran out of its declared context/KV window.
pub const ASSIST_ERR_CONTEXT_FULL: u32 = 10;

/// Number of defined ERR codes — the space is closed.
pub const ASSIST_ERR_COUNT: u32 = 10;

// ── Codec helpers ───────────────────────────────────────────────────

/// Build a `class | payload<<32` reply word.
#[inline]
pub const fn assist_reply(class: u64, payload: u32) -> u64 {
    class | ((payload as u64) << 32)
}

/// Split a reply word into `(class, payload)`. `class` is the low 32
/// bits — ASSIST ops and `ASSIST_ERR_*` codes all live in u32, and a
/// WORD reply's class field is stage data (callers checking the class
/// alphabet still discriminate WORD streams correctly because a stage
/// word never collides with the reply ops by construction of the
/// serve-side ordering: WORD words are only ever the value, the
/// reader knows it's mid-pull by protocol position).
#[inline]
pub const fn assist_reply_split(word: u64) -> (u64, u32) {
    (word & 0xffff_ffff, (word >> 32) as u32)
}

/// Is `w[0]` a legal request op? The union of every negotiated
/// version's alphabet — v2's ops are known code points; the
/// negotiated epoch, not the alphabet, gates them.
#[inline]
pub fn assist_op_known(op: u64) -> bool {
    ASSIST_REQUEST_OPS_V1.contains(&op) || ASSIST_REQUEST_OPS_V2.contains(&op)
}

/// Does this op carry a session id at `w[1]`? (All except HELLO.)
#[inline]
pub const fn assist_op_has_sid(op: u64) -> bool {
    op != ASSIST_OP_HELLO && assist_op_known_const(op)
}

const fn assist_op_known_const(op: u64) -> bool {
    matches!(
        op,
        ASSIST_OP_PROMPT
            | ASSIST_OP_PROMPT_CHUNK
            | ASSIST_OP_PROMPT_COMMIT
            | ASSIST_OP_NEXT
            | ASSIST_OP_ABORT
            | ASSIST_OP_RESET
            | ASSIST_OP_CLOSE
            | ASSIST_OP_SAVE
    )
}

/// Version negotiation, VB1's rule: the greatest version inside both
/// windows. `None` → `ERR UNSUPPORTED_VERSION` — an unknown version is
/// a typed refusal, never a silent fallback.
///
/// a-shared-corr (F-SHARED-1-8): `client_min == 0` is refused — a hello
/// that never declared a real floor does not negotiate (a zero minimum
/// is not "I accept any version", it is an unproclaimed lower bound).
#[inline]
pub const fn assist_negotiate_version(client_min: u16, client_max: u16) -> Option<u16> {
    if client_min == 0 {
        return None;
    }
    if client_max < ASSIST_VERSION_MIN || client_min > ASSIST_VERSION_MAX {
        return None;
    }
    if client_max < ASSIST_VERSION_MAX {
        Some(client_max)
    } else {
        Some(ASSIST_VERSION_MAX)
    }
}

/// Feature negotiation, VB1's AND rule: the offered set ∩ what this
/// version defines. Unknown bits are masked — never granted, never
/// fatal. v1 defines none, so this always returns 0.
#[inline]
pub const fn assist_negotiate_features(client_offered: u32) -> u32 {
    client_offered & ASSIST_FEATURES_V1
}

/// Is `code` inside the closed ERR space?
#[inline]
pub const fn assist_err_known(code: u32) -> bool {
    code >= 1 && code <= ASSIST_ERR_COUNT
}

/// Human-name for an ERR code (log/evidence strings).
pub const fn assist_err_name(code: u32) -> &'static str {
    match code {
        ASSIST_ERR_MALFORMED => "malformed",
        ASSIST_ERR_UNSUPPORTED_VERSION => "unsupported-version",
        ASSIST_ERR_UNKNOWN_OP => "unknown-op",
        ASSIST_ERR_BAD_SID => "bad-sid",
        ASSIST_ERR_BUSY => "busy",
        ASSIST_ERR_SESSION_LIMIT => "session-limit",
        ASSIST_ERR_OVERSIZE => "oversize",
        ASSIST_ERR_BAD_STATE => "bad-state",
        ASSIST_ERR_FAULT => "fault",
        ASSIST_ERR_CONTEXT_FULL => "context-full",
        _ => "?",
    }
}

/// Human-name for an op value.
pub const fn assist_op_name(op: u64) -> &'static str {
    match op {
        ASSIST_OP_HELLO => "HELLO",
        ASSIST_OP_PROMPT => "PROMPT",
        ASSIST_OP_PROMPT_CHUNK => "PROMPT_CHUNK",
        ASSIST_OP_PROMPT_COMMIT => "PROMPT_COMMIT",
        ASSIST_OP_NEXT => "NEXT",
        ASSIST_OP_ABORT => "ABORT",
        ASSIST_OP_RESET => "RESET",
        ASSIST_OP_CLOSE => "CLOSE",
        ASSIST_OP_SAVE => "SAVE",
        ASSIST_OP_DONE => "DONE",
        ASSIST_OP_ACK => "ACK",
        ASSIST_OP_SESSION => "SESSION",
        ASSIST_OP_TOKEN => "TOKEN",
        ASSIST_OP_ERR => "ERR",
        ASSIST_OP_WORD => "WORD",
        _ => "?",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn op_alphabets_disjoint_and_banded() {
        for &op in ASSIST_REQUEST_OPS_V1
            .iter()
            .chain(ASSIST_REQUEST_OPS_V2.iter())
            .chain(ASSIST_REPLY_OPS_V1.iter())
        {
            assert!(op >= 0x50 && op <= 0x5e, "op {op:#x} outside the 0x50 band");
        }
        for &r in &ASSIST_REPLY_OPS_V1 {
            assert!(!assist_op_known(r), "reply op {r:#x} leaked into request alphabet");
        }
        // Pairwise dup check without `Vec` (this crate is `no_std`;
        // the earlier `to_vec` shape never compiled off a std host).
        let v1 = ASSIST_REQUEST_OPS_V1;
        let v2 = ASSIST_REQUEST_OPS_V2;
        for (i, &a) in v1.iter().enumerate() {
            for &b in v1.iter().skip(i + 1) {
                assert_ne!(a, b, "dup request op within v1");
            }
            for &b in v2.iter() {
                assert_ne!(a, b, "dup request op across v1/v2");
            }
        }
        for (i, &a) in v2.iter().enumerate() {
            for &b in v2.iter().skip(i + 1) {
                assert_ne!(a, b, "dup request op within v2");
            }
        }
        // v2's extension sits past the reply alphabet — never inside
        // v1's band and never colliding with a reply code point.
        for &op in &ASSIST_REQUEST_OPS_V2 {
            assert!(op > 0x5d, "v2 op {op:#x} inside the v1 band");
        }
    }

    #[test]
    fn err_space_closed_and_named() {
        for c in 1..=ASSIST_ERR_COUNT {
            assert!(assist_err_known(c));
            assert_ne!(assist_err_name(c), "?");
        }
        assert!(!assist_err_known(0));
        assert!(!assist_err_known(ASSIST_ERR_COUNT + 1));
        assert_eq!(assist_err_name(0), "?");
    }

    #[test]
    fn reply_pack_round_trips() {
        let w = assist_reply(ASSIST_OP_SESSION, 7);
        assert_eq!(assist_reply_split(w), (ASSIST_OP_SESSION, 7));
        let w = assist_reply(ASSIST_OP_ERR, ASSIST_ERR_BUSY);
        assert_eq!(assist_reply_split(w), (ASSIST_OP_ERR, ASSIST_ERR_BUSY));
        assert_eq!(assist_reply(ASSIST_OP_ACK, 0), ASSIST_OP_ACK);
        assert_eq!(assist_reply(ASSIST_OP_DONE, 0), ASSIST_OP_DONE);
    }

    #[test]
    fn negotiation_is_vb1() {
        assert_eq!(assist_negotiate_version(1, 1), Some(1));
        // F-SHARED-1-8: a zero client floor is typed-refused, never
        // negotiated — `(0, 9)` and `(0, 1)` both fail.
        assert_eq!(assist_negotiate_version(0, 9), None);
        assert_eq!(assist_negotiate_version(0, 1), None);
        assert_eq!(assist_negotiate_version(0, 0), None);
        assert_eq!(assist_negotiate_version(1, 2), Some(2));
        assert_eq!(assist_negotiate_version(2, 2), Some(2));
        assert_eq!(assist_negotiate_version(2, 9), Some(2));
        assert_eq!(assist_negotiate_version(3, 2), None);
        assert_eq!(assist_negotiate_version(3, 3), None);
        assert_eq!(assist_negotiate_features(0xffff_ffff), ASSIST_FEATURES_V1);
    }

    #[test]
    fn flags_alphabet_is_closed() {
        assert_eq!(ASSIST_FLAG_RESUME & !ASSIST_FLAGS_KNOWN, 0);
        assert_eq!(ASSIST_FLAGS_KNOWN, 1);
    }

    #[test]
    fn bounds_hold_the_geometry() {
        assert_eq!(ASSIST_CHUNK_BYTES, 40);
        assert_eq!(ASSIST_REQUEST_WORDS, 8);
        assert_eq!(ASSIST_REPLY_WORDS, 1);
        // PROMPT's inline window is exactly the splice window.
        assert_eq!(ASSIST_CHUNK_WORDS, ASSIST_REQUEST_WORDS - 3);
        assert!(ASSIST_MAX_PROMPT_BYTES >= ASSIST_CHUNK_BYTES as u32);
        assert!(ASSIST_MAX_OUT_BYTES >= ASSIST_CHUNK_BYTES as u32);
    }

    #[test]
    fn sid_ops_cover_everything_but_hello() {
        for &op in ASSIST_REQUEST_OPS_V1
            .iter()
            .chain(ASSIST_REQUEST_OPS_V2.iter())
        {
            assert_eq!(assist_op_has_sid(op), op != ASSIST_OP_HELLO);
        }
        assert!(assist_op_known(ASSIST_OP_SAVE));
        assert!(!assist_op_known(0x5f));
        assert!(!assist_op_known(0x60));
    }
}
