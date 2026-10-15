#!/usr/bin/env python3
"""Execute native preview/model/exchange bodies and carried desktop scenarios."""
import importlib
gate = importlib.import_module("check-u53-host")
if __name__ == "__main__":
    fixtures = ["kernel/tests/r01a-host/fixtures/u54_visual.rs.in",
                "kernel/tests/r01a-host/fixtures/u55_extensions.rs.in",
                "kernel/tests/r01a-host/fixtures/u56_pointer.rs.in",
                "kernel/tests/r01a-host/fixtures/u57_files.rs.in",
                "kernel/tests/r01a-host/fixtures/u58_preview.rs.in"]
    gate.main(extra_fixture=fixtures, extra_inputs=fixtures + [
        "tools/check-u54-host.py", "tools/check-u55-host.py", "tools/check-u56-host.py",
        "tools/check-u57-host.py", "tools/check-u58-host.py", "console/src/file_worker.rs",
        "userland_rt/src/directory.rs", "userland_rt/src/services.rs", "userland_rt/src/streams.rs",
        "tools/build-u54-fonts.py", "console/assets/fonts.json", "console/assets/FONT-LICENSE.txt"])
