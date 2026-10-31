/*
 * vgcp_agent.c — minimal guest-side GCP agent for the VeridianOS
 * linux-bridge (lane05). Runs as /init inside the guest initramfs.
 *
 * Freestanding static x86-64 binary (no libc): raw syscalls only, so the
 * initramfs needs nothing but this file plus device nodes for
 * /dev/console and /dev/ttyS0 (the emulated 16550 the SVM exit model
 * bridges to the host-side guest_control::channel).
 *
 * Protocol implemented (see docs/phase-11_5-gcp-guest-agent.md):
 *   0. Emit the payload userspace marker ("VeridianOS Linux guest init
 *      reached") — arms the host-side post-userspace exit grace so the
 *      session below gets ~40k exits of budget instead of the post-init
 *      16k window alone.
 *   1. Wait for the supervisor HELLO event frame on /dev/ttyS0
 *      (resyncing on the "VGCP" marker — the wire is shared with the
 *      guest console, so arbitrary text precedes/interleaves frames).
 *      Best-effort: if no decodable HELLO arrives the fallback epoch is
 *      1, which is the session epoch the host supervisor advertises, so
 *      the reply still satisfies the negotiation seam.
 *   2. Answer with a well-formed guest HELLO (role=GuestAgent, epoch
 *      echoed from the supervisor's frame, features per /vgcp-mode).
 *      This one frame is what drives the host channel
 *      HelloSent -> CapsExchanged -> Ready.
 *   3. Send one EXEC_COMMAND request (draft extension 0x8000) and report
 *      the response on the console: an INVALID_STATE transport refusal
 *      when the guest_exec bit was not negotiated, or the ENOSYS stub
 *      result when it was.
 *   4. Emit the shared payload-done marker so the run ends on the short
 *      drain bound instead of burning the whole userspace grace window.
 *
 * Modes (/vgcp-mode, default "exec"):
 *   exec    — advertise bidirectional_requests|guest_exec, send EXEC_COMMAND.
 *             Requires a host kernel built with `gcp-exec`: the feature-bit
 *             seam fails HELLO validation closed on unknown bits.
 *   noexec  — advertise bidirectional_requests only, send EXEC_COMMAND
 *             anyway → on-wire INVALID_STATE refusal (or silent refusal
 *             on a non-gcp-exec host). Safe on every guest-control build.
 *   late    — answer the HELLO only after ~500 exits of console output;
 *             pairs with the `gcp-deadline-demo` kernel feature to drive
 *             Timeout -> Failed then a refused late HELLO.
 *   silent  — never answer; Deadline-only peer (Timeout -> Failed).
 *
 * NOTE on log strings: the host stream decoder resynchronizes on the
 * 4-byte "VGCP" marker anywhere on this shared console wire, so agent
 * log lines deliberately never contain that literal — a text false
 * anchor costs the host a rejected scan per occurrence (counted noise,
 * never fatal, but it muddies the resync accounting).
 */

typedef unsigned long  u64;
typedef unsigned int   u32;
typedef unsigned short u16;
typedef unsigned char  u8;
typedef long           i64;
typedef int            i32;
typedef unsigned long  usize;

/* ── raw syscalls (x86-64) ─────────────────────────────────────────── */

static long sys1(long n, long a)
{
    long r;
    __asm__ volatile("syscall" : "=a"(r) : "a"(n), "D"(a) : "rcx", "r11", "memory");
    return r;
}
static long sys3(long n, long a, long b, long c)
{
    long r;
    __asm__ volatile("syscall" : "=a"(r) : "a"(n), "D"(a), "S"(b), "d"(c) : "rcx", "r11", "memory");
    return r;
}

#define SYS_read        0
#define SYS_write       1
#define SYS_open        2
#define SYS_close       3
#define SYS_poll        7
#define SYS_ioctl       16
#define SYS_pause       34
#define SYS_nanosleep   35
#define SYS_reboot      169
#define SYS_exit_group  231

static long sys_read(int fd, void *buf, usize n)            { return sys3(SYS_read, fd, (long)buf, (long)n); }
static long sys_write(int fd, const void *buf, usize n)     { return sys3(SYS_write, fd, (long)buf, (long)n); }
static long sys_open(const char *p, int flags)              { return sys3(SYS_open, (long)p, flags, 0); }
static long sys_close(int fd)                               { return sys1(SYS_close, fd); }
static long sys_ioctl(int fd, unsigned long req, void *arg) { return sys3(SYS_ioctl, fd, (long)req, (long)arg); }

#define O_RDONLY   0
#define O_WRONLY   1
#define O_RDWR     2
#define O_NOCTTY   0400

struct pollfd { int fd; short events; short revents; };
#define POLLIN 1
static long sys_poll(struct pollfd *fds, unsigned int nfds, int timeout_ms)
{
    return sys3(SYS_poll, (long)fds, nfds, timeout_ms);
}

/* ── tiny mem/str helpers (no libc) ────────────────────────────────── */

static void *v_memset(void *d, int c, usize n)
{
    u8 *p = d;
    while (n--) *p++ = (u8)c;
    return d;
}
static void *v_memcpy(void *d, const void *s, usize n)
{
    u8 *p = d; const u8 *q = s;
    while (n--) *p++ = *q++;
    return d;
}
static usize v_strlen(const char *s)
{
    usize n = 0;
    while (s[n]) n++;
    return n;
}
/* buf starts with the mode keyword m and ends at whitespace/NUL. */
static int mode_is(const char *buf, const char *m)
{
    usize i = 0;
    while (m[i] && buf[i] == m[i]) i++;
    if (m[i] != 0)
        return 0;
    return buf[i] == 0 || buf[i] == '\n' || buf[i] == '\r' || buf[i] == ' ' || buf[i] == '\t';
}

/* ── LE field accessors ────────────────────────────────────────────── */

static u16 rd16(const u8 *p, usize off) { return (u16)(p[off] | (u16)(p[off + 1] << 8)); }
static u32 rd32(const u8 *p, usize off)
{
    return (u32)p[off] | ((u32)p[off + 1] << 8) | ((u32)p[off + 2] << 16) | ((u32)p[off + 3] << 24);
}
static u64 rd64(const u8 *p, usize off) { return (u64)rd32(p, off) | ((u64)rd32(p, off + 4) << 32); }
static void wr16(u8 *p, usize off, u16 v) { p[off] = (u8)v; p[off + 1] = (u8)(v >> 8); }
static void wr32(u8 *p, usize off, u32 v)
{
    p[off] = (u8)v; p[off + 1] = (u8)(v >> 8); p[off + 2] = (u8)(v >> 16); p[off + 3] = (u8)(v >> 24);
}
static void wr64(u8 *p, usize off, u64 v) { wr32(p, off, (u32)v); wr32(p, off + 4, (u32)(v >> 32)); }

/* ── console logging (fd 1 = /dev/console for init; else open it) ──── */

static int log_fd = 1;

static void log_str(const char *s)
{
    if (sys_write(log_fd, s, v_strlen(s)) < 0 && log_fd != 0)
        sys_write(0, s, v_strlen(s));
}
static void log_u64(u64 v)
{
    char buf[24];
    int i = 24;
    if (v == 0) { log_str("0"); return; }
    while (v) { buf[--i] = (char)('0' + v % 10); v /= 10; }
    sys_write(log_fd, buf + i, 24 - i);
}
static void log_hex(u64 v)
{
    char buf[16];
    int i = 16;
    log_str("0x");
    if (v == 0) { log_str("0"); return; }
    while (v) { int d = (int)(v & 15); buf[--i] = (char)(d < 10 ? '0' + d : 'a' + d - 10); v >>= 4; }
    sys_write(log_fd, buf + i, 16 - i);
}

/* ── ttyS0 raw mode ────────────────────────────────────────────────── */

/* kernel struct termios (x86-64, NCCS=19): 4 u32 + line + cc[19] = 36 B */
struct termios_min {
    u32 c_iflag, c_oflag, c_cflag, c_lflag;
    u8  c_line;
    u8  c_cc[19];
};
#define TCGETS 0x5401
#define TCSETS 0x5402   /* TCSANOW: apply now, keep queued input */
#define VMIN   6
#define VTIME  5

static int tty_raw(int fd)
{
    struct termios_min t;
    if (sys_ioctl(fd, TCGETS, &t) < 0)
        return -1;
    t.c_iflag = 0;                       /* no ICRNL/IXON/ISTRIP/INPCK */
    t.c_oflag = 0;                       /* no OPOST/ONLCR — binary out */
    t.c_cflag = (t.c_cflag & ~0x430u) | 0x30u | 0x100u; /* ~PARENB|CSTOPB|CSIZE|CRTSCTS -> CS8|CREAD */
    t.c_lflag = 0;                       /* no ICANON/ECHO/ISIG/IEXTEN */
    t.c_line  = 0;
    t.c_cc[VMIN]  = 1;                   /* read returns with >=1 byte */
    t.c_cc[VTIME] = 0;
    if (sys_ioctl(fd, TCSETS, &t) < 0)
        return -1;
    return 0;
}

/* ── VGCP frame plumbing ───────────────────────────────────────────── */

#define BASE_HEADER_LEN 64u
#define RX_BUF_LEN     4608u

static const u8 VGCP[4] = { 'V', 'G', 'C', 'P' };

#define FLAG_RESPONSE  0x0001u
#define FLAG_EVENT     0x0002u
#define FLAG_ACK       0x0004u
#define FLAG_EXTENSION 0x0010u

#define MSG_HELLO        1u
#define MSG_EXEC_COMMAND 0x8000u

#define FEAT_BIDIRECTIONAL_REQUESTS 0x1ull
#define FEAT_GUEST_EXEC             (1ull << 32)

#define STATUS_OK            0u
#define STATUS_INVALID_STATE 2u

static u8 rx_buf[RX_BUF_LEN];

/* Read exactly n bytes into buf (bounded read; 0 = ok, <0 = error/timeout). */
static int read_full(int fd, u8 *buf, usize n)
{
    usize got = 0;
    while (got < n) {
        long r = sys_read(fd, buf + got, n - got);
        if (r <= 0)
            return -1;
        got += (usize)r;
    }
    return 0;
}

/*
 * Read one complete VGCP frame into rx_buf with magic resync, like the
 * host-side StreamDecoder: garbage bytes are skipped until "VGCP" is
 * anchored, then header + payload are assembled. `poll_ms` bounds the
 * total wait (0 = wait forever). Returns frame length, 0 on timeout, -1
 * on structural impossibility (frame too big for the buffer).
 */
static int read_frame(int fd, int poll_ms)
{
    /* Phase 1: resync on the 4-byte magic. */
    u8 win[4] = { 0, 0, 0, 0 };
    unsigned matched = 0;
    long waited = 0;
    while (matched < 4) {
        struct pollfd p = { fd, POLLIN, 0 };
        long r = sys_poll(&p, 1, poll_ms > 0 ? 250 : -1);
        if (r == 0) {
            waited += 250;
            if (poll_ms > 0 && waited >= poll_ms)
                return 0;
            continue;
        }
        if (r < 0)
            return -1;
        u8 b;
        if (sys_read(fd, &b, 1) != 1)
            continue;
        win[0] = win[1]; win[1] = win[2]; win[2] = win[3]; win[3] = b;
        /* longest suffix of win that is a prefix of VGCP */
        matched = 0;
        for (unsigned k = 4; k > 0; k--) {
            if (win[4 - k] == VGCP[0]) {
                unsigned j;
                for (j = 1; j < k; j++)
                    if (win[4 - k + j] != VGCP[j])
                        break;
                if (j == k) { matched = k; break; }
            }
        }
    }
    v_memcpy(rx_buf, VGCP, 4);

    /* Phase 2: header (60 more bytes), then payload by total_len. */
    if (read_full(fd, rx_buf + 4, BASE_HEADER_LEN - 4) < 0)
        return -1;
    u32 total = rd32(rx_buf, 12);
    u32 poff  = rd32(rx_buf, 48);
    u32 plen  = rd32(rx_buf, 52);
    if (total < BASE_HEADER_LEN || total > RX_BUF_LEN || poff + plen != total || poff < BASE_HEADER_LEN)
        return -1;
    if (read_full(fd, rx_buf + BASE_HEADER_LEN, total - BASE_HEADER_LEN) < 0)
        return -1;
    return (int)total;
}

/* ── HELLO payload (56 B fixed) ────────────────────────────────────── */

#define HELLO_PAYLOAD_LEN 56

struct hello {
    u8  role;
    u64 epoch;
    u64 features;
    u64 instance_id;
    u64 session_nonce;
    u32 max_message_len;
    u16 max_pending;
};

static void encode_hello(u8 *frame, const struct hello *h)
{
    v_memset(frame, 0, BASE_HEADER_LEN + HELLO_PAYLOAD_LEN);
    v_memcpy(frame, VGCP, 4);
    wr16(frame, 4, 1);                              /* major */
    wr16(frame, 6, 0);                              /* minor: protocol floor */
    wr16(frame, 8, BASE_HEADER_LEN);                /* header_len */
    wr16(frame, 10, FLAG_EVENT);                    /* flags */
    wr32(frame, 12, BASE_HEADER_LEN + HELLO_PAYLOAD_LEN);
    wr16(frame, 16, MSG_HELLO);
    /* request_id = 0 (event), service_id = 0, status = OK */
    wr64(frame, 28, h->epoch);
    wr32(frame, 48, BASE_HEADER_LEN);
    wr32(frame, 52, HELLO_PAYLOAD_LEN);

    u8 *p = frame + BASE_HEADER_LEN;
    p[0] = h->role;                                 /* 2 = GuestAgent */
    wr16(p, 2, 1);                                  /* versions.min  = 1.0 */
    wr16(p, 4, 0);
    wr16(p, 6, 1);                                  /* versions.max  = 1.1 */
    wr16(p, 8, 1);
    wr16(p, 10, 1);                                 /* minimum_acceptable 1.0 */
    wr16(p, 12, 0);
    wr64(p, 16, h->epoch);
    wr64(p, 24, h->instance_id);
    wr64(p, 32, h->features);
    wr32(p, 40, h->max_message_len);
    wr16(p, 44, h->max_pending);
    wr64(p, 48, h->session_nonce);
}

/* Decode only what the agent needs from a peer HELLO payload. */
static void decode_hello_fields(const u8 *payload, struct hello *h)
{
    h->role            = payload[0];
    h->epoch           = rd64(payload, 16);
    h->instance_id     = rd64(payload, 24);
    h->features        = rd64(payload, 32);
    h->max_message_len = rd32(payload, 40);
    h->max_pending     = rd16(payload, 44);
    h->session_nonce   = rd64(payload, 48);
}

/* ── EXEC_COMMAND request (draft extension, 0x8000) ────────────────── */

#define EXEC_PREFIX_LEN 24

static usize encode_exec_command(u8 *frame, u64 request_id, u64 epoch,
                                 u64 token, const char *arg0)
{
    u32 arg0_len = (u32)v_strlen(arg0);
    u32 argv_len = 2 + arg0_len;
    u32 plen = EXEC_PREFIX_LEN + argv_len;

    v_memset(frame, 0, BASE_HEADER_LEN + plen);
    v_memcpy(frame, VGCP, 4);
    wr16(frame, 4, 1);
    wr16(frame, 6, 1);                              /* negotiated minor */
    wr16(frame, 8, BASE_HEADER_LEN);
    wr16(frame, 10, FLAG_EXTENSION);                /* request shape */
    wr32(frame, 12, BASE_HEADER_LEN + plen);
    wr16(frame, 16, MSG_EXEC_COMMAND);
    wr64(frame, 20, request_id);
    wr64(frame, 28, epoch);
    wr32(frame, 48, BASE_HEADER_LEN);
    wr32(frame, 52, plen);

    u8 *p = frame + BASE_HEADER_LEN;
    wr64(p, 0, token);                              /* exec_token */
    wr32(p, 8, 1);                                  /* flags: STDOUT */
    wr32(p, 12, 5000);                              /* timeout_ms */
    wr16(p, 16, 1);                                 /* arg_count */
    wr32(p, 20, argv_len);
    wr16(p, 24, (u16)arg0_len);
    v_memcpy(p + 26, arg0, arg0_len);
    return BASE_HEADER_LEN + plen;
}

/* ── payload contract markers (watched by the host smoke loop) ─────── */

/* "VeridianOS Linux guest init reached" — LINUX_USERSPACE_MARKER. */
static const char USERSPACE_MARKER[] =
    "VeridianOS Linux guest init reached\n";
/* "lane04 deep-init sequence complete" — LINUX_PAYLOAD_DONE_MARKER: the
 * shared 'payload finished' contract; emitting it ends the run after a
 * short drain window instead of an idle grace timeout. */
static const char PAYLOAD_DONE_MARKER[] =
    "lane04 deep-init sequence complete\n";

/* ── modes ─────────────────────────────────────────────────────────── */

#define MODE_EXEC   0   /* advertise guest_exec, send EXEC_COMMAND      */
#define MODE_NOEXEC 1   /* advertise base only, send EXEC_COMMAND       */
#define MODE_LATE   2   /* delayed HELLO answer (deadline demo)         */
#define MODE_SILENT 3   /* never answer (deadline demo)                 */

static int read_mode(void)
{
    char buf[16];
    v_memset(buf, 0, sizeof buf);
    int fd = sys_open("/vgcp-mode", O_RDONLY);
    if (fd >= 0) {
        sys_read(fd, buf, sizeof(buf) - 1);
        sys_close(fd);
        if (mode_is(buf, "noexec")) return MODE_NOEXEC;
        if (mode_is(buf, "late"))   return MODE_LATE;
        if (mode_is(buf, "silent")) return MODE_SILENT;
    }
    return MODE_EXEC;
}

/* Burn ~n VM-exits through the UART (one exit per THR byte). */
static void burn_exits(unsigned n)
{
    static const char dots[] =
        "................................................................"
        "................................................................";
    while (n) {
        unsigned chunk = n > sizeof(dots) - 1 ? sizeof(dots) - 1 : n;
        sys_write(log_fd, dots, chunk);
        n -= chunk;
    }
}

#ifndef VGCP_FIXTURE_MAIN
static void run(void) __attribute__((noreturn, used));

/*
 * ELF entry point. The guest kernel jumps here with rsp == 0 (mod 16)
 * and argc/argv on the stack — the *process-entry* ABI. GCC, however,
 * compiles every ordinary function assuming the *post-call* ABI state
 * (rsp == 8 mod 16 at entry, because call pushed a return address), and
 * under -O2 it freely emits aligned SSE spills (movaps) relative to
 * rsp. Entering C straight from the kernel therefore leaves the frame
 * off by 8 and the first movaps #GP-faults (observed live: traps:
 * init[1] general protection fault -> panic Attempted to kill init!).
 * A naked asm stub realigns rsp and does a real call into the actual
 * body, restoring the ABI state GCC expects.
 */
__asm__(
    ".text\n"
    ".globl _start\n"
    "_start:\n"
    "\tand $-16, %rsp\n"
    "\txor %ebp, %ebp\n"
    "\tcall run\n"
    "\tud2");

static void run(void)
{
    int mode = read_mode();
    static const char *names[] = { "exec", "noexec", "late", "silent" };

    /* Console may already be fd 1 (kernel opens /dev/console for init
     * when the node exists); make sure something receives the log. */
    {
        int c = sys_open("/dev/console", O_WRONLY | O_NOCTTY);
        if (c >= 0)
            log_fd = c;
    }
    /* Payload contract marker first — arms the host-side post-userspace
     * exit grace window before any negotiation work begins. */
    log_str("\n");
    log_str(USERSPACE_MARKER);
    log_str("[GCP] agent up mode=");
    log_str(names[mode]);
    log_str("\n");

    int tty = sys_open("/dev/ttyS0", O_RDWR | O_NOCTTY);
    if (tty < 0) {
        log_str("[GCP] FATAL: cannot open /dev/ttyS0\n");
        for (;;) sys1(SYS_pause, 0);
    }
    if (tty_raw(tty) < 0)
        log_str("[GCP] warn: termios raw failed (continuing)\n");

    if (mode == MODE_LATE) {
        log_str("[GCP] late mode: burning ~500 exits before HELLO\n");
        burn_exits(500);
    }

    struct hello peer;
    v_memset(&peer, 0, sizeof peer);

    if (mode != MODE_SILENT) {
        /* Bounded wait for the supervisor HELLO. The host arms it when
         * the kernel-side "Run /init" marker lands; the guest serial
         * driver drains it via IRQ4 into the tty buffer, typically
         * before this process runs. If it never decodes we still answer
         * with epoch=1 — the supervisor's session epoch — because a
         * blind-but-valid HELLO is all the seam needs for Ready. */
        int n = read_frame(tty, 4000);
        if (n > 0
            && rd16(rx_buf, 16) == MSG_HELLO
            && (rd16(rx_buf, 10) & FLAG_EVENT)) {
            decode_hello_fields(rx_buf + rd32(rx_buf, 48), &peer);
            log_str("[GCP] supervisor HELLO: role=");
            log_u64(peer.role);
            log_str(" epoch=");
            log_u64(peer.epoch);
            log_str(" features=");
            log_hex(peer.features);
            log_str(" max_msg=");
            log_u64(peer.max_message_len);
            log_str("\n");
        } else if (n > 0) {
            log_str("[GCP] first frame not HELLO; using binding epoch\n");
        } else {
            log_str("[GCP] no HELLO received; answering epoch=1\n");
            peer.epoch = 1;
        }
    }

    if (mode != MODE_SILENT) {
        /* Guest HELLO: role=GuestAgent, epoch echoed, features per mode. */
        u8 frame[BASE_HEADER_LEN + HELLO_PAYLOAD_LEN];
        struct hello me = {
            .role = 2,
            .epoch = peer.epoch ? peer.epoch : 1,
            .features = FEAT_BIDIRECTIONAL_REQUESTS
                      | (mode == MODE_EXEC ? FEAT_GUEST_EXEC : 0),
            .instance_id = 0x4755455354414701ull,   /* "GUESTAG\x01" tag */
            .session_nonce = 0x4E4F4E4345000002ull,
            .max_message_len = 8192,
            .max_pending = 16,
        };
        encode_hello(frame, &me);
        sys_write(tty, frame, sizeof frame);
        log_str("[GCP] guest HELLO sent: features=");
        log_hex(me.features);
        log_str(" epoch=");
        log_u64(me.epoch);
        log_str("\n");
    }

    if (mode == MODE_EXEC || mode == MODE_NOEXEC) {
        /* Minimal extension handling: one EXEC_COMMAND request, then
         * report the on-wire disposition. */
        u8 frame[256];
        const u64 req_id = 0x1eafc001ull;
        const u64 token  = 0xa1e70001ull;
        u64 epoch = peer.epoch ? peer.epoch : 1;
        usize len = encode_exec_command(frame, req_id, epoch, token,
                                        "/sbin/vgcp-nop");
        sys_write(tty, frame, len);
        log_str("[GCP] EXEC_COMMAND sent: req=");
        log_hex(req_id);
        log_str(" token=");
        log_hex(token);
        log_str(" bytes=");
        log_u64(len);
        log_str("\n");

        int n = read_frame(tty, 6000);
        if (n > 0) {
            u16 type   = rd16(rx_buf, 16);
            u16 flags  = rd16(rx_buf, 10);
            u64 rid    = rd64(rx_buf, 20);
            u32 status = rd32(rx_buf, 44);
            u32 poff   = rd32(rx_buf, 48);
            u32 plen   = rd32(rx_buf, 52);
            log_str("[GCP] response: type=");
            log_hex(type);
            log_str(" flags=");
            log_hex(flags);
            log_str(" req=");
            log_hex(rid);
            log_str(" status=");
            log_u64(status);
            log_str(" plen=");
            log_u64(plen);
            if (type == MSG_EXEC_COMMAND
                && flags == (FLAG_EXTENSION | FLAG_RESPONSE | FLAG_ACK)
                && status == STATUS_OK && plen == 32) {
                const u8 *r = rx_buf + poff;
                log_str(" result{token=");
                log_hex(rd64(r, 0));
                log_str(" exit=");
                if (rd32(r, 8) == 0xffffffffu) log_str("-1");
                else log_u64(rd32(r, 8));
                log_str(" term=");
                log_u64(rd16(r, 12));
                log_str(" errno=");
                log_u64(rd32(r, 16));
                log_str("}");
            } else if (status == STATUS_INVALID_STATE) {
                log_str(" (INVALID_STATE refusal)");
            }
            log_str("\n");
        } else {
            log_str("[GCP] no response frame (silent refusal / feature off)\n");
        }
    }

    log_str("[GCP] session done; idling\n");
    /* Shared payload-done contract: tells the host smoke loop the
     * payload finished so the VM stops on the short drain bound. */
    log_str(PAYLOAD_DONE_MARKER);
    for (;;)
        sys1(SYS_pause, 0);
}
#else
/* Fixture generator (hosted build): emits the exact guest HELLO frame
 * bytes this agent would put on the wire for the requested mode, so a
 * host-side test can feed *real agent output* into GuestChannel::feed_rx
 * rather than a Rust-side re-encode. Usage:
 *   gcc -O2 -DVGCP_FIXTURE_MAIN -o gen vgcp_agent.c && ./gen noexec > hello.bin
 */
int main(int argc, char **argv)
{
    extern long write(int, const void *, unsigned long);
    int mode = MODE_EXEC;
    if (argc > 1) {
        if (mode_is(argv[1], "noexec")) mode = MODE_NOEXEC;
        else if (mode_is(argv[1], "late")) mode = MODE_LATE;
        else if (mode_is(argv[1], "silent")) mode = MODE_SILENT;
    }
    if (argc > 2 && mode_is(argv[2], "exec-cmd")) {
        u8 eframe[256];
        usize elen = encode_exec_command(eframe, 0x1eafc001ull, 1,
                                         0xa1e70001ull, "/sbin/vgcp-nop");
        write(1, eframe, elen);
        return 0;
    }
    u8 frame[BASE_HEADER_LEN + HELLO_PAYLOAD_LEN];
    struct hello me = {
        .role = 2,
        .epoch = 1,                     /* GCP_SESSION_EPOCH */
        .features = FEAT_BIDIRECTIONAL_REQUESTS
                  | (mode == MODE_EXEC ? FEAT_GUEST_EXEC : 0),
        .instance_id = 0x4755455354414701ull,
        .session_nonce = 0x4E4F4E4345000002ull,
        .max_message_len = 8192,
        .max_pending = 16,
    };
    encode_hello(frame, &me);
    write(1, frame, sizeof frame);
    return 0;
}
#endif
