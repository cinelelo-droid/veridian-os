#!/usr/bin/env python3
"""Selected local stack reservations of the actual linked console, not a call-chain proof."""
import importlib
m=importlib.import_module('check-u75-stack')
m.LIMITS.update({'<console::workflow_suite::Suite>::prepare':768,
 '<console::workflow_suite::Suite>::load':128, 'console::workflow_suite::activate':192,
 'console::workflow_suite::prepare':128, 'console::workflow_suite::run':192,
 'console::workflow_suite::action':128, 'console::workflow_suite::handle':128})
if __name__=='__main__':m.main()
