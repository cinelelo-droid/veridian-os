#!/usr/bin/env python3
"""Selected local terminal reservations; inherited bounds and grants unchanged."""
import importlib
m=importlib.import_module('check-u80-stack').m
m.LIMITS.update({'console::terminal_suite::activate':384,'console::terminal_suite::handle':384,
 'console::terminal_suite::action':512,'console::terminal_suite::perform':512,
 'console::terminal_suite::sync':256,'console::terminal_suite_view::paint':384,
 'console::terminal_suite_view::list':384,'console::terminal_reader::capture':384})
if __name__=='__main__':m.main()
