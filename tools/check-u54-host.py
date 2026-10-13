#!/usr/bin/env python3
"""Run the carried native display bodies plus font/clip/F4 boundary checks."""
import importlib

gate = importlib.import_module("check-u53-host")

if __name__ == "__main__":
    fixture = "kernel/tests/r01a-host/fixtures/u54_visual.rs.in"
    gate.main(extra_fixture=fixture, extra_inputs=[fixture, "tools/check-u54-host.py",
              "tools/build-u54-fonts.py", "console/assets/fonts.json", "console/assets/FONT-LICENSE.txt"])
