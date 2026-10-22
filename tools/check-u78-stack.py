#!/usr/bin/env python3
"""Selected emitted local reservations; unchanged main and worker stack grants."""
import importlib
m=importlib.import_module('check-u77-stack').m
m.LIMITS.update({'console::desktop_portal::handle':384,'console::desktop_portal::open':256,
 'console::desktop_portal::jump':256,'console::desktop_portal_view::paint':384,
 'console::desktop_portal_view::home':384,'console::desktop_portal_view::list':384,
 'console::notice_centre::handle':384,'console::notice_centre::paint':384,
 '<console::desktop_navigation::Trail>::record':128,
 'console::wide_math::divide':128,'console::wide_math::native_self_check':1024})
if __name__=='__main__':m.main()
