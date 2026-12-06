//! SIGINT, SIGTERM and SIGHUP while bykit waits for a program it started (Unix).
//!
//! Such a program leads a process group of its own, so that bykit can stop it together
//! with what it started. A Ctrl-C in the terminal, or a signal that a caller sends to bykit,
//! does not reach that group: left alone, the signal would end bykit and the program would
//! go on. So while a `Watch` exists, these signals only leave a note here, and the code that
//! waits for the program stops it. On Windows nothing here does anything.

#[cfg(unix)]
use std::sync::{
    atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering},
    Mutex,
};

/// The first signal that came while a `Watch` existed, or 0.
#[cfg(unix)]
static RECEIVED: AtomicI32 = AtomicI32::new(0);
/// How many of them came.
#[cfg(unix)]
static COUNT: AtomicU32 = AtomicU32::new(0);
/// Set by code that tells about the signal itself and makes bykit exit with 128 + signal.
#[cfg(unix)]
static REPORTED: AtomicBool = AtomicBool::new(false);

#[cfg(unix)]
const SIGNALS: [libc::c_int; 3] = [libc::SIGINT, libc::SIGTERM, libc::SIGHUP];

/// How many `Watch` values exist, and what each signal did before the first of them.
#[cfg(unix)]
static WATCHES: Mutex<(usize, Vec<(libc::c_int, libc::sigaction)>)> = Mutex::new((0, Vec::new()));

/// The signal handler. It only stores to atomics: no allocation, no lock, no output.
#[cfg(unix)]
extern "C" fn note(signal: libc::c_int) {
    let _ = RECEIVED.compare_exchange(0, signal, Ordering::SeqCst, Ordering::SeqCst);
    COUNT.fetch_add(1, Ordering::SeqCst);
}

/// While one exists, SIGINT, SIGTERM and SIGHUP do not end bykit: `received` tells of them.
/// Create it before the program starts and keep it until the program has been stopped or
/// has ended.
///
/// When the last one is dropped, the signals do again what they did before. If one came and
/// nobody called `reported`, bykit then sends it to itself and ends by it, as it would have
/// without the watch. This is how a signal ends bykit when it came while a helper such as
/// git ran, or just after the last look at `received`.
pub struct Watch(());

impl Watch {
    pub fn start() -> Self {
        #[cfg(unix)]
        {
            let mut watches = WATCHES.lock().unwrap_or_else(|e| e.into_inner());
            if watches.0 == 0 {
                for signal in SIGNALS {
                    // SAFETY: both structures are valid for the calls, and `note` is safe to
                    // run as a signal handler. An ignored signal stays ignored (`nohup`, a
                    // background job of a shell), so bykit never hears of it.
                    unsafe {
                        let mut old: libc::sigaction = std::mem::zeroed();
                        if libc::sigaction(signal, std::ptr::null(), &mut old) != 0
                            || old.sa_sigaction == libc::SIG_IGN
                        {
                            continue;
                        }
                        let mut new: libc::sigaction = std::mem::zeroed();
                        new.sa_sigaction = note as extern "C" fn(libc::c_int) as libc::sighandler_t;
                        libc::sigemptyset(&mut new.sa_mask);
                        // Reads and writes that a signal interrupts go on by themselves.
                        new.sa_flags = libc::SA_RESTART;
                        if libc::sigaction(signal, &new, std::ptr::null_mut()) == 0 {
                            watches.1.push((signal, old));
                        }
                    }
                }
            }
            watches.0 += 1;
        }
        Self(())
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            let mut watches = WATCHES.lock().unwrap_or_else(|e| e.into_inner());
            watches.0 -= 1;
            if watches.0 > 0 {
                return;
            }
            for (signal, old) in watches.1.drain(..) {
                // SAFETY: `old` is what sigaction returned for this signal.
                unsafe {
                    libc::sigaction(signal, &old, std::ptr::null_mut());
                }
            }
            let signal = RECEIVED.load(Ordering::SeqCst);
            if signal != 0 && !REPORTED.load(Ordering::SeqCst) {
                // SAFETY: raise takes no pointers. The signal has its former effect again.
                unsafe {
                    libc::raise(signal);
                }
            }
        }
    }
}

/// The first signal that came while a `Watch` existed. It stays set: after it, bykit only
/// stops what it started and exits.
pub fn received() -> Option<i32> {
    #[cfg(unix)]
    {
        Some(RECEIVED.load(Ordering::SeqCst)).filter(|&signal| signal != 0)
    }
    #[cfg(not(unix))]
    None
}

/// Whether a second signal came: whoever sent it does not want to wait any longer.
#[cfg(unix)]
pub fn repeated() -> bool {
    COUNT.load(Ordering::SeqCst) > 1
}

/// Call when bykit tells about the signal itself and exits with 128 + signal: dropping the
/// last `Watch` then does not end bykit by the signal.
#[cfg(unix)]
pub fn reported() {
    REPORTED.store(true, Ordering::SeqCst);
}

/// The name of a signal that a `Watch` takes note of.
pub fn name(signal: i32) -> &'static str {
    #[cfg(unix)]
    match signal {
        libc::SIGINT => "SIGINT",
        libc::SIGHUP => "SIGHUP",
        libc::SIGTERM => "SIGTERM",
        _ => "a signal",
    }
    #[cfg(not(unix))]
    {
        let _ = signal;
        "a signal"
    }
}

/// The error of a call that `signal` interrupted: bykit exits with 128 + signal.
#[cfg(unix)]
pub fn error(signal: i32) -> crate::Error {
    crate::Error {
        message: format!("interrupted by {}", name(signal)),
        code: 128 + signal,
        reason: Some("interrupted"),
        phase: None,
    }
}
