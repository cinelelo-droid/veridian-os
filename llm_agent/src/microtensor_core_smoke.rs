use libveridian::syscalls::print;

pub fn run_microtensor_core_smoke() {
    print("[LLM][MT] microtensor core smoke start\n");

    match microtensor_core::run_microtensor_core_smoke() {
        Ok(()) => {
            print("[LLM][MT] microtensor core smoke passed\n");
        }
        Err(_) => {
            print("[LLM][MT] microtensor core smoke FAILED\n");
        }
    }
}
