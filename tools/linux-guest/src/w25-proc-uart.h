/* w25-proc-uart.h -- the shared raw-syscall + COM1 evidence door
 * for the w25-process-lifecycle persona binaries. Every persona
 * is -nostdlib (the lane's payload budget is the radix-12 window,
 * 4096 slots: bzImage + initramfs must fit 16 MiB, so a glibc
 * static persona cannot ship): the whole persona is direct
 * x86_64 syscalls + ioperm-driven COM1 bytes, byte-identical
 * semantics to the glibc personas other lanes carry.
 *
 * Emit path: com1_raw (ioperm + THR-empty poll + outb) is the
 * ONLY door -- the w19p discipline. /dev/console writes double
 * the byte stream onto the same UART and the carrier's [guest]
 * line assembler merges the two writes byte-interleaved. To
 * keep the raw stream single-writer, init mutes kernel printk
 * and drops the console tty's RX echo BEFORE the first marker
 * (the leg stages input scripts into the UART; echo-off leaves
 * those bytes queued-and-quiet) -- the same ordering
 * w25-blk-init.c uses.
 *
 * Every marker is one WHOLE line built in a buffer and emitted
 * in a single com1_raw pass: a fragment-level emit is a second
 * interleave window for any straggler byte on the UART.
 */
#ifndef W25_PROC_UART_H
#define W25_PROC_UART_H

#define O_RDONLY     00000000
#define O_WRONLY     00000001
#define O_RDWR       00000002
#define O_NOCTTY     00000400
#define O_NONBLOCK   00004000

#define WNOHANG      1

#define W25_TCGETS   0x5401
#define W25_TCSETS   0x5402
/* ECHO|ECHOE|ECHOK|ECHONL -- the blkinit echo-off mask. */
#define W25_ECHOMASK 0x78

/* asm-generic termios: 4 c_*flag u32, c_line u8, c_cc[19],
 * c_ispeed/c_ospeed u32 -- 36 bytes total. */
struct w25_termios {
    unsigned int c_iflag;
    unsigned int c_oflag;
    unsigned int c_cflag;
    unsigned int c_lflag;
    unsigned char c_line;
    unsigned char c_cc[19];
    unsigned int c_ispeed;
    unsigned int c_ospeed;
};

struct w25_timespec {
    long tv_sec;
    long tv_nsec;
};

static inline long w25_sc0(long nr)
{
    long r;
    __asm__ volatile("syscall" : "=a"(r) : "a"(nr)
                     : "rcx", "r11", "memory");
    return r;
}

static inline long w25_sc1(long nr, unsigned long a1)
{
    long r;
    __asm__ volatile("syscall" : "=a"(r) : "a"(nr), "D"(a1)
                     : "rcx", "r11", "memory");
    return r;
}

static inline long w25_sc2(long nr, unsigned long a1, unsigned long a2)
{
    long r;
    __asm__ volatile("syscall" : "=a"(r) : "a"(nr), "D"(a1), "S"(a2)
                     : "rcx", "r11", "memory");
    return r;
}

static inline long w25_sc3(long nr, unsigned long a1, unsigned long a2,
                           unsigned long a3)
{
    long r;
    __asm__ volatile("syscall" : "=a"(r) : "a"(nr), "D"(a1), "S"(a2),
                                       "d"(a3)
                     : "rcx", "r11", "memory");
    return r;
}

static inline long w25_sc4(long nr, unsigned long a1, unsigned long a2,
                           unsigned long a3, unsigned long a4)
{
    long r;
    register unsigned long r4 __asm__("r10") = a4;
    __asm__ volatile("syscall" : "=a"(r) : "a"(nr), "D"(a1), "S"(a2),
                                       "d"(a3), "r"(r4)
                     : "rcx", "r11", "memory");
    return r;
}

static inline long w25_sc5(long nr, unsigned long a1, unsigned long a2,
                           unsigned long a3, unsigned long a4,
                           unsigned long a5)
{
    long r;
    register unsigned long r4 __asm__("r10") = a4;
    register unsigned long r5 __asm__("r8") = a5;
    __asm__ volatile("syscall" : "=a"(r) : "a"(nr), "D"(a1), "S"(a2),
                                       "d"(a3), "r"(r4), "r"(r5)
                     : "rcx", "r11", "memory");
    return r;
}

/* syscalls the persona uses (x86_64 table order) */
#define W25_SYS_read       0
#define W25_SYS_write      1
#define W25_SYS_open       2
#define W25_SYS_close      3
#define W25_SYS_ioctl      16
#define W25_SYS_pipe       22
#define W25_SYS_dup2       33
#define W25_SYS_pause      34
#define W25_SYS_nanosleep  35
#define W25_SYS_getpid     39
#define W25_SYS_fork       57
#define W25_SYS_execve     59
#define W25_SYS_wait4      61
#define W25_SYS_getppid    110
#define W25_SYS_mount      165
#define W25_SYS_ioperm     173
#define W25_SYS_exit_group 231

static long w25_ioperm(unsigned long from, unsigned long num, int on)
{
    return w25_sc3(W25_SYS_ioperm, from, num, (unsigned long)on);
}

static long w25_open(const char *path, int flags, int mode)
{
    return w25_sc3(W25_SYS_open, (unsigned long)path,
                   (unsigned long)flags, (unsigned long)mode);
}

static long w25_read(int fd, char *s, unsigned long n)
{
    return w25_sc3(W25_SYS_read, (unsigned long)fd,
                   (unsigned long)s, n);
}

static long w25_write(int fd, const char *s, unsigned long n)
{
    return w25_sc3(W25_SYS_write, (unsigned long)fd,
                   (unsigned long)s, n);
}

static long w25_pipe(int *fds)
{
    return w25_sc1(W25_SYS_pipe, (unsigned long)fds);
}

static long w25_dup2(int oldfd, int newfd)
{
    return w25_sc2(W25_SYS_dup2, (unsigned long)oldfd,
                   (unsigned long)newfd);
}

static long w25_close(int fd)
{
    return w25_sc1(W25_SYS_close, (unsigned long)fd);
}

static long w25_ioctl(int fd, unsigned long cmd, void *arg)
{
    return w25_sc3(W25_SYS_ioctl, (unsigned long)fd, cmd,
                   (unsigned long)arg);
}

static long w25_mount(const char *src, const char *dst,
                      const char *fstype, unsigned long flags)
{
    return w25_sc5(W25_SYS_mount, (unsigned long)src,
                   (unsigned long)dst, (unsigned long)fstype, flags, 0);
}

static long w25_fork(void)
{
    return w25_sc0(W25_SYS_fork);
}

static long w25_execve(const char *path, char *const *argv,
                       char *const *envp)
{
    return w25_sc3(W25_SYS_execve, (unsigned long)path,
                   (unsigned long)argv, (unsigned long)envp);
}

static long w25_wait4(long pid, int *status, int flags)
{
    return w25_sc4(W25_SYS_wait4, (unsigned long)pid,
                   (unsigned long)status, (unsigned long)flags, 0);
}

static long w25_getpid(void)
{
    return w25_sc0(W25_SYS_getpid);
}

static long w25_getppid(void)
{
    return w25_sc0(W25_SYS_getppid);
}

static long w25_nanosleep(long sec, long nsec)
{
    struct w25_timespec ts;
    ts.tv_sec = sec;
    ts.tv_nsec = nsec;
    return w25_sc2(W25_SYS_nanosleep, (unsigned long)&ts, 0);
}

static long w25_pause(void)
{
    return w25_sc0(W25_SYS_pause);
}

static void w25_exit_group(int code)
{
    w25_sc1(W25_SYS_exit_group, (unsigned long)code);
    __builtin_unreachable();
}

/* ioport in/out -- valid only after a successful ioperm claim. */
static inline void w25_outb(unsigned char v, unsigned short port)
{
    __asm__ volatile("outb %0,%1" :: "a"(v), "Nd"(port));
}

static inline unsigned char w25_inb(unsigned short port)
{
    unsigned char v;
    __asm__ volatile("inb %1,%0" : "=a"(v) : "Nd"(port));
    return v;
}

/* Emit the marker raw on COM1 with ioperm -- reaches the carrier's
 * serial log regardless of the tty/console plumbing state (the
 * whole point of the park-side evidence: a console path the
 * persona never plumbed cannot hide the line). COM1-raw ONLY:
 * mirroring to /dev/console doubles the byte stream onto the
 * same UART and the carrier's [guest] line assembler merges the
 * two writes byte-interleaved (the w19p discipline). */
static void w25_com1_raw(const char *s)
{
    int spin;
    if (w25_ioperm(0x3f8, 8, 1) != 0)
        return;
    while (*s) {
        spin = 1 << 18;
        while ((w25_inb(0x3f8 + 5) & 0x20) == 0 && --spin)
            ;
        w25_outb((unsigned char)*s++, 0x3f8);
    }
    w25_ioperm(0x3f8, 8, 0);
}

/* One whole marker line, COM1 raw only. */
static void w25_mark(const char *s)
{
    w25_com1_raw(s);
}

/* Whole-line builder: markers assemble in a buffer and emit in
 * ONE com1_raw pass so a fragment-level emit cannot open a
 * second interleave window on the UART. */
#define W25_LN_MAX 240
struct w25_ln {
    char b[W25_LN_MAX];
    int n;
};

static void w25_ln_reset(struct w25_ln *l)
{
    l->n = 0;
}

static void w25_ln_str(struct w25_ln *l, const char *s)
{
    while (*s && l->n < W25_LN_MAX - 2)
        l->b[l->n++] = *s++;
}

static void w25_ln_u32(struct w25_ln *l, unsigned long v)
{
    char t[16];
    int i = 0;
    if (v == 0) {
        if (l->n < W25_LN_MAX - 2)
            l->b[l->n++] = '0';
        return;
    }
    while (v) {
        t[i++] = (char)('0' + (v % 10));
        v /= 10;
    }
    while (i && l->n < W25_LN_MAX - 2)
        l->b[l->n++] = t[--i];
}

static void w25_ln_hex8(struct w25_ln *l, unsigned long v)
{
    int i;
    for (i = 7; i >= 0 && l->n < W25_LN_MAX - 2; i--) {
        unsigned d = (unsigned)(v >> (4 * i)) & 0xf;
        l->b[l->n++] = (char)(d < 10 ? '0' + d : 'a' + d - 10);
    }
}

/* Terminate the line and emit it in one pass. */
static void w25_ln_flush(struct w25_ln *l)
{
    l->b[l->n++] = '\n';
    l->b[l->n] = 0;
    w25_mark(l->b);
    l->n = 0;
}

#endif /* W25_PROC_UART_H */
