use assert_cmd::{cargo::cargo_bin_cmd, Command};
use std::{path::Path, time::Duration};

fn bykit(home: &Path) -> Command {
    let mut command = cargo_bin_cmd!("bykit");
    command
        .current_dir(home)
        .env("APPDATA", home)
        .env("LOCALAPPDATA", home)
        .env("XDG_CONFIG_HOME", home)
        .env("XDG_STATE_HOME", home)
        .env("HOME", home)
        .env("BYKIT_STATS", "off")
        .env_remove("BYKIT_RUN_LOG_MAX_AGE_DAYS")
        .timeout(Duration::from_secs(30));
    command
}

#[cfg(unix)]
#[test]
fn writable_state_ancestor_skips_pruning_but_run_still_works() {
    use std::{fs, os::unix::fs::PermissionsExt, time::SystemTime};
    let home = tempfile::tempdir().unwrap();
    let state = home.path().join("state");
    let logs = state.join("bykit/logs");
    fs::create_dir_all(&logs).unwrap();
    for path in [logs.parent().unwrap(), &logs] {
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }
    fs::set_permissions(&state, fs::Permissions::from_mode(0o770)).unwrap();
    let old = logs.join("run-kept-a1b2c3.log");
    fs::File::create(&old)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(2 * 86_400))
        .unwrap();
    bykit(home.path())
        .env("XDG_STATE_HOME", &state)
        .env("BYKIT_RUN_LOG_MAX_AGE_DAYS", "1")
        .args(["run", "--", "sh", "-c", "exit 0"])
        .assert()
        .success();
    assert!(old.is_file());
    assert_eq!(fs::read_dir(logs).unwrap().count(), 2);
}

#[cfg(windows)]
#[test]
fn job_fixture() {
    use std::{process::Command as ChildCommand, thread};
    let spawn = |role| {
        ChildCommand::new(std::env::current_exe().unwrap())
            .args(["--exact", "job_fixture", "--nocapture"])
            .env("BYKIT_TEST_JOB_ROLE", role)
            .spawn()
            .unwrap()
    };
    match std::env::var("BYKIT_TEST_JOB_ROLE").as_deref() {
        Ok("root") => {
            // Give bykit time to attach its Job Object before creating descendants.
            thread::sleep(Duration::from_millis(300));
            let mut middle = spawn("middle");
            let start = std::time::Instant::now();
            loop {
                if let Some(status) = middle.try_wait().unwrap() {
                    assert!(status.success());
                    break;
                }
                assert!(start.elapsed() < Duration::from_secs(4));
                thread::sleep(Duration::from_millis(10));
            }
            println!("error: middle exited");
            thread::sleep(Duration::from_secs(12));
        }
        Ok("middle") => {
            let child = spawn("leaf");
            println!("error: leaf pid {}", child.id());
            std::process::exit(0);
        }
        Ok("leaf") => thread::sleep(Duration::from_secs(12)),
        _ => {}
    }
}

#[cfg(windows)]
#[test]
fn timeout_ends_descendant_after_intermediate_parent_exits() {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, WAIT_OBJECT_0},
        System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE},
    };
    let home = tempfile::tempdir().unwrap();
    let result = bykit(home.path())
        .env("BYKIT_TEST_JOB_ROLE", "root")
        .args(["--all", "run", "--timeout", "5", "--"])
        .arg(std::env::current_exe().unwrap())
        .args(["--exact", "job_fixture", "--nocapture"])
        .assert()
        .code(124);
    let output = String::from_utf8_lossy(&result.get_output().stderr);
    assert!(output.contains("error: middle exited"), "{output}");
    assert!(output.contains("and was killed"), "{output}");
    let pid = output
        .lines()
        .find_map(|line| line.split_once("error: leaf pid ").map(|(_, pid)| pid))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    // SAFETY: the wait and close use only a successfully opened process handle.
    unsafe {
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !handle.is_null() {
            let state = WaitForSingleObject(handle, 0);
            CloseHandle(handle);
            assert_eq!(state, WAIT_OBJECT_0);
        } else {
            assert_eq!(std::io::Error::last_os_error().raw_os_error(), Some(87));
        }
    }
}

#[cfg(windows)]
#[test]
fn console_fixture() {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
    }
    if std::env::var_os("BYKIT_TEST_CONSOLE_ROLE").is_some() {
        let mut list = [0u32; 16];
        // SAFETY: the buffer holds `list.len()` process ids.
        let count = unsafe { GetConsoleProcessList(list.as_mut_ptr(), list.len() as u32) };
        println!("console processes: {count}");
    }
}

/// A command shares bykit's console, as it would share a shell's: a console of its own costs
/// a conhost.exe start. Without a console, bykit gives it a hidden one, so no window opens.
#[cfg(windows)]
#[test]
fn run_shares_the_console_or_gives_a_hidden_one() {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    let home = tempfile::tempdir().unwrap();
    // A new hidden console holds bykit alone until the command joins it.
    for (flags, expected) in [(CREATE_NO_WINDOW, 2), (DETACHED_PROCESS, 1)] {
        let output = std::process::Command::new(assert_cmd::cargo::cargo_bin!("bykit"))
            .current_dir(home.path())
            .env("LOCALAPPDATA", home.path())
            .env("APPDATA", home.path())
            .env("BYKIT_STATS", "off")
            .env("BYKIT_TEST_CONSOLE_ROLE", "child")
            .args(["--all", "run", "--"])
            .arg(std::env::current_exe().unwrap())
            .args(["--exact", "console_fixture", "--nocapture"])
            .creation_flags(flags)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&output.stdout);
        assert_eq!(output.status.code(), Some(0), "{text}");
        assert!(
            text.contains(&format!("console processes: {expected}\n")),
            "flags {flags:#x}: {text}"
        );
    }
}
