#![no_main]

use libfuzzer_sys::fuzz_target;
use phase5_fuzz::platform::adapters::dtb::parse_dtb_envelope;
use phase5_fuzz::platform::adapters::input::AdapterInput;
use phase5_fuzz::platform::provenance::FirmwareSource;

fuzz_target!(|data: &[u8]| {
    if data.len() < 8 {
        return;
    }
    // Fuzz the DTB envelope parser with arbitrary bytes.
    // Fail-closed: any malformed input must return Err, not panic.
    let input = AdapterInput::new(FirmwareSource::DeviceTree, 0, 0, data);
    let _ = parse_dtb_envelope(input);
});
