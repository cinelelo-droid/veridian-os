#!/usr/bin/env python3
"""Selected local file workflow reservations; inherited bounds and grants unchanged."""
import importlib
m=importlib.import_module('check-u78-stack').m
m.LIMITS.update({'console::file_workflows::activate':512,'console::file_workflows::handle':384,
 'console::file_workflows::open_with':384,'console::file_workflows::action':512,
 'console::file_workflows::drive':512,'console::file_workflows_view::paint':384,
 'console::file_workflows_view::list':384,'console::file_jobs::plan_notes':512,
 'console::file_jobs::plan_copies':512})
if __name__=='__main__':m.main()
