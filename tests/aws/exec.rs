use crate::fixture::Fixture;
use std::{fs, io::Write, process::Stdio};

#[test]
fn exec_sets_profile_clears_credentials_and_preserves_exit_status() {
    let f = Fixture::new();
    let output = f
        .command(&["exec", "dev", "--", "shell", "child-argument"])
        .env("SHELL_STATUS", "23")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(23));
    let out = String::from_utf8(output.stdout).unwrap();
    assert!(out.contains("shell:child-argument:dev"));
    assert!(out.contains("credentials:unset:unset:unset:unset:unset"));
    assert!(out.contains(&format!(
        "config:{}:{}",
        f.0.join("config").display(),
        f.0.join("credentials").display()
    )));
    assert!(
        f.calls().is_empty(),
        "exec must not discover or log in for an explicit profile"
    );
}

#[test]
fn exec_passes_arguments_literally_and_inherits_streams() {
    let f = Fixture::new();
    f.script("child", "#!/bin/sh\nprintf '%s\\n' \"$@\"\nIFS= read -r line\nprintf 'input:%s\\n' \"$line\"\nprintf 'child stderr\\n' >&2\n");
    let output = f.input(
        &[
            "exec",
            "dev",
            "--",
            "child",
            "--help",
            "a b",
            "",
            "$(touch injected); `touch injected`",
        ],
        "hello\n",
    );
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "--help\na b\n\n$(touch injected); `touch injected`\ninput:hello\n"
    );
    assert_eq!(output.stderr, b"child stderr\n");
    assert!(!f.0.join("injected").exists());
}

#[test]
fn exec_preserves_signal_termination() {
    use std::os::unix::process::ExitStatusExt;
    let f = Fixture::new();
    let output = f
        .command(&["exec", "dev", "--", "/bin/sh", "-c", "kill -TERM $$"])
        .output()
        .unwrap();
    assert_eq!(output.status.signal(), Some(15));
}

#[test]
fn exec_requires_command_and_valid_profile() {
    for args in [
        vec!["exec", "dev"],
        vec!["exec", "dev", "--"],
        vec!["exec", "", "--", "shell"],
        vec!["exec", "bad\nprofile", "--", "shell"],
    ] {
        let f = Fixture::new();
        let output = f.command(&args).output().unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(f.calls().is_empty());
        assert!(!f.0.join("tora/aws-profile-history").exists());
    }
}

#[test]
fn exec_missing_program_reports_failure() {
    let f = Fixture::new();
    let output = f
        .command(&["exec", "dev", "--", "missing-program"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(!output.stderr.is_empty());
    assert!(f.calls().is_empty());
}

#[test]
fn exec_can_select_search_or_cancel_without_logging_in() {
    let f = Fixture::new();
    let output = f.input(&["exec", "--", "shell", "arg"], "/DEV\n1\n");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("shell:arg:dev"));
    assert_eq!(f.calls(), "configure\nlist-profiles\n");
    let f = Fixture::new();
    let output = f.input(&["exec", "--", "shell"], "q\n");
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(!f.0.join("tora/aws-profile-history").exists());
}

#[test]
fn exec_select_ignores_current_profile() {
    for flag in ["--select", "-s"] {
        let f = Fixture::new();
        let mut child = f
            .command(&["exec", flag, "--", "shell", "arg"])
            .env("AWS_PROFILE", "current")
            .env("AWS_DEFAULT_PROFILE", "fallback")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(b"2\n").unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "{flag}");
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("shell:arg:dev"),
            "{flag}"
        );
        assert_eq!(f.calls(), "configure\nlist-profiles\n", "{flag}");
    }
}

#[test]
fn exec_login_reuses_valid_credentials_without_logging_in() {
    for args in [
        ["exec", "--login", "dev", "--", "shell", "arg"],
        ["exec", "-l", "dev", "--", "shell", "arg"],
        ["exec", "dev", "--login", "--", "shell", "arg"],
    ] {
        let f = Fixture::new();
        let output = f
            .command(&args)
            .env("CHECK_STATUS", "0")
            .env("SHELL_STATUS", "23")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(23));
        let out = String::from_utf8(output.stdout).unwrap();
        assert!(out.starts_with("shell:arg:dev\n"), "{out}");
        assert!(out.contains("credentials:unset:unset:unset:unset:unset"));
        assert!(String::from_utf8_lossy(&output.stderr).contains("skipping login"));
        assert_eq!(f.calls(), "sts\nget-caller-identity\n--profile\ndev\n");
        assert_eq!(
            fs::read_to_string(f.0.join("tora/aws-profile-history")).unwrap(),
            "dev\n"
        );
    }
}

#[test]
fn exec_login_logs_in_when_expired_and_keeps_stdout_for_the_command() {
    let f = Fixture::new();
    let output = f
        .command(&[
            "exec",
            "--login",
            "--no-browser",
            "--use-device-code",
            "dev",
            "--",
            "shell",
            "arg",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let out = String::from_utf8(output.stdout).unwrap();
    assert!(out.starts_with("shell:arg:dev\n"), "{out}");
    assert!(!out.contains("login output"));
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("login output"));
    assert!(err.contains("SSO login completed"));
    assert_eq!(
        f.calls(),
        "sts\nget-caller-identity\n--profile\ndev\nsso\nlogin\n--profile\ndev\n--no-browser\n--use-device-code\n"
    );
    assert_eq!(
        fs::read_to_string(f.0.join("tora/aws-profile-history")).unwrap(),
        "dev\n"
    );
}

#[test]
fn exec_login_failure_never_runs_the_command() {
    for (name, value, calls) in [
        (
            "LOGIN_STATUS",
            "3",
            "sts\nget-caller-identity\n--profile\ndev\nsso\nlogin\n--profile\ndev\n",
        ),
        (
            "CHECK_ERROR",
            "Could not connect to the endpoint URL",
            "sts\nget-caller-identity\n--profile\ndev\n",
        ),
    ] {
        let f = Fixture::new();
        f.script("child", "#!/bin/sh\ntouch ran\n");
        let output = f
            .command(&["exec", "--login", "dev", "--", "child"])
            .env(name, value)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(!output.stderr.is_empty());
        assert_eq!(f.calls(), calls);
        assert!(!f.0.join("ran").exists());
        assert!(!f.0.join("tora/aws-profile-history").exists());
    }
}

#[test]
fn exec_login_options_require_login_and_stay_literal_after_separator() {
    for option in ["--no-browser", "--use-device-code"] {
        let f = Fixture::new();
        let output = f
            .command(&["exec", "dev", option, "--", "shell"])
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("--login"));
        assert!(f.calls().is_empty());
    }
    let f = Fixture::new();
    f.script("child", "#!/bin/sh\nprintf '%s\\n' \"$@\"\n");
    let output = f
        .command(&["exec", "dev", "--", "child", "--login", "--no-browser"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"--login\n--no-browser\n");
    assert!(f.calls().is_empty());
}
