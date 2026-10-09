"""Verify lifetime/refund controls by mutating generated replay source only."""

import argparse
import hashlib
import json
import subprocess
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("source", type=Path)
parser.add_argument("out", type=Path)
args = parser.parse_args()
args.out.mkdir(parents=True, exist_ok=True)
source = args.source.read_text()
start = source.index("                    // F-ELF-RET-1:")
end = source.index("                    loaded_pages[loaded_pages_count]", start)
body = source[start:end]
guard = "if !crate::mm::vmm::map_page_error_allows_frame_reclaim(map_err)"
assert body.count(guard) == 1
refund_start = body.index("                        } else if let Err(err) =")
refund_end = body.index("                        return None;", refund_start)
refund = body[refund_start:refund_end]
controls = {
    "unproven-error-freed": body.replace(guard, "if false"),
    "safe-error-retained": body.replace(guard, "if true"),
    "free-refusal-discarded": body.replace(refund, """                        } else {
                            let _ = crate::mm::pmm::PMM.lock().free(frame, 0);
                        }
"""),
}
for name, changed in controls.items():
    assert changed != body, name
    mutated = source.replace(body, changed)
    path = args.out / (name + ".rs")
    path.write_text(mutated)
    binary = args.out / name
    build = subprocess.run(["rustc", "--edition=2024", "--test", "-O", str(path),
                            "-o", str(binary)], capture_output=True, text=True)
    assert build.returncode == 0, build.stdout + build.stderr
    result = subprocess.run([str(binary), "--test-threads=1", "--nocapture"],
                            capture_output=True, text=True)
    text = result.stdout + result.stderr
    (args.out / (name + ".log")).write_text(text)
    assert result.returncode == 101, (name, result.returncode)
    summary = next(line for line in text.splitlines() if line.startswith("test result:"))
    print(json.dumps({"control": name, "exit": result.returncode,
                      "source_sha256": hashlib.sha256(mutated.encode()).hexdigest(),
                      "result": summary}))
