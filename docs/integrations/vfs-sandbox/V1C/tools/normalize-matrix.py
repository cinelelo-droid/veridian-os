#!/usr/bin/env python3
"""VFS-1C workspace-matrix diagnostic normalizer.

Regenerates WORKSPACE-MATRIX-COMPARISON.json from the EXISTING committed raw
logs (no matrix rerun). Extends the VFS-1B normalization with one additional
drop rule for transient Cargo coordination records:

    ^\\s*Blocking waiting for file lock on .+$

These lines are cargo cache-lock coordination output, not compiler
diagnostics. Explicitly NOT dropped: error:/warning: lines, package
compilation failures, rustc diagnostics, linker diagnostics, missing-file
errors.
"""
import json, re

V1C='/mnt/c/Users/leo1l/.gemini/antigravity/scratch/veridian-os-vfs-integration-worktree/docs/integrations/vfs-sandbox/V1C'
LOGS=V1C+'/logs'

PKGS=[("veridian-shared","bare-metal","cargo check -p veridian-shared --target x86_64-unknown-none"),
 ("veridian-validation-core","bare-metal","cargo check -p veridian-validation-core --target x86_64-unknown-none"),
 ("microtensor-core","bare-metal","cargo check -p microtensor-core --target x86_64-unknown-none"),
 ("microtensor-kv-cache","bare-metal","cargo check -p microtensor-kv-cache --target x86_64-unknown-none"),
 ("veridian-state-machine","bare-metal","cargo check -p veridian-state-machine --target x86_64-unknown-none"),
 ("veridian-fault-injection","bare-metal","cargo check -p veridian-fault-injection --target x86_64-unknown-none"),
 ("libveridian","bare-metal","cargo check -p libveridian --target x86_64-unknown-none"),
 ("init","bare-metal","cargo check -p init --target x86_64-unknown-none"),
 ("registry","bare-metal","cargo check -p registry --target x86_64-unknown-none"),
 ("llm_agent","bare-metal","cargo check -p llm_agent --target x86_64-unknown-none"),
 ("vision_agent","bare-metal","cargo check -p vision_agent --target x86_64-unknown-none"),
 ("veridian-kernel","bare-metal","cargo check -p veridian-kernel --target x86_64-unknown-none"),
 ("veridian-bootloader","boot-uefi","cargo check -p veridian-bootloader --target x86_64-unknown-uefi"),
 ("read_elf","host-only","cargo check -p read_elf"),
 ("veridian-trace","host-only","cargo check -p veridian-trace")]

# progress/coordination lines that are NOT diagnostics
DROP=re.compile(r'^\s*(Compiling|Checking|Downloading|Downloaded|Updating|Finished|Installing|Installed|Locking|Adding|Removing|Waiting|warning: build failed, waiting for other jobs to finish)')
# VFS-1C extension: transient cargo package-cache lock coordination
DROP_FILELOCK=re.compile(r'^\s*Blocking waiting for file lock on .+$')

def normalize(path, tree):
    out=[]
    dropped_filelock=0
    for ln in open(path, errors='replace').read().splitlines():
        if DROP.match(ln): continue
        if DROP_FILELOCK.match(ln):
            dropped_filelock+=1
            continue
        ln=ln.replace(tree,'<TREE>')
        ln=re.sub(r'/home/leo1l/v1c-work/target-v1c-(base|cand)','<TARGET>',ln)
        ln=re.sub(r'/mnt/c/Users/leo1l/\.gemini/antigravity/scratch/veridian-os-vfs-integration-worktree','<WORKTREE>',ln)
        if ln.strip(): out.append(ln.rstrip())
    return out, dropped_filelock

rows=[]; cot=0; ok=True; total_filelock=0
for name,lane,cmd in PKGS:
    be=open(f'{LOGS}/v1c-mx-{name}-base.exit').read().strip()
    ce=open(f'{LOGS}/v1c-mx-{name}-cand.exit').read().strip()
    bn,db=normalize(f'{LOGS}/v1c-mx-{name}-base.raw.log','/home/leo1l/v1c-work/sim-baseline')
    cn,dc=normalize(f'{LOGS}/v1c-mx-{name}-cand.raw.log','/home/leo1l/v1c-work/sim-candidate')
    total_filelock+=db+dc
    co=[l for l in sorted(set(cn)-set(bn)) if l.startswith('error')]
    cot+=len(co)
    if co or (be=='0' and ce!='0'): ok=False
    rows.append({"package":name,"lane":lane,"command":cmd,
      "baseline_exit":int(be),"candidate_exit":int(ce),
      "exit_classification_equal":be==ce,
      "candidate_only_compile_errors":len(co),
      "candidate_only_normalized_records":sorted(set(cn)-set(bn)),
      "baseline_only_normalized_records":sorted(set(bn)-set(cn)),
      "normalized_diagnostics_identical":sorted(bn)==sorted(cn),
      "pre_existing_failure":be!='0',
      "logs":{"baseline":f"logs/v1c-mx-{name}-base.raw.log","candidate":f"logs/v1c-mx-{name}-cand.raw.log"}})

comp={"phase":"VFS-1C","baseline_commit":"f560b7acdf6a3417456d6e76ad03be668c26b3b6",
  "candidate_commit":"34184060afb347f9ffee77ca9bfb4436b1d63dcc",
  "normalization":"progress lines dropped; VFS-1C extension drops transient cargo cache-lock coordination lines matching ^\\s*Blocking waiting for file lock on .+$ (NOT compiler diagnostics); sim tree -> <TREE>; target dirs -> <TARGET>; integration worktree path -> <WORKTREE>. Never dropped: error:/warning: lines, package compilation failures, rustc/linker diagnostics, missing-file errors.",
  "transient_filelock_lines_excluded":total_filelock,
  "package_count":len(rows),
  "candidate_only_compile_errors_total":cot,
  "all_exit_classifications_equal":all(r["exit_classification_equal"] for r in rows),
  "no_package_worse_on_candidate":all(not (r["baseline_exit"]==0 and r["candidate_exit"]!=0) for r in rows),
  "all_normalized_diagnostics_identical":all(r["normalized_diagnostics_identical"] for r in rows),
  "verdict":"PASS" if ok and all(r["normalized_diagnostics_identical"] for r in rows) else "FAIL",
  "known_pre_existing_failures_equal_both_sides":["init","veridian-kernel","read_elf","veridian-trace"],
  "rows":rows}
json.dump(comp, open(V1C+'/WORKSPACE-MATRIX-COMPARISON.json','w'), indent=2)
print("package_count:", comp["package_count"])
print("candidate_only_compile_errors_total:", comp["candidate_only_compile_errors_total"])
print("all_exit_classifications_equal:", comp["all_exit_classifications_equal"])
print("no_package_worse_on_candidate:", comp["no_package_worse_on_candidate"])
print("all_normalized_diagnostics_identical:", comp["all_normalized_diagnostics_identical"])
print("transient_filelock_lines_excluded:", comp["transient_filelock_lines_excluded"])
print("verdict:", comp["verdict"])
for r in rows:
    assert r["normalized_diagnostics_identical"], r["package"]
    assert r["candidate_only_normalized_records"]==[], r["package"]
    assert r["baseline_only_normalized_records"]==[], r["package"]
print("per-row assertions: all rows normalized_diagnostics_identical=true, candidate_only=[], baseline_only=[]")
