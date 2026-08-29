#![no_main]

use libfuzzer_sys::fuzz_target;
use phase5_fuzz::platform::adapters::acpi::parse_acpi_rsdp;
use phase5_fuzz::platform::adapters::input::AdapterInput;
use phase5_fuzz::platform::provenance::FirmwareSource;

fuzz_target!(|data: &[u8]| {
    if data.len() < 8 {
        return;
    }
    // Fuzz the ACPI RSDP parser with arbitrary bytes.
    // Fail-closed: any malformed input must return Err, not panic.
    let input = AdapterInput::new(FirmwareSource::Acpi, 0, 0, data);
    let _ = parse_acpi_rsdp(input);
});
