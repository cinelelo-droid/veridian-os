//! Reuse the startup client's existing main TCB after its console CLOSE.
use crate::file_exchange::{Completion, EXCHANGE};
use crate::files::{Row, Snapshot};
use libveridian::syscalls::{print, wait, yield_now};
use userland_rt::{directory::Kind, services};
use veridian_shared::slot_layout::DOMAIN_SERVICE_REQ_NOTIF_SLOT;

pub fn run() -> ! {
    let mut done = 0;
    loop {
        let _ = wait(DOMAIN_SERVICE_REQ_NOTIF_SLOT);
        while let Some((token, root)) = EXCHANGE.pending(done) {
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
            while !EXCHANGE.publish(Completion { token, snapshot }) {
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
