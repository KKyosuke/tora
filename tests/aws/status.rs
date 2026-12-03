use crate::fixture::{Fixture, SESSION_CACHE, START_URL, START_URL_CACHE, write_sso_cache};
use std::{fs, io::Write, process::Stdio};

const STS_STATUS_CALL: &str = "--profile\ndev\nsts\nget-caller-identity\n--query\n[Account,Arn,UserId]\n--output\ntext\n--cli-connect-timeout\n5\n--cli-read-timeout\n10\n";

#[test]
fn status_shows_identity_and_sso_session_expiry_without_leaking_tokens() {
    let f = Fixture::new();
    write_sso_cache(
        &f,
        SESSION_CACHE,
        r#"{"startUrl": "https://example.awsapps.com/start", "accessToken": "secret-access-token", "expiresAt": "2099-01-01T00:00:00Z", "refreshToken": "secret-refresh-token"}"#,
    );
    // The legacy cache must be ignored when the profile uses an sso-session.
    write_sso_cache(
        &f,
        START_URL_CACHE,
        r#"{"accessToken": "secret-legacy-token", "expiresAt": "2000-01-01T00:00:00Z"}"#,
    );
    let workdir = f.0.join("workdir");
    fs::create_dir(&workdir).unwrap();
    let output = f
        .command(&["status", "dev"])
        .current_dir(&workdir)
        .env("CHECK_STATUS", "0")
        .env("SSO_SESSION", "abc")
        .env("SSO_START_URL", START_URL)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    // The whoami report, followed by the SSO expiry.
    assert!(stdout.starts_with(
        "Profile: dev\nAccount: 123456789012\n\
         ARN: arn:aws:sts::123456789012:assumed-role/AWSReservedSSO_Admin_0123/alice\n\
         User ID: AROAEXAMPLE:alice\nRegion: (not configured)\n"
    ));
    assert!(stdout.contains("SSO expires: 2099-01-01T00:00:00Z ("));
    assert!(stdout.contains("remaining, refreshed automatically"));
    assert!(!stdout.contains("secret") && !stderr.contains("secret"));
    assert_eq!(
        f.calls(),
        format!(
            "{STS_STATUS_CALL}--profile\ndev\nconfigure\nget\nregion\n\
             --profile\ndev\nconfigure\nget\nsso_session\n"
        )
    );
    assert!(
        !f.0.join("tora/aws-profile-history").exists(),
        "status is read-only"
    );
}

#[test]
fn status_reads_legacy_start_url_cache() {
    let f = Fixture::new();
    write_sso_cache(
        &f,
        START_URL_CACHE,
        r#"{"startUrl": "https://example.awsapps.com/start", "region": "us-east-1", "accessToken": "secret-legacy-token", "expiresAt": "2099-01-01T00:00:00UTC"}"#,
    );
    let output = f
        .command(&["status", "dev"])
        .env("CHECK_STATUS", "0")
        .env("SSO_START_URL", START_URL)
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("SSO expires: 2099-01-01T00:00:00UTC ("));
    assert!(stdout.contains(" remaining)\n"));
    assert!(!stdout.contains("secret"));
}

#[test]
fn status_reports_unknown_expiry_without_failing() {
    for (session, cache) in [
        (None, None),
        (Some("abc"), None),
        (Some("abc"), Some("not json")),
        (Some("abc"), Some(r#"{"accessToken": "secret-token"}"#)),
        (
            Some("abc"),
            Some(r#"{"accessToken": "secret-token", "expiresAt": "tomorrow"}"#),
        ),
    ] {
        let f = Fixture::new();
        if let Some(cache) = cache {
            write_sso_cache(&f, SESSION_CACHE, cache);
        }
        let mut command = f.command(&["status", "dev"]);
        command.env("CHECK_STATUS", "0");
        if let Some(session) = session {
            command.env("SSO_SESSION", session);
        }
        let output = command.output().unwrap();
        assert!(output.status.success());
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(stdout.contains("Account: 123456789012\n"));
        assert!(stdout.ends_with("SSO expires: unknown\n"), "{stdout}");
        assert!(!stdout.contains("secret"));
    }
}

#[test]
fn status_fails_without_logging_in_when_unauthenticated() {
    for error in [
        "Error loading SSO Token: Token for session does not exist",
        "Error when retrieving token from sso: Token has expired and refresh failed",
    ] {
        let f = Fixture::new();
        write_sso_cache(
            &f,
            SESSION_CACHE,
            r#"{"accessToken": "secret-token", "expiresAt": "2000-01-01T00:00:00Z"}"#,
        );
        let output = f
            .command(&["status", "dev"])
            .env("CHECK_ERROR", error)
            .env("SSO_SESSION", "abc")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert_eq!(
            stdout,
            "Profile: dev\nSSO expires: 2000-01-01T00:00:00Z (expired)\n"
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("not logged in or the session has expired"));
        assert!(stderr.contains("`tora aws sso dev`"));
        assert!(!stderr.contains("secret"));
        assert!(!f.calls().contains("login"));
    }
}

#[test]
fn status_reports_unrelated_errors_and_does_not_echo_unsafe_profiles() {
    let f = Fixture::new();
    let output = f
        .command(&["status", "dev"])
        .env("CHECK_ERROR", "Could not connect to the endpoint URL")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Could not connect"));
    assert_eq!(f.calls(), STS_STATUS_CALL);

    let f = Fixture::new();
    let output = f
        .command(&["status", "$(touch injected)"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("run `tora aws sso` to log in"));
}

#[test]
fn status_resolves_profile_and_ambient_credential_chain() {
    // Explicit profile clears ambient credential env vars; bare `status` uses env/saved profile
    // (preserving ambient credentials if set). Clear the fixture's dummy ambient keys when
    // checking profile-based resolution.
    let without_ambient = |mut cmd: std::process::Command| {
        for name in [
            "AWS_ACCESS_KEY_ID",
            "AWS_SECRET_ACCESS_KEY",
            "AWS_SESSION_TOKEN",
            "AWS_SECURITY_TOKEN",
        ] {
            cmd.env_remove(name);
        }
        cmd
    };

    for (args, expected) in [
        (vec!["status"], "current"),
        (vec!["status", "explicit"], "explicit"),
    ] {
        let f = Fixture::new();
        let mut cmd = f.command(&args);
        if args.len() == 1 {
            cmd = without_ambient(cmd);
        }
        let output = cmd
            .env("AWS_PROFILE", "current")
            .env("AWS_DEFAULT_PROFILE", "fallback")
            .env("CHECK_STATUS", "0")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.starts_with(&format!("Profile: {expected}\n")),
            "{stdout}"
        );
        assert!(stdout.contains("SSO expires: "), "{stdout}");
    }

    let f = Fixture::new();
    let output = without_ambient(f.command(&["status"]))
        .env("AWS_PROFILE", "")
        .env("AWS_DEFAULT_PROFILE", "fallback")
        .env("CHECK_STATUS", "0")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).starts_with("Profile: fallback\n"));

    // Without environment variables, the saved default is used.
    let f = Fixture::new();
    fs::create_dir_all(f.0.join("tora")).unwrap();
    fs::write(f.0.join("tora/config"), "aws.profile=saved\n").unwrap();
    let output = without_ambient(f.command(&["status"]))
        .env("CHECK_STATUS", "0")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).starts_with("Profile: saved\n"));
    assert!(!f.calls().contains("list-profiles"));

    // With no profile configured at all, `status` checks the default credential chain without
    // prompting interactively (and omits the `SSO expires:` line).
    let f = Fixture::new();
    let output = without_ambient(f.command(&["status"]))
        .env("CHECK_STATUS", "0")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.starts_with("Profile: default (credential chain)\n"),
        "{stdout}"
    );
    assert!(!stdout.contains("SSO expires:"), "{stdout}");
    assert!(!f.calls().contains("list-profiles"));
}

#[test]
fn status_select_ignores_current_profile_and_can_cancel() {
    for flag in ["--select", "-s"] {
        let f = Fixture::new();
        let mut child = f
            .command(&["status", flag])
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
            String::from_utf8_lossy(&output.stdout).starts_with("Profile: dev\n"),
            "{flag}"
        );
        assert!(
            f.calls().starts_with("configure\nlist-profiles\n"),
            "{flag}"
        );
    }
    let f = Fixture::new();
    assert!(!f.input(&["status", "-s"], "q\n").status.success());
    assert_eq!(f.calls(), "configure\nlist-profiles\n");
}
