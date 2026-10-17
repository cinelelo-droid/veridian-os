//! Fair desktop I/O worker on the startup client's existing main TCB after CLOSE.
use crate::console_log::print;
use crate::file_exchange::{Completion, Content, EXCHANGE, Job};
use crate::file_preview::Capture;
use crate::files::{Row, Snapshot};
use libveridian::syscalls::{wait, yield_now};
use userland_rt::{directory::Kind, services};
use veridian_shared::slot_layout::DOMAIN_SERVICE_REQ_NOTIF_SLOT;

pub fn run() -> ! {
    let mut done = 0;
    let mut monitor_done = 0;
    loop {
        let _ = wait(DOMAIN_SERVICE_REQ_NOTIF_SLOT);
        loop {
            crate::document_worker::step();
            match crate::monitor::EXCHANGE.pending(monitor_done) {
                Ok(Some((token, ()))) => {
                    let result = services::list_processes();
                    print("[MONITOR] snapshot status=");
                    print(result.as_ref().err().map(|e| e.name()).unwrap_or("ready"));
                    print("\n");
                    if let Ok(snapshot) = result {
                        for row in snapshot.rows.iter().take(snapshot.len) {
                            print("[MONITOR] row pid=");
                            userland_rt::print_dec(row.pid);
                            print(" state=");
                            userland_rt::print_dec(row.state as u64);
                            print(" code=");
                            userland_rt::print_dec(row.code as u64);
                            print(" name=");
                            if let Ok(name) = core::str::from_utf8(row.name()) {
                                print(name);
                            }
                            print("\n");
                        }
                    }
                    while !crate::monitor::EXCHANGE.publish(crate::monitor::Completion {
                        token,
                        content: result,
                    }) {
                        yield_now();
                    }
                    monitor_done = token;
                }
                Err(_) => {
                    yield_now();
                    continue;
                }
                Ok(None) => {}
            }
            let (token, job) = match EXCHANGE.pending(done) {
                Ok(Some(job)) => job,
                Ok(None) => break,
                Err(_) => {
                    yield_now();
                    continue;
                }
            };
            if let Job::Inspect(root, name) = job {
                let len = name.iter().position(|&b| b == 0).unwrap_or(32);
                let mut path = [0; 36];
                path[..4].copy_from_slice(root.path().as_bytes());
                path[4..4 + len].copy_from_slice(&name[..len]);
                let mut scanner = crate::file_inspect::Scanner::new();
                let result = match core::str::from_utf8(&path[..4 + len]) {
                    Ok(path) => crate::file_read::read(path, &mut |bytes| scanner.append(bytes)),
                    Err(_) => Err(userland_rt::streams::Error::Malformed),
                };
                let report = scanner.finish(result);
                while !EXCHANGE.publish(Completion {
                    token,
                    content: Content::Inspection(report),
                }) {
                    yield_now();
                }
                done = token;
                continue;
            }
            if let Job::Read(root, name) = job {
                let len = name.iter().position(|&b| b == 0).unwrap_or(32);
                let mut path = [0u8; 36];
                path[..4].copy_from_slice(root.path().as_bytes());
                path[4..4 + len].copy_from_slice(&name[..len]);
                let mut capture = Capture::new();
                let result = match core::str::from_utf8(&path[..4 + len]) {
                    Ok(path) => crate::file_read::read(path, &mut |bytes| {
                        capture.append(bytes);
                        Ok(())
                    })
                    .map_err(|error| error.name()),
                    Err(_) => Err("malformed"),
                };
                let data = capture.finish(result);
                while !EXCHANGE.publish(Completion {
                    token,
                    content: Content::Preview(data),
                }) {
                    yield_now();
                }
                done = token;
                print("[FILES] read bytes=");
                userland_rt::print_dec(data.total);
                print(" captured=");
                userland_rt::print_dec(data.len as u64);
                print(" status=");
                print(data.error.unwrap_or("ready"));
                print("\n");
                continue;
            }
            let Job::List(root) = job else { unreachable!() };
            // Validated, sorted, complete snapshot only after DONE and cap cleanup.
            let snapshot = match services::list_files(root.path()) {
                Ok(directory) => {
                    let mut snapshot = Snapshot::EMPTY;
                    for (index, entry) in directory.entries().iter().enumerate() {
                        let mut row = Row::EMPTY;
                        row.name[..entry.name().len()].copy_from_slice(entry.name());
                        row.size = entry.size();
                        row.directory = entry.kind() == Kind::Directory;
                        row.executable = entry.executable();
                        snapshot.rows[index] = row;
                        snapshot.len += 1;
                    }
                    snapshot
                }
                Err(error) => Snapshot::failed(error.name()),
            };
            // No renderer reference or mailbox lease existed during the SDK call.
            while !EXCHANGE.publish(Completion {
                token,
                content: Content::Listing(snapshot),
            }) {
                yield_now();
            }
            done = token;
            print("[FILES] snapshot root=");
            print(root.path());
            print(" entries=");
            userland_rt::print_dec(snapshot.len as u64);
            print(" status=");
            print(snapshot.error.unwrap_or("ready"));
            print("\n");
            for row in snapshot.rows.iter().take(snapshot.len) {
                print("[FILES] row name=");
                if let Ok(name) = core::str::from_utf8(row.name()) {
                    print(name);
                }
                print(" bytes=");
                userland_rt::print_dec(row.size);
                print("\n");
            }
        }
    }
}
