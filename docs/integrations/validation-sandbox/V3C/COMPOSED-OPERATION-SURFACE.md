# Composed operation surface

This table is normative. A composed operation is evaluated in `step_ordinal`
order; the first failing step owns the returned error, and the ordered state
effects define the mutation boundary. The table contains no placeholder
signature. `BindProcessContext` is deliberately composed around the actual
`ProcessSecurityBindingTable::bind_process_context` method: the direct method
returns only `AlreadyExists` or `InternalError` and does not validate process
or context existence.

`BindProcessContext` error priority is fixed: (1) unknown namespace-bound
process → `NotFound`; (2) unknown context → `NotFound`; (3) already-bound pid →
`AlreadyExists`; (4) full binding table → `InternalError`; (5) successful slot
write → `Ok(())`. The prechecks and final write run under one exclusive
`&mut VfsServer` operation in the future adapter, so no concurrent mutation is
permitted between them. This is a serialized assumption, not a live atomic
primitive; a future validated bind or instrumentation hook is required before
concurrent use is authorized.

`SetProcessCreds` is also composed: it resolves `pid → SecurityContextId`,
then calls `SecurityContextTable::update_context`. Credentials are therefore
context-scoped and propagate to every pid bound to that context.

The full ordered source-backed sequence is in
`COMPOSED-OPERATION-SURFACE.tsv`.
