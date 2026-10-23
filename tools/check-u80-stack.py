#!/usr/bin/env python3
"""Desktop style local reservations; all carried limits remain unchanged."""
import importlib
m=importlib.import_module('check-u79-stack').m
m.LIMITS.update({'console::personalization::activate':384,'console::personalization::handle':384,
 'console::personalization::action':512,'console::personalization_view::paint':384,
 'console::personalization_view::list':384,'<console::desktop_style::Style>::compose':512,
 'console::style_exchange::parse':384})
if __name__=='__main__':m.main()
