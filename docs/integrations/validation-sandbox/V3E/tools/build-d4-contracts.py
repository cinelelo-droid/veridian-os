#!/usr/bin/env python3
"""V3E Gate D4 contract builder.

Writes the four normative D4 contract tables, schemas/D4-SCHEMAS.json
(canonical serialization), the D4-DECISION.tsv INCOMPLETE seed, and
README-V3E.md.  Loads the V3E ID-surface inventory (L0/L1 survey output),
the V3C D4-REQUIRED-ID-INTERFACE.tsv (verbatim interface alignment), and
the V3C SOURCE-SURFACE sanctioned authority set; every cross-reference is
SELF-CHECKED before any file is written.

No decision of completion is embedded anywhere: D4-DECISION.tsv carries
INCOMPLETE until the verifier-gated closeout flips it.
"""
from __future__ import annotations

import csv
import io
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]                     # V3E
VS = ROOT.parent
V3C = VS / "V3C"
SURVEY = json.loads((ROOT / "surfaces/V3E-ID-SURFACE-INVENTORY.json").read_text(encoding="utf-8"))

BLOB8 = {r["file_path"].rsplit("/", 1)[1]: r["git_blob"][:8] for r in SURVEY["files"]}
VARIANTS = SURVEY["error_variants"]                            # {name: discriminant}
SURVEY_ID_TYPES = set(SURVEY["all_id_types"])
SURVEY_COUNTER_OWNERS = {t.split(":")[0] for t in SURVEY["all_counters"]}


def sur(blob8: str) -> str:
    if blob8 not in BLOB8.values():
        raise SystemExit(f"unknown survey blob8 {blob8}; have {sorted(BLOB8.values())}")
    return f"V3E-SURVEY-{blob8}"


SUR_TYPES = sur(BLOB8["types.rs"])            # b230fc12
SUR_SECURITY = sur(BLOB8["security.rs"])      # 21345d99
SUR_SERVER = sur(BLOB8["server.rs"])          # c89d35a6
SUR_MOUNT = sur(BLOB8["mount.rs"])            # 2aea224e
SUR_NS = sur(BLOB8["namespace.rs"])           # e9966047
SUR_CLIENT = sur(BLOB8["client.rs"])          # adf40f86
SUR_IPC = sur(BLOB8["ipc.rs"])                # f955166e
SUR_FD = sur(BLOB8["fd_table.rs"])            # bf7ecff1
L2J = "L2-D4-CONTRACT-JUDGMENT"

# V3C verbatim alignment: interface_id -> lookup_direction (byte-exact)
V3C_ROWS = {r["interface_id"]: r
            for r in csv.DictReader(open(V3C / "D4-REQUIRED-ID-INTERFACE.tsv"), delimiter="\t")}
V3C_LOOKUP = {k: v["lookup_direction"] for k, v in V3C_ROWS.items()}

# ---------------------------------------------------------------- catalogue
CAT_HEADER = ["mapping_id", "id_class", "primary_key", "mapping_direction", "model_counterpart",
              "live_type", "live_owner", "generation_class", "lifecycle_class", "stale_map_coverage",
              "d4_interface", "v3c_basis", "source_authority", "authority_level", "notes"]
CATALOGUE = [
    ["D4-IDM-001", "ProcessId", "model process id (per scenario registration)", "bidirectional",
     "process_id (model entities)", "ProcessId(pub u64)", "VfsServer;ProcessNamespaceMap",
     "value-identity", "durable-until-cleanup", "D4-SHM-001", "D4-IF-001", "D4-IF-001",
     SUR_TYPES, "L1",
     "no generation counter (value-identity class); rebind updates the binding atomically; the map stays injective; retired mappings are never resurrected"],
    ["D4-IDM-002", "SecurityContextId", "model context label (one per model context)", "bidirectional",
     "security_context (model context label)", "SecurityContextId(u64)", "SecurityContextTable",
     "allocated-counter", "durable-until-remove", "D4-SHM-002;D4-SHM-003", "D4-IF-002", "D4-IF-002",
     SUR_SECURITY, "L1",
     "live allocates via create_context with next_id advance FIRST and entry insertion SECOND; the adapter records the returned id under the model label; the map stays injective"],
    ["D4-IDM-003", "SecurityEpoch", "security context id (epoch tracked per context)", "model-to-live",
     "context_epoch_sequence (model epoch sequence)", "SecurityEpoch(pub u64)", "SecurityContextTable;SecurityContextEntry",
     "epoch-counter", "monotonic-per-owner", "D4-SHM-004;D4-SHM-005", "D4-IF-003", "D4-IF-003",
     SUR_SECURITY, "L1",
     "generation IS the epoch value; live current epoch MUST equal the model context_epochs value after each RevokeContextEpoch; epochs never collide (strictly increasing per context)"],
    ["D4-IDM-004", "VfsHandle", "live handle value (handle-map keyed)", "bidirectional",
     "handle (model handle entity)", "VfsHandle(pub u64)", "OpenFileTable;VfsServer",
     "allocated-counter", "durable-until-cleanup", "D4-SHM-006;D4-SHM-007", "D4-IF-004", "D4-IF-004",
     SUR_TYPES, "L1",
     "fixture injection at InsertHandle; live allocation at ClaimDelivery; fixture/live partition fixed by D4-AGR-013; move-completion releases the source handle reservation"],
    ["D4-IDM-005", "HandleDeliveryId", "live delivery id (delivery-map keyed)", "bidirectional",
     "delivery_id (model next_delivery_id mirror)", "HandleDeliveryId(pub u64)", "HandleDeliveryTable;VfsServer",
     "allocated-counter", "durable-until-terminal-ack", "D4-SHM-008;D4-SHM-009", "D4-IF-005", "D4-IF-005",
     SUR_SERVER, "L1",
     "live->model recording at DeliveryCreated and model->live lookup at Claim/Cancel/Observed/Ack; model and live counters advance in lockstep, one increment per successful offer; the map is total over live deliveries"],
    ["D4-IDM-006", "FileDescriptor", "adapter fd allocation key (lowest-free slot order)", "adapter-owned-unmapped",
     "none", "FileDescriptor(pub i32)", "FileDescriptorTable;VfsClient",
     "lowest-free-slot-allocation", "durable-until-cleanup", "D4-SHM-010", "D4-IF-006", "D4-IF-006",
     SUR_TYPES, "L1",
     "the model has no fd class; fd values are IGNORED-FIELDS in comparison (only the mapped handle is compared); positional slot indices are FORBIDDEN identity data per V3C IGNORED-FIELDS; lowest-free deterministic order fixed by D4-AGR-010"],
    ["D4-IDM-007", "request_id", "client monotonic sequence position", "adapter-owned-unmapped",
     "none (normalized sequence via D3-IF-010)", "VfsMessageHeader.request_id raw u64", "VfsClient;VfsMessageHeader",
     "strictly-monotonic-allocator", "per-client-scenario", "D4-SHM-011;D4-SHM-012", "D4-IF-007", "D4-IF-007",
     SUR_CLIENT, "L1",
     "strictly monotonic; overflow returns InternalError at u64::MAX; ids are never reused; same-request transport replay preserves the exact id; the cfg-test setter is source evidence only, never the interface; D4-DEPENDENT per V3C IGNORED-FIELDS"],
    ["D4-IDM-008", "NamespaceId", "fixture namespace constant (scenario-global)", "model-to-live",
     "none (model has no namespace concept)", "NamespaceId(pub u64)", "NamespaceTable;NamespaceView",
     "fixture-constant", "never-retired", "D4-SHM-013;D4-SHM-014", "D4-IF-008", "D4-IF-008",
     SUR_NS, "L1",
     "exactly one deterministic fixture namespace is created before the first SetupProcess; a missing fixture namespace at SetupProcess is a fixture defect"],
    ["D4-IDM-009", "PrincipalId", "fixture principal constant (scenario-global)", "live-internal-excluded",
     "none (model credentials are VfsRights only)", "PrincipalId(u64)", "VfsCredentials",
     "fixture-constant", "never-retired", "D4-SHM-015", "D4-IF-009", "D4-IF-009",
     SUR_SECURITY, "L1",
     "one-way fixture supply used to construct VfsCredentials; canonical u64 constant inside credentials; credentials rights compared via the VfsRights rule (ACTOR-RIGHTS-CONTRACT)"],
    ["D4-IDM-010", "GroupId", "fixture group constant set (scenario-global)", "live-internal-excluded",
     "none (model credentials are VfsRights only)", "GroupId(u64)", "VfsCredentials",
     "fixture-constant", "never-retired", "D4-SHM-016", "D4-IF-009", "D4-IF-009",
     SUR_SECURITY, "L1",
     "one-way fixture supply; supplementary group set bounded by VFS_MAX_SUPPLEMENTARY_GROUPS=8; constant values, no collision"],
    ["D4-IDM-011", "ModelObjectId", "pid and model_object composite key (InsertHandle registration)", "bidirectional",
     "model_object (InsertHandle object field)", "fixture node identity (mock driver object store)", "IdsRegistry (adapter object mapping)",
     "explicit-registration", "scenario-scoped-registration", "D4-SHM-017;D4-SHM-018", "D4-IF-010", "D4-IF-010",
     L2J, "L2",
     "ids.resolve_object(model_object) before any write; registration creates the live fixture/node identity; the mapping is injective within a scenario; retired mappings are not reused; D4-DEPENDENT per V3C IGNORED-FIELDS"],
    ["D4-IDM-012", "DelegationId", "live delegation id (delegation-table keyed)", "live-to-model",
     "delegation_record (snapshot-observed accounting)", "DelegationId(pub u64)", "DelegationTable;VfsServer",
     "allocated-counter", "durable-until-cancel-or-cleanup", "D4-SHM-019;D4-SHM-020", "none", "none",
     SUR_SERVER, "L1",
     "monotonic and never wraps; internal slots can be reused but a stale DelegationId never resolves to a different record (live source rule); capacity VFS_MAX_DELEGATIONS=128; retirement at cancel, cleanup revoke, or cleanup remove"],
    ["D4-IDM-013", "MountId", "live mount id (mount-table keyed)", "live-internal-excluded",
     "none", "MountId(pub u64)", "MountTable;MountRegistry",
     "allocated-counter", "fixture-lifetime", "D4-SHM-021", "none", "none",
     SUR_MOUNT, "L1",
     "MountRegistry.next_id wrapping_add semantics recorded by D4-AGR-007; entries persist for the fixture lifetime; MountNotFound signals a fixture defect"],
    ["D4-IDM-014", "FsDriverId", "fixture driver registration key", "live-internal-excluded",
     "none", "FsDriverId(pub u64)", "MountRegistry;DriverRegistry",
     "fixture-constant", "fixture-lifetime", "D4-SHM-022", "none", "none",
     SUR_MOUNT, "L1",
     "driver registrations persist for the fixture lifetime; DriverNotFound signals a fixture defect; not mapped into model space"],
    ["D4-IDM-015", "DriverHandle", "driver scoped handle value (driver-pool keyed)", "live-internal-excluded",
     "none", "DriverHandle(pub u64)", "MockFsDriver;FsPool",
     "driver-scoped-counter", "driver-fixture-lifetime", "none", "none", "none",
     SUR_SERVER, "L1",
     "driver-scoped identity inside the fixture driver side; never enters model comparison; the D4 mapping contract does not translate driver handles"],
    ["D4-IDM-016", "PathId", "dto path identifier position (framing DTO field)", "live-internal-excluded",
     "none (path carried as NormalizedPath value)", "PathId(pub u64)", "VfsMessageHeader",
     "dto-field", "transport-per-message", "none", "none", "none",
     SUR_IPC, "L1",
     "DTO-level path identifier; not a registry-managed identity; path semantics are carried by the NormalizedPath value domain (V3D SSC-027)"],
]

# ------------------------------------------------------------------ AGR
AGR_HEADER = ["rule_id", "rule_name", "id_class_refs", "counter_owner", "counter_semantics",
              "increment_discipline", "overflow_behavior", "reuse_policy", "wraparound_rule",
              "isolation_rule", "deterministic_substitute", "source_authority", "authority_level", "notes"]
AGR = [
    ["D4-AGR-001", "security-context-id-allocation", "SecurityContextId", "SecurityContextTable.next_id",
     "checked-add-monotonic",
     "checked_add(0) yields the allocated id and checked_add(1) advances the cursor; the cursor advance commits FIRST and the entry insertion SECOND (paired write order is contractual)",
     "InternalError at u64::MAX cursor advance; the u64::MAX id value itself is allocatable exactly once before the cursor guard fires",
     "no reuse: retired context ids are never re-allocated because the cursor is strictly monotonic",
     "checked arithmetic makes wraparound impossible; overflow is an error, never a wrap",
     "fresh table per server instance construction; scenario teardown discards every registration",
     "allocated_id_sequence (monotonic from one per server instance)",
     SUR_SECURITY, "L1",
     "positional entry slot index is FORBIDDEN identity data per V3C IGNORED-FIELDS; capacity VFS_MAX_SECURITY_CONTEXTS=64"],
    ["D4-AGR-002", "security-epoch-advance", "SecurityEpoch", "SecurityContextEntry.epoch",
     "epoch-monotonic-checked-add",
     "bump_epoch advances by checked_add(1) only under RevokeContextEpoch; an unknown context returns NotFound before any advance",
     "InternalError at u64::MAX epoch advance",
     "epochs are never reused; the sequence is strictly increasing per context",
     "checked arithmetic; overflow is an error, never a wrap",
     "per-context epoch value; initialized at context creation",
     "context_epoch_value (mirrored in the context_epochs snapshot per D3-IF-009)",
     SUR_SECURITY, "L1",
     "generation IS the epoch value; the model equality rule is enforced after each RevokeContextEpoch"],
    ["D4-AGR-003", "delegation-id-allocation", "DelegationId", "DelegationTable.next_id",
     "checked-add-monotonic",
     "prepare/commit allocation: a zero-valued cursor is rejected, a free slot is reserved, checked_add(1) computes next_id_after, and the commit assigns the cursor only after the record is written",
     "InternalError at cursor overflow; TooManyOpenFilesGlobal when no slot is free",
     "internal slots can be reused after removal, but a stale DelegationId never resolves to a different record (live source rule recorded verbatim in intent)",
     "the cursor is monotonic and never wraps; checked arithmetic forbids wrap",
     "fresh table per server instance construction",
     "delegation_id_sequence (monotonic from one per server instance)",
     SUR_SERVER, "L1",
     "capacity VFS_MAX_DELEGATIONS=128; prepare/commit keeps allocation all-or-nothing under the cleanup barrier"],
    ["D4-AGR-004", "delivery-id-allocation", "HandleDeliveryId", "HandleDeliveryTable.next_id",
     "checked-add-monotonic",
     "prepare/commit allocation with checked_add(1) for next_id_after; one increment per successful offer; the model next_delivery_id mirrors the live allocation",
     "InternalError at cursor overflow; table-full is a live capacity error",
     "no id reuse: terminal acknowledgement deletes the record but the id is never re-allocated",
     "the cursor is monotonic and never wraps; checked arithmetic forbids wrap",
     "fresh table per server instance construction; cleanup deletes terminal receipts per pid",
     "delivery_id_sequence (model and live in lockstep)",
     SUR_SERVER, "L1",
     "capacity VFS_MAX_HANDLE_DELIVERIES=128; lockstep advance is the basis of the D4-IF-005 totality obligation"],
    ["D4-AGR-005", "vfs-handle-allocation", "VfsHandle", "OpenFileTable.next_handle",
     "checked-add-monotonic",
     "prepare/commit allocation: PreparedOftAllocation reserves slot, handle value, and next_handle_before mutation; checked_add(1) computes the post value",
     "InternalError at cursor overflow; TooManyOpenFilesGlobal at capacity",
     "a closed handle frees its slot but its value is never re-emitted by the monotonic cursor",
     "the cursor is monotonic and never wraps; checked arithmetic forbids wrap",
     "per-server open file table; CleanupProcess closes all of the pid entries",
     "handle_value_sequence (monotonic from one per server instance)",
     SUR_SERVER, "L1",
     "capacity VFS_MAX_OPEN_FILES=256; the fixture/live partition is fixed separately by D4-AGR-013"],
    ["D4-AGR-006", "driver-handle-allocation", "DriverHandle", "MockFsDriver.next_handle",
     "checked-add-monotonic",
     "driver-pool allocation advances next_handle with checked arithmetic inside the fixture driver side",
     "checked arithmetic; overflow is an error",
     "driver-scoped values; no model-visible reuse because driver handles are excluded from comparison",
     "the cursor is monotonic and never wraps",
     "fixture driver instance scope",
     "driver_handle_sequence (driver-scoped, comparison-excluded)",
     SUR_SERVER, "L1",
     "driver handles never enter the model/live mapping surface; recorded here for counter completeness only"],
    ["D4-AGR-007", "mount-id-allocation", "MountId", "MountRegistry.next_id",
     "wrapping-add-monotonic",
     "allocate assigns MountId(next_id) then advances with wrapping_add(1); recorded as a live source fact",
     "wrapping_add at u64::MAX is the live semantics; contractually unreachable because scenario-lifetime allocation is bounded by VFS_MAX_MOUNTS=32 slots",
     "mount entries persist for the fixture lifetime; no live unmount exists in the frozen surface, so no reuse path exists",
     "authoritative interpretation: ids are opaque registry keys; the wrapping semantic is NEVER used as positional identity or numeric-cast substitute (VAL-INV-036); no scenario can approach the wrap boundary",
     "fixture-lifetime registry per server instance",
     "mount_id_sequence (fixture-bounded, opaque keys)",
     SUR_MOUNT, "L1",
     "the divergent live semantics are documented honestly rather than normalized away; the contract forbids deriving identity from the counter arithmetic"],
    ["D4-AGR-008", "namespace-id-allocation", "NamespaceId", "NamespaceTable.next_namespace_id",
     "saturating-monotonic",
     "create_namespace assigns NamespaceId(next_namespace_id) then advances with checked_add(1).unwrap_or(current)",
     "saturating live semantics: at u64::MAX the cursor sticks instead of erroring; contractually unreachable because exactly one fixture namespace is created per scenario",
     "namespace entries persist for the fixture lifetime; cleanup unbinds process bindings, not namespace entries",
     "saturating monotonic; the stick-at-max semantic is recorded as a live fact and is never an identity source",
     "scenario-global single fixture namespace",
     "namespace_id_constant (single fixture value per scenario)",
     SUR_NS, "L1",
     "single namespace per scenario makes collision impossible by construction"],
    ["D4-AGR-009", "request-id-allocation", "request_id", "VfsClient.next_request_id",
     "strict-monotonic-no-reuse",
     "next_rid returns the current value then advances by one; the u64::MAX guard errors before any advance; initial seed enters through the D4 allocator configuration",
     "InternalError at u64::MAX; no id is produced past the guard",
     "ids are never reused; same-request transport replay preserves the exact id; retirement occurs only after scenario reconciliation",
     "strict monotonic advance; wrap is impossible because the guard precedes the advance",
     "per client instance and per scenario; the cfg-test setter is source evidence only, never the interface",
     "request_id_sequence (strictly monotonic, adapter-seeded)",
     SUR_CLIENT, "L1",
     "offer dedup uses (source_pid, offer_request_id); mismatched payload is InternalError and mismatched echoed id is FATAL-INFRASTRUCTURE; D4-DEPENDENT per V3C IGNORED-FIELDS"],
    ["D4-AGR-010", "fd-slot-allocation", "FileDescriptor", "FileDescriptorTable.slots",
     "lowest-free-deterministic",
     "allocate performs a linear scan returning the lowest free slot; reservation via the reserved slot state commits to occupied only after the write succeeds; release returns the slot to free",
     "table exhaustion returns TooManyOpenFiles at MAX_FD_COUNT=64",
     "slot reuse is governed by the lowest-free rule; fd values are IGNORED-FIELDS in comparison (only the mapped handle is compared), so reuse is comparison-invisible",
     "not a counter; slots are a finite state machine and positional slot indices are FORBIDDEN identity data per V3C IGNORED-FIELDS",
     "per process fd table; CleanupProcess retires all fds of the pid",
     "lowest_free_slot_order (deterministic scan from slot zero)",
     SUR_FD, "L1",
     "fd identity for the mapping contract is the mapped handle, never the slot; the retired-fd occurrence rule is D4-SHM-010"],
    ["D4-AGR-011", "fixture-identity-constants", "NamespaceId;PrincipalId;GroupId;FsDriverId", "none (constants)",
     "constant-fixture",
     "no increments; deterministic constants fixed at adapter initialization before the first SetupProcess/SetupSecurityContext",
     "not applicable (constants)",
     "not applicable (constants)",
     "not applicable (constants)",
     "constants re-established identically at every adapter initialization; identical across scenarios by construction",
     "fixture_identity_constants (recorded in the adapter initialization record)",
     L2J, "L2",
     "named requirement from V3C D4-IF-008 and D4-IF-009; a missing fixture at initialization is FATAL-INFRASTRUCTURE"],
    ["D4-AGR-012", "reboot-recycle-isolation", "*", "VfsServer::new() instance boundary",
     "instance-boundary-reseed",
     "every live counter (next_id, next_handle, next_namespace_id, next_request_id, epoch) re-seeds at owner construction; no counter persists across server instances",
     "not applicable (construction-time reseed)",
     "ids from a previous scenario instance are unresolvable: the registry does not survive teardown; stale references translate per D4-STALE-HANDLE-MAP",
     "reseed makes cross-instance wraparound comparisons meaningless; ids are instance-scoped values, never persistent coordinates",
     "the scenario boundary IS the isolation domain; model and live counters re-establish lockstep at scenario start",
     "scenario_instance_epoch (adapter-recorded, not a live counter)",
     L2J, "L2",
     "addresses reboot and process-recycle determinism: the frozen live surface carries no persistent state (every V3D durable component is instance-scoped)"],
    ["D4-AGR-013", "fixture-live-handle-partition", "VfsHandle", "adapter handle-map reservation vs OpenFileTable.next_handle",
     "partition-reservation",
     "fixture handles injected at InsertHandle are recorded under an explicit adapter reservation before any live allocation; live allocation proceeds from OpenFileTable.next_handle",
     "not applicable (partition rule)",
     "fixture reservations retire with the process at CleanupProcess; retired fixture values are not re-reserved within the scenario",
     "not applicable (partition rule)",
     "per process handle table; any live allocation emitting a reserved fixture value is CONTRACT-VIOLATION (named requirement D4-IF-004)",
     "fixture_handle_reservation_set (adapter-maintained, disjoint from the live sequence)",
     L2J, "L2",
     "fixes the V3C named requirement: fixture handles MUST NOT collide with live-allocated handles"],
]

# ------------------------------------------------------------------ SHM
SHM_HEADER = ["mapping_id", "id_class_ref", "staleness_condition", "operation_scope", "result_kind",
              "vfs_error_code", "error_discriminant", "model_outcome", "classification_rationale",
              "v3c_basis", "authority_level"]
NONE = "none"
SHM = [
    ["D4-SHM-001", "ProcessId", "retired model pid referenced by an operation", "any operation scope",
     "vfs-error", "NotFound", "-1", "NotFound",
     "retired mappings are never resurrected; the operation is translated through the mapped error per V3C OUTCOME-ERROR-MAPPING", "D4-IF-001", "L2"],
    ["D4-SHM-002", "SecurityContextId", "removed context referenced by a model position", "context reference scope",
     "vfs-error", "NotFound", "-1", "NotFound",
     "a reference to a removed context maps to NotFound per the V3C interface row", "D4-IF-002", "L2"],
    ["D4-SHM-003", "SecurityContextId", "live hit for an unmapped context id", "any scope presenting a live id",
     "contract-violation", NONE, NONE, "contract-violation",
     "a live context the registry does not know is a stale adapter map (adapter defect), not a translatable stale condition", "D4-IF-002", "L2"],
    ["D4-SHM-004", "SecurityEpoch", "holder presents an epoch below the current context epoch", "ClaimDelivery scope",
     "vfs-error", "Revoked", "-43", "Revoked",
     "the live claim path returns VfsError::Revoked for stale epoch holders; maps to model Revoked per V3C OUTCOME-ERROR-MAPPING", "D4-IF-003", "L2"],
    ["D4-SHM-005", "SecurityEpoch", "holder presents an epoch below the current context epoch", "non-claim credential evaluation scope",
     "vfs-error", "PermissionDenied", "-2", "PermissionDenied",
     "rights re-evaluation under live credentials denies the stale holder; live access checks return VfsError::PermissionDenied; maps to model PermissionDenied; this row discharges the D4-IF-003 catalogue mandate for non-claim scopes", "D4-IF-003", "L2"],
    ["D4-SHM-006", "VfsHandle", "retired or never-mapped handle", "offer scope",
     "vfs-error", "BadHandle", "-17", "BadHandle",
     "the live BadHandle variant denotes a handle that does not refer to an open object; maps to model BadHandle", "D4-IF-004", "L2"],
    ["D4-SHM-007", "VfsHandle", "unmapped handle surfacing at fd resolution", "unknown-fd scope",
     "contract-violation", NONE, NONE, "contract-violation",
     "an InvalidFd occurrence at adapter-defect scopes signals adapter sequencing defect, not a legitimate stale translation", "D4-IF-004", "L2"],
    ["D4-SHM-008", "HandleDeliveryId", "unknown or retired delivery id", "ClaimDelivery/CancelDelivery scope",
     "vfs-error", "NotFound", "-1", "NotFound",
     "live cancellation paths also return NotFound for source_pid mismatch and non-Pending state; the map is total over live deliveries", "D4-IF-005", "L2"],
    ["D4-SHM-009", "HandleDeliveryId", "unmapped live delivery id in a model position", "model-side reference",
     "contract-violation", NONE, NONE, "contract-violation",
     "an unmapped live id in a model position is a stale adapter map (adapter defect)", "D4-IF-005", "L2"],
    ["D4-SHM-010", "FileDescriptor", "retired fd presented for use", "any fd scope",
     "contract-violation", NONE, NONE, "contract-violation",
     "use of a retired fd is impossible under lowest-free allocation with process-scoped retirement; an InvalidFd occurrence is an adapter sequencing defect (the directive-named BadFileDescriptor token aligns to the live InvalidFd variant per the schema alignment table)", "D4-IF-006", "L2"],
    ["D4-SHM-011", "request_id", "allocator counter at u64::MAX", "request allocation",
     "vfs-error", "InternalError", "-99", "InternalError",
     "the strict monotonic guard returns InternalError before any advance; maps to model InternalError per V3C OUTCOME-ERROR-MAPPING", "D4-IF-007", "L2"],
    ["D4-SHM-012", "request_id", "echoed reply id differs from the sent id", "reply correlation",
     "fatal-infrastructure", NONE, NONE, "fatal-infrastructure",
     "a mismatched echoed id is FATAL-INFRASTRUCTURE; a mismatched payload on a matching id is InternalError", "D4-IF-007", "L2"],
    ["D4-SHM-013", "NamespaceId", "fixture namespace missing at SetupProcess", "process setup scope",
     "contract-violation", NONE, NONE, "contract-violation",
     "NamespaceNotFound at SetupProcess signals a fixture defect (adapter initialization failure), not a model-visible stale condition", "D4-IF-008", "L2"],
    ["D4-SHM-014", "NamespaceId", "fixture namespace cannot be created at initialization", "adapter initialization",
     "fatal-infrastructure", NONE, NONE, "fatal-infrastructure",
     "the adapter aborts initialization if the fixture cannot be created", "D4-IF-008", "L2"],
    ["D4-SHM-015", "PrincipalId", "fixture principal missing at initialization", "adapter initialization",
     "fatal-infrastructure", NONE, NONE, "fatal-infrastructure",
     "missing fixture identity at initialization is FATAL-INFRASTRUCTURE", "D4-IF-009", "L2"],
    ["D4-SHM-016", "GroupId", "fixture group set missing at initialization", "adapter initialization",
     "fatal-infrastructure", NONE, NONE, "fatal-infrastructure",
     "missing fixture group set at initialization is FATAL-INFRASTRUCTURE; supplementary groups bounded by VFS_MAX_SUPPLEMENTARY_GROUPS=8", "D4-IF-009", "L2"],
    ["D4-SHM-017", "ModelObjectId", "unknown object presented", "pre-mutation scope",
     "vfs-error", "NotFound", "-1", "NotFound",
     "ids.resolve_object fails closed before any mutation; unknown object maps to NotFound", "D4-IF-010", "L2"],
    ["D4-SHM-018", "ModelObjectId", "duplicate (pid, model_object) registration", "registration scope",
     "vfs-error", "AlreadyExists", "-3", "AlreadyExists",
     "the duplicate key is (pid, model_object); collisions return AlreadyExists and retired mappings are not reused", "D4-IF-010", "L2"],
    ["D4-SHM-019", "DelegationId", "unknown or cancelled delegation id", "cancel scope",
     "vfs-error", "NotFound", "-1", "NotFound",
     "live cancellation paths return NotFound for unknown delegation ids; cancel-by-source-pid enumeration never aliases a stale id to a live record", NONE, "L2"],
    ["D4-SHM-020", "DelegationId", "delegation record absent at exact-removal bookkeeping", "exact-removal internal scope",
     "vfs-error", "InternalError", "-99", "InternalError",
     "the live exact-removal preparation returns InternalError when the record is absent: an adapter bookkeeping inconsistency; maps to model InternalError per V3C OUTCOME-ERROR-MAPPING", NONE, "L2"],
    ["D4-SHM-021", "MountId", "fixture mount missing at resolution", "mount resolution scope",
     "vfs-error", "MountNotFound", "-31", "none",
     "no model outcome exists under the frozen mapping; classified as a fixture defect", NONE, "L2"],
    ["D4-SHM-022", "FsDriverId", "fixture driver missing at registration lookup", "driver lookup scope",
     "vfs-error", "DriverNotFound", "-37", "none",
     "no model outcome exists under the frozen mapping; classified as a fixture defect", NONE, "L2"],
]

# ------------------------------------------------------------------ IF
IF_HEADER = ["interface_id", "interface_kind", "interface_name", "owner", "signature_contract",
             "registration_obligation", "retirement_obligation", "generation_obligation",
             "stale_translation_obligation", "error_obligation", "lookup_direction_v3c",
             "v3c_basis", "authority_level"]
IFS = [
    ["D4-IF-001", "trait-method", "pid-map registration and lookup", "RealVfsAdapter",
     "trait-method(pid_map register(model_pid, live_pid) -> Result<Registration, ContractViolation>; resolve(model_pid) -> Result<LivePid, MapMissing>)",
     "SetupProcess registers exactly one live process per model process",
     "CleanupProcess retires the mapping; retired mappings are never resurrected",
     "no generation counter (value-identity class); staleness is defined purely by registration state",
     "D4-SHM-001",
     "D4-MAP-MISSING -> CONTRACT-VIOLATION (operation aborted pre-send)",
     V3C_LOOKUP["D4-IF-001"], "D4-IF-001", "L2"],
    ["D4-IF-002", "trait-method", "security-context mapping with allocation recording", "RealVfsAdapter",
     "trait-method(security_map record_allocated(model_label, live_context_id) -> Result<Recording, ContractViolation>; resolve_label(model_label) -> Result<LiveContextId, MapMissing>)",
     "SetupSecurityContext records the live-allocated id under the model label after create_context",
     "RemoveSecurityContext retires the mapping when the context is removed",
     "no generation on the id itself; generation lives in SecurityEpoch (D4-IF-003)",
     "D4-SHM-002;D4-SHM-003",
     "unmapped reference -> CONTRACT-VIOLATION; live NotFound for a mapped id -> CONTRACT-VIOLATION",
     V3C_LOOKUP["D4-IF-002"], "D4-IF-002", "L2"],
    ["D4-IF-003", "trait-method", "security-epoch expectation tracker", "RealVfsAdapter",
     "trait-method(epoch_tracker expected_epoch(model_context) -> EpochValue; check_holder(model_context, presented_epoch) -> StaleVerdict)",
     "epoch expectation initialized at context creation",
     "never retired; monotonic per context",
     "generation IS the epoch value; live current epoch MUST equal the model context_epochs value after each RevokeContextEpoch",
     "D4-SHM-004;D4-SHM-005",
     "stale observation returns mapped Revoked at claim scope and PermissionDenied at credential-evaluation scopes (catalogue complete per this contract)",
     V3C_LOOKUP["D4-IF-003"], "D4-IF-003", "L2"],
    ["D4-IF-004", "trait-method", "handle-map resolution with fixture partition", "RealVfsAdapter",
     "trait-method(handle_map resolve(handle_key) -> Result<LiveHandle, BadHandleMapping>; reserve_fixture(pid, handle_value) -> Result<Reservation, ContractViolation>)",
     "fixture injection at InsertHandle; live allocation recorded at ClaimDelivery",
     "CleanupProcess retires all of the pid handles; move-completion releases the source reservation",
     "no generation; identity is the value; fixture/live partition fixed by D4-AGR-013",
     "D4-SHM-006;D4-SHM-007",
     "unmapped handle -> BadHandle mapping (offer scopes) or CONTRACT-VIOLATION (adapter defect scopes)",
     V3C_LOOKUP["D4-IF-004"], "D4-IF-004", "L2"],
    ["D4-IF-005", "trait-method", "delivery-id lockstep recorder", "RealVfsAdapter",
     "trait-method(delivery_map record_delivery(live_delivery_id) -> MappedDeliveryId; resolve(mapped_id) -> Result<LiveDeliveryId, NotFoundMapping>)",
     "live->model recording at DeliveryCreated; one increment per successful offer",
     "retirement at terminal acknowledgement, CancelDelivery, or CleanupProcess",
     "model and live counters advance in lockstep",
     "D4-SHM-008;D4-SHM-009",
     "an unmapped live id in a model position -> CONTRACT-VIOLATION; a model id with no live record -> NotFound mapping",
     V3C_LOOKUP["D4-IF-005"], "D4-IF-005", "L2"],
    ["D4-IF-006", "trait-method", "deterministic fd allocation", "RealVfsAdapter",
     "trait-method(fd_allocator allocate_lowest_free(pid) -> FileDescriptor; retire_all(pid) -> RetirementCount)",
     "InsertHandle allocates the next free fd slot in deterministic lowest-free order",
     "CleanupProcess retires all fds of the pid",
     "no generation; lowest-free deterministic order fixed by D4-AGR-010",
     "D4-SHM-010",
     "InvalidFd occurrence -> CONTRACT-VIOLATION; the model never sees fds",
     V3C_LOOKUP["D4-IF-006"], "D4-IF-006", "L2"],
    ["D4-IF-007", "trait-method", "request-id allocator configuration", "RealVfsAdapter",
     "trait-method(request_allocator next_rid() -> Result<RequestId, OverflowInternalError>; configure_seed(deterministic_seed) -> SeedRecord)",
     "initial seed enters through the D4 allocator configuration; each model operation obtains a strictly monotonic id",
     "retirement after scenario reconciliation; ids are never reused",
     "strictly monotonic; overflow returns InternalError at u64::MAX; no reuse",
     "D4-SHM-011;D4-SHM-012",
     "mismatched payload InternalError; mismatched echoed id FATAL-INFRASTRUCTURE; the cfg-test setter is never the interface",
     V3C_LOOKUP["D4-IF-007"], "D4-IF-007", "L2"],
    ["D4-IF-008", "visibility", "fixture namespace constant", "RealVfsAdapter",
     "visibility(fixture_namespace: NamespaceId constant created at adapter initialization before the first SetupProcess)",
     "exactly one deterministic fixture namespace before the first SetupProcess",
     "never retired during a run",
     "no generation",
     "D4-SHM-013;D4-SHM-014",
     "NamespaceNotFound at SetupProcess -> CONTRACT-VIOLATION (fixture defect); initialization failure -> FATAL-INFRASTRUCTURE",
     V3C_LOOKUP["D4-IF-008"], "D4-IF-008", "L2"],
    ["D4-IF-009", "visibility", "fixture principal and group constants", "RealVfsAdapter",
     "visibility(fixture_principals: PrincipalId/GroupId constants supplied into VfsCredentials at initialization)",
     "fixture identities supplied before SetupSecurityContext",
     "never retired",
     "no generation",
     "D4-SHM-015;D4-SHM-016",
     "missing fixture identity at initialization -> FATAL-INFRASTRUCTURE",
     V3C_LOOKUP["D4-IF-009"], "D4-IF-009", "L2"],
    ["D4-IF-010", "trait-method", "object identity registry", "RealVfsAdapter",
     "trait-method(ids_registry resolve_object(model_object) -> Result<LiveNode, NotFoundMapping>; register(pid, model_object) -> Result<LiveNode, AlreadyExistsMapping>)",
     "ids.resolve_object(model_object) before any write; registration creates the live fixture/node identity",
     "registration retires at scenario end; retired mappings are not reused",
     "no generation counter; identity is the explicit ModelObjectId/live-node mapping",
     "D4-SHM-017;D4-SHM-018",
     "unknown object -> NotFound before mutation; duplicate (pid, model_object) -> AlreadyExists",
     V3C_LOOKUP["D4-IF-010"], "D4-IF-010", "L2"],
]

# ------------------------------------------------------------------ schema
ID_CLASS_TOKENS = sorted({r[1] for r in CATALOGUE})
SHM_IDS = sorted(r[0] for r in SHM)
IF_IDS = sorted(V3C_LOOKUP)
VFS_ERROR_CODES = sorted(VARIANTS) + [NONE]
MODEL_OUTCOMES = sorted({r[7] for r in SHM})

TABLES = {
    "contracts/D4-ID-MAPPING-CATALOGUE.tsv": {
        "header": CAT_HEADER,
        "required": [c for c in CAT_HEADER if c != "notes"],
        "unique": ["mapping_id"],
        "expected_rows": len(CATALOGUE),
        "key_pattern": "^D4-IDM-\\d{3}$",
        "canonical_sort_key": "mapping_id",
        "enums": {
            "mapping_direction": {"kind": "exact", "values": sorted(
                {"adapter-owned-unmapped", "bidirectional", "live-internal-excluded", "live-to-model", "model-to-live"})},
            "generation_class": {"kind": "exact", "values": sorted(
                {"allocated-counter", "driver-scoped-counter", "dto-field", "epoch-counter",
                 "explicit-registration", "fixture-constant", "lowest-free-slot-allocation",
                 "strictly-monotonic-allocator", "value-identity"})},
            "lifecycle_class": {"kind": "exact", "values": sorted(
                {"durable-until-cancel-or-cleanup", "durable-until-cleanup", "durable-until-remove",
                 "durable-until-terminal-ack", "driver-fixture-lifetime", "fixture-lifetime",
                 "monotonic-per-owner", "never-retired", "per-client-scenario",
                 "scenario-scoped-registration", "transport-per-message"})},
            "d4_interface": {"kind": "token", "values": IF_IDS + [NONE]},
            "authority_level": {"kind": "exact", "values": ["L1", "L2"]},
        },
        "authority_pattern": "^(L1-(DIRECT|HELPER)-\\d{3}|V3E-SURVEY-[0-9a-f]{8}|V3D-SURVEY-[0-9a-f]{8}|L2-IGNORED_FIELDS-[A-Za-z0-9_/-]+|L2-D4-CONTRACT-JUDGMENT)$",
    },
    "contracts/D4-ALLOCATION-GENERATION-RULES.tsv": {
        "header": AGR_HEADER,
        "required": [c for c in AGR_HEADER if c != "notes"],
        "unique": ["rule_id"],
        "expected_rows": len(AGR),
        "key_pattern": "^D4-AGR-\\d{3}$",
        "canonical_sort_key": "rule_id",
        "enums": {
            "id_class_refs": {"kind": "token", "values": ID_CLASS_TOKENS + ["*"]},
            "counter_semantics": {"kind": "exact", "values": sorted(
                {"checked-add-monotonic", "constant-fixture", "epoch-monotonic-checked-add",
                 "instance-boundary-reseed", "lowest-free-deterministic", "partition-reservation",
                 "saturating-monotonic", "strict-monotonic-no-reuse", "wrapping-add-monotonic"})},
            "authority_level": {"kind": "exact", "values": ["L1", "L2"]},
        },
        "authority_pattern": "^(L1-(DIRECT|HELPER)-\\d{3}|V3E-SURVEY-[0-9a-f]{8}|V3D-SURVEY-[0-9a-f]{8}|L2-D4-CONTRACT-JUDGMENT)$",
    },
    "contracts/D4-STALE-HANDLE-MAP.tsv": {
        "header": SHM_HEADER,
        "required": SHM_HEADER,
        "unique": ["mapping_id"],
        "expected_rows": len(SHM),
        "key_pattern": "^D4-SHM-\\d{3}$",
        "canonical_sort_key": "mapping_id",
        "enums": {
            "result_kind": {"kind": "exact", "values": ["contract-violation", "fatal-infrastructure", "vfs-error"]},
            "vfs_error_code": {"kind": "exact", "values": VFS_ERROR_CODES},
            "model_outcome": {"kind": "exact", "values": MODEL_OUTCOMES},
            "authority_level": {"kind": "exact", "values": ["L2"]},
        },
    },
    "contracts/D4-INTERFACE-SPEC.tsv": {
        "header": IF_HEADER,
        "required": IF_HEADER,
        "unique": ["interface_id"],
        "expected_rows": len(IFS),
        "key_pattern": "^D4-IF-\\d{3}$",
        "canonical_sort_key": "interface_id",
        "enums": {
            "interface_kind": {"kind": "exact", "values": ["trait-method", "visibility"]},
            "owner": {"kind": "exact", "values": ["RealVfsAdapter"]},
            "stale_translation_obligation": {"kind": "token", "values": SHM_IDS},
            "authority_level": {"kind": "exact", "values": ["L2"]},
        },
    },
    "surfaces/V3E-ID-SURFACE-INVENTORY.tsv": {
        "header": ["file_path", "git_blob", "bytes", "id_type_declarations", "counter_declarations",
                   "capacity_constants", "error_variant_count", "id_classification",
                   "classification_basis", "authority_levels"],
        "required": ["file_path", "git_blob", "bytes", "id_classification", "classification_basis", "authority_levels"],
        "unique": ["file_path"],
        "expected_rows": 17,
        "key_pattern": "^crates/veridian-vfs-core/[A-Za-z0-9_][A-Za-z0-9_/.-]*$",
        "canonical_sort_key": "file_path",
        "enums": {
            "id_classification": {"kind": "exact", "values": sorted(
                {"allocation-and-table-core", "crate-manifest", "crate-root", "error-domain", "example",
                 "fixture-topology-ids", "identity-and-allocation-core", "identity-value-types",
                 "memory-fixture", "path-normalization", "positional-slot-domain",
                 "request-id-allocator-domain", "test-fixture-driver", "transport-ephemeral",
                 "transport-framing-ids"})},
            "authority_levels": {"kind": "exact", "values": ["L0", "L0;L1"]},
        },
    },
}

SCHEMA = {
    "schema_version": "V3E-d4-contract-schemas-1",
    "base_commit": "08e6615b048de8a2df106924c184fcf9a4974bf2",
    "pinned_target_commit": SURVEY["target_commit"],
    "tables": TABLES,
    "d4_interfaces": IF_IDS,
    "id_class_tokens": ID_CLASS_TOKENS,
    "shm_ids": SHM_IDS,
    "mandated_model_id_classes": ["DelegationId", "FileDescriptor", "FsDriverId", "HandleDeliveryId",
                                  "MountId", "NamespaceId", "ProcessId", "RequestId",
                                  "SecurityContextId", "VfsHandle"],
    "directive_id_class_aliases": {"RequestId": "request_id"},
    "model_only_id_classes": ["ModelObjectId"],
    "coverage_source_files": ["src/mount.rs", "src/namespace.rs", "src/security.rs",
                              "src/server.rs", "src/types.rs"],
    "directive_token_alignment": {"BadFileDescriptor": "InvalidFd", "NotFound": "NotFound",
                                  "PermissionDenied": "PermissionDenied", "StaleHandle": "BadHandle"},
    "stale_exempt_lifecycles": ["driver-fixture-lifetime", "transport-per-message"],
    "vfs_error_variants": VARIANTS,
    "forbidden_cast_patterns": ["\\bas u(8|16|32|64|128|size)\\b", "\\bas i(8|16|32|64|size)\\b",
                                "\\btransmute\\b", "positional index as (id|identity)",
                                "slot index as", "numeric cast", "reinterpret cast"],
    "forbidden_nondeterminism_patterns": ["wall-?clock", "\\btimestamp", "\\brandom", "\\bthread-?id",
                                          "\\bgettimeofday", "\\bInstant::now"],
    "authority_reference_rules": {
        "L0": "git facts at the pinned target commit (blob shas, file set)",
        "L1": "deterministic source-derived facts recorded by the V3E survey (V3E-SURVEY-<blob8>), "
              "V3C SOURCE-SURFACE authority ids (L1-DIRECT/L1-HELPER), or V3D survey ids (V3D-SURVEY)",
        "L2": "contract judgments (L2-D4-CONTRACT-JUDGMENT) or V3C IGNORED-FIELDS authority ids; "
              "L2 rows MUST NOT assert live symbol spans of the form file.rs:LINE",
        "authority_level_coherence": "authority_level L1 <=> source_authority is an L1-family token; "
                                     "authority_level L2 <=> source_authority is an L2-family token",
    },
    "v3c_read_only_references": ["D4-REQUIRED-ID-INTERFACE.tsv", "SOURCE-SURFACE.json",
                                 "IGNORED-FIELDS.tsv", "OUTCOME-ERROR-MAPPING.tsv"],
    "v3d_read_only_references": ["contracts/SNAPSHOT-STATE-COMPONENTS.tsv",
                                 "surfaces/V3D-SOURCE-INVENTORY.json"],
    "decision_prohibition": "this schema embeds no D4 completion decision; D4-DECISION.tsv is the only "
                            "decision surface and is verifier-gated (V3E-C20)",
}

DECISION_HEADER = ["decision_id", "decision", "value", "status", "basis"]
DECISION_SEED = [
    ["D4-contract-definition", "D4 deterministic model/live id-mapping contract", "INCOMPLETE", "PENDING",
     "awaiting verifier-gated closeout evidence"],
    ["D4-implementation", "D4 id-mapping implementation", "NOT AUTHORIZED", "PASS",
     "this phase defines the contract only; no Rust id-mapping code"],
    ["Plane-B", "Validation Plane B", "BLOCKED", "BLOCKED",
     "VAL-INV-005: Plane B unblocks only on D1+D2+D3+D4 PASS"],
    ["V3-implementation", "Validation V3 implementation", "NOT AUTHORIZED", "PASS",
     "no implementation is authorized by contract definition"],
]

README = """# Validation Integration V3E — Gate D4 Authoritative Deterministic Model/Live ID-Mapping Contract

Phase V3E is a docs/tools/evidence-only phase based strictly on commit
08e6615b048de8a2df106924c184fcf9a4974bf2 (V3D HEAD) on branch
validation-plane-b-rb1.  Functional code delta is zero: no production Rust
code is authored, and no prior phase artefact (V3C, V3C-RB1, V3D) is
modified.

## What this contract defines

How every model identifier maps deterministically to and from live VFS
identifiers, across six normative surfaces:

| Surface | Rows | Role |
|---|---|---|
| contracts/D4-ID-MAPPING-CATALOGUE.tsv | 16 | every ID mapping class: primary keys, directionality, generation class, live owners |
| contracts/D4-ALLOCATION-GENERATION-RULES.tsv | 13 | generation counters, increment/overflow semantics, reuse and wraparound rules, reboot/recycle isolation |
| contracts/D4-STALE-HANDLE-MAP.tsv | 22 | stale/revoked/retired translation to exact live VfsError codes or CONTRACT-VIOLATION/FATAL-INFRASTRUCTURE |
| contracts/D4-INTERFACE-SPEC.tsv | 10 | D4-IF-001..010 trait and DTO obligations, byte-verbatim aligned with V3C D4-REQUIRED-ID-INTERFACE.tsv |
| schemas/D4-SCHEMAS.json | 5 tables | strict schemas, closed enums, canonical serialization |
| surfaces/V3E-ID-SURFACE-INVENTORY.tsv | 17 | pinned-commit L0/L1 ID surface facts (re-derived by the survey tool) |

## Authority model (VAL-INV-010)

* L0: git facts at the pinned target commit 7d459be6 (file set and blob shas).
* L1: deterministic source-derived facts recorded by tools/survey-d4-sources.py
  (authority ids V3E-SURVEY-<blob8>), plus sanctioned V3C SOURCE-SURFACE ids.
* L2: contract judgments (L2-D4-CONTRACT-JUDGMENT).  L2 rows never assert
  live symbol spans.

## Directive token alignment (honesty note)

The phase directive named four example stale-translation codes: NotFound,
BadFileDescriptor, StaleHandle, PermissionDenied.  The live VfsError domain
(error.rs, 40 variants, re-derived by the survey and by verifier check
V3E-C13) contains NotFound (-1) and PermissionDenied (-2) but has no
BadFileDescriptor or StaleHandle variants.  Per the L0-before-directive
rule, schemas/D4-SCHEMAS.json records the alignment BadFileDescriptor ->
InvalidFd (-15) and StaleHandle -> BadHandle (-17), and D4-STALE-HANDLE-MAP
rows translate stale conditions only through variants that actually exist
in the pinned source.

## VAL-INV-036 enforcement

No raw cast of a numeric value, and no positional index, substitutes for
the authoritative ID mapping contract: verifier check V3E-C11 scans every
normative artefact for cast patterns and positional-substitution patterns,
and every counter-backed mapping class is bound to an allocation-generation
rule that names the authoritative registry mechanism.  Internal slot
indices (security context slots, fd slots, delegation/delivery/open-file
slots) are recording media only; identity is always the mapped key.
Divergent live counter semantics (MountRegistry wrapping_add,
NamespaceTable saturating advance) are recorded as L1 facts and
contractually forbidden from serving as identity sources.

## Verification

* tools/verify-d4-contract.py: checks V3E-C01..V3E-C20; exit 0 only at 20/20.
* tools/verify-d4-schemas.py: standalone strict schema check.
* tools/run-d4-negative-controls.py: authentic mutation matrix (sandboxed
  copies, real byte mutations, copied verifier, expected-gate rejection).

## Invariants preserved

VAL-INV-002 (strict baseline), VAL-INV-005 (Plane B BLOCKED until D1-D4 all
PASS), VAL-INV-010 (L0/L1 vs L2 separation), VAL-INV-036 (no cast or
positional-index identity substitutes), VAL-INV-040/041 (five-tuple
evidence and exit-code integrity), VAL-INV-044 (no pycache/pyc),
VAL-INV-048 (canonical ZIP modes).

## Stop condition

D4 contract completion is not implementation authorization.  Do not proceed
to Plane B unblocking or RealVfsAdapter implementation.  Wait for formal
adversarial adjudication.
"""


def write_tsv(rel: str, header: list, rows: list) -> None:
    buf = io.StringIO()
    w = csv.writer(buf, delimiter="\t", lineterminator="\n")
    w.writerow(header)
    for r in rows:
        if len(r) != len(header):
            raise SystemExit(f"{rel}: row width {len(r)} != {len(header)}: {r[:2]}")
        w.writerow(r)
    (ROOT / rel).write_text(buf.getvalue(), encoding="utf-8")


def self_check() -> None:
    idm_ids = {r[0] for r in CATALOGUE}
    id_classes = {r[1] for r in CATALOGUE}
    shm_ids = {r[0] for r in SHM}
    # distinct sorted keys
    for name, rows in (("catalogue", CATALOGUE), ("agr", AGR), ("shm", SHM), ("ifs", IFS)):
        keys = [r[0] for r in rows]
        if keys != sorted(keys) or len(keys) != len(set(keys)):
            raise SystemExit(f"{name}: keys not distinct-sorted")
    # AGR refs valid
    for r in AGR:
        for tok in r[2].split(";"):
            if tok != "*" and tok not in id_classes:
                raise SystemExit(f"{r[0]}: bad id_class_ref {tok}")
    # SHM refs valid + no orphan SHM rows
    covered = {t for r in CATALOGUE for t in r[9].split(";") if t != NONE}
    for r in SHM:
        if r[1] not in id_classes:
            raise SystemExit(f"{r[0]}: bad id_class_ref {r[1]}")
    if covered != shm_ids:
        raise SystemExit(f"SHM coverage mismatch: covered^shm = {sorted(covered ^ shm_ids)}")
    for r in CATALOGUE:
        for tok in r[9].split(";"):
            if tok != NONE and tok not in shm_ids:
                raise SystemExit(f"{r[0]}: stale_map_coverage dangles on {tok}")
    # IF stale obligations valid
    for r in IFS:
        for tok in r[8].split(";"):
            if tok not in shm_ids:
                raise SystemExit(f"{r[0]}: stale_translation_obligation dangles on {tok}")
    # exempt-lifecycle coverage rule
    exempt = set(SCHEMA["stale_exempt_lifecycles"])
    for r in CATALOGUE:
        if r[8] not in exempt and r[9] == NONE:
            raise SystemExit(f"{r[0]}: non-exempt lifecycle {r[8]} without SHM coverage")
    # counter-backed classes referenced by AGR
    agr_refs = {t for r in AGR for t in r[2].split(";")}
    for r in CATALOGUE:
        if r[7] in {"allocated-counter", "epoch-counter", "strictly-monotonic-allocator",
                    "lowest-free-slot-allocation", "driver-scoped-counter"} and r[1] not in agr_refs:
            raise SystemExit(f"{r[0]}: counter-backed class without AGR rule")
    # survey coverage: every survey id type catalogued (modulo model-only)
    model_only = set(SCHEMA["model_only_id_classes"])
    missing = SURVEY_ID_TYPES - id_classes
    if missing:
        raise SystemExit(f"survey id types without catalogue rows: {sorted(missing)}")
    extra = id_classes - SURVEY_ID_TYPES - model_only
    if extra:
        raise SystemExit(f"catalogue id classes absent from survey: {sorted(extra)}")
    # directive-mandated classes covered (with aliases)
    aliases = SCHEMA["directive_id_class_aliases"]
    for c in SCHEMA["mandated_model_id_classes"]:
        if aliases.get(c, c) not in id_classes:
            raise SystemExit(f"directive-mandated class uncovered: {c}")
    # survey counter owners covered by AGR counter_owner cells
    agr_owners = {r[3] for r in AGR}
    for owner in SURVEY_COUNTER_OWNERS:
        if owner not in agr_owners:
            raise SystemExit(f"survey counter owner without AGR row: {owner}")
    # V3C verbatim rows exist for every IF
    if sorted(V3C_LOOKUP) != sorted(r[0] for r in IFS):
        raise SystemExit("IF id set != V3C D4-REQUIRED-ID-INTERFACE id set")
    # variant enums sourced from survey
    for r in SHM:
        if r[5] != NONE and r[5] not in VARIANTS:
            raise SystemExit(f"{r[0]}: vfs_error_code {r[5]} not a live variant")
        if r[5] != NONE and str(VARIANTS[r[5]]) != r[6]:
            raise SystemExit(f"{r[0]}: discriminant {r[6]} != live {VARIANTS[r[5]]}")
    # schema canonical bytes stable
    js = json.dumps(SCHEMA, indent=2, sort_keys=True, ensure_ascii=True) + "\n"
    if json.dumps(json.loads(js), indent=2, sort_keys=True, ensure_ascii=True) + "\n" != js:
        raise SystemExit("schema canonicalization unstable")
    print(f"SELF-CHECK PASS catalogue={len(CATALOGUE)} agr={len(AGR)} shm={len(SHM)} "
          f"ifs={len(IFS)} id_classes={len(id_classes)}")


def main() -> int:
    self_check()
    write_tsv("contracts/D4-ID-MAPPING-CATALOGUE.tsv", CAT_HEADER, CATALOGUE)
    write_tsv("contracts/D4-ALLOCATION-GENERATION-RULES.tsv", AGR_HEADER, AGR)
    write_tsv("contracts/D4-STALE-HANDLE-MAP.tsv", SHM_HEADER, SHM)
    write_tsv("contracts/D4-INTERFACE-SPEC.tsv", IF_HEADER, IFS)
    (ROOT / "schemas/D4-SCHEMAS.json").write_text(
        json.dumps(SCHEMA, indent=2, sort_keys=True, ensure_ascii=True) + "\n", encoding="utf-8")
    write_tsv("D4-DECISION.tsv", DECISION_HEADER, DECISION_SEED)
    (ROOT / "README-V3E.md").write_text(README, encoding="utf-8")
    print("BUILD PASS: 4 contract TSVs + D4-SCHEMAS.json + D4-DECISION.tsv (INCOMPLETE) + README-V3E.md")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
