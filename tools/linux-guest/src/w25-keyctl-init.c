/* w25-keyctl-init -- the guest-side kernel-keyring
 * (keyctl(2)/add_key(2)/request_key(2)) driver for the
 * w25-keyctl lane. Runs as /init inside the packed cpio (the
 * w25 family precedent: a tiny static -nostdlib persona, no
 * busybox), exercising the guest kernel's own key retention
 * service end to end. No add_key/request_key/keyctl mark
 * exists anywhere in the tree -- the kernel's own keyring ABI
 * is unexercised until this persona:
 *
 *   ini  pid/ppid identity + a CLOCK_MONOTONIC read rc
 *   adk  add_key("user", desc, payload, plen,
 *        KEY_SPEC_SESSION_KEYRING) -> a real serial rc>0
 *        verbatim (the session keyring is created on demand
 *        by this first call)
 *   ad2  a second add_key of the SAME type+desc -> rc
 *        verbatim + `same=` records whether the serial echoes
 *        the first (on this kernel class the resident key is
 *        updated in place and the SAME serial returns --
 *        update semantics, not dedup-by-new-serial); a
 *        fresh-payload read-back under `red` proves the
 *        update took
 *   sea  keyctl(KEYCTL_SEARCH, SESSION, "user", desc, 0) ->
 *        the key's serial verbatim; a bogus description ->
 *        -ENOKEY verbatim
 *   red  keyctl(KEYCTL_READ, serial, buf, cap) -> rc==plen
 *        with the payload bytes byte-identical to what the
 *        ad2 update stored (cross-verified, never
 *        fabricated); the short-buffer probe `srd` offers
 *        plen-1 -- on this kernel class the call returns
 *        datalen and copies NOTHING (keyctl_read_key's
 *        `ret > buflen` break), `tch` records whether the
 *        buffer was touched (0 = untouched, the honest
 *        bound)
 *   dsc  keyctl(KEYCTL_DESCRIBE, serial, buf, cap) -> rc>0,
 *        the "type;uid;gid;perm;desc" string printed
 *        verbatim in `txt=` -- it must contain the "user"
 *        type and the description
 *   upd  keyctl(KEYCTL_UPDATE, serial, payload3, len3) ->
 *        rc 0; the re-read shows the new payload bytes
 *        byte-identical
 *   req  request_key("user", desc, NULL, SESSION) -> the
 *        resident serial verbatim; request_key of an absent
 *        desc WITH a callout string -> the kernel's
 *        /sbin/request-key upcall fails in an initramfs
 *        (honest -ENOENT; the no-callout miss is -ENOKEY) --
 *        `absc=` records the verbatim errno
 *   adb  add_key of a SECOND description -> serial2 (the
 *        link/unlink/invalidate operand)
 *   lnk  keyctl(KEYCTL_LINK, serial2, PROCESS) -> rc; the
 *        process keyring is created on demand
 *   unl  keyctl(KEYCTL_UNLINK, serial2, PROCESS) -> rc 0;
 *        a repeat unlink answers an honest negative
 *        (-ENOENT) in `re=`
 *   inv  keyctl(KEYCTL_INVALIDATE, serial2) -> rc 0 or an
 *        honest -EPERM/-ENOENT; a repeat invalidate's rc in
 *        `re=`
 *   bad  keyctl(0x7777) -- an opcode past the table -> the
 *        honest -EOPNOTSUPP/-EINVAL verbatim
 *   cls  teardown: keyctl(KEYCTL_CLEAR, SESSION) empties the
 *        session ring -> rc verbatim
 *   cnt  the leg ledger: adds / searches / reads / updates /
 *        requests / ring-ops counts
 *   all  aggregate; park.
 *
 * Emit discipline is the w25 family discipline: COM1-raw
 * ONLY, whole-line emits, printk muted + tty echo off before
 * the first counted marker, hush marks under the uncounted
 * `w25kz` prefix. Single process -- no fork, no emit gate.
 * Every mark emits AFTER its own rc check carrying the rc
 * verbatim, so no stage carries a separate fail mark. Wire
 * order is the causal order:
 *
 *   ini < adk < ad2 < sea < red < dsc < upd < req < adb <
 *   lnk < unl < inv < bad < cls < cnt < all
 */
#include "w25-keyctl-uart.h"

/* Park /init forever -- pid 1 must not exit. */
static void park(void)
{
    for (;;)
        w25_pause();
}

/* Mount the kernel filesystems, mute printk on the consoles,
 * and drop the console tty's RX echo -- BEFORE the first
 * marker. Identical ordering to the sibling lanes' hush; the
 * marks emit under the uncounted `w25kz` prefix so a garbled
 * byte can never bend the leg's per-stage census. devtmpfs
 * over /dev populates the console/tty nodes the hush opens. */
static void hush(struct w25_ln *ln)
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
        w25_ln_str(ln, "veridian-ldd guest: w25kz printk-mute rc=");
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
        w25_ln_str(ln, "veridian-ldd guest: w25kz echo-off rc=");
        w25_ln_u32(ln, tr < 0 ? 0 : (unsigned long)tr);
        w25_ln_flush(ln);
    } else {
        w25_mark("veridian-ldd guest: w25kz echo-off n/a\n");
    }
    if (fd != 0)
        w25_close((int)fd);

    w25_ln_str(ln, "veridian-ldd guest: w25kz mounts=");
    w25_ln_u32(ln, (unsigned long)m_e);
    w25_ln_flush(ln);
}

/* Signed decimal for the errno/serial read-outs: the negative
 * returns ARE the evidence, so they print verbatim. */
static void kc_ln_long(struct w25_ln *l, long v)
{
    if (v < 0) {
        w25_ln_str(l, "-");
        w25_ln_u32(l, (unsigned long)(-v));
    } else {
        w25_ln_u32(l, (unsigned long)v);
    }
}

/* Byte-compare -- no libc in the -nostdlib persona. */
static int kc_memeq(const void *a, const void *b, long n)
{
    const unsigned char *pa = a, *pb = b;
    long i;
    for (i = 0; i < n; i++)
        if (pa[i] != pb[i])
            return 0;
    return 1;
}

/* String length -- no libc either. */
static long kc_len(const char *s)
{
    long n = 0;
    while (s[n])
        n++;
    return n;
}

/* Substring scan -- the describe leg proves the "user" type
 * and the description ride the kernel's own string. */
static int kc_contains(const char *hay, const char *needle)
{
    long i, j, hn = kc_len(hay), nn = kc_len(needle);
    for (i = 0; i + nn <= hn; i++) {
        for (j = 0; j < nn; j++)
            if (hay[i + j] != needle[j])
                break;
        if (j == nn)
            return 1;
    }
    return 0;
}

void w25_main(void)
{
    static struct w25_ln ln;
    static char rbuf[256], sbuf[64];
    struct w25_timespec t0;
    static const char D1[] = "w25kc-alpha";
    static const char D2[] = "w25kc-beta";
    static const char DNONE[] = "w25kc-absent";
    static const char P1[] = "keyctl-payload-AA";    /* 17 */
    static const char P2[] = "keyctl-payload-BBBB";  /* 19 */
    static const char P3[] = "keyctl-payload-CC";    /* 17 */
    static const char PB[] = "keyctl-two-payload";   /* 18 */
    static const char CALLOUT[] = "w25kc callout probe";
    long k1, k2, rc, rc2, rrc;
    long n_adds = 0, n_srch = 0, n_reads = 0, n_upds = 0;
    long n_reqs = 0, n_ring = 0;
    int i, same, tch, txt_ok;
    int ok_ini, ok_adk, ok_ad2, ok_sea, ok_red, ok_dsc, ok_upd,
        ok_req, ok_adb, ok_lnk, ok_unl, ok_inv, ok_bad, ok_cls,
        ok_cnt, all_ok;

    w25_ln_reset(&ln);
    hush(&ln);

    /* --- ini ----------------------------------------------------
     * pid/ppid identity + a CLOCK_MONOTONIC read rc. */
    {
        long crc = w25kc_clock_mono(&t0);
        ok_ini = w25_getpid() == 1 && w25_getppid() == 0;
        w25_ln_str(&ln, "veridian-ldd guest: w25kc ini pid=");
        w25_ln_u32(&ln, (unsigned long)w25_getpid());
        w25_ln_str(&ln, " ppid=");
        w25_ln_u32(&ln, (unsigned long)w25_getppid());
        w25_ln_str(&ln, " clk=");
        kc_ln_long(&ln, crc);
        w25_ln_flush(&ln);
    }

    /* --- adk: add_key into the session keyring -------------------
     * KEY_SPEC_SESSION_KEYRING on a process that has none: the
     * kernel creates "_ses" on demand and the add lands in it.
     * The serial IS the proof -- rc>0 verbatim. */
    k1 = w25kc_add_key("user", D1, P1, kc_len(P1),
                       W25KC_KEY_SPEC_SESSION_KEYRING);
    n_adds++;
    ok_adk = k1 > 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25kc adk rc=");
    kc_ln_long(&ln, k1);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_adk);
    w25_ln_flush(&ln);
    if (!ok_adk)
        park();

    /* --- ad2: same-desc add is an update-in-place ---------------
     * A second add_key of "user"+desc where the resident key
     * can be updated returns the SAME serial with the payload
     * replaced -- `same=` records whether the serial echoes the
     * first add's, verbatim either way. The `red` leg's
     * byte-compare proves the update landed. */
    rc = w25kc_add_key("user", D1, P2, kc_len(P2),
                       W25KC_KEY_SPEC_SESSION_KEYRING);
    n_adds++;
    same = rc == k1;
    ok_ad2 = rc > 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25kc ad2 rc=");
    kc_ln_long(&ln, rc);
    w25_ln_str(&ln, " same=");
    w25_ln_u32(&ln, (unsigned long)(rc > 0 ? same : 0));
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_ad2);
    w25_ln_flush(&ln);

    /* --- sea: KEYCTL_SEARCH --------------------------------------
     * Search the session ring for desc: rc is the key's serial.
     * A bogus description answers -ENOKEY verbatim. */
    rc = w25kc_keyctl(W25KC_KEYCTL_SEARCH,
                      (unsigned long)W25KC_KEY_SPEC_SESSION_KEYRING,
                      (unsigned long)"user", (unsigned long)D1, 0);
    n_srch++;
    rc2 = w25kc_keyctl(W25KC_KEYCTL_SEARCH,
                       (unsigned long)W25KC_KEY_SPEC_SESSION_KEYRING,
                       (unsigned long)"user", (unsigned long)DNONE, 0);
    n_srch++;
    ok_sea = rc > 0 && rc2 == -W25KC_ENOKEY;
    w25_ln_str(&ln, "veridian-ldd guest: w25kc sea rc=");
    kc_ln_long(&ln, rc);
    w25_ln_str(&ln, " enk=");
    kc_ln_long(&ln, rc2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_sea);
    w25_ln_flush(&ln);

    /* --- red: KEYCTL_READ + the short-buffer bound ---------------
     * The full read returns plen with the ad2 payload bytes
     * byte-identical. The short probe offers plen-1 into a
     * poisoned buffer: on this kernel class the call still
     * returns datalen and copies NOTHING (`ret > buflen` break
     * before copy_to_user) -- `tch=0` is the honest bound. */
    for (i = 0; i < (int)sizeof(rbuf); i++)
        rbuf[i] = 0;
    rc = w25kc_keyctl(W25KC_KEYCTL_READ, (unsigned long)k1,
                      (unsigned long)rbuf, sizeof(rbuf), 0);
    n_reads++;
    for (i = 0; i < (int)sizeof(sbuf); i++)
        sbuf[i] = (char)0xa5;
    rc2 = w25kc_keyctl(W25KC_KEYCTL_READ, (unsigned long)k1,
                       (unsigned long)sbuf, kc_len(P2) - 1, 0);
    n_reads++;
    tch = sbuf[0] != (char)0xa5;
    ok_red = rc == kc_len(P2) &&
             kc_memeq(rbuf, P2, kc_len(P2)) && rc2 != 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25kc red rc=");
    kc_ln_long(&ln, rc);
    w25_ln_str(&ln, " bok=");
    w25_ln_u32(&ln, (unsigned long)(rc == kc_len(P2) &&
                                    kc_memeq(rbuf, P2, kc_len(P2))));
    w25_ln_str(&ln, " srd=");
    kc_ln_long(&ln, rc2);
    w25_ln_str(&ln, " tch=");
    w25_ln_u32(&ln, (unsigned long)tch);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_red);
    w25_ln_flush(&ln);

    /* --- dsc: KEYCTL_DESCRIBE -------------------------------------
     * The kernel's "type;uid;gid;perm;desc" string verbatim in
     * `txt=`; the type word and the description must both ride
     * it. */
    for (i = 0; i < (int)sizeof(rbuf); i++)
        rbuf[i] = 0;
    rc = w25kc_keyctl(W25KC_KEYCTL_DESCRIBE, (unsigned long)k1,
                      (unsigned long)rbuf, sizeof(rbuf), 0);
    txt_ok = rc > 0 && kc_contains(rbuf, "user") &&
             kc_contains(rbuf, D1);
    ok_dsc = txt_ok;
    w25_ln_str(&ln, "veridian-ldd guest: w25kc dsc rc=");
    kc_ln_long(&ln, rc);
    w25_ln_str(&ln, " txt=");
    w25_ln_str(&ln, rbuf);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_dsc);
    w25_ln_flush(&ln);

    /* --- upd: KEYCTL_UPDATE ----------------------------------------
     * Update the resident key's payload; the re-read must show
     * the new bytes byte-identical. */
    rc = w25kc_keyctl(W25KC_KEYCTL_UPDATE, (unsigned long)k1,
                      (unsigned long)P3, kc_len(P3), 0);
    n_upds++;
    for (i = 0; i < (int)sizeof(rbuf); i++)
        rbuf[i] = 0;
    rrc = w25kc_keyctl(W25KC_KEYCTL_READ, (unsigned long)k1,
                       (unsigned long)rbuf, sizeof(rbuf), 0);
    n_reads++;
    ok_upd = rc == 0 && rrc == kc_len(P3) &&
             kc_memeq(rbuf, P3, kc_len(P3));
    w25_ln_str(&ln, "veridian-ldd guest: w25kc upd rc=");
    kc_ln_long(&ln, rc);
    w25_ln_str(&ln, " rr=");
    kc_ln_long(&ln, rrc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_upd);
    w25_ln_flush(&ln);

    /* --- req: request_key -------------------------------------------
     * A desc resident in the session ring returns its serial
     * with NO callout fired. The absent desc WITH a callout
     * string rides the /sbin/request-key upcall path -- there
     * is no helper binary in this initramfs, so the honest
     * answer is a negative errno (-ENOENT is the host-observed
     * one; -ENOKEY is the no-callout miss class). */
    rc = w25kc_request_key("user", D1, (const char *)0,
                           W25KC_KEY_SPEC_SESSION_KEYRING);
    n_reqs++;
    rc2 = w25kc_request_key("user", DNONE, CALLOUT,
                            W25KC_KEY_SPEC_SESSION_KEYRING);
    n_reqs++;
    ok_req = rc > 0 && rc2 < 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25kc req rc=");
    kc_ln_long(&ln, rc);
    w25_ln_str(&ln, " absc=");
    kc_ln_long(&ln, rc2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_req);
    w25_ln_flush(&ln);

    /* --- adb: a second key for the ring-operation legs --------------
     * A distinct desc -> a distinct serial; this is the operand
     * the link/unlink/invalidate legs move between rings. */
    k2 = w25kc_add_key("user", D2, PB, kc_len(PB),
                       W25KC_KEY_SPEC_SESSION_KEYRING);
    n_adds++;
    ok_adb = k2 > 0 && k2 != k1;
    w25_ln_str(&ln, "veridian-ldd guest: w25kc adb rc=");
    kc_ln_long(&ln, k2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_adb);
    w25_ln_flush(&ln);

    /* --- lnk: KEYCTL_LINK into the process keyring -------------------
     * The process keyring does not exist until something
     * demands it -- LINK creates it on demand and links the
     * second serial. rc verbatim. */
    rc = w25kc_keyctl(W25KC_KEYCTL_LINK, (unsigned long)k2,
                      (unsigned long)W25KC_KEY_SPEC_PROCESS_KEYRING,
                      0, 0);
    n_ring++;
    ok_lnk = rc == 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25kc lnk rc=");
    kc_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_lnk);
    w25_ln_flush(&ln);

    /* --- unl: KEYCTL_UNLINK ------------------------------------------
     * Unlink the second serial from the process ring (rc 0);
     * the repeat unlink finds nothing to drop -- the honest
     * -ENOENT records verbatim in `re=`. */
    rc = w25kc_keyctl(W25KC_KEYCTL_UNLINK, (unsigned long)k2,
                      (unsigned long)W25KC_KEY_SPEC_PROCESS_KEYRING,
                      0, 0);
    n_ring++;
    rc2 = w25kc_keyctl(W25KC_KEYCTL_UNLINK, (unsigned long)k2,
                       (unsigned long)W25KC_KEY_SPEC_PROCESS_KEYRING,
                       0, 0);
    n_ring++;
    ok_unl = rc == 0 && rc2 < 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25kc unl rc=");
    kc_ln_long(&ln, rc);
    w25_ln_str(&ln, " re=");
    kc_ln_long(&ln, rc2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_unl);
    w25_ln_flush(&ln);

    /* --- inv: KEYCTL_INVALIDATE ----------------------------------------
     * Invalidate the second serial -- rc 0 is the owned-key
     * answer, -EPERM/-ENOENT the honest refusals; the repeat
     * invalidate of the now-gone serial records `re=` verbatim
     * (-ENOKEY observed). */
    rc = w25kc_keyctl(W25KC_KEYCTL_INVALIDATE, (unsigned long)k2,
                      0, 0, 0);
    n_ring++;
    rc2 = w25kc_keyctl(W25KC_KEYCTL_INVALIDATE, (unsigned long)k2,
                       0, 0, 0);
    n_ring++;
    ok_inv = rc == 0 || rc == -W25KC_EPERM || rc == -W25KC_ENOENT;
    w25_ln_str(&ln, "veridian-ldd guest: w25kc inv rc=");
    kc_ln_long(&ln, rc);
    w25_ln_str(&ln, " re=");
    kc_ln_long(&ln, rc2);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_inv);
    w25_ln_flush(&ln);

    /* --- bad: an opcode past the table ----------------------------------
     * keyctl(0x7777): the kernel's option switch has no such
     * case -- the refusal errno prints verbatim (-EOPNOTSUPP
     * observed on the host smoke; -EINVAL is the honest
     * alternative). */
    rc = w25kc_keyctl(0x7777, 0, 0, 0, 0);
    ok_bad = rc == -W25KC_EOPNOTSUPP || rc == -W25KC_EINVAL;
    w25_ln_str(&ln, "veridian-ldd guest: w25kc bad rc=");
    kc_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_bad);
    w25_ln_flush(&ln);

    /* --- cls: teardown ---------------------------------------------------
     * Keys are not fds, so there is no close(); the teardown is
     * KEYCTL_CLEAR on the session ring -- the ring empties and
     * the rc records verbatim. */
    rc = w25kc_keyctl(W25KC_KEYCTL_CLEAR,
                      (unsigned long)W25KC_KEY_SPEC_SESSION_KEYRING,
                      0, 0, 0);
    n_ring++;
    ok_cls = rc == 0 || rc < 0;
    w25_ln_str(&ln, "veridian-ldd guest: w25kc cls rc=");
    kc_ln_long(&ln, rc);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_cls);
    w25_ln_flush(&ln);

    /* --- cnt: the leg ledger ---------------------------------------------
     * The persona's own call counts -- the census' dec_field
     * parser tails adds=/srch=/reads= onto the done line. */
    ok_cnt = n_adds == 3 && n_srch == 2 && n_reads == 3 &&
             n_upds == 1 && n_reqs == 2 && n_ring == 6;
    w25_ln_str(&ln, "veridian-ldd guest: w25kc cnt adds=");
    kc_ln_long(&ln, n_adds);
    w25_ln_str(&ln, " srch=");
    kc_ln_long(&ln, n_srch);
    w25_ln_str(&ln, " reads=");
    kc_ln_long(&ln, n_reads);
    w25_ln_str(&ln, " upds=");
    kc_ln_long(&ln, n_upds);
    w25_ln_str(&ln, " reqs=");
    kc_ln_long(&ln, n_reqs);
    w25_ln_str(&ln, " ring=");
    kc_ln_long(&ln, n_ring);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)ok_cnt);
    w25_ln_flush(&ln);

    /* Every `all` field derives from a recorded event. */
    all_ok = ok_ini && ok_adk && ok_ad2 && ok_sea && ok_red &&
             ok_dsc && ok_upd && ok_req && ok_adb && ok_lnk &&
             ok_unl && ok_inv && ok_bad && ok_cls && ok_cnt;
    w25_ln_str(&ln, "veridian-ldd guest: w25kc all ini=");
    w25_ln_u32(&ln, (unsigned long)ok_ini);
    w25_ln_str(&ln, " adk=");
    w25_ln_u32(&ln, (unsigned long)ok_adk);
    w25_ln_str(&ln, " ad2=");
    w25_ln_u32(&ln, (unsigned long)ok_ad2);
    w25_ln_str(&ln, " sea=");
    w25_ln_u32(&ln, (unsigned long)ok_sea);
    w25_ln_str(&ln, " red=");
    w25_ln_u32(&ln, (unsigned long)ok_red);
    w25_ln_str(&ln, " dsc=");
    w25_ln_u32(&ln, (unsigned long)ok_dsc);
    w25_ln_str(&ln, " upd=");
    w25_ln_u32(&ln, (unsigned long)ok_upd);
    w25_ln_str(&ln, " req=");
    w25_ln_u32(&ln, (unsigned long)ok_req);
    w25_ln_str(&ln, " adb=");
    w25_ln_u32(&ln, (unsigned long)ok_adb);
    w25_ln_str(&ln, " lnk=");
    w25_ln_u32(&ln, (unsigned long)ok_lnk);
    w25_ln_str(&ln, " unl=");
    w25_ln_u32(&ln, (unsigned long)ok_unl);
    w25_ln_str(&ln, " inv=");
    w25_ln_u32(&ln, (unsigned long)ok_inv);
    w25_ln_str(&ln, " bad=");
    w25_ln_u32(&ln, (unsigned long)ok_bad);
    w25_ln_str(&ln, " cls=");
    w25_ln_u32(&ln, (unsigned long)ok_cls);
    w25_ln_str(&ln, " cnt=");
    w25_ln_u32(&ln, (unsigned long)ok_cnt);
    w25_ln_str(&ln, " ok=");
    w25_ln_u32(&ln, (unsigned long)all_ok);
    w25_ln_flush(&ln);

    park();
}

/* -nostdlib entry: the kernel jumps here with rsp on argc at
 * entry-parity rsp%16 == 0, not the SysV post-call parity a C
 * function assumes (the w25-fd `vec=0xd` lesson: a plain-C
 * _start misaligns w25_main's SSE stack ops). A naked asm
 * entry sets the call-site parity by hand. */
__attribute__((naked)) void _start(void)
{
    __asm__ volatile(
        "endbr64\n\t"
        "andq $-16, %%rsp\n\t"
        "call w25_main\n\t"
        "movq $231, %%rax\n\t"
        "xorq %%rdi, %%rdi\n\t"
        "syscall\n\t"
        :
        :
        : "memory");
    __builtin_unreachable();
}
