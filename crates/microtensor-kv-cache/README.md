# VeridianOS Ring 3 KV Cache Bundle

This is the exported Ring 3 source bundle for the microtensor-kv-cache.

## Purpose

It demonstrates how a userland Ring 3 application inside VeridianOS should
import and use the cache engine without standard libraries or dynamic memory
reservations.

## Integration

Include the src/ directory in your userland compilation tree.
The main entry point for validation is `veridianos_ring3_kv_entry::veridianos_ring3_kv_cache_smoke_entry()`.

## Limitations

- No true kernel integration.
- No C ABI / FFI.
- Copy-on-write requires reference counts and a free physical block; shared-block
  writes fail without mutation when the pool is exhausted.
- Requires external thread synchronization.
