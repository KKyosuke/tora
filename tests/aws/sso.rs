use crate::fixture::Fixture;
use std::{
    fs,
    io::Write,
    os::unix::fs::PermissionsExt,
    process::{Command, Stdio},
};

#[test]
fn lists_profiles_without_duplicates_in_original_order() {
    let f = Fixture::new();
    let output = f.command(&["profile", "list"]).output().unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"default\ndev\n");
    assert_eq!(f.calls(), "configure\nlist-profiles\n");
}

#[test]
fn explicit_profile_skips_discovery_and_opens_authenticated_shell() {
    let f = Fixture::new();
    let output = f
        .command(&["sso", "custom", "--no-browser", "--use-device-code"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let out = String::from_utf8(output.stdout).unwrap();
    assert!(out.contains("shell:-i:custom"));
    assert!(out.contains("credentials:unset:unset:unset:unset:unset"));
    assert!(out.contains(&format!(
        "config:{}:{}",
        f.0.join("config").display(),
        f.0.join("credentials").display()
    )));
    assert_eq!(
        f.calls(),
        "sts\nget-caller-identity\n--profile\ncustom\nsso\nlogin\n--profile\ncustom\n--no-browser\n--use-device-code\n"
    );
}

#[test]
fn login_failure_never_opens_shell_or_exports() {
    for extra in [vec![], vec!["--export"]] {
        let f = Fixture::new();
        let mut args = vec!["sso", "dev"];
        args.extend(extra);
        let output = f.command(&args).env("LOGIN_STATUS", "3").output().unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("aws sso login failed"));
    }
}

#[test]
fn export_is_evaluable_and_cannot_execute_profile_or_login_output() {
    let f = Fixture::new();
    let profile = "a'b $(touch injected); `touch injected`";
    let output = f.command(&["sso", profile, "--export"]).output().unwrap();
    assert!(output.status.success());
    let script = String::from_utf8(output.stdout).unwrap();
    assert!(!script.contains("login output"));
    let evaluated = Command::new("/bin/sh")
        .arg("-c")
        .arg(format!("{script}\nprintf '%s' \"$AWS_PROFILE\""))
        .current_dir(&f.0)
        .output()
        .unwrap();
    assert!(evaluated.status.success());
    assert_eq!(String::from_utf8(evaluated.stdout).unwrap(), profile);
    assert!(!f.0.join("injected").exists());
}

#[test]
fn no_shell_only_logs_in() {
    let f = Fixture::new();
    let output = f.command(&["sso", "dev", "--no-shell"]).output().unwrap();
    assert!(output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("SSO login completed"));
}

#[test]
fn piped_menu_selects_profile() {
    let f = Fixture::new();
    let output = f.input(&["sso", "--export"], "2\n");
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("export AWS_PROFILE='dev'"));
}

#[test]
fn empty_discovery_accepts_manual_profile() {
    let f = Fixture::new();
    let mut command = f.command(&["sso", "--export"]);
    command
        .env("PROFILES", "")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().unwrap();
    child.stdin.take().unwrap().write_all(b"manual\n").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("export AWS_PROFILE='manual'"));
}

#[test]
fn cancelled_menu_and_eof_do_not_log_in() {
    for input in ["q\n", ""] {
        let f = Fixture::new();
        let output = f.input(&["sso"], input);
        assert!(!output.status.success());
        assert_eq!(f.calls(), "configure\nlist-profiles\n");
    }
}

#[test]
fn missing_aws_has_actionable_error() {
    let f = Fixture::new();
    fs::remove_file(f.0.join("aws")).unwrap();
    let output = f.command(&["sso", "dev"]).output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("install/configure AWS CLI v2"));
    assert!(output.stdout.is_empty());
}

#[test]
fn discovery_failure_does_not_attempt_login() {
    let f = Fixture::new();
    let output = f
        .command(&["sso"])
        .env("LIST_STATUS", "1")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_eq!(f.calls(), "configure\nlist-profiles\n");
    assert!(output.stdout.is_empty());
}

#[test]
fn shell_exit_status_is_preserved() {
    let f = Fixture::new();
    let output = f
        .command(&["sso", "dev"])
        .env("SHELL_STATUS", "7")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(7));
}

#[test]
fn control_characters_and_empty_profiles_are_rejected_before_login() {
    for profile in ["", "\n", "dev\x1b[2J"] {
        let f = Fixture::new();
        let output = f.command(&["sso", profile]).output().unwrap();
        assert!(!output.status.success());
        assert!(f.calls().is_empty());
    }
}

#[test]
fn export_and_no_shell_are_mutually_exclusive() {
    let f = Fixture::new();
    assert!(
        !f.command(&["sso", "dev", "--export", "--no-shell"])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(f.calls().is_empty());
}

#[test]
fn valid_credentials_skip_login_in_all_output_modes() {
    for mode in [None, Some("--export"), Some("--no-shell")] {
        let f = Fixture::new();
        let mut args = vec!["sso", "dev"];
        args.extend(mode);
        let output = f.command(&args).env("CHECK_STATUS", "0").output().unwrap();
        assert!(output.status.success());
        assert_eq!(f.calls(), "sts\nget-caller-identity\n--profile\ndev\n");
        assert_eq!(
            fs::read_to_string(f.0.join("tora/aws-profile-history")).unwrap(),
            "dev\n"
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        match mode {
            None => assert!(stdout.contains("shell:-i:dev")),
            Some("--export") => assert!(stdout.contains("export AWS_PROFILE='dev'")),
            _ => assert!(stdout.is_empty()),
        }
    }
}

#[test]
fn current_profile_is_reused_and_explicit_profile_wins() {
    for (args, expected) in [
        (vec!["sso"], "current"),
        (vec!["sso", "explicit"], "explicit"),
    ] {
        let f = Fixture::new();
        let output = f
            .command(&args)
            .env("AWS_PROFILE", "current")
            .env("AWS_DEFAULT_PROFILE", "fallback")
            .env("CHECK_STATUS", "0")
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(
            f.calls(),
            format!("sts\nget-caller-identity\n--profile\n{expected}\n")
        );
    }
    let f = Fixture::new();
    let output = f
        .command(&["sso"])
        .env("AWS_PROFILE", "")
        .env("AWS_DEFAULT_PROFILE", "fallback")
        .env("CHECK_STATUS", "0")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("shell:-i:fallback"));
}

#[test]
fn select_ignores_current_profile() {
    for flag in ["--select", "-s"] {
        let f = Fixture::new();
        let mut child = f
            .command(&["sso", flag])
            .env("AWS_PROFILE", "current")
            .env("AWS_DEFAULT_PROFILE", "fallback")
            .env("CHECK_STATUS", "0")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(b"2\n").unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "{flag}");
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("shell:-i:dev"),
            "{flag}"
        );
        assert!(
            f.calls().starts_with("configure\nlist-profiles\n"),
            "{flag}"
        );
    }
}

#[test]
fn select_conflicts_with_explicit_profile() {
    for flag in ["--select", "-s"] {
        let f = Fixture::new();
        assert!(
            !f.command(&["sso", "dev", flag])
                .output()
                .unwrap()
                .status
                .success(),
            "{flag}"
        );
        assert!(f.calls().is_empty(), "{flag}");
    }
}

#[test]
fn missing_and_expired_sso_credentials_trigger_login() {
    for error in [
        "Error loading SSO Token: Token for session does not exist",
        "The SSO session associated with this profile has expired or is otherwise invalid.",
        "An error occurred (ExpiredToken) when calling the GetCallerIdentity operation",
        "An error occurred (UnauthorizedException) when calling the GetRoleCredentials operation",
    ] {
        let f = Fixture::new();
        let output = f
            .command(&["sso", "dev"])
            .env("CHECK_ERROR", error)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(f.calls().contains("sso\nlogin\n"));
    }
}

#[test]
fn unrelated_check_errors_do_not_login_or_export() {
    for error in [
        "Could not connect to the endpoint URL",
        "The config profile (dev) could not be found",
        "An error occurred (AccessDenied) when calling the AssumeRole operation",
    ] {
        for extra in [None, Some("--export")] {
            let f = Fixture::new();
            let mut args = vec!["sso", "dev"];
            args.extend(extra);
            let output = f.command(&args).env("CHECK_ERROR", error).output().unwrap();
            assert!(!output.status.success());
            assert!(output.stdout.is_empty());
            assert!(String::from_utf8_lossy(&output.stderr).contains(error));
            assert_eq!(f.calls(), "sts\nget-caller-identity\n--profile\ndev\n");
        }
    }
}

#[test]
fn history_is_shared_deduplicated_and_does_not_change_profiles_output() {
    let f = Fixture::new();
    assert!(
        f.command(&["sso", "dev", "--no-shell"])
            .output()
            .unwrap()
            .status
            .success()
    );
    let output = f.input(&["exec", "--", "shell", "arg"], "1\n");
    assert!(String::from_utf8_lossy(&output.stdout).contains("shell:arg:dev"));
    assert!(
        f.command(&["exec", "default", "--", "shell"])
            .output()
            .unwrap()
            .status
            .success()
    );
    let history = f.0.join("tora/aws-profile-history");
    assert_eq!(fs::read_to_string(&history).unwrap(), "default\ndev\n");
    assert_eq!(
        fs::metadata(history).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        f.command(&["profile", "list"]).output().unwrap().stdout,
        b"default\ndev\n"
    );
    let output = f.input(&["sso", "--export"], "1\n");
    assert!(String::from_utf8_lossy(&output.stdout).contains("export AWS_PROFILE='default'"));
}

#[test]
fn failed_login_does_not_change_history() {
    let f = Fixture::new();
    assert!(
        f.command(&["sso", "dev", "--no-shell"])
            .output()
            .unwrap()
            .status
            .success()
    );
    let output = f
        .command(&["sso", "default", "--export"])
        .env("LOGIN_STATUS", "1")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_eq!(
        fs::read_to_string(f.0.join("tora/aws-profile-history")).unwrap(),
        "dev\n"
    );
}

#[test]
fn corrupt_and_stale_history_do_not_break_selection() {
    for content in [
        b"\xff\xfe".as_slice(),
        b"deleted\n\x1b[2J\ndev\ndev\n",
        b"\n",
    ] {
        let f = Fixture::new();
        fs::create_dir(f.0.join("tora")).unwrap();
        fs::write(f.0.join("tora/aws-profile-history"), content).unwrap();
        let output = f.input(&["sso", "--export"], "/dev\n1\n");
        assert!(output.status.success());
        assert!(String::from_utf8_lossy(&output.stdout).contains("export AWS_PROFILE='dev'"));
        let err = String::from_utf8_lossy(&output.stderr);
        assert!(!err.contains("deleted"));
        assert!(!err.contains("\x1b[2J"));
    }
}

#[test]
fn history_is_bounded_and_save_failure_is_nonfatal() {
    let f = Fixture::new();
    fs::create_dir(f.0.join("tora")).unwrap();
    let history = f.0.join("tora/aws-profile-history");
    fs::write(
        &history,
        (0..20)
            .map(|i| format!("profile-{i}\n"))
            .collect::<String>(),
    )
    .unwrap();
    assert!(
        f.command(&["sso", "dev", "--no-shell"])
            .output()
            .unwrap()
            .status
            .success()
    );
    let saved = fs::read_to_string(&history).unwrap();
    assert_eq!(saved.lines().count(), 20);
    assert!(saved.starts_with("dev\nprofile-0\n"));
    assert!(!saved.contains("profile-19\n"));
    fs::remove_file(&history).unwrap();
    fs::create_dir(&history).unwrap();
    let output = f.command(&["sso", "dev", "--export"]).output().unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("export AWS_PROFILE='dev'"));
    assert!(String::from_utf8_lossy(&output.stderr).contains("could not save"));
}

#[test]
fn search_with_no_matches_can_reset_or_enter_custom_profile() {
    let f = Fixture::new();
    let output = f.input(&["sso", "--export"], "/missing\n1\n/\n2\n");
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("export AWS_PROFILE='dev'"));
    assert!(String::from_utf8_lossy(&output.stderr).contains("No matching profiles"));
    let output = f.input(&["sso", "--export"], "/missing\n0\ncustom\n");
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("export AWS_PROFILE='custom'"));
}

#[test]
fn profile_menu_marks_last_used_profile() {
    let f = Fixture::new();
    fs::create_dir(f.0.join("tora")).unwrap();
    fs::write(f.0.join("tora/aws-profile-history"), "dev\ndefault\n").unwrap();
    let output = f.input(&["sso", "--export"], "1\n");
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("  1. dev  (last used)\n"), "{err}");
    assert!(err.contains("  2. default  (recent)\n"), "{err}");
    assert!(String::from_utf8_lossy(&output.stdout).contains("export AWS_PROFILE='dev'"));
}
