#!/usr/bin/env python3
"""Process diagnostic emitted local reservations; inherited limits stay unchanged."""
import importlib
m=importlib.import_module('check-u82-stack').m
m.LIMITS.update({'console::graphics::accept_monitor':2048,'console::process_suite::activate':384,'console::process_suite::handle':384,
 'console::process_suite::action':512,'console::process_suite::plan':384,
 'console::process_suite::export':384,'console::process_suite_view::paint':576,
 '<console::process_journal::Journal>::observe':512,'console::process_report::prepare':384})
if __name__=='__main__':m.main()
