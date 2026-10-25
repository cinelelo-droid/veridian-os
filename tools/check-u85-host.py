#!/usr/bin/env python3
"""Desktop suite production models and all carried desktop regressions."""
import importlib
import subprocess
import sys
from pathlib import Path

gate = importlib.import_module('check-u53-host')
if __name__ == '__main__':
    subprocess.run([sys.executable, str(Path(__file__).with_name('check-u84-resources.py'))], check=True)
    fixtures = [f'kernel/tests/r01a-host/fixtures/{name}.rs.in' for name in
                ['u54_visual', 'u55_extensions', 'u56_pointer', 'u57_files', 'u58_preview',
                 'u59_workspace', 'u60_documents', 'u61_editor', 'u62_launcher',
                 'u63_session', 'u64_notebook', 'u65_damage', 'u66_pointer', 'u67_productivity', 'u68_toolkit', 'u69_expansion', 'u70_workflows', 'u71_workbench', 'u72_desktop_suite', 'u73_productivity', 'u74_essentials', 'u75_creative', 'u76_workflows','u77_desktop_hub','u78_portal','u79_file_workflows','u80_personalization','u81_terminal','u82_editing','u83_processes','u84_arrangements','u85_files']]
    gate.main(extra_fixture=fixtures, extra_inputs=fixtures + ['tools/check-u85-host.py',
        'tools/check-u59-resources.py', 'tools/check-u84-resources.py', 'console/src/document_worker.rs', 'console/src/file_worker.rs',
        'userland_rt/src/services.rs', 'init/src/loader.rs'],
        rustc_args=['-C', 'opt-level=1', '-C', 'overflow-checks=yes', '-C', 'debug-assertions=yes'])
