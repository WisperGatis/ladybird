/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */

// Seatbelt profile fragments, copied verbatim from the C++ implementation that this crate replaces. Seatbelt parses
// these as-is, so the text must not change except where the code in seatbelt.rs appends to it.

pub const MACH_IOKIT_PROPERTIES_DENY: &str = r#"
(allow iokit-get-properties)
(deny iokit-get-properties
    (iokit-property
        "IOMACAddress"
        "IOPlatformSerialNumber"
        "IOPlatformUUID"
        "mlb-serial-number"
        "serial-number"))
"#;

pub const MACH_FONTS: &str = r#"
(allow mach-lookup
    (global-name "com.apple.fonts")
    (global-name "com.apple.FontObjectsServer"))
"#;

pub const MACH_AUDIO: &str = r#"
(allow mach-lookup
    (global-name "com.apple.audio.audiohald")
    (global-name "com.apple.audio.AudioSession")
    (xpc-service-name "com.apple.audio.SandboxHelper"))
"#;

pub const MACH_AUDIO_COMPONENT: &str = r#"
(allow mach-lookup
    (global-name "com.apple.audio.AudioComponentRegistrar"))
"#;

pub const MACH_VIDEO_DECODING: &str = r#"
(allow mach-lookup
    (xpc-service-name "com.apple.coremedia.videodecoder"))
"#;

pub const FCNTL_GETPATH: &str = r#"
(allow system-fcntl
    (fcntl-command F_GETPATH))
"#;

pub const MACH_IOSURFACE: &str = r#"
(allow iokit-open-user-client
    (iokit-user-client-class "IOSurfaceRootUserClient"))
"#;

pub const MACH_GPU: &str = r#"
(allow mach-lookup
    (global-name "com.apple.CARenderServer")
    (xpc-service-name "com.apple.MTLCompilerService"))

; Metal loads the driver bundles for some GPUs from here.
(allow file-read* file-test-existence
    (subpath "/Library/GPUBundles"))

"#;

pub const MACH_DISPLAY: &str = r#"
(allow mach-lookup
    (global-name "com.apple.windowserver.active"))
"#;

pub const PROFILE_BASE: &str = r#"
(version 1)

; Seatbelt otherwise adds syscalls that it thinks go with the allowed operations, such as fork() with process-fork.
(disable-syscall-inference)

(deny default
    (with message "Ladybird macOS sandbox default deny"))

(deny process-info*)
(allow process-info-pidinfo process-info-rusage process-info-setcontrol
    (target self))
(allow signal (target self))
(allow sysctl-read
    (sysctl-name
        "hw.activecpu"
        "hw.byteorder"
        "hw.cachelinesize"
        "hw.cachesize"
        "hw.cpufamily"
        "hw.cpusubfamily"
        "hw.cputype"
        "hw.l1dcachesize"
        "hw.l1icachesize"
        "hw.l2cachesize"
        "hw.l3cachesize"
        "hw.logicalcpu"
        "hw.logicalcpu_max"
        "hw.machine"
        "hw.memsize"
        "hw.model"
        "hw.ncpu"
        "hw.nperflevels"
        "hw.pagesize"
        "hw.pagesize_compat"
        "hw.physicalcpu"
        "hw.physicalcpu_max"
        "hw.tbfrequency"
        "hw.tbfrequency_compat"
        "hw.vectorunit"
        "kern.bootargs"
        "kern.hv_vmm_present"
        "kern.maxfilesperproc"
        "kern.osproductversion"
        "kern.osrelease"
        "kern.ostype"
        "kern.osvariant_status"
        "kern.osversion"
        "kern.secure_kernel"
        "kern.usrstack64"
        "kern.version"
        "kern.willshutdown"
        "machdep.cpu.brand_string"
        "sysctl.name2oid"
        "sysctl.proc_cputype"
        "sysctl.proc_translated"
        "vm.malloc_ranges")
    (sysctl-name-prefix "hw.optional.")
    (sysctl-name-prefix "hw.perflevel"))
(allow ipc-posix-shm-write-create ipc-posix-shm-write-unlink
    (ipc-posix-name-prefix "/shm-"))
(allow network-outbound
    (literal "/private/var/run/syslog"))

(deny syscall-unix
    (with send-signal SIGKILL)
    (with message "Ladybird macOS sandbox syscall deny"))

(allow syscall-unix
    (syscall-group-bsdthread)
    (syscall-group-close)
    (syscall-group-fcntl)
    (syscall-group-kevent)
    (syscall-group-kqueue)
    (syscall-group-mkdir)
    (syscall-group-open)
    (syscall-group-open-dprotected)
    (syscall-group-pthread)
    (syscall-group-pthread-cv)
    (syscall-group-pthread-locks)
    (syscall-group-read)
    (syscall-group-recv)
    (syscall-group-rlimit)
    (syscall-group-select)
    (syscall-group-send)
    (syscall-group-signal)
    (syscall-group-sockopt)
    (syscall-group-stat)
    (syscall-group-statfs)
    (syscall-group-ulock)
    (syscall-group-write)
    (syscall-number
        SYS___disable_threadsignal
        SYS___mac_syscall
        SYS___semwait_signal
        SYS___semwait_signal_nocancel
        SYS_abort_with_payload
        SYS_access
        SYS_change_fdguard_np
        SYS_connect
        SYS_connect_nocancel
        SYS_crossarch_trap
        SYS_csops
        SYS_csops_audittoken
        SYS_dup
        SYS_exit
        SYS_faccessat
        SYS_fileport_makefd
        SYS_fileport_makeport
        SYS_fgetattrlist
        SYS_fgetxattr
        SYS_fremovexattr
        SYS_fsetxattr
        SYS_flock
        SYS_fsgetpath
        SYS_fsync
        SYS_ftruncate
        SYS_getaudit_addr
        SYS_getattrlist
        SYS_getattrlistbulk
        SYS_getdirentries64
        SYS_getentropy
        SYS_getegid
        SYS_geteuid
        SYS_getgid
        SYS_getpeername
        SYS_getpid
        SYS_getpriority
        SYS_getrusage
        SYS_getsockname
        SYS_gettid
        SYS_gettimeofday
        SYS_getuid
        SYS_getxattr
        SYS_ioctl
        SYS_issetugid
        SYS_kdebug_trace
        SYS_kdebug_trace64
        SYS_kdebug_trace_string
        SYS_kdebug_typefilter
        SYS_listxattr
        SYS_lseek
        SYS_madvise
        SYS_mlock
        SYS_mmap
        SYS_mprotect
        SYS_mremap_encrypted
        SYS_msync
        SYS_munlock
        SYS_munmap
        SYS_open
        SYS_open_nocancel
        SYS_openat
        SYS_openat_nocancel
        SYS_os_fault_with_payload
        SYS_pathconf
        SYS_persona
        SYS_pipe
        SYS_poll
        SYS_proc_info
        SYS_readlink
        SYS_removexattr
        SYS_rename
        SYS_rmdir
        SYS_sendfile
        SYS_setxattr
        SYS_shm_open
        SYS_shm_unlink
        SYS_shared_region_check_np
        SYS_shared_region_map_and_slide_2_np
        SYS_socket
        SYS_socketpair
        SYS_sysctl
        SYS_sysctlbyname
        SYS_thread_selfid
        SYS_umask
        SYS_unlink
        SYS_unlinkat
        SYS_work_interval_ctl
        SYS_workq_kernreturn
        SYS_workq_open))

; System frameworks ask for the mount table, the host UUID and the System Integrity Protection state while they set
; themselves up, and cope when they cannot have them. Fail these calls instead of killing the helper.
(deny syscall-unix
    (with errno 1)
    (syscall-number
        SYS_csrctl
        SYS_getfsstat
        SYS_getfsstat64
        SYS_gethostuuid))

; Mach vouchers carry attributes through the kernel's voucher attribute managers, which parse recipes that the caller
; provides. The helpers do not create vouchers of their own.
(deny syscall-mach
    (machtrap-number MSC_host_create_mach_voucher_trap))

(deny dynamic-code-generation)
(deny iokit-get-properties)
(deny nvram*)

(deny file-lock)

; NB: dyld needs F_ADDFILESIGS_RETURN to load libraries after the sandbox is in place, for example Metal's GPU plugin.
(deny system-fcntl)
(allow system-fcntl
    (fcntl-command
        F_ADDFILESIGS_RETURN
        F_BARRIERFSYNC
        F_CHECK_LV
        F_DUPFD
        F_DUPFD_CLOEXEC
        F_FULLFSYNC
        F_GETFD
        F_GETFL
        F_GETLK
        F_GETNOSIGPIPE
        F_GETPROTECTIONCLASS
        F_NOCACHE
        F_OFD_GETLK
        F_OFD_SETLK
        F_OFD_SETLKW
        F_RDADVISE
        F_SETFD
        F_SETFL
        F_SETLK
        F_SETLKW
        F_SETNOSIGPIPE))

(deny file-test-existence)

(allow file-read-metadata file-test-existence
    (literal "/Library")
    (literal "/System/Volumes/Data")
    (literal "/etc")
    (literal "/private")
    (literal "/private/etc")
    (literal "/private/tmp")
    (literal "/private/var")
    (literal "/private/var/db")
    (literal "/tmp")
    (literal "/usr")
    (literal "/var"))

(allow file-read* file-test-existence
    (literal "/")
    (literal "/dev/null")
    (literal "/dev/random")
    (literal "/dev/urandom")
    (literal "/etc/localtime")
    (literal "/private/etc/localtime")
    (subpath "/etc/ssl")
    (subpath "/private/etc/ssl")
    (subpath "/System")
    (subpath "/Library/Preferences/Logging")
    (subpath "/private/var/db/timezone")
    (subpath "/var/db/timezone")
    (subpath "/usr/lib")
    (subpath "/usr/share"))

(allow file-map-executable
    (subpath "/System")
    (subpath "/usr/lib"))

"#;

pub const PROFILE_NETWORK: &str = r#"
; Connect to hosts on the network and to the system's network daemons, but not to local sockets of other processes.
(allow network-outbound
    (remote ip)
    (control-name "com.apple.netsrc")
    (literal "/private/var/run/mDNSResponder"))

; SecTrust evaluates TLS certificates through the per-user trust daemon.
(allow mach-lookup
    (global-name "com.apple.trustd.agent"))

; Sharing a port with another socket would let a helper receive traffic that is meant for another process.
(deny socket-option-set
    (require-all
        (socket-option-level SOL_SOCKET)
        (socket-option-name SO_REUSEADDR SO_REUSEPORT)))

(allow sysctl-read
    (sysctl-name-prefix "net.routetable."))
(allow system-socket
    (require-all
        (socket-domain AF_SYSTEM)
        (socket-protocol 2)))
(allow system-necp-client-action)
(allow file-test-existence
    (literal "/private/var/run/mDNSResponder")
    (literal "/var/run/mDNSResponder"))
(allow syscall-unix
    (syscall-number
        SYS___channel_open
        SYS_necp_client_action
        SYS_necp_open))
"#;
