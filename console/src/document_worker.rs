//! Mutations run only on the existing desktop I/O TCB, outside model leases.
use crate::console_log::print;
use crate::document_ops::{CHANNEL, Completion, Kind, Outcome};
use libveridian::syscalls::yield_now;
use userland_rt::services;
struct CopyBackend;
impl crate::file_copy::Backend for CopyBackend {
    fn read(
        &mut self,
        path: &str,
        sink: &mut dyn FnMut(&[u8]) -> Result<(), userland_rt::streams::Error>,
    ) -> Result<u64, userland_rt::streams::Error> {
        crate::file_read::read(path, sink)
    }
    fn create(&mut self, path: &str, bytes: &[u8]) -> Result<u64, userland_rt::writer::Failure> {
        services::create_file(path, bytes)
    }
}
static mut COPY_BUFFER: crate::file_copy::Buffer = crate::file_copy::Buffer::new();
#[inline(never)]
pub fn step() -> bool {
    let request = loop {
        match CHANNEL.take_request() {
            Ok(Some(request)) => break request,
            Ok(None) => return false,
            Err(_) => yield_now(),
        }
    };
    let length = request.name.iter().position(|&b| b == 0).unwrap_or(32);
    let mut path = [0; 36];
    path[..4].copy_from_slice(b"tmp:");
    path[4..4 + length].copy_from_slice(&request.name[..length]);
    let path = core::str::from_utf8(&path[..4 + length]);
    let outcome = match request.kind {
        Kind::Copy(source) => {
            // SAFETY: only this existing I/O worker accesses its private staging buffer.
            match crate::file_copy::copy(&mut CopyBackend, source, request.name, unsafe {
                &mut *(&raw mut COPY_BUFFER)
            }) {
                Ok(bytes) => Outcome::Copied(bytes),
                Err(error) => Outcome::CopyFailed(error),
            }
        }
        Kind::Save => match path {
            Ok(path) => match services::create_file(path, &request.bytes[..request.len]) {
                Ok(bytes) => Outcome::Saved(bytes),
                Err(error) => Outcome::SaveFailed(error),
            },
            Err(_) => Outcome::SaveFailed(userland_rt::writer::Failure::before_create(
                userland_rt::streams::Error::Malformed,
            )),
        },
        Kind::Remove => match path {
            Ok(path) => match services::remove_file(path) {
                Ok(()) => Outcome::Removed,
                Err(error) => Outcome::RemoveFailed(error),
            },
            Err(_) => Outcome::RemoveFailed(userland_rt::removal::Failure::before_remove(
                userland_rt::streams::Error::Malformed,
            )),
        },
    };
    print("[DOCUMENT] operation=");
    print(match request.kind {
        Kind::Save => "save",
        Kind::Remove => "remove",
        Kind::Copy(_) => "copy",
    });
    print(" name=");
    if let Ok(name) = core::str::from_utf8(&request.name[..length]) {
        print(name);
    }
    print(" status=");
    print(match outcome {
        Outcome::Saved(_) | Outcome::Removed | Outcome::Copied(_) => "ready",
        Outcome::CopyFailed(error) => error.message(),
        Outcome::SaveFailed(error) => error.error.name(),
        Outcome::RemoveFailed(error) => error.error.name(),
    });
    match outcome {
        Outcome::SaveFailed(failure)
        | Outcome::CopyFailed(crate::file_copy::Failure::Write(failure)) => {
            print(" creation=");
            print(match failure.creation {
                userland_rt::writer::Creation::NotCreated => "not-created",
                userland_rt::writer::Creation::Possible => "possible",
                userland_rt::writer::Creation::Created => "created",
            });
            print(" acknowledged=");
            userland_rt::print_dec(failure.acknowledged);
            print(" cleanup=");
            print(if failure.cleanup_complete {
                "complete"
            } else {
                "incomplete"
            });
        }
        Outcome::RemoveFailed(failure) => {
            print(" removal=");
            print(match failure.removal {
                userland_rt::removal::Removal::NotRemoved => "not-removed",
                userland_rt::removal::Removal::Possible => "possible",
                userland_rt::removal::Removal::Removed => "removed",
            });
            print(" cleanup=");
            print(if failure.cleanup_complete {
                "complete"
            } else {
                "incomplete"
            });
        }
        _ => {}
    }
    print("\n");
    let completion = Completion {
        token: request.token,
        kind: request.kind,
        name: request.name,
        revision: request.revision,
        outcome,
    };
    loop {
        match CHANNEL.publish(completion) {
            Ok(true) => break,
            Ok(false) => {
                print("[DOCUMENT] completion refused: stale\n");
                break;
            }
            Err(_) => yield_now(),
        }
    }
    true
}
