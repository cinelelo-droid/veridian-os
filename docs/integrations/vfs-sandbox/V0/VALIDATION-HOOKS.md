# Plane-B Forward Hooks (V0.R1)

D2-D4 are NOT implemented here. Hooks are identified, not baked in.

```
RealVfsAdapter seam            may be added after D1   (transport-abstract API)
normalized live snapshot hook  may be added after D1   (D3; no production semantics change)
model/live ID mapping seam     may be added after D1   (D4; model IDs stay out of production)
fault points                   must exist during integration (live rollback paths exposed later)
trace capture                  may be added after D1   (veridian-trace point)
```

The live VFS integration must NOT bake validation-model IDs into production
APIs. The final source's own ID newtypes are production types; model IDs are
validation-layer types bridged only via D4.
