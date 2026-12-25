use veridian_net_core::http::*;

#[test]
fn urls() {
    let u = parse_url(b"http://10.0.2.2:8000/a/b.txt?x=1").unwrap();
    assert_eq!((u.host, u.port, u.path), (&b"10.0.2.2"[..], 8000, &b"/a/b.txt?x=1"[..]));
    let u = parse_url(b"http://example.com").unwrap();
    assert_eq!((u.host, u.port, u.path), (&b"example.com"[..], 80, &b"/"[..]));
    for bad in [
        &b""[..],
        b"example.com",
        b"https://example.com/",
        b"http://",
        b"http:///x",
        b"http://h:0/",
        b"http://h:65536/",
        b"http://h:99999999999999999999/",
        b"http://h:/",
        b"http://h:8o/",
        b"http://user@h/",
        b"http://h/a b",
        b"http://h/\r\nX: y",
        b"http://h\0/",
    ] {
        assert_eq!(parse_url(bad), None, "{:?}", String::from_utf8_lossy(bad));
    }
}

fn head(text: &[u8]) -> (Head, usize) {
    let mut p = HeadParser::new();
    for (i, b) in text.iter().enumerate() {
        match p.push(*b) {
            Head::More => {}
            h => return (h, i + 1),
        }
    }
    (Head::More, text.len())
}

#[test]
fn response_heads() {
    let t = b"HTTP/1.0 200 OK\r\nServer: x\r\ncontent-LENGTH:  12 \r\n\r\nbody";
    assert_eq!(
        head(t),
        (Head::Done { status: 200, content_length: Some(12), chunked: false }, t.len() - 4)
    );
    let t = b"HTTP/1.1 404\nTransfer-Encoding: chunked\n\n";
    assert_eq!(
        head(t).0,
        Head::Done { status: 404, content_length: None, chunked: true }
    );
    for bad in [
        &b"SSH-2.0-OpenSSH\r\n"[..],
        b"HTTP/2.0 200 OK\r\n",
        b"HTTP/1.1 20 OK\r\n",
        b"HTTP/1.1 2000 OK\r\n",
        b"HTTP/1.1 999 no\r\n",
        b"HTTP/1.\r\n",
        b"\r\n",
        b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\nContent-Length: 2\r\n",
        b"HTTP/1.1 200 OK\r\nContent-Length: -1\r\n",
        b"HTTP/1.1 200 OK\r\nContent-Length: 99999999999999999999\r\n",
    ] {
        assert_eq!(head(bad).0, Head::Bad, "{:?}", String::from_utf8_lossy(bad));
    }
}

#[test]
fn oversize_heads_are_bounded() {
    // One long header line is skipped...
    let mut t = b"HTTP/1.1 200 OK\r\nX: ".to_vec();
    t.extend(std::iter::repeat_n(b'a', 1000));
    t.extend_from_slice(b"\r\nContent-Length: 3\r\n\r\n");
    assert!(matches!(head(&t).0, Head::Done { content_length: Some(3), .. }));
    // ...an endless one is refused at the cap.
    let mut t = b"HTTP/1.1 200 OK\r\n".to_vec();
    t.extend(std::iter::repeat_n(b'a', 100_000));
    assert_eq!(head(&t), (Head::Bad, HEAD_MAX + 1));
}
