# W25_ENOSYS_FRONTIER -- the last unmeasured syscall numbers + the corpus census

Lane `w25-enosys-frontier` (`feat/w25-enosys-frontier`, wire prefix `w25en`).
Two surfaces, one lane: (1) syscall nrs 454..462 on x86_64 -- the LAST
numbers no prior lane called -- measured end-to-end as ONE honest
-ENOSYS taxonomy; (2) the corpus-completeness census: an auditable
nr -> lane classification for every x86_64 nr 0..462.

## Wire-prefix divergence (disclosed)

The dispatch prescribed the `w25ef` mark prefix; that prefix is
w25-eventfd's live census surface (`w25ef_*` counters, `w25ef <stage>`
marks). This lane rides `w25en` everywhere -- persona marks, the
census arm/blob, pins, this doc, the sidecar. (w25ss -> w25hs
precedent: rename fully, disclose in every record surface.)

## Surface verdicts (guest = Alpine 6.6.14-0-virt)

| nr | name | lands in kernel | guest verdict | host 6.8.0-1061-aws |
|----|------|-----------------|---------------|-------------------|
| 454 | futex_wake | 6.7 | -ENOSYS x3 | -EINVAL x3 |
| 455 | futex_wait | 6.7 | -ENOSYS x3 | -EINVAL x3 |
| 456 | futex_requeue | 6.7 | -ENOSYS x3 | -EINVAL x3 |
| 457 | statmount | 6.8 | -ENOSYS x3 | -EINVAL/-EINVAL/-EFAULT |
| 458 | listmount | 6.8 | -ENOSYS x3 | -EINVAL/-EINVAL/-EFAULT |
| 459 | lsm_get_self_attr | 6.8 | -ENOSYS x3 | -EINVAL x3 |
| 460 | lsm_set_self_attr | 6.8 | -ENOSYS x3 | -EINVAL x3 |
| 461 | lsm_list_modules | 6.8 | -ENOSYS x3 | -EFAULT x3 |
| 462 | mseal | 6.10 | -ENOSYS x3 | -ENOSYS x3 |
| 463 | (beyond 6.6 table) | -- | -ENOSYS | -ENOSYS |
| 4294967295 | (32-bit saturation) | -- | -ENOSYS | -ENOSYS |
| 39 | getpid (machinery sanity) | always | pid=1 (live) | pid (live) |

A doorless nr is argument-blind: entry_SYSCALL_64 stamps pt_regs.ax
= -ENOSYS before the dispatcher parses args, so each nr's
valid-args / bogus-flags / null-ptr triplet answers -38 verbatim.
That uniformity IS the verdict -- this is the honest -ENOSYS family
pattern the map_shadow_stack lane set for nr-453-adjacent doors.

Guest-side absence proof: the committed bzImage's gzip stream
(offset 16057, vmlinux 33856000 bytes) greppable `__x64_sys_*`
name region carries NONE of the nine names under exact-name
matching (kernel/logs/w25-enosys-frontier/kallsyms-absence.log).
The name region is partial (no-arg SYSCALL_DEFINE0 names like
__x64_sys_getpid are absent despite live doors), so kallsyms
absence is supporting evidence; the decisive fact is the 6.6
x86_64 syscall table ending at nr 453.

## Wire shape

16 counted `w25en <stage>` marks in wire order: `ini` (pid=1
ppid=0 identity) -> `san` (getpid through the counted door --
machinery sanity before the family verdict) -> `454`..`462`
(per-nr v=/f=/n= triplet) -> `b63` (nr 463 boundary) -> `bff`
(0xffffffff) -> `cnt` ledger (cl=30 en=29 pv=1) -> `all` +
`all+` (split presence list). Emit-after-check; `w25en fail
<s>` sits between prefix and stage so it can never alias; the
`w25xz` hush preamble is uncounted; single COM1 writer. The
leg-side compact census: W25EN_STAGES_B [u8;64] .data blob +
W25EN_CTRS [AtomicU8;19] + ONE w25en_arm prefix-scan
bare-called at x2 sites after w25hn_arm + w25qc_dec_field
ledger reuse + loop-driven `w25en done:` strictly after
`w25hn done:`.

## Coverage census -- nr -> lane map, x86_64 nrs 0..462

Method (auditable): every `tools/linux-guest/src/w25*-init.c`
persona + `w25*-uart.h` header was scanned for `W25*_SYS_*`
numeric door defines; each nr maps to its lane name. A nr not
claimed by any persona is then classified against the 6.6
x86_64 table: nrs 335..423 are reserved (never assigned);
nrs 454..462 are post-6.6 additions; the NI stub list
(uselib 134, _sysctl 156, create_module 174,
get_kernel_syms 177, query_module 178, nfsservctl 180,
getpmsg 181, putpmsg 182, afs_syscall 183, tuxcall 184,
security 185, set_thread_area 205, get_thread_area 211,
epoll_ctl_old 214, epoll_wait_old 215, vserver 236)
is wired to sys_ni on 6.6 -> -ENOSYS. Everything else is a
real 6.6 door no persona calls -- `present-uncalled(6.6)`,
disclosed honestly rather than folded into either bucket; the
real covered-uncalled doors are exactly four: 26 msync,
167 swapon, 259 mknodat, and 438 pidfd_getfd.
Caveat (method limitation, corr-w25-enosys-frontier): the
define-scan credits a nr only to lanes whose own files define
W25*_SYS_*, so a lane probing through an INCLUDED header's
define (w25-futex rides w25-pt-uart.h:71) or through a
literal-nr call (w25-madvise-uart.h:107 / w25-mremap-uart.h:99
issue w25_sc2(11,..)) is under-credited -- attribution gaps of
that shape are annotated per-row, not silently folded away.

| nr | class |
|----|-------|
| 0 | measured(proc) |
| 1 | measured(proc/seccomp) |
| 2 | measured(proc) |
| 3 | measured(proc) |
| 4 | measured(fifo/fspick/mount_api/mount_setattr/vfs_links) |
| 5 | measured(fchmodat2/handle_at/memfd/memfd_secret/mount) |
| 6 | measured(vfs_links) |
| 7 | measured(eventfd/fd/fifo/ipv6/pidfd/sigfd/timerfd/unix) |
| 8 | measured(cachestat/copy_file_range/fsync_dir/memfd/memfd_secret/sendfile) |
| 9 | measured(cachestat/io_uring/memfd/memfd_secret/mmap/pt/rlimit/userfaultfd) |
| 10 | measured(cachestat/map_shadow_stack/memfd_secret/mmap) |
| 11 | measured(cachestat/io_uring/map_shadow_stack/memfd/memfd_secret/mmap/pt/userfaultfd) |
| 12 | present-uncalled(6.6) |
| 13 | measured(fd/futex_waitv/mmap/mq/restart_syscall/seccomp/sendfile/sig/sigfd) |
| 14 | measured(fd/mmap/process_mrelease/sig/sigfd) |
| 15 | measured(futex_waitv/mmap/mq/restart_syscall/sig) |
| 16 | measured(proc) |
| 17 | measured(aio/cachestat/copy_file_range/fadvise/io_uring/memfd_secret/syncfs/vfs_links) |
| 18 | measured(memfd_secret/syncfs) |
| 19 | present-uncalled(6.6) |
| 20 | present-uncalled(6.6) |
| 21 | measured(faccessat2) |
| 22 | measured(cap_prctl/proc) |
| 23 | measured(unix) |
| 24 | measured(ipv6/netlink_route/pt/sched) |
| 25 | measured(mremap) |
| 26 | present-uncalled(6.6) |
| 27 | measured(memfd_secret/mincore) |
| 28 | measured(madvise/map_shadow_stack/memfd_secret) |
| 29 | measured(sysvshm) |
| 30 | measured(sysvshm) |
| 31 | measured(sysvshm) |
| 32 | present-uncalled(6.6) |
| 33 | measured(proc) |
| 34 | measured(proc) |
| 35 | measured(proc/restart_syscall) |
| 36 | measured(itimer) |
| 37 | present-uncalled(6.6) |
| 38 | measured(itimer/ppoll) |
| 39 | measured(enosys/proc) |
| 40 | measured(sendfile) |
| 41 | measured(cachestat/ipv6/netlink_route) |
| 42 | measured(ipv6) |
| 43 | measured(ipv6) |
| 44 | measured(ipv6/netlink_route) |
| 45 | measured(ipv6/netlink_route) |
| 46 | measured(scm_rights/unix) |
| 47 | measured(netlink_route/scm_rights/unix) |
| 48 | measured(ipv6) |
| 49 | measured(ipv6/netlink_route) |
| 50 | measured(ipv6) |
| 51 | measured(ipv6/netlink_route) |
| 52 | measured(ipv6) |
| 53 | measured(epoll/ppoll/scm_rights/sendfile/unix) |
| 54 | present-uncalled(6.6) |
| 55 | present-uncalled(6.6) |
| 56 | measured(cachestat/pt/userfaultfd) |
| 57 | measured(proc) |
| 58 | present-uncalled(6.6) |
| 59 | measured(proc) |
| 60 | measured(cachestat/clone3/mount_setattr/pt/userfaultfd) |
| 61 | measured(map_shadow_stack/proc) |
| 62 | measured(aio/fd/io_uring/mount_setattr/process_madvise/process_mrelease/ptrace/restart_syscall/sig/sigfd) |
| 63 | measured(unshare) |
| 64 | measured(sysvsem) |
| 65 | measured(sysvsem) |
| 66 | measured(sysvsem) |
| 67 | measured(sysvshm) |
| 68 | measured(sysvmsq) |
| 69 | measured(sysvmsq) |
| 70 | measured(sysvmsq) |
| 71 | measured(sysvmsq) |
| 72 | measured(close_range/flock/fspick/memfd/memfd_secret/perf_event/scm_rights) |
| 73 | present-uncalled(6.6) |
| 74 | measured(cachestat/fsync_dir/madvise/memfd_secret) |
| 75 | measured(fsync_dir) |
| 76 | present-uncalled(6.6) |
| 77 | measured(cachestat/memfd/memfd_secret/mincore) |
| 78 | present-uncalled(6.6) |
| 79 | measured(chroot) |
| 80 | measured(chroot/faccessat2/fchmodat2/fspick) |
| 81 | measured(chroot) |
| 82 | measured(fsync_dir/inotify/vfs_links) |
| 83 | measured(chroot/copy_file_range/faccessat2/fchmodat2/fspick/fsync_dir/handle_at/inotify/mount_api/mount_setattr/openat2/statfs/statx) |
| 84 | measured(copy_file_range/fsync_dir/handle_at/statfs/statx) |
| 85 | present-uncalled(6.6) |
| 86 | measured(vfs_links) |
| 87 | measured(copy_file_range/fsync_dir/handle_at/inotify/mincore/mount_setattr/statfs/statx/vfs_links) |
| 88 | measured(faccessat2/fchmodat2/fspick/handle_at/mount_setattr/openat2/statx/vfs_links/xattr) |
| 89 | measured(fspick/unshare/vfs_links) |
| 90 | measured(inotify) |
| 91 | present-uncalled(6.6) |
| 92 | measured(faccessat2) |
| 93 | present-uncalled(6.6) |
| 94 | present-uncalled(6.6) |
| 95 | measured(faccessat2/fchmodat2) |
| 96 | present-uncalled(6.6) |
| 97 | measured(rlimit) |
| 98 | measured(rlimit) |
| 99 | present-uncalled(6.6) |
| 100 | present-uncalled(6.6) |
| 101 | measured(ptrace) |
| 102 | measured(process_madvise/process_mrelease/seccomp) |
| 103 | measured(kmsg) |
| 104 | measured(process_mrelease) |
| 105 | measured(acct/fchmodat2/handle_at/landlock/mount_setattr/process_madvise/process_mrelease/quotactl/rlimit/sched_affinity/unshare) |
| 106 | present-uncalled(6.6) |
| 107 | measured(process_mrelease/seccomp) |
| 108 | present-uncalled(6.6) |
| 109 | present-uncalled(6.6) |
| 110 | measured(proc) |
| 111 | present-uncalled(6.6) |
| 112 | present-uncalled(6.6) |
| 113 | present-uncalled(6.6) |
| 114 | present-uncalled(6.6) |
| 115 | present-uncalled(6.6) |
| 116 | measured(faccessat2/quotactl) |
| 117 | measured(faccessat2) |
| 118 | measured(faccessat2) |
| 119 | measured(faccessat2) |
| 120 | measured(faccessat2) |
| 121 | present-uncalled(6.6) |
| 122 | present-uncalled(6.6) |
| 123 | present-uncalled(6.6) |
| 124 | present-uncalled(6.6) |
| 125 | measured(cap_prctl) |
| 126 | measured(cap_prctl) |
| 127 | present-uncalled(6.6) |
| 128 | present-uncalled(6.6) |
| 129 | present-uncalled(6.6) |
| 130 | present-uncalled(6.6) |
| 131 | present-uncalled(6.6) |
| 132 | present-uncalled(6.6) |
| 133 | measured(fifo) |
| 134 | -ENOSYS(6.6) |
| 135 | present-uncalled(6.6) |
| 136 | present-uncalled(6.6) |
| 137 | measured(fspick/mount_api/mount_setattr/statfs) |
| 138 | measured(statfs) |
| 139 | present-uncalled(6.6) |
| 140 | measured(sched) |
| 141 | measured(sched) |
| 142 | measured(sched) |
| 143 | measured(sched) |
| 144 | measured(process_mrelease/sched) |
| 145 | measured(process_mrelease/sched) |
| 146 | measured(sched) |
| 147 | measured(sched) |
| 148 | measured(sched) |
| 149 | measured(process_madvise) |
| 150 | measured(process_madvise) |
| 151 | present-uncalled(6.6) |
| 152 | present-uncalled(6.6) |
| 153 | present-uncalled(6.6) |
| 154 | present-uncalled(6.6) |
| 155 | measured(chroot) |
| 156 | -ENOSYS(6.6) |
| 157 | measured(acct/cap_prctl/landlock/seccomp) |
| 158 | measured(pt) |
| 159 | present-uncalled(6.6) |
| 160 | measured(rlimit) |
| 161 | measured(chroot) |
| 162 | present-uncalled(6.6) |
| 163 | measured(acct) |
| 164 | present-uncalled(6.6) |
| 165 | measured(fspick/proc) |
| 166 | measured(chroot/copy_file_range/faccessat2/fchmodat2/fspick/fsync_dir/handle_at/mount/mount_api/mount_setattr/quotactl/statfs/statx/syncfs/vfs_links/xattr) |
| 167 | present-uncalled(6.6) |
| 168 | present-uncalled(6.6) |
| 169 | present-uncalled(6.6) |
| 170 | measured(unshare) |
| 171 | present-uncalled(6.6) |
| 172 | present-uncalled(6.6) |
| 173 | measured(proc) |
| 174 | -ENOSYS(6.6) |
| 175 | present-uncalled(6.6) |
| 176 | present-uncalled(6.6) |
| 177 | -ENOSYS(6.6) |
| 178 | -ENOSYS(6.6) |
| 179 | measured(quotactl) |
| 180 | -ENOSYS(6.6) |
| 181 | -ENOSYS(6.6) |
| 182 | -ENOSYS(6.6) |
| 183 | -ENOSYS(6.6) |
| 184 | -ENOSYS(6.6) |
| 185 | -ENOSYS(6.6) |
| 186 | measured(pt/userfaultfd) |
| 187 | present-uncalled(6.6) |
| 188 | measured(xattr) |
| 189 | measured(xattr) |
| 190 | measured(xattr) |
| 191 | measured(xattr) |
| 192 | measured(xattr) |
| 193 | measured(xattr) |
| 194 | measured(xattr) |
| 195 | measured(xattr) |
| 196 | measured(xattr) |
| 197 | measured(xattr) |
| 198 | measured(xattr) |
| 199 | measured(xattr) |
| 200 | present-uncalled(6.6) |
| 201 | present-uncalled(6.6) |
| 202 | measured(futex/futex_waitv/pt/userfaultfd) |
| 203 | measured(process_madvise/process_mrelease/sched/sched_affinity) |
| 204 | measured(sched/sched_affinity) |
| 205 | -ENOSYS(6.6) |
| 206 | measured(aio) |
| 207 | measured(aio) |
| 208 | measured(aio) |
| 209 | measured(aio) |
| 210 | measured(aio) |
| 211 | -ENOSYS(6.6) |
| 212 | present-uncalled(6.6) |
| 213 | present-uncalled(6.6) |
| 214 | -ENOSYS(6.6) |
| 215 | -ENOSYS(6.6) |
| 216 | present-uncalled(6.6) |
| 217 | measured(chroot/fsync_dir/mount/vfs_links) |
| 218 | present-uncalled(6.6) |
| 219 | measured(restart_syscall) |
| 220 | present-uncalled(6.6) |
| 221 | measured(cachestat/fadvise) |
| 222 | measured(posix_timer) |
| 223 | measured(posix_timer) |
| 224 | measured(posix_timer) |
| 225 | measured(posix_timer) |
| 226 | measured(posix_timer) |
| 227 | present-uncalled(6.6) |
| 228 | measured(epoll/epoll_pwait2/eventfd/fd/fspick/futex/futex_waitv/getrandom/ipv6/itimer/keyctl/mount_api/mount_setattr/mq/netlink_route/posix_timer/ppoll/restart_syscall/timerfd) |
| 229 | present-uncalled(6.6) |
| 230 | measured(restart_syscall) |
| 231 | measured(proc) |
| 232 | measured(epoll/epoll_pwait2) |
| 233 | measured(epoll/epoll_pwait2/kcmp) |
| 234 | measured(futex_waitv) |
| 235 | present-uncalled(6.6) |
| 236 | -ENOSYS(6.6) |
| 237 | measured(mempolicy/mempolicy_home) |
| 238 | measured(mempolicy/mempolicy_home) |
| 239 | measured(mempolicy/mempolicy_home) |
| 240 | measured(mq) |
| 241 | measured(mq) |
| 242 | measured(mq) |
| 243 | measured(mq) |
| 244 | measured(mq) |
| 245 | measured(mq) |
| 246 | present-uncalled(6.6) |
| 247 | present-uncalled(6.6) |
| 248 | measured(keyctl) |
| 249 | measured(keyctl) |
| 250 | measured(keyctl) |
| 251 | present-uncalled(6.6) |
| 252 | present-uncalled(6.6) |
| 253 | present-uncalled(6.6) |
| 254 | measured(inotify) |
| 255 | measured(inotify) |
| 256 | present-uncalled(6.6) |
| 257 | measured(faccessat2/fchmodat2) |
| 258 | present-uncalled(6.6) |
| 259 | present-uncalled(6.6) |
| 260 | present-uncalled(6.6) |
| 261 | present-uncalled(6.6) |
| 262 | measured(fchmodat2) |
| 263 | measured(bpf) |
| 264 | present-uncalled(6.6) |
| 265 | present-uncalled(6.6) |
| 266 | present-uncalled(6.6) |
| 267 | present-uncalled(6.6) |
| 268 | measured(fchmodat2) |
| 269 | measured(faccessat2) |
| 270 | measured(ppoll) |
| 271 | measured(ppoll) |
| 272 | measured(mount_setattr/unshare) |
| 273 | present-uncalled(6.6) |
| 274 | present-uncalled(6.6) |
| 275 | measured(splice) |
| 276 | measured(splice) |
| 277 | measured(syncfs) |
| 278 | measured(splice) |
| 279 | present-uncalled(6.6) |
| 280 | present-uncalled(6.6) |
| 281 | present-uncalled(6.6) |
| 282 | present-uncalled(6.6) |
| 283 | measured(epoll/epoll_pwait2/eventfd/fd/ppoll/timerfd) |
| 284 | present-uncalled(6.6) |
| 285 | measured(memfd_secret) |
| 286 | measured(epoll/epoll_pwait2/eventfd/fd/ppoll/timerfd) |
| 287 | measured(eventfd/fd/timerfd) |
| 288 | present-uncalled(6.6) |
| 289 | measured(fd/sigfd) |
| 290 | measured(epoll/epoll_pwait2/eventfd/fd) |
| 291 | measured(epoll/epoll_pwait2/kcmp) |
| 292 | present-uncalled(6.6) |
| 293 | measured(sendfile/splice) |
| 294 | measured(inotify) |
| 295 | present-uncalled(6.6) |
| 296 | present-uncalled(6.6) |
| 297 | present-uncalled(6.6) |
| 298 | measured(perf_event) |
| 299 | present-uncalled(6.6) |
| 300 | measured(fanotify) |
| 301 | measured(fanotify) |
| 302 | present-uncalled(6.6) |
| 303 | measured(handle_at) |
| 304 | measured(handle_at) |
| 305 | present-uncalled(6.6) |
| 306 | measured(syncfs) |
| 307 | present-uncalled(6.6) |
| 308 | measured(unshare) |
| 309 | measured(rseq) |
| 310 | measured(process_vm) |
| 311 | measured(process_vm) |
| 312 | measured(kcmp) |
| 313 | present-uncalled(6.6) |
| 314 | measured(sched_attr) |
| 315 | measured(sched_attr) |
| 316 | present-uncalled(6.6) |
| 317 | measured(seccomp) |
| 318 | measured(getrandom) |
| 319 | measured(cachestat/memfd) |
| 320 | present-uncalled(6.6) |
| 321 | measured(bpf) |
| 322 | present-uncalled(6.6) |
| 323 | measured(userfaultfd) |
| 324 | measured(membarrier) |
| 325 | present-uncalled(6.6) |
| 326 | measured(copy_file_range) |
| 327 | present-uncalled(6.6) |
| 328 | present-uncalled(6.6) |
| 329 | measured(pkeys) |
| 330 | measured(pkeys) |
| 331 | measured(pkeys) |
| 332 | measured(statx) |
| 333 | present-uncalled(6.6) |
| 334 | measured(rseq) |
| 335 | -ENOSYS(6.6) |
| 336 | -ENOSYS(6.6) |
| 337 | -ENOSYS(6.6) |
| 338 | -ENOSYS(6.6) |
| 339 | -ENOSYS(6.6) |
| 340 | -ENOSYS(6.6) |
| 341 | -ENOSYS(6.6) |
| 342 | -ENOSYS(6.6) |
| 343 | -ENOSYS(6.6) |
| 344 | -ENOSYS(6.6) |
| 345 | -ENOSYS(6.6) |
| 346 | -ENOSYS(6.6) |
| 347 | -ENOSYS(6.6) |
| 348 | -ENOSYS(6.6) |
| 349 | -ENOSYS(6.6) |
| 350 | -ENOSYS(6.6) |
| 351 | -ENOSYS(6.6) |
| 352 | -ENOSYS(6.6) |
| 353 | -ENOSYS(6.6) |
| 354 | -ENOSYS(6.6) |
| 355 | -ENOSYS(6.6) |
| 356 | -ENOSYS(6.6) |
| 357 | -ENOSYS(6.6) |
| 358 | -ENOSYS(6.6) |
| 359 | -ENOSYS(6.6) |
| 360 | -ENOSYS(6.6) |
| 361 | -ENOSYS(6.6) |
| 362 | -ENOSYS(6.6) |
| 363 | -ENOSYS(6.6) |
| 364 | -ENOSYS(6.6) |
| 365 | -ENOSYS(6.6) |
| 366 | -ENOSYS(6.6) |
| 367 | -ENOSYS(6.6) |
| 368 | -ENOSYS(6.6) |
| 369 | -ENOSYS(6.6) |
| 370 | -ENOSYS(6.6) |
| 371 | -ENOSYS(6.6) |
| 372 | -ENOSYS(6.6) |
| 373 | -ENOSYS(6.6) |
| 374 | -ENOSYS(6.6) |
| 375 | -ENOSYS(6.6) |
| 376 | -ENOSYS(6.6) |
| 377 | -ENOSYS(6.6) |
| 378 | -ENOSYS(6.6) |
| 379 | -ENOSYS(6.6) |
| 380 | -ENOSYS(6.6) |
| 381 | -ENOSYS(6.6) |
| 382 | -ENOSYS(6.6) |
| 383 | -ENOSYS(6.6) |
| 384 | -ENOSYS(6.6) |
| 385 | -ENOSYS(6.6) |
| 386 | -ENOSYS(6.6) |
| 387 | -ENOSYS(6.6) |
| 388 | -ENOSYS(6.6) |
| 389 | -ENOSYS(6.6) |
| 390 | -ENOSYS(6.6) |
| 391 | -ENOSYS(6.6) |
| 392 | -ENOSYS(6.6) |
| 393 | -ENOSYS(6.6) |
| 394 | -ENOSYS(6.6) |
| 395 | -ENOSYS(6.6) |
| 396 | -ENOSYS(6.6) |
| 397 | -ENOSYS(6.6) |
| 398 | -ENOSYS(6.6) |
| 399 | -ENOSYS(6.6) |
| 400 | -ENOSYS(6.6) |
| 401 | -ENOSYS(6.6) |
| 402 | -ENOSYS(6.6) |
| 403 | -ENOSYS(6.6) |
| 404 | -ENOSYS(6.6) |
| 405 | -ENOSYS(6.6) |
| 406 | -ENOSYS(6.6) |
| 407 | -ENOSYS(6.6) |
| 408 | -ENOSYS(6.6) |
| 409 | -ENOSYS(6.6) |
| 410 | -ENOSYS(6.6) |
| 411 | -ENOSYS(6.6) |
| 412 | -ENOSYS(6.6) |
| 413 | -ENOSYS(6.6) |
| 414 | -ENOSYS(6.6) |
| 415 | -ENOSYS(6.6) |
| 416 | -ENOSYS(6.6) |
| 417 | -ENOSYS(6.6) |
| 418 | -ENOSYS(6.6) |
| 419 | -ENOSYS(6.6) |
| 420 | -ENOSYS(6.6) |
| 421 | -ENOSYS(6.6) |
| 422 | -ENOSYS(6.6) |
| 423 | -ENOSYS(6.6) |
| 424 | measured(pidfd) |
| 425 | measured(io_uring) |
| 426 | measured(io_uring) |
| 427 | measured(io_uring) |
| 428 | measured(mount_api/mount_setattr) |
| 429 | measured(mount_api/mount_setattr) |
| 430 | measured(mount_api/mount_setattr) |
| 431 | measured(fspick/mount_api/mount_setattr) |
| 432 | measured(fspick/mount_api/mount_setattr) |
| 433 | measured(fspick) |
| 434 | measured(pidfd/process_madvise/process_mrelease) |
| 435 | measured(clone3) |
| 436 | measured(close_range) |
| 437 | measured(openat2) |
| 438 | present-uncalled(6.6) |
| 439 | measured(faccessat2) |
| 440 | measured(process_madvise) |
| 441 | measured(epoll_pwait2) |
| 442 | measured(mount_setattr) |
| 443 | measured(quotactl) |
| 444 | measured(landlock) |
| 445 | measured(landlock) |
| 446 | measured(landlock) |
| 447 | measured(cachestat/memfd_secret) |
| 448 | measured(process_mrelease) |
| 449 | measured(futex_waitv) |
| 450 | measured(mempolicy_home) |
| 451 | measured(cachestat) |
| 452 | measured(fchmodat2) |
| 453 | measured(map_shadow_stack) |
| 454 | measured(enosys) |
| 455 | measured(enosys) |
| 456 | measured(enosys) |
| 457 | measured(enosys) |
| 458 | measured(enosys) |
| 459 | measured(enosys) |
| 460 | measured(enosys) |
| 461 | measured(enosys) |
| 462 | measured(enosys) |

Totals: 254 measured / 105 -ENOSYS(6.6) / 104 present-uncalled(6.6).

## Evidence

- kernel/logs/w25-enosys-frontier/host-probe.log -- the 6.8
  live-family reference + kallsyms recipe + fence ledger
- kernel/logs/w25-enosys-frontier/kallsyms-absence.log --
  per-nr exact-name absence proof on the committed bzImage
- kernel/logs/w25-enosys-frontier/dry-run.out/.strace --
  persona machinery dry-run on the 6.8 host (parks at 454
  ok=0 as designed: the -22 live-door contrast)
- kernel/logs/w25-enosys-frontier/elf-measure.txt --
  FEATURED union re-measure (demand 213, +43 headroom)
- kernel/logs/w25-enosys-frontier/carrier-release.host-smp1
  -m768.log -- the 6.6 guest wire (the -ENOSYS family)

## Corrections (corr-w25-enosys-frontier)

Post-review reclassifications on this matrix -- the record
heals closing `docs/tracku/reviews/w25-enosys-frontier.md`'s
F-W25EF-REV-1..5 (closure record
`docs/tracku/CORR_W25_ENOSYS_FRONTIER.md`):

- Census re-buckets: 26 msync, 167 swapon, and 259 mknodat are
  real 6.6 doors (tbl sys_* entry + __x64_sys_* name present
  in the committed vmlinux) and moved to
  present-uncalled(6.6); 134 uselib, 156 _sysctl,
  177 get_kernel_syms, 180 nfsservctl, 181 getpmsg,
  182 putpmsg, 205 set_thread_area, 211 get_thread_area,
  214 epoll_ctl_old, and 215 epoll_wait_old are NI stubs
  (runtime -38; seven of the ten lack their __x64_sys_* name
  in the guest kallsyms -- uselib, set_thread_area, and
  get_thread_area keep weak COND_SYSCALL stub names, which is
  what the name-presence method mistook for live doors) and
  moved to -ENOSYS(6.6). Totals re-derived: 254 measured /
  105 -ENOSYS / 104 present-uncalled.
- Nr 202's cell previously read
  `| 202 | measured(futex_waitv/pt/userfaultfd) |` and
  omitted the futex lane itself (its W25_SYS_futex define
  lives in the included w25-pt-uart.h:71); the row now
  credits futex. The same blind spot leaves nr 11
  under-attributed (w25-madvise-uart.h:107 /
  w25-mremap-uart.h:99 call w25_sc2(11,..) literally).
- host-probe.log's nr=458 bogus cell is arg-shape annotated
  in place: the recorded -22 is the non-~0 usize shape;
  usize=~0 hits the copyin bound before the flags mask and
  yields -14, matching the review's re-probe.
- The stub-list prose now binds each NI name to its upstream
  v6.6 syscall_64.tbl nr and adds _sysctl 156,
  set_thread_area 205, get_thread_area 211, epoll_ctl_old
  214, and epoll_wait_old 215, which the original list
  missed entirely.
- Provenance: the pack sha256 recorded in the impl sidecar
  (a405f551.., deterministic x2 on the lane box) is
  toolchain-bound -- the pack recipe is deterministic
  per-toolchain but the unversioned host gcc differs across
  boxes, so a verbatim re-pack elsewhere yields a different
  sha (038a4273.. x2) while /init stays 10712 bytes and the
  member list is identical.
