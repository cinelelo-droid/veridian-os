# Plane-B Forward Hooks

D2–D4 are NOT implemented here. The following hooks are identified for future
validation integration and classified.

| Hook | Classification | Notes |
|---|---|---|
| RealVfsAdapter seam | may be added after D1 | transport-abstract client/server API is the future adapter surface |
| Normalized live snapshot hook | may be added after D1 | observability point for D3; must not alter production semantics |
| Model/live ID mapping seam | may be added after D1 | D4 bridge; keep model IDs out of production APIs |
| Fault points | must exist during VFS integration | error/rollback paths already present; expose as fault points later |
| Trace capture | may be added after D1 | veridian-trace integration point |

## Constraint

The live VFS integration must NOT bake validation-model IDs (ProcessId as
model newtype, HandleDeliveryId, etc.) into production APIs. Validation-model
concepts stay in the validation layer; production uses kernel/live types.
