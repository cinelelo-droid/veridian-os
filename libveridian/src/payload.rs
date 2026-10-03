//! W4 (KI-2): the init↔payload-consumer contract — a window CNode of
//! 4 KiB frame caps staging tar-member bytes, plus a read-only info
//! page telling the consumer the member layout and the untyped grant
//! band it retypes its own frames from. Both sides code against these
//! literals — init writes the page, the consumer parses it.

/// Magic stamped on the info page — `"V4PAYLOD"` little-endian.
pub const DOMAIN_PAYLOAD_INFO_MAGIC: u64 = 0x5749_4E44_5041_594C;
/// Wire version of [`DomainPayloadInfo`].
pub const DOMAIN_PAYLOAD_INFO_VERSION: u64 = 1;
/// Member records the info page carries.
pub const DOMAIN_PAYLOAD_MAX_MEMBERS: usize = 8;
/// First window index a member's frames may occupy. Index 0 of the
/// radix-12 window CNode shares its cptr with the containing CNode
/// cap, so a frame parked there can never be re-resolved by the
/// child -- member staging starts at slot 1 and every member
/// `first_slot` counts from this base.
pub const DOMAIN_PAYLOAD_WINDOW_BASE: u64 = 1;

/// One staged member — `[skip..len)` of the tar member occupies
/// `page_count` consecutive window slots starting at `first_slot`,
/// holding `byte_len` real bytes (the tail page is partial).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DomainPayloadMemberInfo {
    /// First window slot this member's bytes occupy.
    pub first_slot: u64,
    /// Window slots the member spans.
    pub page_count: u64,
    /// Staged byte count (member length minus skip).
    pub byte_len: u64,
    /// Bytes skipped at the member head (the bzImage real-mode stub —
    /// the staged image is page-aligned so a consumer can commit it at
    /// a 4 KiB-aligned gpa without a re-align pass).
    pub skip: u64,
    /// Member name, NUL-padded (self-describing markers only — the
    /// consumer indexes members by declared order).
    pub name: [u8; 24],
}

/// The read-only page init maps at the spec's declared `info_vaddr`.
#[repr(C)]
pub struct DomainPayloadInfo {
    /// [`DOMAIN_PAYLOAD_INFO_MAGIC`].
    pub magic: u64,
    /// [`DOMAIN_PAYLOAD_INFO_VERSION`].
    pub version: u64,
    /// Child CNode slot holding the payload window CNode cap.
    pub window_slot: u64,
    /// `members[0..member_count]` are populated, in declared order.
    pub member_count: u64,
    /// First child slot of the untyped grant band — the agent-memory
    /// pool cap at `grant_base + i` is the child's i-th retype source
    /// (the payload window itself staged out of the same pools).
    pub grant_base: u64,
    /// Untyped caps granted at `grant_base..grant_base + grant_count`.
    pub grant_count: u64,
    /// Member layout records.
    pub members: [DomainPayloadMemberInfo; DOMAIN_PAYLOAD_MAX_MEMBERS],
}
