use std::process::ExitCode;

use blk_conf::{
    cases::{Config, Outcome, run_all},
    loopback::LoopbackLink,
    table::render,
};

fn main() -> ExitCode {
    let mut link = LoopbackLink::new(64);
    let verdicts = run_all(
        &mut link,
        &Config {
            scratch_lba: 8,
            backing_sectors: 64,
            fresh_provider: true,
            // 29.7b: the loopback image is byte-deterministic — check
            // every returned byte.
            lba0_prefix: None,
            expected_image_byte: Some(blk_conf::loopback::image_byte),
            scratch_lba_b: 9,
            scratch_lba_c: 10,
            content_pins: blk_conf::loopback::LOOPBACK_PINS,
            image_byte: blk_conf::loopback::image_byte,
        },
    );
    let mut output = String::new();
    render(&verdicts, &mut output).expect("rendering the conformance table cannot fail");
    print!("{output}");
    if verdicts
        .iter()
        .any(|verdict| matches!(verdict.outcome, Outcome::Fail(_)))
    {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
