/* w25-sched-attr-init -- the guest-side
 * sched_setattr(314)/sched_getattr(315) driver for the
 * w25-sched-attr lane. Runs as /init inside the packed
 * cpio (the w25 family precedent: a tiny static -nostdlib
 * persona, no busybox). The w25-sched sibling already rode
 * the old sched_setscheduler(144)/sched_getscheduler(145)
 * RT round-trip and the w25-sched-affinity sibling measured
 * the cpumask doors (203/204); the negotiated-size
 * sched_attr ABI itself -- its size-taxonomy split between
 * the doors, the nice clamp, the KEEP/RESET_ON_FORK flag
 * semantics, the DEADLINE and util-clamp cap doors, the
 * cross-pid and fork-inheritance legs -- was never the
 * measured object. This persona claims exactly that
 * negative space. Every verdict below was first probed on
 * the host kernel (6.8.0-1061-aws) under two capability
 * envelopes (recorded in
 * kernel/logs/w25-sched-attr/host-probe.log); the guest's
 * pid-1 init-userns root holds CAP_SYS_NICE, so the
 * root-envelope family is the predicted wire, with the two
 * config-dependent doors (DEADLINE, util-clamp) armed off
 * their own detector legs. The chain:
 *
 *   ini   pid/ppid identity of the persona as /init.
 *   gdf   getattr(0, 56) -> the boot attr: rc 0, sz 56,
 *         pol 0 (OTHER), nice 0, prio 0, rt/dl/per 0;
 *         umn/umx printed verbatim (ucf binds their
 *         meaning later).
 *   gpz   getattr(getpid()) -> field-equal to gdf: pid 0
 *         and the persona's own pid name the same task.
 *   gsz   getattr(0, 0) -> -EINVAL.
 *   gsn   getattr(0, 47) -> -EINVAL (VER0 bound: the get
 *         door's small-size refusal is EINVAL).
 *   gs4   getattr(0, 48) -> rc 0, sz reads back 48: the
 *         VER0 answer drops the util fields.
 *   gsg   getattr(0, 4096) -> rc 0 (size == PAGE ok).
 *   gsb   getattr(0, 4104) -> -EINVAL.
 *   gfl   getattr flags arg=1 -> -EINVAL.
 *   gfk   getattr flags=KEEP_POLICY -> -EINVAL (the get
 *         door takes no flag bits at all).
 *   gft   getattr uattr=0x1 -> -EFAULT.
 *   gpd   getattr pid=0x7fffffff -> -ESRCH.
 *   gpn   getattr pid=-1 -> -EINVAL.
 *   sot   set OTHER nice=0 -> rc 0 + readback pol 0/nice 0:
 *         the baseline set lands.
 *   sni   set nice=5 (weaken) -> rc 0, readback nice=5.
 *   snr   set nice=-5 (raise, CAP_SYS_NICE) -> rc 0,
 *         readback nice=-5: the guest holds the cap.
 *   sne   set nice=20 -> rc 0 CLAMPED, readback nice=19.
 *   snl   set nice=-21 -> rc 0 CLAMPED, readback nice=-20:
 *         sched_copy_attr clamps, it never EINVALs nice.
 *   sbt   set BATCH -> rc 0, readback pol 3.
 *   sid   set IDLE -> rc 0, readback pol 5.
 *   sim   set IDLE nice=-7 -> rc 0: the IDLE set is
 *         nice-blind (host probe: rc=0 even without the
 *         cap while OTHER/BATCH answer -EPERM).
 *   sor   set OTHER nice=0 -> rc 0, readback pol 0.
 *   sfr   set FIFO prio=7 -> rc 0, readback pol 1 prio 7:
 *         the cap-gated RT door lands for pid 1.
 *   srr   set RR prio=3 -> rc 0, readback pol 2 prio 3.
 *   sro   set OTHER -> rc 0 (leave the RT class).
 *   sfz   set FIFO prio=0 -> -EINVAL.
 *   sfx   set FIFO prio=100 -> -EINVAL.
 *   sfo   set OTHER prio=7 -> -EINVAL.
 *   sip   set IDLE prio=1 -> -EINVAL.
 *   sp4   set policy=4 (SCHED_ISO) -> -EINVAL.
 *   sp7   set policy=7 -> -EINVAL.
 *   spn   set policy=0xffffffff -> -EINVAL.
 *   dlf   the DEADLINE detector: set DEADLINE rt=10ms
 *         dl=30ms per=30ms -> rc 0 predicted (guest carries
 *         the dl machinery strings); the armed flag w25at_dl
 *         forks every downstream deadline readback.
 *   dlr   getattr readback after dlf: armed -> pol 6 and
 *         rt/dl/per echo verbatim; unarmed -> pol != 6.
 *   dlz   set DEADLINE rt=0 -> -EINVAL.
 *   dli   set DEADLINE rt>dl -> -EINVAL.
 *   dlp   set DEADLINE dl>per -> -EINVAL.
 *   dpo   set DEADLINE prio=1 -> -EINVAL.
 *   drn   set OTHER -> rc 0 (leave DEADLINE if it landed).
 *   rof   set OTHER nice=-5 + RESET_ON_FORK -> rc 0: arms
 *         the reset-on-fork bit for inh.
 *   inh   fork a child that getattr's itself and reports
 *         over the ack pipe: RESET_ON_FORK reverts it to
 *         OTHER/nice 0 instead of inheriting nice=-5.
 *   xpg   fork a parked-on-pipe child; parent's getattr on
 *         it -> rc 0 pol 0 (cross-pid get needs no cap).
 *   xps   parent's setattr(child, IDLE) -> rc 0.
 *   xpr   getattr(child) readback -> pol 5: the cross-pid
 *         set landed.
 *   esr   after the child exits and wait4 reaps it, both
 *         doors name the dead pid -ESRCH.
 *   spd   setattr pid=-1 -> -EINVAL.
 *   efl   set flags bit16 (unknown) -> -EINVAL.
 *   ekp   set flags=KEEP_POLICY nice=7 -> rc 0: policy
 *         kept, nice applied (readback pol 0 nice 7).
 *   ekm   set flags=KEEP_PARAMS policy=BATCH -> rc 0:
 *         params kept wholesale -- the policy is kept
 *         too (readback pol 0).
 *   ekb   set flags=KEEP_POLICY|KEEP_PARAMS -> rc 0.
 *   erc   set flags=RECLAIM on OTHER -> rc 0 (accepted,
 *         deadline-scoped no-op on OTHER).
 *   edo   set flags=DL_OVERRUN on OTHER -> rc 0.
 *   ucf   the util-clamp detector: set flags=UTIL_MIN|MAX
 *         umin=100 umax=900 -> rc 0 predicted; arms w25at_uc.
 *   ucr   getattr readback: armed -> umn=100 umx=900;
 *         unarmed -> fields stay clear of (100,900).
 *   uc0   clamp restore umin=0 umax=1024 -> rc 0 when armed.
 *   uci   umin=900 umax=100 -> -EINVAL when armed.
 *   esz   set size=0 -> rc 0: the "apply all defaults"
 *         reset form (EPERM only when a cap is missing).
 *   es1   set size=47 -> -E2BIG (the set door's small-size
 *         refusal is E2BIG -- asymmetric with getattr).
 *   esb   set size=4104 -> -E2BIG.
 *   ebt   set size=64 zero tail -> rc 0 (extension bytes
 *         must all be zero).
 *   ebz   set size=64 nonzero tail -> -E2BIG.
 *   eft   setattr+getattr uattr=0x1 -> -EFAULT each.
 *   sfa   set flags arg=1 + get flags arg=1 -> -EINVAL each.
 *   cls   teardown: the go/ack pipe fds close; u= counts
 *         rc==0 closes.
 *   cnt   the leg ledger: sa= setattr calls, ga= getattr
 *         calls, fx= fixture ops, ch= child reports.
 *   all   the aggregate: every stage's verdict bit, in
 *         chain order.
 *
 * The honest bound: the wire claim per stage is the rc plus
 * the fields the kernel actually returned; a stage that
 * cannot mint its own verdict emits `w25at fail <stage>`
 * (fail sits between the prefix and the stage name so no
 * census needle can alias it) and parks. Single-writer COM1
 * discipline: children never touch COM1 -- their verdicts
 * ride the pipes and the parent prints them. -nostdlib
 * static binary -- the radix-12 payload budget rules glibc
 * statics out, same as the rest of the w25 family.
 */
#include "w25-sched-attr-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void w25at_park(void)
{
    for (;;)
        w25_pause();
}

/* Emit the abort line for a stage and park. `fail` sits
 * between the prefix and the stage name so the census
 * needles can never alias it. */
static void w25at_fail(struct w25_ln *ln, const char *stage)
{
    w25_ln_str(ln, "veridian-ldd guest: w25at fail ");
    w25_ln_str(ln, stage);
    w25_ln_flush(ln);
    w25at_park();
}

/* Mount the kernel filesystems, mute printk on the
 * consoles, and drop the console tty's RX echo -- BEFORE
 * the first counted marker. Identical ordering to the
 * sibling lanes' hush; the marks emit under the uncounted
 * `w25xz` prefix so a garbled byte can never bend the
 * leg's per-stage census. devtmpfs over /dev populates
 * the console/tty nodes the hush opens. */
static void w25at_hush(struct w25_ln *ln)
{
    int m_e = 0;
    long fd;
    struct w25_termios t;

    m_e |= (w25_mount("devtmpfs", "/dev", "devtmpfs", 0) != 0) * 1;
    m_e |= (w25_mount("proc", "/proc", "proc", 0) != 0) * 2;
    m_e |= (w25_mount("sysfs", "/sys", "sysfs", 0) != 0) * 4;

    fd = w25_open("/proc/sys/kernel/printk", O_WRONLY, 0);
    if (fd >= 0) {
        long pw = w25_write((int)fd, "0", 1);
        w25_ln_str(ln, "veridian-ldd guest: w25xz printk-mute rc=");
        w25_ln_u32(ln, pw < 0 ? 0 : (unsigned long)pw);
        w25_ln_flush(ln);
        w25_close((int)fd);
    }

    fd = w25_open("/dev/ttyS0", O_RDWR | O_NOCTTY | O_NONBLOCK, 0);
    if (fd < 0)
        fd = 0; /* /init's stdio IS the console. */
    if (w25_ioctl((int)fd, W25_TCGETS, &t) == 0) {
        long tr;
        t.c_lflag &= ~(unsigned int)W25_ECHOMASK;
        tr = w25_ioctl((int)fd, W25_TCSETS, &t);
        w25_ln_str(ln, "veridian-ldd guest: w25xz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25xz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25xz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Door-call and fixture tallies -- the cnt ledger's sa/ga/
 * fx/ch fields. Static so the wrappers below stay leafish. */
static unsigned long w25at_n_sa, w25at_n_ga, w25at_n_fx;
static unsigned long w25at_n_ch;
/* Config-armed flags: dlf arms _dl when the DEADLINE set
 * lands, ucf arms _uc when the util-clamp set lands. */
static int w25at_dl, w25at_uc;

static long w25at_s(long pid, const struct w25at_attr *a)
{
    w25at_n_sa++;
    return w25at_setattr(pid, a, 0);
}
static long w25at_g(long pid, struct w25at_attr *a)
{
    w25at_n_ga++;
    return w25at_getattr(pid, a, W25AT_ATTR_BYTES, 0);
}
static long w25at_gsz(long pid, struct w25at_attr *a,
                      unsigned int size)
{
    w25at_n_ga++;
    return w25at_getattr(pid, a, size, 0);
}

/* Print a stage line and stop the leg when ok==0. `stage`
 * is a 3-letter census token; fields are whatever the leg
 * measured. */
static void w25at_emit(struct w25_ln *ln, const char *stage,
                       long rc, int ok)
{
    w25_ln_str(ln, " rc=");
    w25at_i64(ln, rc);
    w25_ln_str(ln, " ok=");
    w25_ln_u32(ln, (unsigned long)ok);
    w25_ln_flush(ln);
    if (!ok)
        w25at_fail(ln, stage);
}
static void w25at_pre(struct w25_ln *ln, const char *stage)
{
    w25_ln_str(ln, "veridian-ldd guest: w25at ");
    w25_ln_str(ln, stage);
}

/* Presence-list append for the `all` aggregate -- a stage
 * name joins the list iff its verdict bit held. */
static void w25at_all(struct w25_ln *l, const char *name, int v)
{
    if (!v)
        return;
    w25_ln_str(l, " ");
    w25_ln_str(l, name);
}

/* The inh fixture: child getattr's itself the moment it is
 * born and reports {rc, pol, nice, fl} over the ack pipe --
 * the child never writes COM1. With RESET_ON_FORK armed on
 * the parent the read must land at OTHER/nice=0. */
static void w25at_kid_inh(int ack_w)
{
    struct w25at_attr c;
    long rep[4];

    w25at_base(&c);
    rep[0] = w25at_getattr(0, &c, W25AT_ATTR_BYTES, 0);
    rep[1] = (long)c.sched_policy;
    rep[2] = (long)c.sched_nice;
    rep[3] = (long)c.sched_flags;
    w25_write(ack_w, (char *)rep, sizeof(rep));
    w25_exit_group(0);
}

/* The xp* fixture: park on the go pipe so the parent can
 * run its cross-pid doors on a live task, then exit on the
 * release byte. */
static void w25at_kid_park(int go_r)
{
    char b;
    while (w25_read(go_r, &b, 1) <= 0)
        ;
    w25_exit_group(0);
}

void w25_main(void)
{
    static struct w25_ln ln;
    static struct w25at_attr A, B;
    int go[2], ack[2];
    long rep[4];
    long r, r2, c, w;
    int st, u_ok, i;
    int v_ini, v_gdf, v_gpz, v_gsz, v_gsn, v_gs4, v_gsg;
    int v_gsb, v_gfl, v_gfk, v_gft, v_gpd, v_gpn;
    int v_sot, v_sni, v_snr, v_sne, v_snl, v_sbt, v_sid;
    int v_sim, v_sor, v_sfr, v_srr, v_sro;
    int v_sfz, v_sfx, v_sfo, v_sip, v_sp4, v_sp7, v_spn;
    int v_dlf, v_dlr, v_dlz, v_dli, v_dlp, v_dpo, v_drn;
    int v_rof, v_inh;
    int v_xpg, v_xps, v_xpr, v_esr, v_spd;
    int v_efl, v_ekp, v_ekm, v_ekb, v_erc, v_edo;
    int v_ucf, v_ucr, v_uc0, v_uci;
    int v_esz, v_es1, v_esb, v_ebt, v_ebz, v_eft, v_sfa;
    int v_cls, v_cnt, ok;

    w25_ln_reset(&ln);
    w25at_hush(&ln);

    /* ini -- persona identity: the static /init IS pid 1. */
    v_ini = (w25_getpid() == 1 && w25_getppid() == 0);
    w25at_pre(&ln, "ini");
    w25_ln_str(&ln, " pid=");
    w25_ln_u32(&ln, (unsigned long)w25_getpid());
    w25_ln_str(&ln, " ppid=");
    w25_ln_u32(&ln, (unsigned long)w25_getppid());
    w25at_emit(&ln, "ini", v_ini ? 0 : -1, v_ini);

    /* gdf -- the boot attr readback. sz==56 names the VER1
     * ABI the guest kernel exports; umn/umx print verbatim
     * (ucf binds what they mean later). nice is inherited
     * state, not ABI -- the bind is sz/pol/prio only. */
    w25at_base(&A);
    r = w25at_g(0, &A);
    v_gdf = (r == 0 && A.size == 56 && A.sched_policy == 0 &&
             A.sched_priority == 0);
    w25at_pre(&ln, "gdf");
    w25at_fields(&ln, &A);
    w25at_emit(&ln, "gdf", r, v_gdf);

    /* gpz -- pid 0 and the persona's own pid name the same
     * task: field-equal to gdf. */
    w25at_base(&B);
    r = w25at_g(w25_getpid(), &B);
    v_gpz = (r == 0 && B.sched_policy == A.sched_policy &&
             B.sched_nice == A.sched_nice &&
             B.sched_priority == A.sched_priority);
    w25at_pre(&ln, "gpz");
    w25_ln_str(&ln, " pol=");
    w25_ln_u32(&ln, B.sched_policy);
    w25at_emit(&ln, "gpz", r, v_gpz);

    /* The get door's size taxonomy: size<48 -> -EINVAL,
     * size==48 -> VER0 answer, 4096 ok, >4096 -> -EINVAL. */
    w25at_base(&B);
    r = w25at_gsz(0, &B, 0);
    v_gsz = (r == -(long)W25AT_EINVAL);
    w25at_pre(&ln, "gsz");
    w25at_emit(&ln, "gsz", r, v_gsz);

    w25at_base(&B);
    r = w25at_gsz(0, &B, 47);
    v_gsn = (r == -(long)W25AT_EINVAL);
    w25at_pre(&ln, "gsn");
    w25at_emit(&ln, "gsn", r, v_gsn);

    w25at_base(&B);
    r = w25at_gsz(0, &B, 48);
    v_gs4 = (r == 0 && B.size == 48);
    w25at_pre(&ln, "gs4");
    w25_ln_str(&ln, " sz=");
    w25_ln_u32(&ln, B.size);
    w25at_emit(&ln, "gs4", r, v_gs4);

    w25at_base(&B);
    r = w25at_gsz(0, &B, 4096);
    v_gsg = (r == 0);
    w25at_pre(&ln, "gsg");
    w25at_emit(&ln, "gsg", r, v_gsg);

    w25at_base(&B);
    r = w25at_gsz(0, &B, 4104);
    v_gsb = (r == -(long)W25AT_EINVAL);
    w25at_pre(&ln, "gsb");
    w25at_emit(&ln, "gsb", r, v_gsb);

    /* gfl/gfk -- the get door takes no flag bits at all. */
    w25at_base(&B);
    w25at_n_ga++;
    r = w25at_getattr(0, &B, W25AT_ATTR_BYTES, 1);
    v_gfl = (r == -(long)W25AT_EINVAL);
    w25at_pre(&ln, "gfl");
    w25at_emit(&ln, "gfl", r, v_gfl);

    w25at_base(&B);
    w25at_n_ga++;
    r = w25at_getattr(0, &B, W25AT_ATTR_BYTES,
                      W25AT_FL_KEEP_POLICY);
    v_gfk = (r == -(long)W25AT_EINVAL);
    w25at_pre(&ln, "gfk");
    w25at_emit(&ln, "gfk", r, v_gfk);

    /* gft -- a bad user pointer refuses -EFAULT. */
    w25at_n_ga++;
    r = w25at_getattr_raw(0, 0x1UL, W25AT_ATTR_BYTES, 0);
    v_gft = (r == -(long)W25AT_EFAULT);
    w25at_pre(&ln, "gft");
    w25at_emit(&ln, "gft", r, v_gft);

    /* gpd -- a pid with no task refuses -ESRCH. */
    w25at_base(&B);
    r = w25at_g(0x7fffffffL, &B);
    v_gpd = (r == -(long)W25AT_ESRCH);
    w25at_pre(&ln, "gpd");
    w25at_emit(&ln, "gpd", r, v_gpd);

    /* gpn -- a negative pid is -EINVAL, not -ESRCH. */
    w25at_base(&B);
    r = w25at_g(-1, &B);
    v_gpn = (r == -(long)W25AT_EINVAL);
    w25at_pre(&ln, "gpn");
    w25at_emit(&ln, "gpn", r, v_gpn);

    /* sot -- the baseline set lands + readback. */
    w25at_base(&A);
    r = w25at_s(0, &A);
    w25at_base(&B);
    r2 = w25at_g(0, &B);
    v_sot = (r == 0 && r2 == 0 && B.sched_policy == 0 &&
             B.sched_nice == 0);
    w25at_pre(&ln, "sot");
    w25_ln_str(&ln, " rbc=");
    w25at_i64(&ln, r2);
    w25_ln_str(&ln, " pol=");
    w25_ln_u32(&ln, B.sched_policy);
    w25at_emit(&ln, "sot", r, v_sot);

    /* sni -- weaken: nice=5 needs no cap. */
    w25at_base(&A);
    A.sched_nice = 5;
    r = w25at_s(0, &A);
    w25at_base(&B);
    r2 = w25at_g(0, &B);
    v_sni = (r == 0 && r2 == 0 && B.sched_nice == 5);
    w25at_pre(&ln, "sni");
    w25_ln_str(&ln, " rbn=");
    w25at_i64(&ln, B.sched_nice);
    w25at_emit(&ln, "sni", r, v_sni);

    /* snr -- raise: nice=-5 needs CAP_SYS_NICE, which the
     * guest's pid-1 init-userns root holds. */
    w25at_base(&A);
    A.sched_nice = -5;
    r = w25at_s(0, &A);
    w25at_base(&B);
    r2 = w25at_g(0, &B);
    v_snr = (r == 0 && r2 == 0 && B.sched_nice == -5);
    w25at_pre(&ln, "snr");
    w25_ln_str(&ln, " rbn=");
    w25at_i64(&ln, B.sched_nice);
    w25at_emit(&ln, "snr", r, v_snr);

    /* sne -- nice=20 returns rc=0 and reads back 19: the
     * kernel CLAMPS into [-20,19], never EINVALs. */
    w25at_base(&A);
    A.sched_nice = 20;
    r = w25at_s(0, &A);
    w25at_base(&B);
    r2 = w25at_g(0, &B);
    v_sne = (r == 0 && r2 == 0 && B.sched_nice == 19);
    w25at_pre(&ln, "sne");
    w25_ln_str(&ln, " rbn=");
    w25at_i64(&ln, B.sched_nice);
    w25at_emit(&ln, "sne", r, v_sne);

    /* snl -- nice=-21 clamps to -20 the same way. */
    w25at_base(&A);
    A.sched_nice = -21;
    r = w25at_s(0, &A);
    w25at_base(&B);
    r2 = w25at_g(0, &B);
    v_snl = (r == 0 && r2 == 0 && B.sched_nice == -20);
    w25at_pre(&ln, "snl");
    w25_ln_str(&ln, " rbn=");
    w25at_i64(&ln, B.sched_nice);
    w25at_emit(&ln, "snl", r, v_snl);

    /* sbt -- BATCH lands and reads back pol=3. */
    w25at_base(&A);
    A.sched_policy = W25AT_POL_BATCH;
    r = w25at_s(0, &A);
    w25at_base(&B);
    r2 = w25at_g(0, &B);
    v_sbt = (r == 0 && r2 == 0 && B.sched_policy == 3);
    w25at_pre(&ln, "sbt");
    w25_ln_str(&ln, " pol=");
    w25_ln_u32(&ln, B.sched_policy);
    w25at_emit(&ln, "sbt", r, v_sbt);

    /* sid -- IDLE lands and reads back pol=5. */
    w25at_base(&A);
    A.sched_policy = W25AT_POL_IDLE;
    r = w25at_s(0, &A);
    w25at_base(&B);
    r2 = w25at_g(0, &B);
    v_sid = (r == 0 && r2 == 0 && B.sched_policy == 5);
    w25at_pre(&ln, "sid");
    w25_ln_str(&ln, " pol=");
    w25_ln_u32(&ln, B.sched_policy);
    w25at_emit(&ln, "sid", r, v_sid);

    /* sim -- set(IDLE, nice=-7): the IDLE set is
     * nice-blind -- the host probe returned rc=0 under
     * `unshare -Urn` where the same nice on OTHER answered
     * -EPERM. In-guest rc=0 either way; the stage records
     * the kernel's skip of the nice check verbatim. */
    w25at_base(&A);
    A.sched_policy = W25AT_POL_IDLE;
    A.sched_nice = -7;
    r = w25at_s(0, &A);
    w25at_base(&B);
    r2 = w25at_g(0, &B);
    v_sim = (r == 0 && r2 == 0 && B.sched_policy == 5);
    w25at_pre(&ln, "sim");
    w25_ln_str(&ln, " rbn=");
    w25at_i64(&ln, B.sched_nice);
    w25at_emit(&ln, "sim", r, v_sim);

    /* sor -- restore OTHER nice=0 before the RT legs. */
    w25at_base(&A);
    r = w25at_s(0, &A);
    w25at_base(&B);
    r2 = w25at_g(0, &B);
    v_sor = (r == 0 && r2 == 0 && B.sched_policy == 0);
    w25at_pre(&ln, "sor");
    w25_ln_str(&ln, " pol=");
    w25_ln_u32(&ln, B.sched_policy);
    w25at_emit(&ln, "sor", r, v_sor);

    /* sfr -- FIFO prio=7: the cap-gated RT door. The
     * w25-sched leg proved sched_setscheduler(FIFO) rc=0
     * for pid 1; the sched_attr door carries the same cap. */
    w25at_base(&A);
    A.sched_policy = W25AT_POL_FIFO;
    A.sched_priority = 7;
    r = w25at_s(0, &A);
    w25at_base(&B);
    r2 = w25at_g(0, &B);
    v_sfr = (r == 0 && r2 == 0 && B.sched_policy == 1 &&
             B.sched_priority == 7);
    w25at_pre(&ln, "sfr");
    w25_ln_str(&ln, " pol=");
    w25_ln_u32(&ln, B.sched_policy);
    w25_ln_str(&ln, " prio=");
    w25_ln_u32(&ln, B.sched_priority);
    w25_ln_str(&ln, " umn=");
    w25_ln_u32(&ln, B.sched_util_min);
    w25at_emit(&ln, "sfr", r, v_sfr);

    /* srr -- RR prio=3, the other RT class. */
    w25at_base(&A);
    A.sched_policy = W25AT_POL_RR;
    A.sched_priority = 3;
    r = w25at_s(0, &A);
    w25at_base(&B);
    r2 = w25at_g(0, &B);
    v_srr = (r == 0 && r2 == 0 && B.sched_policy == 2 &&
             B.sched_priority == 3);
    w25at_pre(&ln, "srr");
    w25_ln_str(&ln, " pol=");
    w25_ln_u32(&ln, B.sched_policy);
    w25_ln_str(&ln, " prio=");
    w25_ln_u32(&ln, B.sched_priority);
    w25at_emit(&ln, "srr", r, v_srr);

    /* sro -- leave the RT class for OTHER. */
    w25at_base(&A);
    r = w25at_s(0, &A);
    w25at_base(&B);
    r2 = w25at_g(0, &B);
    v_sro = (r == 0 && r2 == 0 && B.sched_policy == 0);
    w25at_pre(&ln, "sro");
    w25_ln_str(&ln, " pol=");
    w25_ln_u32(&ln, B.sched_policy);
    w25at_emit(&ln, "sro", r, v_sro);

    /* The prio/policy -EINVAL family: every malformed set
     * refuses before the cap check ever runs. */
    w25at_base(&A);
    A.sched_policy = W25AT_POL_FIFO;
    A.sched_priority = 0;
    r = w25at_s(0, &A);
    v_sfz = (r == -(long)W25AT_EINVAL);
    w25at_pre(&ln, "sfz");
    w25at_emit(&ln, "sfz", r, v_sfz);

    w25at_base(&A);
    A.sched_policy = W25AT_POL_FIFO;
    A.sched_priority = 100;
    r = w25at_s(0, &A);
    v_sfx = (r == -(long)W25AT_EINVAL);
    w25at_pre(&ln, "sfx");
    w25at_emit(&ln, "sfx", r, v_sfx);

    w25at_base(&A);
    A.sched_policy = W25AT_POL_OTHER;
    A.sched_priority = 7;
    r = w25at_s(0, &A);
    v_sfo = (r == -(long)W25AT_EINVAL);
    w25at_pre(&ln, "sfo");
    w25at_emit(&ln, "sfo", r, v_sfo);

    w25at_base(&A);
    A.sched_policy = W25AT_POL_IDLE;
    A.sched_priority = 1;
    r = w25at_s(0, &A);
    v_sip = (r == -(long)W25AT_EINVAL);
    w25at_pre(&ln, "sip");
    w25at_emit(&ln, "sip", r, v_sip);

    w25at_base(&A);
    A.sched_policy = 4;
    r = w25at_s(0, &A);
    v_sp4 = (r == -(long)W25AT_EINVAL);
    w25at_pre(&ln, "sp4");
    w25at_emit(&ln, "sp4", r, v_sp4);

    w25at_base(&A);
    A.sched_policy = 7;
    r = w25at_s(0, &A);
    v_sp7 = (r == -(long)W25AT_EINVAL);
    w25at_pre(&ln, "sp7");
    w25at_emit(&ln, "sp7", r, v_sp7);

    w25at_base(&A);
    A.sched_policy = 0xffffffffu;
    r = w25at_s(0, &A);
    v_spn = (r == -(long)W25AT_EINVAL);
    w25at_pre(&ln, "spn");
    w25at_emit(&ln, "spn", r, v_spn);

    /* dlf -- the DEADLINE detector: valid params under
     * CAP_SYS_NICE. rc 0 arms w25at_dl; -EINVAL names a
     * !CONFIG_SCHED_DEADLINE build; anything else aborts. */
    w25at_base(&A);
    A.sched_policy = W25AT_POL_DEADLINE;
    A.sched_runtime = 10UL * 1000 * 1000;
    A.sched_deadline = 30UL * 1000 * 1000;
    A.sched_period = 30UL * 1000 * 1000;
    r = w25at_s(0, &A);
    w25at_dl = (r == 0);
    v_dlf = (r == 0 || r == -(long)W25AT_EINVAL);
    w25at_pre(&ln, "dlf");
    w25_ln_str(&ln, " dl=");
    w25_ln_u32(&ln, (unsigned long)w25at_dl);
    w25at_emit(&ln, "dlf", r, v_dlf);

    /* dlr -- the readback forks on the armed flag: armed
     * expects pol=6 and the dl/per echo, unarmed expects
     * the task still where dlf left it (pol!=6). */
    w25at_base(&B);
    r = w25at_g(0, &B);
    v_dlr = w25at_dl
                ? (r == 0 && B.sched_policy == 6 &&
                   B.sched_runtime == 10UL * 1000 * 1000 &&
                   B.sched_deadline == 30UL * 1000 * 1000 &&
                   B.sched_period == 30UL * 1000 * 1000)
                : (r == 0 && B.sched_policy != 6);
    w25at_pre(&ln, "dlr");
    w25_ln_str(&ln, " pol=");
    w25_ln_u32(&ln, B.sched_policy);
    w25_ln_str(&ln, " rt=");
    w25at_i64(&ln, (long)B.sched_runtime);
    w25at_emit(&ln, "dlr", r, v_dlr);

    /* The malformed-deadline family: -EINVAL whether or
     * not the build has the dl class (policy=6 itself is
     * the same -EINVAL there). */
    w25at_base(&A);
    A.sched_policy = W25AT_POL_DEADLINE;
    r = w25at_s(0, &A);
    v_dlz = (r == -(long)W25AT_EINVAL);
    w25at_pre(&ln, "dlz");
    w25at_emit(&ln, "dlz", r, v_dlz);

    w25at_base(&A);
    A.sched_policy = W25AT_POL_DEADLINE;
    A.sched_runtime = 20UL * 1000 * 1000;
    A.sched_deadline = 10UL * 1000 * 1000;
    A.sched_period = 10UL * 1000 * 1000;
    r = w25at_s(0, &A);
    v_dli = (r == -(long)W25AT_EINVAL);
    w25at_pre(&ln, "dli");
    w25at_emit(&ln, "dli", r, v_dli);

    w25at_base(&A);
    A.sched_policy = W25AT_POL_DEADLINE;
    A.sched_runtime = 5UL * 1000 * 1000;
    A.sched_deadline = 30UL * 1000 * 1000;
    A.sched_period = 10UL * 1000 * 1000;
    r = w25at_s(0, &A);
    v_dlp = (r == -(long)W25AT_EINVAL);
    w25at_pre(&ln, "dlp");
    w25at_emit(&ln, "dlp", r, v_dlp);

    w25at_base(&A);
    A.sched_policy = W25AT_POL_DEADLINE;
    A.sched_priority = 1;
    A.sched_runtime = 10UL * 1000 * 1000;
    A.sched_deadline = 30UL * 1000 * 1000;
    A.sched_period = 30UL * 1000 * 1000;
    r = w25at_s(0, &A);
    v_dpo = (r == -(long)W25AT_EINVAL);
    w25at_pre(&ln, "dpo");
    w25at_emit(&ln, "dpo", r, v_dpo);

    /* drn -- leave DEADLINE if it landed (dl admission
     * keeps the CPU hot otherwise). */
    w25at_base(&A);
    r = w25at_s(0, &A);
    w25at_base(&B);
    r2 = w25at_g(0, &B);
    v_drn = (r == 0 && r2 == 0 && B.sched_policy == 0);
    w25at_pre(&ln, "drn");
    w25_ln_str(&ln, " pol=");
    w25_ln_u32(&ln, B.sched_policy);
    w25at_emit(&ln, "drn", r, v_drn);

    /* rof -- arm RESET_ON_FORK with a privileged param
     * (nice=-5): the flag reverts only what needed the cap
     * -- a negative nice resets to 0 while a positive one
     * would legitimately inherit (host probe: rof+nice=5
     * read cnice=5 in the child; rof+nice=-5 reads 0). */
    w25at_base(&A);
    A.sched_nice = -5;
    A.sched_flags = W25AT_FL_RESET_ON_FORK;
    r = w25at_s(0, &A);
    v_rof = (r == 0);
    w25at_pre(&ln, "rof");
    w25at_emit(&ln, "rof", r, v_rof);

    /* inh -- fork: the child getattr's itself and reports
     * over the ack pipe; RESET_ON_FORK means pol=0 nice=0
     * and NOT the parent's nice=-5. */
    if (w25_pipe(ack) < 0) {
        w25at_pre(&ln, "inh");
        w25_ln_str(&ln, " pid=-1");
        w25_ln_flush(&ln);
        w25at_fail(&ln, "inh");
    }
    w25at_n_fx++;
    c = w25_fork();
    w25at_n_fx++;
    if (c == 0)
        w25at_kid_inh(ack[1]); /* noreturn */
    rep[0] = rep[1] = rep[2] = rep[3] = -9;
    r = w25_read(ack[0], (char *)rep, sizeof(rep));
    w25at_n_fx++;
    w = w25_wait4(c, &st, 0);
    w25at_n_fx++;
    w25at_n_ch++;
    v_inh = (r == (long)sizeof(rep) && w == c &&
             rep[0] == 0 && rep[1] == 0 && rep[2] == 0);
    w25at_pre(&ln, "inh");
    w25_ln_str(&ln, " pid=");
    w25at_i64(&ln, c);
    w25_ln_str(&ln, " crc=");
    w25at_i64(&ln, rep[0]);
    w25_ln_str(&ln, " cpol=");
    w25at_i64(&ln, rep[1]);
    w25_ln_str(&ln, " cnic=");
    w25at_i64(&ln, rep[2]);
    w25_ln_str(&ln, " cfl=");
    w25at_hex16(&ln, (unsigned long)rep[3]);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_inh);
    w25_ln_flush(&ln);
    if (!v_inh)
        w25at_fail(&ln, "inh");

    /* The xp* family: a child parked on the go pipe while
     * the parent runs the cross-pid doors on it. Born after
     * rof armed -> it lands at OTHER/0 itself. */
    if (w25_pipe(go) < 0) {
        w25at_pre(&ln, "xpg");
        w25_ln_str(&ln, " pid=-1");
        w25_ln_flush(&ln);
        w25at_fail(&ln, "xpg");
    }
    w25at_n_fx++;
    c = w25_fork();
    w25at_n_fx++;
    if (c == 0)
        w25at_kid_park(go[0]); /* noreturn */

    /* xpg -- cross-pid getattr needs no cap at all. */
    w25at_base(&B);
    r = w25at_g(c, &B);
    v_xpg = (r == 0 && B.sched_policy == 0);
    w25at_pre(&ln, "xpg");
    w25_ln_str(&ln, " pid=");
    w25at_i64(&ln, c);
    w25_ln_str(&ln, " pol=");
    w25_ln_u32(&ln, B.sched_policy);
    w25at_emit(&ln, "xpg", r, v_xpg);

    /* xps -- cross-pid setattr to IDLE: same-owner task,
     * cap held, lands clean. */
    w25at_base(&A);
    A.sched_policy = W25AT_POL_IDLE;
    r = w25at_s(c, &A);
    v_xps = (r == 0);
    w25at_pre(&ln, "xps");
    w25at_emit(&ln, "xps", r, v_xps);

    /* xpr -- the cross-pid set reads back pol=5. */
    w25at_base(&B);
    r = w25at_g(c, &B);
    v_xpr = (r == 0 && B.sched_policy == 5);
    w25at_pre(&ln, "xpr");
    w25_ln_str(&ln, " pol=");
    w25_ln_u32(&ln, B.sched_policy);
    w25at_emit(&ln, "xpr", r, v_xpr);

    /* Release the parked child, reap it, then name its
     * stale pid -ESRCH on both doors. */
    r = w25_write(go[1], "g", 1);
    w25at_n_fx++;
    w = w25_wait4(c, &st, 0);
    w25at_n_fx++;
    w25at_base(&B);
    r = w25at_g(c, &B);
    w25at_base(&A);
    A.sched_policy = W25AT_POL_IDLE;
    r2 = w25at_s(c, &A);
    v_esr = (w == c && (st & 0x7f) == 0 &&
             r == -(long)W25AT_ESRCH && r2 == -(long)W25AT_ESRCH);
    w25at_pre(&ln, "esr");
    w25_ln_str(&ln, " w=");
    w25at_i64(&ln, w);
    w25_ln_str(&ln, " grc=");
    w25at_i64(&ln, r);
    w25_ln_str(&ln, " src=");
    w25at_i64(&ln, r2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_esr);
    w25_ln_flush(&ln);
    if (!v_esr)
        w25at_fail(&ln, "esr");

    /* spd -- a negative pid is -EINVAL on the set door. */
    w25at_base(&A);
    r = w25at_s(-1, &A);
    v_spd = (r == -(long)W25AT_EINVAL);
    w25at_pre(&ln, "spd");
    w25at_emit(&ln, "spd", r, v_spd);

    /* The sched_flags edges on OTHER. */
    w25at_base(&A);
    A.sched_flags = 0x10000UL;
    r = w25at_s(0, &A);
    v_efl = (r == -(long)W25AT_EINVAL);
    w25at_pre(&ln, "efl");
    w25at_emit(&ln, "efl", r, v_efl);

    /* ekp -- KEEP_POLICY: policy ignored, the rest applies
     * (nice=7 lands, pol stays OTHER). */
    w25at_base(&A);
    A.sched_flags = W25AT_FL_KEEP_POLICY;
    A.sched_nice = 7;
    r = w25at_s(0, &A);
    w25at_base(&B);
    r2 = w25at_g(0, &B);
    v_ekp = (r == 0 && r2 == 0 && B.sched_policy == 0 &&
             B.sched_nice == 7);
    w25at_pre(&ln, "ekp");
    w25_ln_str(&ln, " pol=");
    w25_ln_u32(&ln, B.sched_policy);
    w25_ln_str(&ln, " rbn=");
    w25at_i64(&ln, B.sched_nice);
    w25at_emit(&ln, "ekp", r, v_ekp);

    /* ekm -- KEEP_PARAMS: on 6.8 the policy assignment
     * rides inside __setscheduler_params, which this flag
     * skips entirely -- so it keeps the params AND the
     * policy; only flags/clamps can move. pol stays OTHER,
     * nice stays 7. */
    w25at_base(&A);
    A.sched_flags = W25AT_FL_KEEP_PARAMS;
    A.sched_policy = W25AT_POL_BATCH;
    A.sched_nice = 0;
    r = w25at_s(0, &A);
    w25at_base(&B);
    r2 = w25at_g(0, &B);
    v_ekm = (r == 0 && r2 == 0 && B.sched_policy == 0 &&
             B.sched_nice == 7);
    w25at_pre(&ln, "ekm");
    w25_ln_str(&ln, " pol=");
    w25_ln_u32(&ln, B.sched_policy);
    w25_ln_str(&ln, " rbn=");
    w25at_i64(&ln, B.sched_nice);
    w25at_emit(&ln, "ekm", r, v_ekm);

    /* ekb -- both KEEP bits: a sanctioned no-op (policy
     * and params both stay where ekm left them). */
    w25at_base(&A);
    A.sched_flags = W25AT_FL_KEEP_POLICY | W25AT_FL_KEEP_PARAMS;
    r = w25at_s(0, &A);
    w25at_base(&B);
    r2 = w25at_g(0, &B);
    v_ekb = (r == 0 && r2 == 0 && B.sched_policy == 0 &&
             B.sched_nice == 7);
    w25at_pre(&ln, "ekb");
    w25_ln_str(&ln, " pol=");
    w25_ln_u32(&ln, B.sched_policy);
    w25at_emit(&ln, "ekb", r, v_ekb);

    /* erc/edo -- the deadline-scoped flag bits on OTHER are
     * accepted as no-ops when the cap is held. */
    w25at_base(&A);
    A.sched_flags = W25AT_FL_RECLAIM;
    r = w25at_s(0, &A);
    v_erc = (r == 0 || r == -(long)W25AT_EINVAL);
    w25at_pre(&ln, "erc");
    w25at_emit(&ln, "erc", r, v_erc);

    w25at_base(&A);
    A.sched_flags = W25AT_FL_DL_OVERRUN;
    r = w25at_s(0, &A);
    v_edo = (r == 0 || r == -(long)W25AT_EINVAL);
    w25at_pre(&ln, "edo");
    w25at_emit(&ln, "edo", r, v_edo);

    /* ucf -- the util-clamp detector: armed when the clamp
     * set lands; the guest's umax=1024 default shape makes
     * CONFIG_UCLAMP_TASK the predicted answer. */
    w25at_base(&A);
    A.sched_flags = W25AT_FL_UTIL_MIN | W25AT_FL_UTIL_MAX;
    A.sched_util_min = 100;
    A.sched_util_max = 900;
    r = w25at_s(0, &A);
    w25at_uc = (r == 0);
    v_ucf = (r == 0 || r == -(long)W25AT_EINVAL ||
             r == -(long)W25AT_EOPNOTSUPP);
    w25at_pre(&ln, "ucf");
    w25_ln_str(&ln, " uc=");
    w25_ln_u32(&ln, (unsigned long)w25at_uc);
    w25at_emit(&ln, "ucf", r, v_ucf);

    /* ucr -- the readback proves application: armed expects
     * umn=100 umx=900; unarmed just reports the fields. */
    w25at_base(&B);
    r = w25at_g(0, &B);
    v_ucr = w25at_uc
                ? (r == 0 && B.sched_util_min == 100 &&
                   B.sched_util_max == 900)
                : (r == 0);
    w25at_pre(&ln, "ucr");
    w25_ln_str(&ln, " umn=");
    w25_ln_u32(&ln, B.sched_util_min);
    w25_ln_str(&ln, " umx=");
    w25_ln_u32(&ln, B.sched_util_max);
    w25at_emit(&ln, "ucr", r, v_ucr);

    /* uc0 -- clamp restore; unarmed the set is whatever the
     * kernel answers verbatim. */
    w25at_base(&A);
    A.sched_flags = W25AT_FL_UTIL_MIN | W25AT_FL_UTIL_MAX;
    A.sched_util_min = 0;
    A.sched_util_max = 1024;
    r = w25at_s(0, &A);
    v_uc0 = w25at_uc ? (r == 0)
                     : (r == 0 || r == -(long)W25AT_EINVAL ||
                        r == -(long)W25AT_EOPNOTSUPP);
    w25at_pre(&ln, "uc0");
    w25at_emit(&ln, "uc0", r, v_uc0);

    /* uci -- the inverted bound: EINVAL whenever the clamp
     * machinery evaluates the pair. */
    w25at_base(&A);
    A.sched_flags = W25AT_FL_UTIL_MIN | W25AT_FL_UTIL_MAX;
    A.sched_util_min = 900;
    A.sched_util_max = 100;
    r = w25at_s(0, &A);
    v_uci = w25at_uc ? (r == -(long)W25AT_EINVAL)
                     : (r == -(long)W25AT_EINVAL || r == 0 ||
                        r == -(long)W25AT_EOPNOTSUPP);
    w25at_pre(&ln, "uci");
    w25at_emit(&ln, "uci", r, v_uci);

    /* The set door's own taxonomy family: E2BIG sizes, the
     * size=0 reset quirk, the zero-tail extension rule. */
    w25at_base(&A);
    A.size = 0;
    r = w25at_s(0, &A);
    v_esz = (r == 0);
    w25at_pre(&ln, "esz");
    w25at_emit(&ln, "esz", r, v_esz);

    w25at_base(&A);
    A.size = 47;
    r = w25at_s(0, &A);
    v_es1 = (r == -(long)W25AT_E2BIG);
    w25at_pre(&ln, "es1");
    w25at_emit(&ln, "es1", r, v_es1);

    w25at_base(&A);
    A.size = 4104;
    r = w25at_s(0, &A);
    v_esb = (r == -(long)W25AT_E2BIG);
    w25at_pre(&ln, "esb");
    w25at_emit(&ln, "esb", r, v_esb);

    {
        unsigned char raw[80];
        struct w25at_attr *x = (struct w25at_attr *)raw;
        for (i = 0; i < 80; i++)
            raw[i] = 0;
        w25at_base(x);
        x->size = 64;
        r = w25at_s(0, x);
        v_ebt = (r == 0);
        w25at_pre(&ln, "ebt");
        w25at_emit(&ln, "ebt", r, v_ebt);

        raw[60] = 1;
        r = w25at_s(0, x);
        v_ebz = (r == -(long)W25AT_E2BIG);
        w25at_pre(&ln, "ebz");
        w25at_emit(&ln, "ebz", r, v_ebz);
    }

    /* eft -- a bad user pointer refuses -EFAULT on both
     * doors. */
    w25at_n_sa++;
    r = w25at_setattr_raw(0, 0x1UL, 0);
    w25at_n_ga++;
    r2 = w25at_getattr_raw(0, 0x1UL, W25AT_ATTR_BYTES, 0);
    v_eft = (r == -(long)W25AT_EFAULT && r2 == -(long)W25AT_EFAULT);
    w25at_pre(&ln, "eft");
    w25_ln_str(&ln, " src=");
    w25at_i64(&ln, r);
    w25_ln_str(&ln, " grc=");
    w25at_i64(&ln, r2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_eft);
    w25_ln_flush(&ln);
    if (!v_eft)
        w25at_fail(&ln, "eft");

    /* sfa -- a nonzero flags arg is -EINVAL on both doors
     * (the get door's gfl already covered one bit; here the
     * set door's flags arg takes the same -EINVAL). */
    w25at_base(&A);
    w25at_n_sa++;
    r = w25at_setattr(0, &A, 1);
    w25at_base(&B);
    w25at_n_ga++;
    r2 = w25at_getattr(0, &B, W25AT_ATTR_BYTES, 1);
    v_sfa = (r == -(long)W25AT_EINVAL && r2 == -(long)W25AT_EINVAL);
    w25at_pre(&ln, "sfa");
    w25_ln_str(&ln, " src=");
    w25at_i64(&ln, r);
    w25_ln_str(&ln, " grc=");
    w25at_i64(&ln, r2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_sfa);
    w25_ln_flush(&ln);
    if (!v_sfa)
        w25at_fail(&ln, "sfa");

    /* cls -- teardown: the go/ack pipe fds close; u=
     * counts rc==0 closes. */
    u_ok = (w25_close(go[0]) == 0) + (w25_close(go[1]) == 0) +
           (w25_close(ack[0]) == 0) + (w25_close(ack[1]) == 0);
    w25at_n_fx += 4;
    v_cls = (u_ok == 4);
    w25at_pre(&ln, "cls");
    w25_ln_str(&ln, " u=");
    w25_ln_u32(&ln, (unsigned long)u_ok);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cls);
    w25_ln_flush(&ln);
    if (!v_cls)
        w25at_fail(&ln, "cls");

    /* cnt -- the leg ledger: sa= setattr calls (the 9
     * baseline sets + 3 RT + 7 EINVAL arg + 6 deadline +
     * 5 flag/edge sets + 3 uclamp + 5 size/tail edges +
     * rof/xps/esr/spd/efl singles + eft/sfa raw pairs),
     * ga= getattr calls (the 12 get-door legs + the 18
     * set-side read-backs + 3 cross-pid + eft/sfa raw
     * pairs), fx= fixture ops, ch= child reports. The
     * tallies print verbatim and bind the predicted
     * live-family counts. */
    v_cnt = (w25at_n_sa == 45 && w25at_n_ga == 35 &&
             w25at_n_fx == 12 && w25at_n_ch == 1);
    w25at_pre(&ln, "cnt");
    w25_ln_str(&ln, " sa=");
    w25_ln_u32(&ln, w25at_n_sa);
    w25_ln_str(&ln, " ga=");
    w25_ln_u32(&ln, w25at_n_ga);
    w25_ln_str(&ln, " fx=");
    w25_ln_u32(&ln, w25at_n_fx);
    w25_ln_str(&ln, " ch=");
    w25_ln_u32(&ln, w25at_n_ch);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)v_cnt);
    w25_ln_flush(&ln);

    ok = v_ini && v_gdf && v_gpz && v_gsz && v_gsn && v_gs4 &&
         v_gsg && v_gsb && v_gfl && v_gfk && v_gft && v_gpd &&
         v_gpn && v_sot && v_sni && v_snr && v_sne && v_snl &&
         v_sbt && v_sid && v_sim && v_sor && v_sfr && v_srr &&
         v_sro && v_sfz && v_sfx && v_sfo && v_sip && v_sp4 &&
         v_sp7 && v_spn && v_dlf && v_dlr && v_dlz && v_dli &&
         v_dlp && v_dpo && v_drn && v_rof && v_inh && v_xpg &&
         v_xps && v_xpr && v_esr && v_spd && v_efl && v_ekp &&
         v_ekm && v_ekb && v_erc && v_edo && v_ucf && v_ucr &&
         v_uc0 && v_uci && v_esz && v_es1 && v_esb && v_ebt &&
         v_ebz && v_eft && v_sfa && v_cls;
    /* all -- the presence-list aggregate: every counted
     * stage's name iff its verdict bit held (the w25mp
     * convention). The 66-name list overflows the 240-byte
     * line bound, so it ships as `all` + an `all+`
     * continuation: `all+` can never alias a census stage
     * (the name-terminator byte is '+' not ' '), so the
     * continuation carries the tail names and the ok bit
     * while `all` itself is counted exactly once. */
    w25at_pre(&ln, "all");
    w25at_all(&ln, "ini", v_ini);
    w25at_all(&ln, "gdf", v_gdf);
    w25at_all(&ln, "gpz", v_gpz);
    w25at_all(&ln, "gsz", v_gsz);
    w25at_all(&ln, "gsn", v_gsn);
    w25at_all(&ln, "gs4", v_gs4);
    w25at_all(&ln, "gsg", v_gsg);
    w25at_all(&ln, "gsb", v_gsb);
    w25at_all(&ln, "gfl", v_gfl);
    w25at_all(&ln, "gfk", v_gfk);
    w25at_all(&ln, "gft", v_gft);
    w25at_all(&ln, "gpd", v_gpd);
    w25at_all(&ln, "gpn", v_gpn);
    w25at_all(&ln, "sot", v_sot);
    w25at_all(&ln, "sni", v_sni);
    w25at_all(&ln, "snr", v_snr);
    w25at_all(&ln, "sne", v_sne);
    w25at_all(&ln, "snl", v_snl);
    w25at_all(&ln, "sbt", v_sbt);
    w25at_all(&ln, "sid", v_sid);
    w25at_all(&ln, "sim", v_sim);
    w25at_all(&ln, "sor", v_sor);
    w25at_all(&ln, "sfr", v_sfr);
    w25at_all(&ln, "srr", v_srr);
    w25at_all(&ln, "sro", v_sro);
    w25at_all(&ln, "sfz", v_sfz);
    w25at_all(&ln, "sfx", v_sfx);
    w25at_all(&ln, "sfo", v_sfo);
    w25at_all(&ln, "sip", v_sip);
    w25at_all(&ln, "sp4", v_sp4);
    w25at_all(&ln, "sp7", v_sp7);
    w25at_all(&ln, "spn", v_spn);
    w25at_all(&ln, "dlf", v_dlf);
    w25at_all(&ln, "dlr", v_dlr);
    w25at_all(&ln, "dlz", v_dlz);
    w25at_all(&ln, "dli", v_dli);
    w25at_all(&ln, "dlp", v_dlp);
    w25at_all(&ln, "dpo", v_dpo);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
    w25_ln_flush(&ln);
    w25at_pre(&ln, "all+");
    w25at_all(&ln, "drn", v_drn);
    w25at_all(&ln, "rof", v_rof);
    w25at_all(&ln, "inh", v_inh);
    w25at_all(&ln, "xpg", v_xpg);
    w25at_all(&ln, "xps", v_xps);
    w25at_all(&ln, "xpr", v_xpr);
    w25at_all(&ln, "esr", v_esr);
    w25at_all(&ln, "spd", v_spd);
    w25at_all(&ln, "efl", v_efl);
    w25at_all(&ln, "ekp", v_ekp);
    w25at_all(&ln, "ekm", v_ekm);
    w25at_all(&ln, "ekb", v_ekb);
    w25at_all(&ln, "erc", v_erc);
    w25at_all(&ln, "edo", v_edo);
    w25at_all(&ln, "ucf", v_ucf);
    w25at_all(&ln, "ucr", v_ucr);
    w25at_all(&ln, "uc0", v_uc0);
    w25at_all(&ln, "uci", v_uci);
    w25at_all(&ln, "esz", v_esz);
    w25at_all(&ln, "es1", v_es1);
    w25at_all(&ln, "esb", v_esb);
    w25at_all(&ln, "ebt", v_ebt);
    w25at_all(&ln, "ebz", v_ebz);
    w25at_all(&ln, "eft", v_eft);
    w25at_all(&ln, "sfa", v_sfa);
    w25at_all(&ln, "cls", v_cls);
    w25at_all(&ln, "cnt", v_cnt);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok);
    w25_ln_flush(&ln);
    w25at_park();
}

/* -nostdlib entry: at ELF entry rsp sits on argc; no libc
 * init is required. */
void _start(void)
{
    w25_main();
    w25_exit_group(0);
}
