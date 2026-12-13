//! Host library test: guest-style wire open/read of init-seeded `/boot.txt`.

use crate::ipc::VfsOpcode;
use crate::mount::{FsDriverId, MountFlags};
use crate::namespace::NamespaceFlags;
use crate::path::normalize_path_bytes;
use crate::security::{VfsCredentials, VfsRights, SYSTEM_GROUP_ID, SYSTEM_PRINCIPAL_ID};
use crate::server::{MockFsDriver, VfsServer};
use crate::types::{FileMode, OpenFlags, ProcessId, VfsHandle};
use crate::wire_codec::{decode_request, encode_request, encoded_len, WireRequest};
use crate::wire_transport::{decode_reply, serve_wire_request, WIRE_REPLY_BUF_BYTES};
use crate::VfsResultCode;

fn normalized(path: &str) -> crate::path::NormalizedPath {
    normalize_path_bytes(path.as_bytes()).unwrap()
}

fn wire_open_frame(rid: u64, pid: ProcessId, path: &[u8]) -> alloc::vec::Vec<u8> {
    let req = WireRequest {
        opcode: VfsOpcode::Open,
        request_id: rid,
        pid,
        handle: VfsHandle::INVALID,
        aux0: u64::from(OpenFlags::RDONLY.raw()),
        aux1: 0,
        path,
    };
    let mut buf = alloc::vec![0u8; encoded_len(path.len()).unwrap()];
    let n = encode_request(&mut buf, &req).unwrap();
    buf.truncate(n);
    buf
}

fn wire_read_frame(rid: u64, pid: ProcessId, handle: VfsHandle, count: u64) -> alloc::vec::Vec<u8> {
    let req = WireRequest {
        opcode: VfsOpcode::Read,
        request_id: rid,
        pid,
        handle,
        aux0: count,
        aux1: 0,
        path: b"",
    };
    let mut buf = alloc::vec![0u8; encoded_len(0).unwrap()];
    let n = encode_request(&mut buf, &req).unwrap();
    buf.truncate(n);
    buf
}

fn le_u64_at(payload: &[u8], off: usize) -> u64 {
    let mut b = [0u8; 8];
    b.copy_from_slice(&payload[off..off + 8]);
    u64::from_le_bytes(b)
}

fn handle_payload_le(handle: VfsHandle) -> [u8; 8] {
    handle.raw().to_le_bytes()
}

#[test]
fn boot_txt_open_read_returns_seeded_byte() {
    const DRIVER: FsDriverId = FsDriverId(10);
    const BOOT_PATH: &[u8] = b"/boot.txt";

    let mut server = VfsServer::new();
    let pid = ProcessId::new(42);
    let ns_id = server
        .create_namespace(normalized("/"), NamespaceFlags::NONE)
        .unwrap();
    server.bind_process_to_namespace(pid, ns_id).unwrap();
    server.register_driver(DRIVER, MockFsDriver::new()).unwrap();
    server
        .mount_in_namespace(ns_id, normalized("/"), DRIVER, MountFlags::empty())
        .unwrap();
    server
        .bind_process_credentials(
            pid,
            VfsCredentials::new(SYSTEM_PRINCIPAL_ID, SYSTEM_GROUP_ID, VfsRights::ALL),
        )
        .unwrap();

    {
        let (_, fs) = server.get_driver_and_fs_mut(DRIVER).unwrap();
        fs.create_file(
            &normalized("/boot.txt"),
            FileMode::new_regular(0o644),
            b"A",
            SYSTEM_PRINCIPAL_ID,
            SYSTEM_GROUP_ID,
        )
        .unwrap();
    }

    let mut data_out = [0u8; 64];
    let mut reply_out = [0u8; WIRE_REPLY_BUF_BYTES];

    let open_frame = wire_open_frame(1, pid, BOOT_PATH);
    let open_dec = decode_request(&open_frame).unwrap();
    let open_outcome = serve_wire_request(
        &mut server,
        &open_dec,
        None,
        &mut data_out,
        &mut reply_out,
    )
    .unwrap();
    let open_reply = decode_reply(&reply_out[..open_outcome.reply_len]).unwrap();
    assert_eq!(open_reply.result, VfsResultCode::SUCCESS);
    assert_eq!(open_reply.payload_size, 8);
    assert_eq!(open_reply.payload.len(), 8);

    let handle_raw = le_u64_at(open_reply.payload, 0);
    let handle = VfsHandle::new(handle_raw);
    assert_ne!(handle, VfsHandle::INVALID);
    assert_eq!(open_reply.payload, handle_payload_le(handle));

    let read_frame = wire_read_frame(2, pid, handle, 1);
    let read_dec = decode_request(&read_frame).unwrap();
    let read_outcome = serve_wire_request(
        &mut server,
        &read_dec,
        None,
        &mut data_out,
        &mut reply_out,
    )
    .unwrap();
    let read_reply = decode_reply(&reply_out[..read_outcome.reply_len]).unwrap();
    assert_eq!(read_reply.result, VfsResultCode::SUCCESS);

    let read_len = le_u64_at(read_reply.payload, 0);
    assert_eq!(read_len, 1);
    assert_eq!(read_outcome.data_len, 1);
    assert_eq!(data_out[0], b'A');
    assert_eq!(&data_out[..read_outcome.data_len], b"A");
}