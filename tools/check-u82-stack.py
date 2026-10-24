#!/usr/bin/env python3
"""Structured editing emitted local frames; all inherited limits remain unchanged."""
import importlib
m=importlib.import_module('check-u81-stack').m
m.LIMITS.update({'console::editing_suite::activate':384,'console::editing_suite::handle':384,
 'console::editing_suite::action':512,'console::editing_suite::prepare':384,
 'console::editing_suite::apply':384,'console::editing_view::paint':512,
 'console::block_edit::prepare':384,'console::delimiter_scan::scan':512})
if __name__=='__main__':m.main()
