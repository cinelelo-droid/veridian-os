#!/usr/bin/env python3
"""Preserve the auxiliary blk-oracle error without changing its assertion."""
from _wincompat import rust_paths
import argparse
import importlib.util
from pathlib import Path
import subprocess


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--repo", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    # Rebased checkpoint remains an ancestor in fresh clones of this branch;
    # its harness is byte-identical to the original eafaf727d4 checkpoint.
    parser.add_argument("--harness-revision", default="590a52914236da65f29df8cf03d4ee367a245432")
    args = parser.parse_args()
    runner = Path(__file__).with_name("run-virtq-products.py")
    spec = importlib.util.spec_from_file_location("products", runner)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    out = args.out.resolve()
    module.build(args.repo.resolve(), out)
    # This is historical evidence, not the corrected product's oracle.
    source = subprocess.check_output([
        "git", "show", args.harness_revision + ":docs/verification/virtq-products.rs"
    ], cwd=args.repo, text=True)
    source = source.replace("leg_projection::trace", "historical_trace")
    source += '''
fn historical_trace(actions: &[u8]) -> (u32, u64, u64, String) {
    let (seen, injected, replayed, state, _) = leg_projection::trace(actions);
    (seen, injected, replayed, state)
}
'''
    assert source.count("fn main() {") == 1
    source = source.replace("fn main() {", "fn product_main() {")
    source += r'''
fn main() {
    let initial = Device::new(0, false, false);
    let (_, posted, error, _) = initial.edges().into_iter().next().unwrap();
    assert!(error.is_none());
    let (_, mut completed, error, _) = posted.edges().into_iter().next().unwrap();
    assert!(error.is_none());
    let mem = GuestMem::new(&mut completed.ram);
    let engine = completed.dev.engine();
    let used = engine.used_ring(&mem, 0).unwrap();
    let base = BASES[completed.dev.qid() as usize];
    let payload_correct = (0..512u64).all(|i|
        mem.read_obj_unaligned::<u8>(base + 0x500 + i).unwrap() == 0xc7);
    let status = mem.read_obj_unaligned::<u8>(base + 0x750).unwrap();
    println!("blk witness: used.idx={} used.entry={used:?}; payload_bytes=512 payload_correct={payload_correct}; status={status}", engine.used_published());
    println!("blk witness: backend.read bytes={} (two 512-byte sector reads); auxiliary oracle expects 512", completed.backend.reads);
    assert_eq!(engine.used_published(), 1);
    assert_eq!(used, (0, 513));
    assert!(payload_correct);
    assert_eq!(status, 0);
    assert_eq!(completed.backend.reads, 1024);
    let (_, _, error, _) = completed.edges().into_iter().next().unwrap();
    assert_eq!(error.as_deref(), Some("endpoint payload/index conservation"));
    println!("STOP (b): production completion is correct; auxiliary backend-read accounting oracle is wrong; failing assertion retained");
}
'''
    path = out / "oracle-witness.rs"
    path.write_text(rust_paths(source), encoding="utf-8")
    executable = out / "oracle-witness"
    subprocess.run(["rustc", "--edition=2024", "-Awarnings", "-O",
                    str(path), "-o", str(executable)], check=True)
    subprocess.run([str(executable)], check=True)


if __name__ == "__main__":
    main()
