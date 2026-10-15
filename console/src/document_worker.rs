//! Mutations run only on the existing desktop I/O TCB, outside model leases.
use crate::document_ops::{CHANNEL, Completion, Kind, Outcome};
use libveridian::syscalls::{print, yield_now};
use userland_rt::services;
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
    print(if request.kind == Kind::Save {
        "save"
    } else {
        "remove"
    });
    print(" name=");
    if let Ok(name) = core::str::from_utf8(&request.name[..length]) {
        print(name);
    }
    print(" status=");
    print(match outcome {
        Outcome::Saved(_) | Outcome::Removed => "ready",
        Outcome::SaveFailed(error) => error.error.name(),
        Outcome::RemoveFailed(error) => error.error.name(),
    });
    match outcome {
        Outcome::SaveFailed(failure) => {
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
