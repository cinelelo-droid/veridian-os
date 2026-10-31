// vgcp_child.c — slim GCP responder for the lane04 work payload.
//
// Adapted from lane05's kernel/payloads/linux/agent/vgcp_agent.c (same
// wire format, proven against GuestChannel), re-scoped as a CHILD
// PROCESS (/sbin/vgcp-child, spawned by /init) instead of /init itself:
//
//   * no payload contract markers — the run's lifecycle belongs to the
//     shell child (the session/done markers are init's, not ours);
//   * waits for the supervisor HELLO on /dev/ttyS0 (magic resync on
//     "V""G""C""P" — this file never spells the 4-letter token in a
//     string, same discipline as vgcp_agent.c);
//   * answers with a GuestAgent HELLO advertising only
//     bidirectional_requests — negotiable on every guest-control host;
//   * then idles, ACKing nothing (the negotiation to Ready is the
//     milestone; EXEC stays ENOSYS-stubbed host-side);
//   * exits on EOF/SIGTERM when init tears the session down.
//
// Static glibc build: gcc -O2 -static (glibc termios instead of the raw
// struct — this child runs under the full guest libc, no need for the
// freestanding stubs the /init variant needed).
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <termios.h>
#include <unistd.h>

typedef uint64_t u64;
typedef uint32_t u32;
typedef uint16_t u16;
typedef uint8_t u8;

#define BASE_HEADER_LEN 64u
#define RX_BUF_LEN     4608u

static const u8 MAGIC[4] = { 'V', 'G', 'C', 'P' };

#define FLAG_EVENT 0x0002u
#define MSG_HELLO  1u

static int log_fd = 1;

static void log_str(const char *s) {
    if (write(log_fd, s, strlen(s)) < 0)
        ;
}
static void log_u64(u64 v) {
    char buf[24];
    int i = 24;
    if (v == 0) { log_str("0"); return; }
    while (v) { buf[--i] = (char)('0' + v % 10); v /= 10; }
    write(log_fd, buf + i, 24 - i);
}
static void log_hex(u64 v) {
    char buf[16];
    int i = 16;
    log_str("0x");
    if (v == 0) { log_str("0"); return; }
    while (v) { int d = (int)(v & 15); buf[--i] = (char)(d < 10 ? '0' + d : 'a' + d - 10); v >>= 4; }
    write(log_fd, buf + i, 16 - i);
}

static u16 rd16(const u8 *p, size_t off) { return (u16)(p[off] | ((u16)p[off + 1] << 8)); }
static u32 rd32(const u8 *p, size_t off) {
    return (u32)p[off] | ((u32)p[off + 1] << 8) | ((u32)p[off + 2] << 16) | ((u32)p[off + 3] << 24);
}
static u64 rd64(const u8 *p, size_t off) { return (u64)rd32(p, off) | ((u64)rd32(p, off + 4) << 32); }
static void wr16(u8 *p, size_t off, u16 v) { p[off] = (u8)v; p[off + 1] = (u8)(v >> 8); }
static void wr32(u8 *p, size_t off, u32 v) {
    p[off] = (u8)v; p[off + 1] = (u8)(v >> 8); p[off + 2] = (u8)(v >> 16); p[off + 3] = (u8)(v >> 24);
}
static void wr64(u8 *p, size_t off, u64 v) { wr32(p, off, (u32)v); wr32(p, off + 4, (u32)(v >> 32)); }

static u8 rx_buf[RX_BUF_LEN];

static int read_full(int fd, u8 *buf, size_t n) {
    size_t got = 0;
    while (got < n) {
        ssize_t r = read(fd, buf + got, n - got);
        if (r <= 0) return -1;
        got += (size_t)r;
    }
    return 0;
}

/* One VGCP frame with magic resync; poll_ms bounds the total wait
 * (0 = forever). Returns frame length, 0 timeout, -1 structural. */
static int read_frame(int fd, int poll_ms) {
    u8 win[4] = { 0, 0, 0, 0 };
    unsigned matched = 0;
    long waited = 0;
    while (matched < 4) {
        struct pollfd p = { .fd = fd, .events = POLLIN, .revents = 0 };
        int r = poll(&p, 1, poll_ms > 0 ? 250 : -1);
        if (r == 0) {
            waited += 250;
            if (poll_ms > 0 && waited >= poll_ms) return 0;
            continue;
        }
        if (r < 0) return -1;
        u8 b;
        if (read(fd, &b, 1) != 1) continue;
        win[0] = win[1]; win[1] = win[2]; win[2] = win[3]; win[3] = b;
        matched = 0;
        for (unsigned k = 4; k > 0; k--) {
            if (win[4 - k] == MAGIC[0]) {
                unsigned j;
                for (j = 1; j < k; j++)
                    if (win[4 - k + j] != MAGIC[j]) break;
                if (j == k) { matched = k; break; }
            }
        }
    }
    memcpy(rx_buf, MAGIC, 4);
    if (read_full(fd, rx_buf + 4, BASE_HEADER_LEN - 4) < 0) return -1;
    u32 total = rd32(rx_buf, 12);
    u32 poff  = rd32(rx_buf, 48);
    u32 plen  = rd32(rx_buf, 52);
    if (total < BASE_HEADER_LEN || total > RX_BUF_LEN || poff + plen != total || poff < BASE_HEADER_LEN)
        return -1;
    if (read_full(fd, rx_buf + BASE_HEADER_LEN, total - BASE_HEADER_LEN) < 0) return -1;
    return (int)total;
}

#define HELLO_PAYLOAD_LEN 56
#define FEAT_BIDIRECTIONAL_REQUESTS 0x1ull

static void encode_hello(u8 *frame, u64 epoch) {
    memset(frame, 0, BASE_HEADER_LEN + HELLO_PAYLOAD_LEN);
    memcpy(frame, MAGIC, 4);
    wr16(frame, 4, 1);
    wr16(frame, 6, 0);
    wr16(frame, 8, BASE_HEADER_LEN);
    wr16(frame, 10, FLAG_EVENT);
    wr32(frame, 12, BASE_HEADER_LEN + HELLO_PAYLOAD_LEN);
    wr16(frame, 16, MSG_HELLO);
    wr64(frame, 28, epoch);
    wr32(frame, 48, BASE_HEADER_LEN);
    wr32(frame, 52, HELLO_PAYLOAD_LEN);

    u8 *p = frame + BASE_HEADER_LEN;
    p[0] = 2;                                   /* role = GuestAgent */
    wr16(p, 2, 1);                              /* versions.min = 1.0 */
    wr16(p, 4, 0);
    wr16(p, 6, 1);                              /* versions.max = 1.1 */
    wr16(p, 8, 1);
    wr16(p, 10, 1);                             /* minimum_acceptable 1.0 */
    wr16(p, 12, 0);
    wr64(p, 16, epoch);
    wr64(p, 24, 0x4755455354414702ull);         /* "GUESTAG\x02" tag */
    wr64(p, 32, FEAT_BIDIRECTIONAL_REQUESTS);
    wr32(p, 40, 8192);                          /* max_message_len */
    wr16(p, 44, 16);                            /* max_pending */
    wr64(p, 48, 0x4E4F4E4345000003ull);         /* session_nonce */
}

int main(void) {
    {
        int c = open("/dev/console", O_WRONLY | O_NOCTTY);
        if (c >= 0) log_fd = c;
    }
    log_str("[GCP-CHILD] up pid=");
    /* reuse log_u64 for pid print */
    log_u64((u64)getpid());
    log_str("\n");

    int tty = open("/dev/ttyS0", O_RDWR | O_NOCTTY);
    if (tty < 0) {
        log_str("[GCP-CHILD] cannot open /dev/ttyS0; exiting\n");
        return 1;
    }
    struct termios t;
    if (tcgetattr(tty, &t) == 0) {
        cfmakeraw(&t);
        t.c_cc[VMIN] = 1;
        t.c_cc[VTIME] = 0;
        tcsetattr(tty, TCSANOW, &t);
    }

    /* Wait for the supervisor HELLO (bounded), then answer. epoch
       falls back to the session constant 1 exactly like vgcp_agent —
       a blind-but-valid HELLO still completes the seam. */
    u64 epoch = 1;
    int n = read_frame(tty, 20000);
    if (n > 0 && rd16(rx_buf, 16) == MSG_HELLO && (rd16(rx_buf, 10) & FLAG_EVENT)) {
        const u8 *pl = rx_buf + rd32(rx_buf, 48);
        epoch = rd64(pl, 16);
        log_str("[GCP-CHILD] supervisor HELLO: role=");
        log_u64(pl[0]);
        log_str(" epoch=");
        log_u64(epoch);
        log_str(" features=");
        log_hex(rd64(pl, 32));
        log_str("\n");
    } else if (n > 0) {
        log_str("[GCP-CHILD] first frame not HELLO; epoch=1\n");
    } else {
        log_str("[GCP-CHILD] no supervisor HELLO in 20s; answering epoch=1\n");
    }

    u8 frame[BASE_HEADER_LEN + HELLO_PAYLOAD_LEN];
    encode_hello(frame, epoch);
    ssize_t w = write(tty, frame, sizeof frame);
    log_str("[GCP-CHILD] guest HELLO sent bytes=");
    log_u64(w > 0 ? (u64)w : 0);
    log_str(" features=0x1 epoch=");
    log_u64(epoch);
    log_str("\n");

    /* Session body: nothing else is implemented host-side yet — idle
       on the tty so the port stays open and owned until init kills us.
       poll-with-timeout lets SIGTERM land promptly. */
    for (;;) {
        struct pollfd p = { .fd = tty, .events = POLLIN, .revents = 0 };
        poll(&p, 1, 5000);
        /* Any further inbound frame is drained+ignored here; the host
           side only tracks the HELLO-driven seam for now. */
        if (p.revents & POLLIN) {
            u8 scratch[256];
            (void)read(tty, scratch, sizeof scratch);
        }
    }
}
