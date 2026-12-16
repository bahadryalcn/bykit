//! Wake on Git exit instead of rounding short queries up to the next sleep.
//! The caller still reaps the child and owns cancellation and the deadline.
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::process::Child;
use std::time::Duration;

#[cfg(target_os = "linux")]
pub(super) fn watch(child: &Child) -> Option<OwnedFd> {
    // SAFETY: pidfd_open takes a pid and flags, and returns a fresh close-on-exec
    // descriptor on success. Older kernels and restricted containers can decline.
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, child.id(), 0u32) };
    (fd >= 0).then(|| unsafe { OwnedFd::from_raw_fd(fd as _) })
}

#[cfg(target_os = "macos")]
pub(super) fn watch(child: &Child) -> Option<OwnedFd> {
    // SAFETY: kqueue returns a new descriptor. The registration is copied by
    // the kernel, has no user data, and disappears when the queue closes.
    unsafe {
        let fd = libc::kqueue();
        if fd < 0 {
            return None;
        }
        let queue = OwnedFd::from_raw_fd(fd);
        if libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) < 0 {
            return None;
        }
        let event = libc::kevent {
            ident: child.id() as _,
            filter: libc::EVFILT_PROC,
            flags: libc::EV_ADD | libc::EV_ONESHOT,
            fflags: libc::NOTE_EXIT,
            data: 0,
            udata: std::ptr::null_mut(),
        };
        (libc::kevent(fd, &event, 1, std::ptr::null_mut(), 0, std::ptr::null()) == 0)
            .then_some(queue)
    }
}

pub(super) fn wait(fd: &OwnedFd, remaining: Duration) -> bool {
    // A signal may be delivered to another thread. Recheck the shared flag
    // within the existing 5 ms upper bound even when poll isn't interrupted.
    let ms = remaining.as_nanos().div_ceil(1_000_000).min(5);
    let mut event = libc::pollfd {
        fd: fd.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: the descriptor is borrowed throughout and event is one writable pollfd.
    let result = unsafe { libc::poll(&mut event, 1, ms as _) };
    result == 0 || (result > 0 && event.revents & libc::POLLIN != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};
    use std::time::Instant;

    #[test]
    fn waiting_never_consumes_the_child_status() {
        // stdin holds the child open until the watcher has been installed.
        let mut child = Command::new("sh")
            .args(["-c", "read line; exit 7"])
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let fd = watch(&child);
        if let Some(fd) = &fd {
            assert!(wait(fd, Duration::from_millis(1)));
            assert!(child.try_wait().unwrap().is_none());
        }
        drop(child.stdin.take());
        if let Some(fd) = &fd {
            let start = Instant::now();
            while child.try_wait().unwrap().is_none() {
                assert!(start.elapsed() < Duration::from_secs(5));
                assert!(wait(fd, Duration::from_millis(5)));
            }
        }
        assert_eq!(child.wait().unwrap().code(), Some(7));
    }
}
