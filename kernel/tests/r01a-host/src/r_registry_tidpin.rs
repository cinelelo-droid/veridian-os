//! Lane `corr/registry-tidpin` (r_registry_tidpin): closes the
//! REVIEW-DOOR2-R1 deferred Wave C residual — a scoped registry row's
//! LOOKUP mint was bound to the whole badge-0 class (~11 boot-image
//! principals), not to the domain that claimed the scope.
//!   * Rows gain a 16-byte *resolve member* field
//!     (`REGISTER_MEMBER_NAME_BYTES`): REGISTER's optional
//!     `words[6..8]` extension (declared length 8, scope word
//!     nonzero) carries a NUL-padded UTF-8 service name. The member
//!     domain's own REGISTER supplies the name→tid binding —
//!     `member_owner` resolves it lazily against the registry's live
//!     rows, comparing kernel-written owner tid to the caller's
//!     kernel-written `sender_tid` (no tid oracle on the wire;
//!     kernel tids are never recycled, so a dead member can never
//!     equal a live caller).
//!   * A membered scoped row resolves iff the caller is badge-0 AND
//!     (sender is the row owner OR the member's owner). A member-less
//!     scoped row keeps the boot-class bound — the documented
//!     exception shape. Unscoped rows are untouched.
//!   * REGISTER refuses (BAD_REQUEST): a member word on an unscoped
//!     claim, a half-declared member (length 7, nonzero words[6]),
//!     and a member that fails the wire-name rule. A membered
//!     tombstone reclaims only under its preserved member
//!     (TOMBSTONE_SCOPE) — scope never loosens across death.
//!   * llm_agent's scoped row names `vision_agent` as its member;
//!     vision_agent self-registers the binding. The wire gains no
//!     op and no LOOKUP reply change — additive REGISTER words only.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const REGISTRY: &str = "registry/src/main.rs";
    const IPC: &str = "libveridian/src/ipc.rs";
    const LLM: &str = "llm_agent/src/main.rs";
    const VISION: &str = "vision_agent/src/main.rs";
    const TRACK_U: &str = "TRACK-U-NATIVE-USERLAND.md";
    const DOC: &str = "docs/tracku/REGISTRY-TIDPIN.md";
    const REVIEW: &str = "docs/reviews/REVIEW-DOOR2-R1.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/registry-tidpin.cmd.txt";

    /// Whitespace-stripped needle match (r_u2's helper, verbatim).
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// Extract a `fn name(` body by brace counting (r_lo_corr's
    /// helper shape).
    fn fn_body<'a>(src: &'a str, needle: &str) -> &'a str {
        let start = src
            .find(needle)
            .unwrap_or_else(|| panic!("{needle} missing"));
        let rest = &src[start..];
        let open = rest.find('{').expect("fn body open missing");
        let mut depth = 0i32;
        for (i, c) in rest.char_indices().skip(open) {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return &rest[..=i];
                    }
                }
                _ => {}
            }
        }
        panic!("{needle} body unterminated")
    }

    /// The row is a 6-tuple: name, cap, owner tid, scope, member,
    /// bound member tid — and every writer/reader site carries the
    /// fields. (Re-aim (corr-registry-2-r1): F-ARG2-2 added the
    /// bound member_tid provenance field.)
    #[test]
    fn member_field_on_the_row() {
        let reg = read_anchor(REGISTRY);
        for needle in [
            "services: [(ServiceName, u64, u64, bool, [u8; 16], u64); MAX_SERVICES],",
            "services: [(ServiceName([0; 32]), 0, 0, false, [0; 16], 0); MAX_SERVICES],",
            "fn member_owner(&self, member: &[u8; 16]) -> Option<u64>",
            "self.services[i].2 != TOMBSTONE_TID && self.services[i].0.to_str() == target",
            "fn lookup(&mut self, name: &ServiceName, probe_armed: bool) -> Option<(u64, u64, bool, [u8; 16], u64)>",
        ] {
            assert!(reg.contains(needle), "member-field needle missing: {needle}");
        }
        // The serve tuple is (cap, owner, scope, member, member_tid).
        let f = flat(&reg);
        assert!(
            f.contains("returnSome((self.services[i].1,self.services[i].2,self.services[i].3,self.services[i].4,self.services[i].5,));"),
            "the lookup serve dropped the owner/member fields"
        );
    }

    /// REGISTER's member decode: words[6..8] copy rides the verbatim
    //  extension carry, the field decodes only at declared length 8,
    /// and all three malformed shapes refuse BAD_REQUEST — before any
    /// tombstone consult or table write.
    #[test]
    fn register_member_decode_fail_closed() {
        let reg = read_anchor(REGISTRY);
        for needle in [
            "msg.words[6] = out.words[6];",
            "msg.words[7] = out.words[7];",
            "let member: [u8; 16] = if msg.info.length >= 8",
            "m[..8].copy_from_slice(&msg.words[6].to_le_bytes());",
            "m[8..].copy_from_slice(&msg.words[7].to_le_bytes());",
            "status = 2; // BAD_REQUEST — malformed member name",
            "status = 2; // BAD_REQUEST — member on an unscoped row",
            "status = 2; // BAD_REQUEST — half-declared member",
            "msg.info.length == 7 && msg.words[6] != 0",
        ] {
            assert!(reg.contains(needle), "member decode missing: {needle}");
        }
        let f = flat(&reg);
        // Ordering inside the REGISTER arm: badge gate → name consult
        // → cap presence → scope decode → member decode → malformed
        // refusals → tombstone consult → claim/append.
        let badge = f.find("out.badge!=0{status=5;").unwrap();
        let scope = f.find("letboot_class_only=msg.info.length>=6").unwrap();
        let decode = f.find("letmember:[u8;16]=ifmsg.info.length>=8").unwrap();
        let malformed = f
            .find("//BAD_REQUEST—malformedmembername")
            .expect("member BAD_REQUEST missing");
        let consult = f.find("registry.tombstone_index(&req.name)").unwrap();
        assert!(
            badge < scope && scope < decode && decode < malformed && malformed < consult,
            "member decode must follow the scope word and precede the tombstone consult"
        );
    }

    /// The pin gate: a membered scoped row mints only for the owner
    /// tid or the member's BOUND owner tid, all under the badge-0
    /// class bound; a member-less scoped row keeps the class-wide
    /// bound; unscoped rows short-circuit `!boot_class_only`
    /// unchanged. (Re-aim (corr-registry-2-r1): F-ARG2-2 — the
    /// member disjunct now compares against the recorded bound
    /// member_tid provenance, not a live name->owner resolve.)
    #[test]
    fn lookup_pin_gate() {
        let reg = read_anchor(REGISTRY);
        for needle in [
            "if !boot_class_only",
            "|| (out.badge == 0",
            "member == [0; 16]",
            "out.sender_tid == owner_tid",
            "out.sender_tid == member_tid",
        ] {
            assert!(reg.contains(needle), "pin gate needle missing: {needle}");
        }
        // The badge gate and the pin precede the mint.
        let badge = reg.find("out.badge == 0").expect("badge gate missing");
        let pin = reg
            .find("out.sender_tid == owner_tid")
            .expect("owner pin missing");
        let mint = reg.find("reply_cap = Some(cap)").expect("mint missing");
        assert!(
            badge < mint && pin < mint,
            "the badge-0 class bound and the tid pin must precede the mint"
        );
        // NOT_FOUND covers both missing and refused — no oracle.
        let f = flat(&fn_body(&reg, "fn _start("));
        assert!(
            f.contains("_=>status=1,//NOT_FOUND"),
            "the NOT_FOUND catch-all moved"
        );
    }

    /// The tombstone member rule: a membered tombstone reclaims only
    /// under the identical member (TOMBSTONE_SCOPE); claim_tombstone
    /// writes the member beside the preserve-or-tighten scope.
    #[test]
    fn tombstone_member_rule() {
        let reg = flat(&read_anchor(REGISTRY));
        for needle in [
            "registry.services[tomb].4!=[0;16]",
            "member!=registry.services[tomb].4",
            "fnclaim_tombstone(&mutself,i:usize,cap:u64,owner_tid:u64,boot_class_only:bool,member:[u8;16],member_tid:u64,)", // Re-aim (corr-registry-2-r1): +member_tid arg
            "self.services[i].3||boot_class_only",
        ] {
            assert!(reg.contains(needle), "tombstone member rule lost `{needle}`");
        }
        // The member refusal sits inside the tombstone consult, ahead
        // of the in-place claim.
        let consult = reg.find("registry.tombstone_index(&req.name)").unwrap();
        let member_refusal = reg.find("member!=registry.services[tomb].4").unwrap();
        let claim = reg.find("registry.claim_tombstone(").unwrap();
        assert!(
            consult < member_refusal && member_refusal < claim,
            "the member-pin refusal must precede the reclaim"
        );
    }

    /// The members: llm declares `vision_agent` on its scoped row
    /// (length 8 = scope + member pair); vision self-registers the
    /// binding before its llm LOOKUP — member-less scoped, the
    /// documented boot-class exception.
    #[test]
    fn members_declared() {
        let l = read_anchor(LLM);
        // Re-aim (userland-rt-r1): the membered claim now rides the
        // shared `register_service_boot_class` helper — the scope
        // word and the `vision_agent` member pair land inside it
        // (words[5] + words[6..8] + length 8 by helper construction).
        for needle in [
            "userland_rt::register_service_boot_class(",
            "Some(\"vision_agent\")",
        ] {
            assert!(l.contains(needle), "llm member claim missing: {needle}");
        }
        let v = read_anchor(VISION);
        for needle in [
            "userland_rt::register_service_boot_class(",
            "CHILD_CSPACE_SELF_ENDPOINT_SLOT",
            "ServiceName::from_str(\"llm_agent\")",
        ] {
            assert!(v.contains(needle), "vision self-register missing: {needle}");
        }
        // The binding lands before the lookup loop it serves.
        let reg_call = v.find("userland_rt::register_service_boot_class(").unwrap();
        let lookup = v.find("lookup_msg.words[0] = OP_LOOKUP;").unwrap();
        assert!(
            reg_call < lookup,
            "the member binding must precede the resolve"
        );
    }

    /// Wire unchanged: no new op, no LOOKUP reply change — REGISTER's
    /// extension words are additive under a nonzero scope word.
    #[test]
    fn wire_unchanged() {
        let ipc = read_anchor(IPC);
        for needle in [
            "pub const OP_REGISTER: u64 = 1;",
            "pub const OP_LOOKUP: u64 = 2;",
            "pub const OP_PROCESS: u64 = 3;",
            "pub const OP_NOTIFY_EXIT: u64 = 4;",
            "pub const REGISTER_SCOPE_BOOT_CLASS: u64 = 1;",
            "pub const REGISTER_MEMBER_NAME_BYTES: usize = 16;",
            "pub fn member_words(&self) -> Option<[u64; 2]>",
        ] {
            assert!(ipc.contains(needle), "wire alphabet drifted: {needle}");
        }
        let f = flat(&ipc);
        assert_eq!(
            f.matches("pubconstOP_").count(),
            4,
            "a new wire op landed — amendment-class, not this lane"
        );
        for banned in ["OP_GRANT", "OP_TRANSFER", "OP_DELEGATE"] {
            assert!(!f.contains(banned), "a grant/transfer op landed");
        }
        // LOOKUP's reply is unchanged: status word + one cap slot.
        let reg = flat(&read_anchor(REGISTRY));
        assert!(reg.contains("reply_msg.words[0]=status;"));
        assert!(
            !reg.contains("reply_msg.words[1"),
            "LOOKUP's reply shape grew a field"
        );
    }

    /// The residual's source row is recorded and the doc carries the
    /// mechanism, the exception justification, and the wire flag.
    #[test]
    fn report_sections() {
        assert!(anchor_path(REVIEW).exists(), "REVIEW-DOOR2-R1.md missing");
        assert!(
            anchor_path(DOC).exists(),
            "docs/tracku/REGISTRY-TIDPIN.md missing"
        );
        let d = read_anchor(DOC);
        for needle in [
            "RESIDUAL",
            "member",
            "REGISTER_MEMBER_NAME_BYTES",
            "REGISTER_SCOPE_BOOT_CLASS",
            "vision_agent",
            "exception",
            "badge-0",
            "wire",
            "TOMBSTONE_SCOPE",
        ] {
            assert!(d.contains(needle), "REGISTRY-TIDPIN.md missing {needle}");
        }
    }

    /// Deliverables: the ledger END row, the sidecar fields, the
    /// lib.rs END decl.
    #[test]
    fn deliverables_present() {
        let t = read_anchor(TRACK_U);
        let last = t.trim_end().lines().last().expect("ledger empty");
        assert!(
            last.starts_with("| registry-tidpin |") || successor_admits(last),
            "registry-tidpin is not the ledger END row"
        );
        let side = read_anchor(SIDECAR);
        for k in ["TIMESTAMP:", "BASE:", "BRANCH:", "VERDICT:", "GATES:"] {
            assert!(side.contains(k), "sidecar missing {k}");
        }
        assert!(anchor_path(SIDECAR).exists());
        let lib = read_anchor(LIB_RS);
        assert_eq!(
            lib.matches("pub mod r_registry_tidpin;").count(),
            1,
            "r_registry_tidpin declared != 1 time"
        );
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_registry_tidpin;" || successor_admits(last_mod.trim()),
            "r_registry_tidpin is not the lib.rs END decl"
        );
    }

    #[test]
    fn successor_admits_extended() {
        assert!(
            successor_admits("pub mod r_registry_tidpin"),
            "MODS missing r_registry_tidpin"
        );
        assert!(
            successor_admits("| registry-tidpin |"),
            "ROWS missing | registry-tidpin |"
        );
    }
}
