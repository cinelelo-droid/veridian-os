#!/usr/bin/env python3
"""Selected emitted reservations; the existing main and worker stacks are unchanged."""
import importlib
m=importlib.import_module('check-u76-stack').m
m.LIMITS.update({'console::desktop_hub::handle':128,'console::desktop_hub::action':128,
 'console::desktop_hub::run':128,'console::desktop_hub::select':128,
 'console::desktop_hub_view::paint':256,'console::desktop_hub_view::catalog':192,
 'console::context_help::paint':192,'console::context_help::lines':128,
 '<console::command_index::Index>::rebuild':128,
 'console::notebook_replace::render':128,'console::notebook_replace::measure':128,
 '<console::note_merge::Merge>::compare':128})
if __name__=='__main__':m.main()
