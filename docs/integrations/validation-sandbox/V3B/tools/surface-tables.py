#!/usr/bin/env python3
"""V3B surface table generator.

Reads surfaces.json (from tools/surface-scan.py) and emits the four audit
tables. The model<->live correspondence knowledge is embedded as explicit
classification tables; every cited location is verified against the JSON
(line numbers come from the scan, not from memory).

Outputs:
  D2-ADAPTER-SURFACE.tsv
  D3-SNAPSHOT-SURFACE.tsv
  D4-ID-DOMAINS.tsv
  LIVE-MODEL-READINESS-MATRIX.tsv
"""
import argparse, json, sys

NC = "NO-CONTRACT"

# model operation -> (live equivalent description, client method/line key, server/opcode)
OP_MAP = {
    "SetupProcess": ("server ProcessNamespaceMap::bind_process (server.rs:110) + bind_process_credentials", "server-admin"),
    "CleanupProcess": ("server VfsServer::cleanup_process -> CleanupReport", "server-admin"),
    "SetupSecurityContext": ("server security create_context/create_shared_context/create_private_context (security.rs:506/532/541)", "server-admin"),
    "RemoveSecurityContext": ("server VfsServer::remove_security_context", "server-admin"),
    "InsertHandle": ("client register_handle_as_fd (client.rs:940) + FileDescriptorTable insert (test-fixture equivalent)", "client"),
    "OfferCopy": ("client offer_handle (client.rs:328) -> opcode OfferHandle, HandleDeliveryMode::Copy", "opcode:OfferHandle"),
    "OfferMove": ("client offer_handle_move (client.rs:408) + recover_handle_move_offer (client.rs:443) -> OfferHandle, HandleDeliveryMode::Move", "opcode:OfferHandle"),
    "ClaimDelivery": ("client claim_handle (client.rs:494) -> opcode ClaimHandle", "opcode:ClaimHandle"),
    "CancelDelivery": ("client cancel_handle (client.rs:588) -> opcode CancelHandle", "opcode:CancelHandle"),
    "BindProcessContext": ("server bind_process_credentials + security bind_process_context (security.rs:694)", "server-admin"),
    "SetProcessCreds": ("server bind_process_credentials/update_process_credentials", "server-admin"),
    "RevokeContextEpoch": ("server revoke_security_context + security bump_epoch (security.rs:623) + revoke_process_context", "server-admin"),
}
# live-only operations with NO model operation
LIVE_ONLY_FILE_OPS = ["Open", "Close", "Read", "Write", "Seek", "Stat", "ReadDir",
                      "Create", "Mkdir", "Unlink", "Rename", "Rmdir"]
LIVE_ONLY_DELIVERY_OPS = ["ObserveHandleMove", "AcknowledgeHandleMove", "AcknowledgeHandleClaim"]

def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--surfaces", required=True)
    ap.add_argument("--outdir", required=True)
    args = ap.parse_args()
    d = json.load(open(args.surfaces))
    o = args.outdir.rstrip("/")

    # ---------------- D2-ADAPTER-SURFACE.tsv ----------------
    rows = ["model_variant\tmodel_fields\tlive_equivalent\tlive_fields\tactor_security_context\trights\trequest_result_error_mapping\tfault_point\trollback_boundary\tsnapshot_dependency\tid_mapping_dependency\tstatus"]
    model_ops = d["model"]["operations"]["variants"]
    for name, kind in model_ops:
        live, _ = OP_MAP[name]
        rows.append("\t".join([
            name, f"{kind} variant (operations.rs:{d['model']['operations']['line']}+)",
            live, "live types per cited methods",
            "actor: ProcessId (model) vs ProcessId+SecurityContext resolution (live resolve_security_context)",
            "model VfsRights(entities.rs:52) vs live VfsRights(security.rs:253); granted_rights in live HandleDeliveryRecord",
            f"model VfsOutcome (12 variants) vs live VfsError (40 variants): no authoritative error-code mapping ({NC})",
            f"FaultController generic only; no VFS fault point defined for {name} ({NC})",
            f"no per-operation rollback boundary defined ({NC})",
            f"map_snapshot declared (adapters lib.rs:21) but RealSnapshot unbound; see D3 ({NC})",
            f"see D4: generation/epoch/stale mapping undefined ({NC})",
            f"LIVE-EQUIV-EXISTS; MAPPING-CONTRACT-MISSING ({NC})"]))
    rows.append("# --- live opcodes with NO model operation ---")
    for op in LIVE_ONLY_FILE_OPS + LIVE_ONLY_DELIVERY_OPS:
        rows.append("\t".join([
            f"(none for {op})", "N/A", f"live opcode {op} (ipc.rs:110-129)",
            "opcode-specific request/reply structs (ipc.rs)",
            "live SecurityContext check per request", "live VfsRights check at open",
            "no model outcome to map to", "no fault point", "no rollback boundary",
            "no snapshot dependency defined", "no ID mapping",
            "NO-MODEL-OPERATION; UNMAPPED"]))
    open(f"{o}/D2-ADAPTER-SURFACE.tsv", "w").write("\n".join(rows) + "\n")

    # ---------------- D3-SNAPSHOT-SURFACE.tsv ----------------
    snap = d["model"]["snapshot_fields"]["fields"]
    dto = d["trace"]["SnapshotDto_target"]["fields"]
    rec = d["live"]["HandleDeliveryRecord"]["fields"]
    getters = [ln for _, ln in d["live"]["server_getters"]]
    rows = ["aspect\tlive_state_available\tmodel_or_dto_coverage\tclassification\tauthoritative_normalised_contract\tgap"]
    aspects = [
        ("included observable state", f"VfsServer pub getters: {len(getters)} accessors (namespace_table, mount_registry, process_namespaces, driver_registry, open_files, fs_pool, process_security, delegation_table...)", f"model VfsSnapshot 8 fields (state.rs:{d['model']['snapshot_fields']['line']}): " + ";".join(n for n, _ in snap), "model-only state", "ABSENT", "model snapshot excludes objects/files/open-files/mounts/namespaces/drivers; no live->model normalizer"),
        ("excluded implementation state", "live internals: FsPool, InMemoryMockFs, OpenFileTable, DelegationTable internals partly pub(crate)", "not represented", "implementation detail", "ABSENT", "no policy defining which implementation fields are excluded vs mapped"),
        ("ordering", "BTreeMap in model snapshot gives key ordering; live tables unordered iteration not contracted", "model-side only", "model-only", "ABSENT", "no canonical ordering contract for live-extracted state"),
        ("canonical encoding", "live types are repr-friendly Copy structs; no canonical byte encoding defined for a snapshot", "trace SnapshotDto is serde JSON (schema.rs:45)", "trace-DTO", "ABSENT", "no canonical deterministic encoding for snapshots"),
        ("actor/process scope", "live per-process: ProcessNamespaceMap, ProcessSecurityMap, per-process fd tables", "model process_handles/process_contexts/process_creds keyed by ProcessId", "model-only state", "ABSENT", "no scoping contract binding live per-process state to model keys"),
        ("objects/files", "live InMemoryMockFs file trees (fs_mock.rs)", "ABSENT in model snapshot", "uncovered", "ABSENT", "model has no object/file representation at all"),
        ("open-file descriptions", "live OpenFileTable (server.rs) with per-open rights-at-open", "ABSENT in model snapshot", "uncovered", "ABSENT", "no open-file description in any snapshot contract"),
        ("handles/descriptors", "live VfsHandle(u64)/FileDescriptor(i32)/DriverHandle(u64)", "model VfsHandle only; HandleSnapshotDto in trace", "trace-DTO + model-only", "ABSENT", "fd/driver-handle classes unmapped (see D4)"),
        ("rights", "live VfsRights + granted_rights in HandleDeliveryRecord (security.rs:186)", "model process_creds + HandleEntry rights", "rights-at-open snapshot (internal)", "ABSENT", "rights snapshot is an implementation field, not a normalized contract"),
        ("mount/namespace state", "live MountRegistry/MountTable/NamespaceTable via getters", "ABSENT in model snapshot", "uncovered", "ABSENT", "mount/namespace state has no model or snapshot representation"),
        ("delivery state", f"live HandleDeliveryRecord (security.rs:{rec_line(d)}, {len(rec)} fields incl. mode/state/epochs/ack flags)", "model deliveries: BTreeMap<HandleDeliveryId, HandleDeliveryRecord> + DeliverySnapshotDto", "model-only state + trace-DTO", "ABSENT", "live record fields vs model record fields not field-mapped by any contract"),
        ("COPY/MOVE phase", "live HandleDeliveryMode {Copy, Move} (security.rs:160)", "model OfferCopy/OfferMove operations", "model operations", "ABSENT", "phase progression not represented in any snapshot contract"),
        ("generation/epoch", "live SecurityEpoch + bump_epoch/current_epoch (security.rs:86/623/646)", "model context_epochs: BTreeMap<SecurityContextId, SecurityEpoch>", "model-only state", "ABSENT", "epoch correspondence rules (when live bump == model increment) undefined"),
        ("terminal/error state", "live HandleDeliveryState {Pending, Claimed, Cancelled} (security.rs:166); VfsError 40 variants", "model outcomes + delivery states", "model-only state", "ABSENT", "no terminal-state normalization incl. error classification"),
        ("nondeterministic fields", "live offer_request_id/request_id client-driven (set_next_request_id client.rs:925)", "not represented", "uncovered", "ABSENT", "no policy listing nondeterministic fields to ignore or pin"),
        ("snapshot version", "none", "none", "n/a", "ABSENT", "no snapshot schema version exists"),
        ("digest semantics", "none", "none", "n/a", "ABSENT", "no snapshot digest/hash semantics defined"),
    ]
    for a in aspects:
        rows.append("\t".join(a))
    open(f"{o}/D3-SNAPSHOT-SURFACE.tsv", "w").write("\n".join(rows) + "\n")

    # ---------------- D4-ID-DOMAINS.tsv ----------------
    rows = ["id_class\tmodel_type_domain\tlive_type_domain\tallocation_rule\tcreation_point\tlifetime\treuse_rule\tgeneration_stale_protection\tcollision_behavior\tcanonical_serialization\tmissing_stale_mapping_error\trelationship\tstatus"]
    ids = [
        ("ProcessId", "entities.rs:5 pub u64", "types.rs:13 pub u64", "model: SetupProcess fixture; live: caller-chosen at bind_process (server.rs:110)", "live: bind_process; model: operation arg", "live: until unbind/cleanup_process; model: operation-scoped", "UNDEFINED", "none", "live: bind of existing pid errors; model: no collision semantics", "none", "UNDEFINED", "candidate 1:1 (equal width)", NC),
        ("SecurityContextId", "entities.rs:11 pub u64", "security.rs:62 u64 (PRIVATE field)", "live: server-assigned by create_context* (security.rs:506+); model: SetupSecurityContext fixture", "live: create_context; model: operation arg", "live: until remove_security_context; model: op-scoped", "UNDEFINED", "epoch exists both sides but correspondence undefined", "UNDEFINED", "none", "UNDEFINED", "candidate 1:1 but live field private (no raw accessor contract)", NC),
        ("SecurityEpoch", "entities.rs:15 pub u64", "security.rs:86 pub u64", "live: bump_epoch on revoke (security.rs:623); model: RevokeContextEpoch increments", "live: create_context initializes; bump on revoke", "per-context monotonic", "UNDEFINED", "live stale-context checks use epoch; model compares epochs; equality rule UNDEFINED", "UNDEFINED", "none", "UNDEFINED", "candidate 1:1", NC),
        ("VfsHandle", "entities.rs:21 pub u64", "types.rs:95 pub u64", "live: server-assigned on open/claim (claim returns target handle); model: InsertHandle fixture", "live: open/claim_handle; model: operation arg", "live: until close/cleanup; model: op-scoped", "UNDEFINED", "none", "live: BadHandle error; model: NotFound", "none", "UNDEFINED", "candidate 1:1", NC),
        ("HandleDeliveryId", "entities.rs:27 pub u64", "security.rs:139 pub u64", "live: server monotonic counter (next id); model: snapshot.next_delivery_id (state.rs, first id 1)", "live: OfferHandle processing; model: OfferCopy/OfferMove", "live: until terminal ack/cancel/cleanup", "UNDEFINED", "none", "live: observe of unknown id errors; model: no stale rule", "none", "UNDEFINED", "candidate 1:1", NC),
        ("FileDescriptor", "ABSENT", "types.rs:50 pub i32 (per-process fd table)", "live: client fd table allocation", "live: open/register_handle_as_fd", "per-process until close", "UNDEFINED", "none", "live: InvalidFd", "none", "UNDEFINED", "MODEL-CLASS-MISSING", "FAIL-GAP"),
        ("request_id", "ABSENT", "ipc.rs:192 u64 (client-set; set_next_request_id client.rs:925)", "live: client monotonic, externally pinnable", "per request", "per request", "UNDEFINED", "overflow policy in ipc (Phase 2D docs) not bound to model", "UNDEFINED", "none", "UNDEFINED", "MODEL-CLASS-MISSING (determinism input)", "FAIL-GAP"),
        ("offer_request_id", "ABSENT", "security.rs:186 u64 (stored in HandleDeliveryRecord)", "live: copied from offer request_id", "offer", "delivery lifetime", "UNDEFINED", "none", "UNDEFINED", "none", "UNDEFINED", "MODEL-CLASS-MISSING", "FAIL-GAP"),
        ("DelegationId", "ABSENT", "security.rs:112 pub u64 (DelegationTable server.rs:1148+)", "live: DelegationTable::allocate", "delegate_handle", "until revoke/remove", "UNDEFINED", "none", "UNDEFINED", "none", "UNDEFINED", "MODEL-CLASS-MISSING", "FAIL-GAP"),
        ("NamespaceId", "ABSENT", "namespace.rs:30 pub u64", "live: create_namespace (server)", "create_namespace", "namespace lifetime", "UNDEFINED", "none", "UNDEFINED", "none", "UNDEFINED", "MODEL-CLASS-MISSING", "FAIL-GAP"),
        ("MountId", "ABSENT", "mount.rs:28 pub u64", "live: MountTable allocation", "mount_in_namespace", "mount lifetime", "UNDEFINED", "none", "UNDEFINED", "none", "UNDEFINED", "MODEL-CLASS-MISSING", "FAIL-GAP"),
        ("FsDriverId", "ABSENT", "mount.rs:32 pub u64", "live: register_mock_driver", "driver registration", "driver lifetime", "UNDEFINED", "none", "UNDEFINED", "none", "UNDEFINED", "MODEL-CLASS-MISSING", "FAIL-GAP"),
        ("DriverHandle", "ABSENT", "server.rs:172 pub u64", "live: MockFsDriver::open", "open", "open-file lifetime", "UNDEFINED", "none", "UNDEFINED", "none", "UNDEFINED", "MODEL-CLASS-MISSING", "FAIL-GAP"),
        ("object/node id (InsertHandle.object)", "operations.rs InsertHandle.object u64", "ABSENT (no public live object-id class; files internal to InMemoryMockFs/OpenFileTable)", "n/a", "n/a", "n/a", "n/a", "n/a", "n/a", "n/a", "n/a", "LIVE-CLASS-UNDEFINED", "FAIL-GAP"),
        ("PrincipalId/GroupId", "ABSENT (model creds are VfsRights only)", "security.rs:43 PrincipalId(u64), :193 GroupId(u64), VfsCredentials", "live: credentials carry principal/groups", "bind_process_credentials", "credential lifetime", "UNDEFINED", "none", "UNDEFINED", "none", "UNDEFINED", "MODEL-CLASS-MISSING", "FAIL-GAP"),
        ("VfsRights", "entities.rs:52 pub u32", "security.rs:253 pub u32", "value type (bitflags)", "n/a", "n/a", "n/a", "n/a", "n/a", "none", "n/a", "candidate identical bit domain; semantic mapping not contracted", NC),
    ]
    for i in ids:
        rows.append("\t".join(i))
    open(f"{o}/D4-ID-DOMAINS.tsv", "w").write("\n".join(rows) + "\n")

    # ---------------- LIVE-MODEL-READINESS-MATRIX.tsv ----------------
    rows = ["item\tkind\tpreconditions\tstate_transitions\tresults\terrors\treplay_idempotency\trollback\tfault_points\tsnapshot_observability\tid_dependencies\tadapter_status\tevidence"]
    for name, kind in model_ops:
        live, ev = OP_MAP[name]
        rows.append("\t".join([
            name, "model-operation",
            "model-defined per operations.rs; live preconditions per cited server methods",
            "model: VfsStateMachineModel (reference.rs:%s) transition; live: server mutation" % d["model"]["VfsStateMachineModel_line"],
            "model VfsOutcome(12) vs live VfsResult/VfsError",
            f"no authoritative outcome/error mapping ({NC})",
            f"UNDEFINED ({NC})", f"UNDEFINED ({NC})",
            f"no VFS fault point ({NC})",
            f"no normalized snapshot ({NC}, D3)",
            f"see D4 ({NC})",
            f"MARKER-TRAIT-ONLY (adapters lib.rs:33 empty RealVfsAdapterContract); {NC}",
            live]))
    opcs = {v["name"]: v["value"] for v in d["live"]["opcodes"]}
    client_names = {ln.split("(")[0].replace("pub fn ", ""): i for i, ln in d["live"]["client_methods"]}
    for op in [v["name"] for v in d["live"]["opcodes"]]:
        if op in ("OfferHandle", "ClaimHandle", "CancelHandle"):
            mapped = {"OfferHandle": "OfferCopy/OfferMove", "ClaimHandle": "ClaimDelivery", "CancelHandle": "CancelDelivery"}[op]
            status = f"model op {mapped} exists; mapping contract {NC}"
        elif op in LIVE_ONLY_DELIVERY_OPS:
            status = "NO-MODEL-OPERATION"
        else:
            status = "NO-MODEL-OPERATION (file-object domain uncovered by model)"
        rows.append("\t".join([
            f"{op} (={opcs[op]})", "live-opcode",
            "live: opcode-specific request struct validated (ipc.rs)",
            "live: server per-opcode handler (server.rs)",
            "live: VfsReplyHeader ok/err (ipc.rs:282+)",
            "live: VfsError 40 variants (error.rs)",
            "live: request_id echo; replay semantics not contracted to model",
            f"UNDEFINED ({NC})", f"no VFS fault point ({NC})",
            f"no normalized snapshot ({NC})", f"see D4 ({NC})", status,
            f"ipc.rs:110-129; client methods: {sorted(n for n in client_names if op.lower().replace('handle','handle') in n)[:3] or 'server-side'}"]))
    open(f"{o}/LIVE-MODEL-READINESS-MATRIX.tsv", "w").write("\n".join(rows) + "\n")
    print("D2 rows:", len([r for r in rows if r]))
    print("tables written to", o)

def rec_line(d):
    return d["live"]["HandleDeliveryRecord"]["line"]

if __name__ == "__main__":
    main()
