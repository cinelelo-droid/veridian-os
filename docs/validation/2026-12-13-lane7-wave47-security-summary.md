# Lane 7 (Security) — wave47 summary

Base `b7e0cbf0c` (wave46 tip), branch `orch47/lane7`, 4 commits, no
merge/push by the lane. Status: **TESTED only, nothing BOOTED**; all
runtime legs are code-proven, guest-unobserved. Capability model never
weakened: authority strictly reduced in every change.

## Commits

| Commit | Subject |
|---|---|
| `5041e0574` | Dedicated cspace roots for AI daemon + KB driver, zero-root disposition pins |
| `42233cf7a` | Dedicated cspace roots for LLM workers, long-lived authority sweep pins |
| `6d2b17731` | Grant-rights sweep, drop excess GRANT/all-rights mints |
| `512f768c0` | Per-client registry badges, owner-checked re-register, send-only service cap |

## HIGH findings fixed

1. **AI daemon root inheritance** (`5041e0574`). Long-lived `-> !`,
   never deleted, held policy authority plus every init cap by root
   inheritance. Compromise → retype/mint/configure/delete anything.
   Fix: dedicated root slot 87 (radix 6), local 1 = policy cap only,
   fail-closed retype→copy→configure(root)→start.
2. **Keyboard driver root inheritance** (`5041e0574`). Long-lived,
   parses device-controlled scancodes, IoPort/IRQ authority plus full
   init root. Fix: dedicated root slot 94, locals 1/2/3 = IRQ-notif
   wait / IRQ ack / console-notif signal; console signal cap copied
   into the KB root, never init slot 1002.
3. **LLM worker root inheritance** (`42233cf7a`). 3 workers configured
   with cspace `0`, inheriting the whole `llm_agent` root (own TCB
   WRITE, registry WRITE, self-endpoint RW|GRANT, scratch frame all
   rights, all worker TCBs/notifications) though a worker only waits
   its start-notification and signals done. Fix: per-worker radix-6
   root (init slots 3650–3652), local 1 = start READ, local 2 = done
   WRITE; agent receives each root READ-only (child slot 304+worker,
   enough for `tcb_configure`, insufficient to mint inside). Any
   root-build failure aborts agent spawn. After this, zero known
   long-lived configures with root inheritance remain.
4. **Grant excess** (`6d2b17731`). IPC transfer requires GRANT on the
   source cap and deposits rights unchanged; cross-CSpace frame
   transfer additionally requires REVOKE. GRANT is load-bearing only
   where the holder must delegate. Reduced: agent scratch frame
   `0xFFFF_FFFF` (EXECUTE + all undefined bits) → exactly
   `RW|GRANT|REVOKE`; echo registry cap `WRITE|GRANT` → `WRITE` (echo
   never delegates it); VirtioDevice broker policy `RW+GRANT+REVOKE`
   → `RW` (driver never delegates the device cap).
5. **Registry name hijack** (`512f768c0`). Every registry client held
   the registry endpoint minted badge 0, and both registry
   implementations replaced a name binding on any re-registration: a
   compromised vision/virtio could re-register `llm_agent` to its own
   endpoint and redirect every later lookup. Fix: per-client badges
   (`agent_idx + 1`: registry 1, llm 2, vision 3, virtio 4; echo
   badge 1 in the separate test-registry namespace); both registries
   record the registering badge as owner and only that badge may
   replace the binding (`NOT_OWNER` status 5 / test payload keeps the
   live binding). Ownership checked before capacity.
6. **Service-endpoint receive theft** (`512f768c0`). llm registered
   its RW|GRANT self endpoint; deposit clones rights unchanged, so
   every lookup client held READ on the llm endpoint — could
   receive/steal requests addressed to llm and reply impersonating
   it. Fix: slot 3 is RW with no GRANT (never leaves the agent); new
   slot 4 send-only WRITE|GRANT provisioned for registration (echo
   pattern); llm registers slot 4. Slot canon gate updated (also
   added slot 304, whose absence made `check-cspace-slots.sh` red at
   base — verified pre-existing).

## Safe by construction (pinned, with exploit-path analysis)

- Remaining zero-root sites in `init/src/main.rs`: 8 sites / 5 TCBs,
  all short-lived validation threads deleted in their own
  `validate_*` scope, none parses untrusted input. Census after
  task 1: cspace-zero 10→8, both-roots-zero 8→6, distinct zero
  TCBs 7→5.
- registry / llm_agent / vision_agent: fresh radix-12 cnode per
  agent via `spawn_agent`, no init-root inheritance. virtio-blk
  idem via `spawn_virtio_driver`. roottask / provider_svc (and
  roottask_exit/ipc_timeout): minimal root ADR-0005, extra authority
  only via explicit broker, zero GRANT mints.
- Shell VFS badge 0: shell is sole holder of WRITE-only request cap
  (no GRANT, cannot delegate) and READ-only reply cap; identity
  rests on sole cap possession. A second VFS client must get a
  distinct badge + per-client reply endpoint before grant.
- Echo/agent send-only inherited GRANT: lookup clients can
  re-delegate SEND only; WRITE-only cannot receive, so no request
  theft or service impersonation.
- Registry endpoint: WRITE for clients/virtio, RW only for the
  registry itself; self TCB WRITE only. Shell/console/echo/VFS/AI/KB
  already had dedicated roots (prior waves + task 1).

## Residuals

- Send-access proliferation: lookup clients inherit GRANT on
  send-only service caps and can re-delegate SEND until the registry
  can mint attenuated copies. No receive/impersonation path.
- One shared send mint (badge 0) cannot distinguish lookup clients;
  caller identity is not claimed from it.
- Vspace stays 0 for AI/KB roots (init image/shmem/telemetry),
  matching the F1 precedent.

## Tests (exact, filtered; full r01a is the integrator gate)

- Task 1: `lane7_wave47 lane8_wave46_sec census_init_internal` —
  7 passed / 0 failed.
- Task 2: same filter — 8 passed / 0 failed.
- Task 3: same filter — 9 passed / 0 failed (grant-rights pin).
- Task 4: `lane7_wave47 foreign_badge reregister_replaces
  successive_reregisters full_table_rejects distinct_names
  lookup_missing lane8_wave46_sec census_init_internal` —
  16 passed / 0 failed, incl. `foreign_badge_cannot_hijack_registered_name`;
  `tools/check-cspace-slots.sh` PASS (10 CHILD_CSPACE pinned,
  36 refs resolve).
- All via `tools/run-r01a-host.sh`, lane-local target (shared target
  hits the E0152 build-std trap).

## Owed at integration

- Rebuild init + llm_agent + registry + kernel targets and run
  serial fixtures (not run under 9-lane contention; init target
  build timed out at 1100 s under load ~13 in task 1).
- Runtime legs code-proven only: AI/KB root retype/copy headroom,
  KB console-signal copy, untyped headroom for 3 extra radix-6
  cnodes, LLM worker wait/signal via locals, echo registration with
  WRITE-only registry cap, scratch-frame delegation with reduced
  rights, virtio probe with RW device cap, badge delivery to
  registry, owner replace on restart, lookup-client send-only
  behaviour. First TCG boot (Lane 6) is where these get observed.
- Expected conflicts: L1×L7 in `init/src/main.rs`, L7×L8 in
  `lib.rs`/sec pins.
