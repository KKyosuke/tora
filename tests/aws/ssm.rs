use crate::fixture::{Fixture, ssm_calls};
use std::{fs, io::Write, process::Stdio};

#[test]
fn ssm_lists_named_instances_and_starts_selected_session() {
    let f = Fixture::new();
    let output = f
        .command(&["ssm", "dev"])
        .env("CHECK_STATUS", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            child.stdin.take().unwrap().write_all(b"/web\n1\n")?;
            child.wait_with_output()
        })
        .unwrap();
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{err}");
    // Online first and sorted by name; EC2 Name tags replace computer names.
    let menu = err.split("Enter number").next().unwrap();
    let web = menu.find("web").unwrap();
    let onprem = menu.find("onprem").unwrap();
    let lost = menu.find("ip-10-0-0-2").unwrap();
    assert!(onprem < web && web < lost, "{menu}");
    assert!(!err.contains("last used"));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "session:dev:i-0aaa:unset\n"
    );
    assert_eq!(
        ssm_calls(&f),
        [
            "sts",
            "describe-instance-information",
            "describe-instances",
            "start-session"
        ]
    );
    assert!(
        f.calls()
            .contains("Name=instance-id,Values=i-0bbb,i-0aaa\n")
    );
    assert_eq!(
        fs::read_to_string(f.0.join("tora/aws-ssm-history")).unwrap(),
        "dev\ti-0aaa\n"
    );
    assert_eq!(
        fs::read_to_string(f.0.join("tora/aws-profile-history")).unwrap(),
        "dev\n"
    );
}

#[test]
fn ssm_marks_last_used_instance_per_profile_and_puts_it_first() {
    let f = Fixture::new();
    fs::create_dir(f.0.join("tora")).unwrap();
    fs::write(
        f.0.join("tora/aws-ssm-history"),
        "other\ti-0aaa\ndev\tmi-0ccc\ndev\ti-0aaa\ndev\ti-gone\n",
    )
    .unwrap();
    let output = f.input(&["ssm", "dev"], "1\n");
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{err}");
    let lines: Vec<&str> = err.lines().filter(|l| l.starts_with("  ")).collect();
    assert!(
        lines[0].contains("mi-0ccc") && lines[0].ends_with("(last used)"),
        "{err}"
    );
    assert!(
        lines[1].contains("i-0aaa") && lines[1].ends_with("(recent)"),
        "{err}"
    );
    assert!(
        lines[2].contains("i-0bbb") && !lines[2].contains('('),
        "{err}"
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("session:dev:mi-0ccc:"));
}

#[test]
fn ssm_explicit_target_skips_listing() {
    let f = Fixture::new();
    let output = f
        .command(&["ssm", "dev", "--target", "i-0123", "--no-browser"])
        .env("SESSION_STATUS", "5")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(5));
    assert_eq!(ssm_calls(&f), ["sts", "login", "start-session"]);
    assert!(f.calls().contains("--no-browser\n"));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "session:dev:i-0123:unset\n"
    );
    assert_eq!(
        fs::read_to_string(f.0.join("tora/aws-ssm-history")).unwrap(),
        "dev\ti-0123\n"
    );
}

#[test]
fn ssm_reuses_current_profile() {
    let f = Fixture::new();
    let output = f
        .command(&["ssm", "-t", "i-1"])
        .env("AWS_PROFILE", "current")
        .env("CHECK_STATUS", "0")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("session:current:i-1:"));
}

#[test]
fn ssm_rejects_missing_plugin_and_invalid_target_before_aws() {
    let f = Fixture::new();
    fs::remove_file(f.0.join("session-manager-plugin")).unwrap();
    let output = f.command(&["ssm", "dev"]).output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("session-manager-plugin not found"));
    assert!(f.calls().is_empty());
    let f = Fixture::new();
    for target in ["--profile", "i 1"] {
        let output = f
            .command(&["ssm", "dev", &format!("--target={target}")])
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("invalid Session Manager target"));
    }
    assert!(f.calls().is_empty());
}

#[test]
fn ssm_handles_empty_list_name_lookup_failure_and_cancel() {
    let f = Fixture::new();
    let output = f
        .command(&["ssm", "dev"])
        .env("CHECK_STATUS", "0")
        .env("SSM_INSTANCES", "")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("no Session Manager managed instances")
    );
    assert!(!f.calls().contains("describe-instances"));

    let f = Fixture::new();
    let mut command = f.command(&["ssm", "dev"]);
    command.env("CHECK_STATUS", "0").env("EC2_STATUS", "254");
    let output = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            child
                .stdin
                .take()
                .unwrap()
                .write_all(b"/ip-10-0-0-1\n1\n")?;
            child.wait_with_output()
        })
        .unwrap();
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{err}");
    assert!(err.contains("could not read EC2 Name tags") && err.contains("AccessDenied"));
    assert!(String::from_utf8_lossy(&output.stdout).contains("session:dev:i-0aaa:"));

    let f = Fixture::new();
    for input in ["q\n", ""] {
        let output = f.input(&["ssm", "dev"], input);
        assert!(!output.status.success());
        assert!(!f.calls().contains("start-session"));
        assert!(!f.0.join("tora/aws-ssm-history").exists());
        // A cancelled selection must not make the profile "last used" either.
        assert!(!f.0.join("tora/aws-profile-history").exists());
    }
}

#[test]
fn ssm_history_is_kept_per_profile() {
    let f = Fixture::new();
    fs::create_dir(f.0.join("tora")).unwrap();
    let mut history = String::from("dev\ti-0dev\n");
    history.extend((0..25).map(|i| format!("prod\ti-{i:04}\n")));
    fs::write(f.0.join("tora/aws-ssm-history"), &history).unwrap();
    let output = f
        .command(&["ssm", "prod", "-t", "i-new"])
        .env("CHECK_STATUS", "0")
        .output()
        .unwrap();
    assert!(output.status.success());
    let saved = fs::read_to_string(f.0.join("tora/aws-ssm-history")).unwrap();
    assert!(saved.starts_with("prod\ti-new\n"), "{saved}");
    // prod is capped at 20 entries; dev's older entry survives.
    assert_eq!(
        saved.lines().filter(|l| l.starts_with("prod\t")).count(),
        20
    );
    assert!(saved.contains("dev\ti-0dev\n"));
    assert!(!saved.contains("prod\ti-0019\n"));
}

#[test]
fn ssm_last_used_is_not_moved_to_an_older_entry() {
    let f = Fixture::new();
    fs::create_dir(f.0.join("tora")).unwrap();
    fs::write(
        f.0.join("tora/aws-ssm-history"),
        "dev\ti-gone\ndev\ti-0aaa\n",
    )
    .unwrap();
    let output = f
        .command(&["ssm", "dev"])
        .env("CHECK_STATUS", "0")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(!err.contains("(last used)"), "{err}");
    assert!(err.contains("i-0aaa") && err.contains("(recent)"), "{err}");
}

#[test]
fn ssm_rejects_instance_id_as_profile() {
    let f = Fixture::new();
    let output = f.command(&["ssm", "i-0123456789abcdef0"]).output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("use --target i-0123456789abcdef0"));
    assert!(f.calls().is_empty());
}

#[test]
fn ssm_offline_last_used_stays_marked_below_online_instances() {
    let f = Fixture::new();
    fs::create_dir(f.0.join("tora")).unwrap();
    fs::write(f.0.join("tora/aws-ssm-history"), "dev\ti-0bbb\n").unwrap();
    let output = f.input(&["ssm", "dev"], "q\n");
    let err = String::from_utf8_lossy(&output.stderr);
    let lines: Vec<&str> = err.lines().filter(|l| l.starts_with("  ")).collect();
    assert_eq!(lines.len(), 3, "{err}");
    assert!(
        lines[0].contains("mi-0ccc") && lines[0].contains("Online"),
        "{err}"
    );
    assert!(lines[1].contains("web"), "{err}");
    assert!(
        lines[2].contains("i-0bbb") && lines[2].ends_with("(last used)"),
        "{err}"
    );
}

#[test]
fn ssm_history_survives_many_profiles() {
    let f = Fixture::new();
    fs::create_dir(f.0.join("tora")).unwrap();
    let history: String = (0..15)
        .flat_map(|p| (0..20).map(move |i| format!("profile-{p}\ti-{i:04}\n")))
        .collect();
    fs::write(f.0.join("tora/aws-ssm-history"), &history).unwrap();
    let output = f
        .command(&["ssm", "dev", "-t", "i-new"])
        .env("CHECK_STATUS", "0")
        .output()
        .unwrap();
    assert!(output.status.success());
    let saved = fs::read_to_string(f.0.join("tora/aws-ssm-history")).unwrap();
    assert_eq!(saved.lines().count(), 301);
    assert!(saved.ends_with("profile-14\ti-0019\n"));
}

#[test]
fn ssm_accepts_instance_like_profile_from_environment() {
    let f = Fixture::new();
    let output = f
        .command(&["ssm", "-t", "i-0aaa"])
        .env("AWS_PROFILE", "i-0123abcd")
        .env("CHECK_STATUS", "0")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("session:i-0123abcd:i-0aaa:"));
}
