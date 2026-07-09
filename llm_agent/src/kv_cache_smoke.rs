use libveridian::syscalls::print;

pub fn run_kv_cache_smoke() {
    print("[LLM][KV] static kv cache smoke start\n");

    match microtensor_kv_cache::veridianos_ring3_kv_entry::veridianos_ring3_kv_cache_smoke_entry() {
        Ok(()) => {
            print("[LLM][KV] static kv cache smoke passed\n");
        }
        Err(_) => {
            print("[LLM][KV] static kv cache smoke FAILED\n");
        }
    }
}
