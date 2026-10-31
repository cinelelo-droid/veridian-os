# AUDIT-REGISTRY-2 — second hostile audit of registry/ post-Wave-C (composed surface)

**Lane:** audit/registry-2 · **Branch:** `audit/registry-2` (off `hoplite/parion-f1e092d0` = `a6b89d80`) · **Read-only** on all production code. First pass over the *composed* registry: scope words (`registry-scope` / door2-r1-corr), member pinning (`registry-tidpin` — `words[6..8]`, LOOKUP mints only to `badge==0 && (sender==owner || sender==member_owner)`), leases (`registry-lease` — `owner=sender_tid`, tombstones, reclaim-by-scope, `OP_NOTIFY_EXIT`), and the pm-failure-domain probe path. Each piece was audited at merge (audit-door-2 §7-9); the pieces interacting were not.

## Method

`registry/src/main.rs` (680 LoC) read end-to-end, then each merge-time invariant re-derived against the neighbors it composes with: `kernel/src/cap/space.rs` (`reply_leg_delivered_cap` :7279-7285, `deposit_ipc_caps_leg` GRANT/Authority/SharedFrame gates), `init/src/loader.rs` (registry slot-96 mints: service specs get badge-0 WRITE, `registry_door` program clients get badge-1 WRITE, `grant_untyped` R|W|G bootstrap untypeds on 12 specs), `init/src/pm_delegation.rs` (pm's delegated badge-0 WRITE|GRANT copy; `notify_pm_exit` — init's own watch also reports), `pm/src/spawn_door.rs` (`notify_registry_exit`), `libveridian/src/ipc.rs` (`OP_NOTIFY_EXIT`, `RegisterRequest::from_message`, `member_words`), `vision_agent`/`llm_agent` (the one live membered pair). The fail-closed floor from audit-door-2 stands unchanged (kernel zero-fills under-declared words; `sender_tid`/`badge` are kernel-written; reply-bound serve loop).

## Audit questions → verdicts

| # | question | verdict |
|---|---|---|
| 1 | member-owner escalate past member scope? | **closed** — the pin only widens *who* resolves; what it resolves is still the stored cap delivered through the reply leg. A member-owner gains a SEND handle on a door, nothing the owner couldn't already hand it directly. |
| 2 | two services claim the same member name? | **closed as documented, new leg filed** — first-wins squat is the carried M-RT-2 residual; the death-boundary rebind it composes with is **F-ARG2-2**. |
| 3 | reclaim-by-scope resurrect a dead owner's rows? | **closed** — `claim_tombstone` rewrites the row with the *claimant's* cap+tid, scope is `old||new` (tighten-only), member must equal. The dead cap was revoked at tombstone; nothing of the dead owner's survives but the name+scope shape. |
| 4 | LOOKUP under tombstone vs live row ordering? | **closed** — one row per name is an invariant (NAME_TAKEN consult at :401, `tombstone_index` reclaim in place at :470-487): live and tombstone never coexist for a name, so there's no ordering to exploit. `lookup` probe-tombstones the queried row's owner before answering; a tombstone answers NOT_FOUND in place. |
| 5 | fake OP_NOTIFY_EXIT tombstone a live service? | **closed, gate wider than documented** — the scratch-TCB re-proof makes a live tid untombstoneable (`status 7`). But "pm is the only reporter" is false → **F-ARG2-3**. |
| 6 | badging edge mints a cap with wrong rights? | **open** — REGISTER's deposit is type-blind and the reply leg's narrowing covers only Endpoint/Notification → **F-ARG2-1** (Major). |

## Findings

### F-ARG2-1 — REGISTER stores a type-blind deposit; the reply leg brokers non-channel caps verbatim (Major)

- `registry/src/main.rs:406` — `let cap_cptr = out.cap_slots[0];` The row stores whatever cap the registrar transferred. `RecvOutput` exposes no cap type and nothing in the arm (or the file) consults one.
- `registry/src/main.rs:625-635` — the LOOKUP reply marshals `cap_transfer[0] = Capability{ cap_type: CapType::Endpoint /* "Assumption for Naming Server" */, object_ref: cptr, rights: WRITE }`. The declared type/rights are *ignored* kernel-side — the comment itself says the real narrowing lives in the kernel.
- `kernel/src/cap/space.rs:7279-7285` — `reply_leg_delivered_cap` narrows **only** `CapType::Endpoint | CapType::Notification` to `rights ∩ {WRITE}`; `_ => Some(cap.clone())` delivers **every other type verbatim — rights and badge intact, GRANT included.** The same file's `deposit_ipc_caps_leg` already type-discriminates (Authority refused, SharedFrame refused, GRANT required to transfer) — the awareness exists; REGISTER never applies it and the reply leg's narrow list doesn't cover the residue.
- **Reach (in-tree, not hypothetical):** all 12 `grant_untyped: true` service specs hold an R|W|G bootstrap Untyped (`init/src/loader.rs:3186-3204` — the mint comment states R|W|G verbatim). Any of those badge-0 domains can `REGISTER name + <bootstrap untyped>`; an *unscoped* row then hands the verbatim R|W|G cap to **any** LOOKUP caller — including badged spawned-program clients, who otherwise hold only WRITE-only badge-1 copies. The resolver gains retype authority over a shared-memory untyped: total kernel-object mint authority laundered through a name the registry promised was a SEND-only door.
- The standing claim in the marshal comment — "the deposited endpoint cap arrives SEND-only … never receive … nor re-deposit it" — is **false for every non-channel type**: a verbatim GRANT-bearing copy *can* be re-deposited onward (it passes `resolve_ipc_send_caps`' resident-GRANT gate).
- **Fix:** refuse non-Endpoint deposits at REGISTER (requires a cap-type read — a `SYS_CNODE_*`-style type query or a kernel-stamped type field on `RecvOutput`), and/or narrow `reply_leg_delivered_cap`'s verbatim arm for replies whose declared type is Endpoint (deliver Endpoint-or-refuse). Defect pin `defect_f_arg2_1_deposit_type_blind` in `r_audit_registry2.rs` asserts a type gate exists in the deposit arm — **fails on this tree**.

### F-ARG2-2 — member pin binds a name resolved per-LOOKUP, not an identity; death-boundary reclaim silently transfers member-owner authority (minor)

- `registry/src/main.rs:269-277` — `member_owner` returns the owner tid of *any* live row carrying the member name — no provenance, no scope requirement on the member row itself, no probe (sound: dead tids never equal live tids — but that's not the hole).
- `registry/src/main.rs:186-202` + `:470-487` — `claim_tombstone` rewrites the tombstoned row with `owner_tid = out.sender_tid` (the claimant). Scope and member must be preserved/tightened — but **nothing checks the claimant's identity against the tombstone's former owner or any prior binding.** The comment advertises exactly this: "the fresh deposit and owner".
- **Composed leg:** llm_agent registers `llm_agent` scoped + `member="vision_agent"`. When vision_agent dies and its row tombstones, *any* badge-0 domain can REGISTER `vision_agent` (scoped — tombstone's preserved scope) → that domain's tid becomes `member_owner("vision_agent")` → it silently inherits resolve authority over every row pinned to the name. A live-squat is the documented M-RT-2 residual; the **death-rebind** is the composed delta — the "documented exception shape" the tidpin comment asserts ("resolves only for the row owner's tid or the tid the member name binds") rebinding to an unrelated tid the moment the member dies.
- Contained: attacker must be badge-0 (the pin can't widen past that class) and the name must be reclaimable; the prize is SEND access to membered rows' doors — in-tree, llm_agent's. 
- **Fix:** bind the pin to provenance, not name — e.g. `member` carries/lobs the bound owner tid on first resolution and never rebinds (fail-closed after member death), or the member row's claim carries a claimer-vs-pinner proof. Defect pin `defect_f_arg2_2_member_name_rebind` asserts `member_owner`'s name→tid consult is no longer the sole binding — **fails on this tree**.

### F-ARG2-3 — "pm is the only reporter" is false: NOTIFY_EXIT admits the whole badge-0 class (minor)

- `registry/src/main.rs:551-580` — the only caller gate is `out.badge != 0 → status 9`. Badge-0 registry copies are held by **every service domain** (loader :221-class mint) plus pm's delegated WRITE|GRANT copy — and init itself is a second reporter (`init/src/pm_delegation.rs:575+` `notify_pm_exit`). The mint table makes "pm-only" unprovable by construction.
- **Contained:** `words[1]` is a hint, never trusted — the scratch-TCB bind re-proves death before any row tombstones (`!probe_armed || bind.is_ok() → status 7 LEASE_OWNER_LIVE`). A live service can never be faked dead. What the wider gate *does* expose: the m-WAVE4-3 probe side effect (a successful `tcb_bind_thread` on a live target rewrites its priority to the scratch TCB's 128) becomes caller-triggerable on an arbitrary tid by any badge-0 domain — not just pm.
- **Fix:** narrow the arm to the janitor identity — a `sender_tid` consult (pm tid / init tid) or a distinct janitor badge minted only to reporters. Defect pin `defect_f_arg2_3_janitor_gate` asserts the NOTIFY_EXIT arm consults the caller's tid — **fails on this tree**.

### Nits / carried

- **N-ARG2-1** — the member row itself is unconstrained: `member_owner` binds *any* live row under the name regardless of scope or registrant class (the name doesn't even need a scoped row). Same first-wins trust root as M-RT-2 — carried.
- **N-ARG2-2** — `OP_NOTIFY_EXIT` reads `words[1]` with no declared-length gate: under-declared → `dead_tid==0` → status 2. Carried F-DOOR2-2; zero-fill keeps it fail-closed.
- **N-ARG2-3** — `claim_tombstone` accepts a *membered* claim over an unmembered tombstone and vice-versa refusal only when the tomb is membered (`member != tomb.4` refused; `tomb.4==0 && member!=0` allowed — documented narrowing, consistent with scope-tighten-only). Consistent, noted.
- **N-ARG2-4** — carried N-RT-1/N-RT-2: self-member is a no-op (`sender==owner` already resolves); member names >16B are unencodable (`member_words` → None). Documented limits, unchanged.

## Verified-closed (mechanism-level)

- **LOOKUP never mints past resolve:** the pin consult `member_owner` mints nothing; the only delivered cap is `reply_cap` = the stored row cap. Member-owner can't escalate past *resolve* — the row's cap is the prize either way.
- **Dead cap never resurrects:** `tombstone` (:159-164) revokes the deposit then re-keys `.1=u64::MAX`; `claim_tombstone` installs the *claimant's* cap. CDT revoke kills delivered children — no stale resolver keeps a working copy of the dead door.
- **Reclaim preserves scope, not authority:** tombstone consult runs before the capacity leg (R-RL-2 ordering); scope OR-tightens; member equality enforced on membered tombs. A scope-holder reclaims a *name*, not the dead owner's rows — the row is rewritten, not resurrected.
- **Deposit hygiene:** `kept = (op==REGISTER && status==0)` — every refusal arm and non-REGISTER op revokes all deposits (:615-620). NAME_TAKEN consults before cap handling.
- **Sweep soundness:** `sweep_dead` tombstones in place (index-stable); `sweep_bounded` burns no probe on tombstones; probe unarmed ⇒ no reclaim, no tombstone.

## Verdict

**0c / 1M / 2m / 4n** — REVISE. F-ARG2-1 is the structural defect: the registry's documented SEND-only guarantee holds only for channel caps, and verbatim GRANT-bearing caps exist in-tree on 12 badge-0 domains. F-ARG2-2/F-ARG2-3 are composition deltas on documented residuals. Three defect pins in `r_audit_registry2.rs` are red by design.

## Gate evidence

Host suite at a6b89d80 baseline: 6730 passed / 0 failed / 19 ignored. With this lane: the 3 defect pins fail by design (pre-existing defect-pin reds elsewhere documented in `audit-registry-2.cmd.txt`); all bookkeeping/census pins green. Verbatim tails: `kernel/logs/solo-integration/audit-registry-2.cmd.txt`.
