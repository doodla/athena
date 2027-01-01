//! Lets the real tmux run where Unix sockets may not be opened.
//!
//! tmux's client finds its server through a Unix socket. The worker's sandbox refuses to open those but has a loopback
//! network of its own, so this library, loaded into tmux alone, gives the two a loopback port instead. The socket's file
//! holds the port's number. Nothing outside tmux is reached that way, and the sandbox still refuses what it refused.
//! What is lost: an open file cannot be passed over such a connection, so nobody can attach to a session.
//!
//! tmux also reads `/proc` for the command and the directory of a pane, and there the numbers can be those of an outer
//! namespace (see `proc.rs`). Those reads are sent to the right place.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::fs;
use std::net::Ipv4Addr;

use libc::{AF_INET, AF_UNIX, sockaddr, sockaddr_in, sockaddr_un, socklen_t};

/// Programs started in tmux's windows must not get this library.
#[used]
#[unsafe(link_section = ".init_array")]
static AT_START: extern "C" fn() = {
    extern "C" fn forget() {
        // SAFETY: tmux has no second thread before `main`.
        unsafe { std::env::remove_var("LD_PRELOAD") };
    }
    forget
};

fn fail(code: c_int) -> c_int {
    // SAFETY: the address of this thread's errno is always valid.
    unsafe { *libc::__errno_location() = code };
    -1
}

/// The file a Unix address names, if it is one.
unsafe fn file(address: *const sockaddr) -> Option<String> {
    // SAFETY: the caller passes an address that is valid for its family, and tmux ends its paths with a zero.
    unsafe {
        ((*address).sa_family == AF_UNIX as u16)
            .then(|| CStr::from_ptr((*address.cast::<sockaddr_un>()).sun_path.as_ptr()).to_string_lossy().into_owned())
    }
}

fn loopback(port: u16) -> sockaddr_in {
    sockaddr_in {
        sin_family: AF_INET as u16,
        sin_port: port.to_be(),
        sin_addr: libc::in_addr { s_addr: u32::from(Ipv4Addr::LOCALHOST).to_be() },
        sin_zero: [0; 8],
    }
}

const SIZE: socklen_t = size_of::<sockaddr_in>() as socklen_t;

#[unsafe(no_mangle)]
extern "C" fn socket(family: c_int, kind: c_int, protocol: c_int) -> c_int {
    let family = if family == AF_UNIX { AF_INET } else { family };
    // SAFETY: a system call with plain numbers.
    unsafe { libc::syscall(libc::SYS_socket, family, kind, protocol) as c_int }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn bind(socket: c_int, address: *const sockaddr, length: socklen_t) -> c_int {
    // SAFETY: the caller keeps the contract of bind(2); the addresses made here outlive the calls.
    unsafe {
        let Some(path) = file(address) else { return libc::syscall(libc::SYS_bind, socket, address, length) as c_int };
        let (mut own, mut size) = (loopback(0), SIZE);
        if libc::syscall(libc::SYS_bind, socket, &raw const own, SIZE) != 0
            || libc::getsockname(socket, (&raw mut own).cast(), &raw mut size) != 0
        {
            return -1;
        }
        match fs::write(path, u16::from_be(own.sin_port).to_string()) {
            Ok(()) => 0,
            Err(error) => fail(error.raw_os_error().unwrap_or(libc::EIO)),
        }
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn connect(socket: c_int, address: *const sockaddr, length: socklen_t) -> c_int {
    // SAFETY: as for `bind`.
    unsafe {
        let Some(path) = file(address) else {
            return libc::syscall(libc::SYS_connect, socket, address, length) as c_int;
        };
        match fs::read_to_string(path) {
            Err(error) => fail(error.raw_os_error().unwrap_or(libc::EIO)),
            Ok(port) => match port.parse() {
                Err(_) => fail(libc::ECONNREFUSED),
                Ok(port) => libc::syscall(libc::SYS_connect, socket, &loopback(port), SIZE) as c_int,
            },
        }
    }
}

/// Sends the message without the open files that only a Unix socket can carry.
#[unsafe(no_mangle)]
unsafe extern "C" fn sendmsg(socket: c_int, message: *const libc::msghdr, flags: c_int) -> isize {
    // SAFETY: the caller keeps the contract of sendmsg(2).
    unsafe {
        let mut message = *message;
        (message.msg_control, message.msg_controllen) = (std::ptr::null_mut(), 0);
        libc::syscall(libc::SYS_sendmsg, socket, &raw const message, flags) as isize
    }
}

/// Who is at the other end? This sandbox's network holds this user's programs only.
#[unsafe(no_mangle)]
unsafe extern "C" fn getsockopt(
    socket: c_int,
    level: c_int,
    name: c_int,
    value: *mut c_void,
    length: *mut socklen_t,
) -> c_int {
    // SAFETY: the caller keeps the contract of getsockopt(2), which for SO_PEERCRED means room for a `ucred`.
    unsafe {
        let code = libc::syscall(libc::SYS_getsockopt, socket, level, name, value, length) as c_int;
        if code == 0 && level == libc::SOL_SOCKET && name == libc::SO_PEERCRED {
            let peer = &mut *value.cast::<libc::ucred>();
            (peer.uid, peer.gid) = (libc::geteuid(), libc::getegid());
        }
        code
    }
}

/// `/proc/<number>/…` with the number that `/proc` itself uses for that process of this namespace.
fn outer(path: &str) -> Option<String> {
    let (inner, rest) = path.strip_prefix("/proc/")?.split_once('/')?;
    inner.parse::<u32>().ok()?;
    let depth = ids(&fs::read_to_string("/proc/self/status").ok()?).len();
    fs::read_dir("/proc").ok()?.flatten().find_map(|entry| {
        let outer = entry.file_name().into_string().ok().filter(|n| n.parse::<u32>().is_ok())?;
        let status = fs::read_to_string(entry.path().join("status")).ok()?;
        (ids(&status).get(depth - 1)? == inner).then(|| format!("/proc/{outer}/{rest}"))
    })
}

fn ids(status: &str) -> Vec<String> {
    let line = status.lines().find_map(|l| l.strip_prefix("NSpid:"));
    line.unwrap_or("").split_whitespace().map(str::to_owned).collect()
}

unsafe fn translated(path: *const c_char) -> CString {
    // SAFETY: the caller passes a path that ends with a zero.
    let path = unsafe { CStr::from_ptr(path) };
    let other = path.to_str().ok().and_then(outer).and_then(|p| CString::new(p).ok());
    other.unwrap_or_else(|| path.to_owned())
}

#[unsafe(no_mangle)]
unsafe extern "C" fn fopen(path: *const c_char, mode: *const c_char) -> *mut libc::FILE {
    // SAFETY: the caller keeps the contract of fopen(3). `fopen64` is the same function under a name not replaced here.
    unsafe { libc::fopen64(translated(path).as_ptr(), mode) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn readlink(path: *const c_char, into: *mut c_char, size: usize) -> isize {
    // SAFETY: the caller keeps the contract of readlink(2).
    unsafe { libc::syscall(libc::SYS_readlinkat, libc::AT_FDCWD, translated(path).as_ptr(), into, size) as isize }
}
