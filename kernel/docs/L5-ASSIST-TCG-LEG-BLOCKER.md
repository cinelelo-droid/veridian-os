# L5 — the ASSIST-CONF TCG leg: why it cannot be built as a transport, and what would unblock it

**Status: BLOCKED at the suite's provider interface, not at the door. No
`expected/assistant-tcg.txt` was produced. No faking wrapper was written.**
Lane 5, at `06e699bc6`; task: author `conformance/assist-tcg-client` on the
`blk-tcg-client` model, boot it, pin the table, add the `assist` line to
`conformance/parity/pairs.txt`.

## 1. What is reachable (checked in source, not assumed)

The door *is* reachable; every piece the blk client uses has an ASSIST twin:

| Piece | Evidence |
|---|---|
| The assistant rides a claims-free spec with a service door | `init/src/loader.rs:3342` (`elf_name: "assistant.elf"`), `requests: &[]`, `service: Some(DomainServiceSpec { … })` at `:3364` |
| A client carrier spec mints registry@96 / provider-TCB@98 / client-EP@99 | `shared/src/slot_layout.rs:89`, `:103`, `:108`; blk stages its client as `vfs_server.elf` on exactly that band (`tools/run-blk-conf-tcg.sh:259-261`) |
| Registry lookup exists as a library call | `userland_rt::lookup_service(registry, name, retries)` (`userland_rt/src/lib.rs:676`) |
| The suite is `no_std`-ready | `conformance/assist/src/lib.rs:1` (`#![cfg_attr(not(feature = "std"), no_std)]`), `table.rs` renders through `core::fmt::Write`, `cases.rs` is core-only |
| The suite driver takes a caller buffer | `cases::run_all(&mut link, &mut verdicts)` (`cases.rs:2844`) |

So a client crate, a runner (a copy of `tools/run-g3-assist-tcg.sh` plus the
staged client), and a boot were all feasible. That is not where it stops.

## 2. The refusal: the suite presents identity as an argument; the wire does not

`AssistLink::call(&mut self, tid: u64, w: &[u64; 8])` (`conformance/assist/src/link.rs:24`)
hands the provider an **arbitrary caller identity**. The suite uses that: it
carries **49 distinct synthetic tids** (one literal per case, `0xA1xx`/`0xBx`).

On the door wire there is no `tid` argument: the provider reads the
**kernel-delivered sender tid**, and the domain keys every session on it —
`owner: tid` at HELLO (`assistant/src/main.rs:1651`), `find_owner(tid)`
(`:712`), the foreign-op refusal `if s.owner != tid` (`:1712`).

How many identities can one domain present? Its main thread, plus **one**
extra TCB slot — `DOMAIN_SERVICE_PROVIDER_TCB_SLOT = 98`
(`shared/src/slot_layout.rs:103`), which is exactly the single foreign sibling
`conformance/blk-tcg-client` spawns once for its one foreign-tid leg. **Two,
maximum.**

So the legs split three ways:

* **single-identity legs** (the majority): they would run faithfully, but see
  the *client's* tid, never the case's literal — every assertion that keys on
  the literal would have to be re-read case by case;
* **two-identity legs** (`foreign-tid-busy` `0xA10b`/`0xA10c`;
  `two-session-interleave` `0xA116`/`0xA117`): expressible with the one
  sibling, at the cost of routing case-tids to threads;
* **five-identity leg** (`eviction-lru`, `cases.rs` — `[0xB1..0xB5]`, five
  `open()`s then a re-touch per tid): **impossible**. MAX_LIVE+1 owners cannot
  exist in one domain.

A client that "assigns" the suite's tids to threads would be exactly the
transport wrapper the ruling forbids, and worse: its table would be a property
of the wrapper's routing, not of the assistant domain. So the leg stops here.

## 3. What would unblock it (each a decision above this lane)

1. **Suite revision (preferred).** Replace `call(tid, …)` with an
   `owner: OwnerSlot` (0/1) and map the two slots to the domain's two real
   threads; re-scope `eviction-lru` to two owners or mark it
   `SKIP:identity-bounded` — the checker already compares verdict classes, and
   a SKIP on *both* providers keeps the pair comparable. This makes ASSIST-CONF
   wire-shaped without weakening any clause: identity is a wire fact, not a
   contract detail.
2. **A documented identity-free subset.** Publish only the legs whose verdict
   cannot depend on the sender identity, declared as such in the suite, and
   compare those tables. Honest, smaller, and it would still be the second
   function's pair.
3. **An LDD-side bridge provider** (the other shape the suite's README names):
   same identity problem — it would have to synthesise tids too.

## 4. Non-claims

No ASSIST-CONF table exists for the assistant domain. Nothing here says the
domain diverges from the contract; it says the suite cannot ask the domain the
question. `conformance/assist`'s `model_matches_pinned_table` stays red and is
still not this lane's (see `conformance/parity/README.md`).

## 5. ADR stub — `ADR-0017` candidate: caller identity is a wire fact (DEFERRED)

**Status: DEFERRED — no ratification, no lane work.** The asymmetry is
architectural: `ASSIST-CONF` carries caller identity as an argument
(`AssistLink::call(tid, …)`, 49 synthetic literals, `eviction-lru` needing
five owners), while the door derives identity from the kernel and a domain can
present at most two (its thread plus `DOMAIN_SERVICE_PROVIDER_TCB_SLOT@98`).
Any client-side mapping makes the verdict table a property of the mapping, so
the suite cannot be driven over the wire as written; a suite revision to
`OwnerSlot` changes a pinned conformance suite and its negative control, which
is an ADR-scale decision and is not on the critical path today. **Revisit when
a second `assist` provider exists** (the CRIT-DECAY condition), at which point
the ADR decides between the `OwnerSlot` revision (option 1) and a declared
identity-free subset (option 2, a second *suite*, never a parity claim). The
LDD-bridge option (3) is rejected: it inherits the same identity problem.
**This path is closed to this lane until that ADR exists.**
