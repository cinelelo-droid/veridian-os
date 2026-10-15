#!/usr/bin/env python3
"""Focused U60 reply-boundary and document workflow, alongside the carried full regression."""
import hashlib
import importlib
import json
from pathlib import Path
u = importlib.import_module('run-u60-tcg')
ROOT = Path(__file__).resolve().parents[1]
SOURCE = 'tools/run-u60-documents-tcg.py'
def build(args, run):
    u.build(args, run)
    path=run/'image.json'; data=json.loads(path.read_text())
    data['source_sha256'][SOURCE]=hashlib.sha256((ROOT/SOURCE).read_bytes()).hexdigest()
    data['scenario']='reply-boundary-and-documents'
    path.write_text(json.dumps(data,indent=2)+'\n')
def validate(data, run):
    u.validate(data,run)
    if SOURCE not in data['source_sha256'] or data.get('scenario')!='reply-boundary-and-documents':
        raise ValueError('focused runner source/scenario receipt required')
def exercise(session,records):
    u.exercise_reply_boundary(session,records)
    u.exercise_documents(session,records)
if __name__ == '__main__':
    u.base.diagnose=u.u55.u54.u53.u50.diagnose
    u.base.main(build_image=build,drive=exercise,lane='U60-documents',validate_image=validate,session_type=u.u55.u54.u53.u50.Session)
