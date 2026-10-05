/* Two real Linux CPUs share a reserved /dev/mem door page. Only the parent
 * emits UART text; port 0x507 marks checked lock acquisitions on either CPU.
 * No successful census is printed before its affinity/syscall/data checks. */
#include "w25-proc-uart.h"

#define DOOR 0x06000000UL
#define ROUNDS 24
struct page {
    volatile unsigned lock, turn, count, writes[2], cpu[2], ready, gate, error, done;
};
static volatile struct page *door;
static volatile unsigned *futex_gate;
static unsigned stage;
static long last_rc;

static long sc6(long nr, unsigned long a, unsigned long b, unsigned long c,
                unsigned long d, unsigned long e, unsigned long f)
{
    long ret;
    register unsigned long r10 __asm__("r10") = d;
    register unsigned long r8 __asm__("r8") = e;
    register unsigned long r9 __asm__("r9") = f;
    __asm__ volatile("syscall" : "=a"(ret) : "a"(nr), "D"(a), "S"(b), "d"(c),
        "r"(r10), "r"(r8), "r"(r9) : "rcx", "r11", "memory");
    return ret;
}
static void mark(unsigned value)
{
    __asm__ volatile("outl %0,%1" :: "a"(value), "Nd"((unsigned short)0x507) : "memory");
}
static unsigned idle(void)
{
    unsigned value;
    __asm__ volatile("inl %1,%0" : "=a"(value) : "Nd"((unsigned short)0x506) : "memory");
    return value;
}
static int pin(unsigned cpu)
{
    unsigned long mask = 1UL << cpu;
    unsigned observed = 99;
    last_rc = w25_sc3(203, 0, sizeof mask, (unsigned long)&mask);
    if (last_rc != 0) return 0;
    last_rc = w25_sc3(309, (unsigned long)&observed, 0, 0);
    if (last_rc != 0 || observed != cpu) return 0;
    door->cpu[cpu] = observed;
    last_rc = w25_ioperm(0x506, 5, 1);
    return last_rc == 0;
}
static int work(unsigned cpu)
{
    for (unsigned i = 0; i < ROUNDS; ++i) {
        unsigned spins = 0;
        while (__atomic_load_n(&door->turn, __ATOMIC_ACQUIRE) != cpu) {
            if (++spins > 10000000 || door->error) return 0;
            if ((spins & 255) == 0) (void)idle();
            __asm__ volatile("pause");
        }
        while (__atomic_exchange_n(&door->lock, 1, __ATOMIC_ACQUIRE)) __asm__ volatile("pause");
        unsigned observed = 99;
        if (w25_sc3(309, (unsigned long)&observed, 0, 0) != 0 || observed != cpu) {
            door->error = 1;
            __atomic_store_n(&door->lock, 0, __ATOMIC_RELEASE);
            return 0;
        }
        ++door->count;
        ++door->writes[cpu];
        mark(((i + 1) << 16) | cpu);
        __atomic_store_n(&door->lock, 0, __ATOMIC_RELEASE);
        __atomic_store_n(&door->turn, cpu ^ 1, __ATOMIC_RELEASE);
    }
    return 1;
}
static void fail(void)
{
    if (door && !door->error) door->error = 1;
    char line[96] = "ext-smp-concurrency FAIL stage=";
    unsigned at = 31;
    line[at++] = '0' + stage / 10;
    line[at++] = '0' + stage % 10;
    const char *prefix = " rc=0x";
    while (*prefix) line[at++] = *prefix++;
    for (int shift = 60; shift >= 0; shift -= 4) line[at++] = "0123456789abcdef"[((unsigned long)last_rc >> shift) & 15];
    prefix = " error=0x";
    while (*prefix) line[at++] = *prefix++;
    unsigned error = door ? door->error : 0;
    for (int shift = 28; shift >= 0; shift -= 4) line[at++] = "0123456789abcdef"[(error >> shift) & 15];
    line[at++] = '\n'; line[at] = 0;
    w25_mark(line);
    for (;;) w25_sc0(W25_SYS_pause);
}
void _start(void)
{
    stage = 1;
    long fd = w25_open("/dev/mem", O_RDWR | 0x101000, 0);
    last_rc = fd;
    if (fd < 0) fail();
    stage = 2;
    long mapping = sc6(9, 0, 4096, 3, 1, fd, DOOR);
    last_rc = mapping;
    if ((unsigned long)mapping >= (unsigned long)-4095) fail();
    door = (volatile struct page *)mapping;
    for (unsigned i = 0; i < sizeof *door / sizeof(unsigned); ++i) ((volatile unsigned *)door)[i] = 0;
    stage = 3;
    if (!pin(0)) fail();
    stage = 4;
    long lapic = sc6(9, 0, 4096, 3, 1, fd, 0xfee00000UL);
    last_rc = lapic;
    if ((unsigned long)lapic >= (unsigned long)-4095) fail();
    stage = 10;
    long barrier = sc6(9, 0, 4096, 3, 0x21, -1UL, 0);
    last_rc = barrier;
    if ((unsigned long)barrier >= (unsigned long)-4095) fail();
    futex_gate = (volatile unsigned *)barrier;
    *futex_gate = 0;
    stage = 5;
    long child = w25_sc0(W25_SYS_fork);
    last_rc = child;
    if (child < 0) fail();
    if (child == 0) {
        if (!pin(1)) { door->error = 0x1000 | ((unsigned)-last_rc & 0x7ff); w25_sc1(W25_SYS_exit_group, 1); }
        /* Keep this wait's wake source unambiguous: mask only CPU 1's
         * local timer before parking. Its ordinary IPI remains enabled. */
        volatile unsigned *local_apic = (volatile unsigned *)lapic;
        local_apic[0x320 / 4] = local_apic[0x320 / 4] | (1U << 16);
        __atomic_store_n(&door->ready, 1, __ATOMIC_RELEASE);
        while (__atomic_load_n(futex_gate, __ATOMIC_ACQUIRE) == 0) {
            long rc = sc6(202, (unsigned long)futex_gate, 0, 0, 0, 0, 0);
            if (rc != 0 && rc != -11 && rc != -4) { door->error = 0x2000 | ((unsigned)-rc & 0x7ff); break; }
        }
        if (!door->error && work(1)) __atomic_store_n(&door->done, 1, __ATOMIC_RELEASE);
        else if (!door->error) door->error = 1;
        w25_sc1(W25_SYS_exit_group, door->error);
        for (;;) {}
    }
    stage = 6;
    volatile unsigned *apic = (volatile unsigned *)lapic;
    unsigned bsp_timer_lvt = apic[0x320 / 4];
    /* Prevent BSP timer preemption from sending a scheduler IPI between
     * the checked idle reply and our explicit ICR store. The BSP continues
     * its user instruction stream; restore its timer immediately below. */
    apic[0x320 / 4] = bsp_timer_lvt | (1U << 16);
    unsigned polls = 0;
    unsigned quiet = 0;
    for (;;) {
        /* Always cross an exit boundary, including before ready is set.
         * Otherwise a short pure spin can exhaust its bound before the
         * exit-granularity scheduler ever runs the child's instruction stream. */
        unsigned parked = idle();
        /* Masking a timer does not discard an earlier IRR occupant. Allow
         * that interrupt to finish before selecting the explicit wake edge. */
        quiet = door->ready && parked ? quiet + 1 : 0;
        if (quiet == 4) break;
        if (++polls > 200000 || door->error) fail();
    }
    /* Physical destination 1, shorthand none, fixed RESCHEDULE_VECTOR.
     * This ordinary guest ICR write occurs while the AP is at real HLT. */
    apic[0x310 / 4] = 1U << 24;
    __asm__ volatile("mfence" ::: "memory");
    apic[0x300 / 4] = 0xfd;
    apic[0x320 / 4] = bsp_timer_lvt;
    __atomic_store_n(&door->gate, 1, __ATOMIC_RELEASE);
    __atomic_store_n(futex_gate, 1, __ATOMIC_RELEASE);
    stage = 7;
    last_rc = sc6(202, (unsigned long)futex_gate, 1, 1, 0, 0, 0);
    if (last_rc != 1) fail();
    mark(0x46555831);
    stage = 8;
    if (!work(0)) fail();
    stage = 9;
    int status = -1;
    if (w25_sc4(61, child, (unsigned long)&status, 0, 0) != child || status != 0) fail();
    if (door->error || !door->done || door->count != 2 * ROUNDS
        || door->writes[0] != ROUNDS || door->writes[1] != ROUNDS
        || door->cpu[0] != 0 || door->cpu[1] != 1 || door->lock) fail();
    w25_mark("ext-smp-concurrency PASS page=06000000 bsp=24 ap=24 handoffs=48 cpu0=0 cpu1=1\n");
    mark(0x534d5000);
    for (;;) w25_sc0(W25_SYS_pause);
}
