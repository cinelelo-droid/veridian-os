#!/usr/bin/env python3
"""View organisation local stack controls; inherited bounds remain unchanged."""
import importlib
m=importlib.import_module('check-u83-stack').m
m.LIMITS.update({'console::arrangement_suite::activate':384,'console::arrangement_suite::prepare':768,
 'console::arrangement_suite::apply':768,'console::arrangement_suite::handle':512,
 'console::arrangement_suite::action':768,'console::arrangement_view::paint':768,
 '<console::arrangement_history::History>::apply':768})
if __name__=='__main__':m.main()
