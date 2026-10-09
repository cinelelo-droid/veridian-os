"""Negative controls for the generated stack byte-publication replay."""

from pathlib import Path
import argparse, subprocess, json, hashlib

parser = argparse.ArgumentParser(description='Mutate a generated stack-zero live-body replay, preserving valid host backing.')
parser.add_argument('source', type=Path)
parser.add_argument('out', type=Path)
args = parser.parse_args()
source = args.source.read_text()
out = args.out
out.mkdir(exist_ok=True)
start = source.index('fn auto_stack(')
end = source.index('\nfn spawn_stack(', start)
auto = source[start:end]
start = source.index('fn spawn_stack(')
end = source.index('\nfn setup(', start)
spawn = source[start:end]
start = source.index('    pub(crate) fn allocate_zeroed_page(')
end = source.index('\n    }', start) + 6
method = source[start:end]
conversion_bypass = method.replace(
    'let _ = self.free(phys, 0);',
    '// Mutant retains live backing so this control never reads freed memory.'
).replace('return None;', 'return Some(phys);')
assert 'self.free(phys, 0)' not in conversion_bypass
mutants = {
    'auto-allocation-reverts-to-uncleared': source.replace(auto, auto.replace('pmm.allocate_zeroed_page()', 'pmm.allocate(0)')),
    'component-allocation-reverts-to-uncleared': source.replace(spawn, spawn.replace('pmm.allocate_zeroed_page()', 'pmm.allocate(0)')),
    'allocator-clears-only-prefix': source.replace(method, method.replace('PAGE_SIZE as usize', '(PAGE_SIZE - 1) as usize')),
    'conversion-error-publishes-uncleared': source.replace(method, conversion_bypass),
}
for name, mutant in mutants.items():
    assert mutant != source, name
    path = out / (name + '.rs')
    path.write_text(mutant)
    binary = out / name
    build = subprocess.run(['rustc', '--edition=2024', '--test', '-O', str(path), '-o', str(binary)], capture_output=True, text=True)
    assert build.returncode == 0, build.stderr
    result = subprocess.run([str(binary), '--test-threads=1', '--nocapture'], capture_output=True, text=True)
    receipt = result.stdout + result.stderr
    (out / (name + '.log')).write_text(receipt)
    assert result.returncode == 101, (name, result.returncode)
    line = next(line for line in receipt.splitlines() if line.startswith('test result:'))
    print(json.dumps({'control': name, 'exit': result.returncode, 'source_sha256': hashlib.sha256(mutant.encode()).hexdigest(), 'result': line}))
