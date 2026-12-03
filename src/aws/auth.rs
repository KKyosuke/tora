use super::{Settings, aws_error, explicit_command, profile};
use std::{
    io,
    process::{Command, Output, Stdio},
};

pub(super) fn logout(settings: &Settings) -> io::Result<()> {
    eprintln!("Logging out ALL cached AWS SSO sessions across all profiles.");
    let status = settings
        .command()
        .args(["sso", "logout"])
        .status()
        .map_err(aws_error)?;
    if !status.success() {
        return Err(io::Error::other(format!("aws sso logout failed: {status}")));
    }
    println!("Logged out all cached SSO sessions. Parent shell environment is unchanged.");
    Ok(())
}

fn credentials_valid(profile: &str, settings: &Settings) -> io::Result<bool> {
    let output = settings
        .profile_command(profile)
        .args(["sts", "get-caller-identity", "--profile", profile])
        .stdout(Stdio::null())
        .output()
        .map_err(aws_error)?;
    authenticated(profile, &output)
}

// Ok(false) means a login is needed; unrelated failures are reported as errors.
pub(super) fn authenticated(profile: &str, output: &Output) -> io::Result<bool> {
    if output.status.success() {
        return Ok(true);
    }
    let error = String::from_utf8_lossy(&output.stderr);
    // AWS CLI does not expose structured errors for local SSO cache failures.
    // Only known missing/expired authentication errors should trigger a browser.
    let message = error.to_ascii_lowercase();
    if message.contains("token has expired and refresh failed")
        || message.contains(
            "sso session associated with this profile has expired or is otherwise invalid",
        )
        || (message.contains("error loading sso token") && message.contains("does not exist"))
        || message.contains("(expiredtoken)")
        || message.contains("(expiredtokenexception)")
        || message.contains("(invalidgrantexception)")
        || (message.contains("(unauthorizedexception)") && message.contains("getrolecredentials"))
    {
        return Ok(false);
    }
    Err(io::Error::other(format!(
        "AWS authentication check failed for profile {profile:?}: {}\n{}",
        output.status,
        error.trim()
    )))
}

// Reuse valid credentials and log in only for known missing/expired authentication.
// All messages and login output go to stderr so stdout stays safe to eval or pipe.
pub(super) fn ensure_login(
    profile: &str,
    settings: &Settings,
    no_browser: bool,
    use_device_code: bool,
) -> io::Result<()> {
    if credentials_valid(profile, settings)? {
        eprintln!("AWS credentials are valid for profile {profile:?}; skipping login.");
        return Ok(());
    }
    sso_login(
        settings.profile_command(profile),
        &["--profile", profile],
        &format!("profile {profile:?}"),
        no_browser,
        use_device_code,
    )
}

/// Runs `aws sso login` for `target` (`--profile NAME` or `--sso-session NAME`).
pub(super) fn sso_login(
    mut command: Command,
    target: &[&str],
    label: &str,
    no_browser: bool,
    use_device_code: bool,
) -> io::Result<()> {
    eprintln!("Logging in with AWS {label}...");
    command.args(["sso", "login"]).args(target);
    if no_browser {
        command.arg("--no-browser");
    }
    if use_device_code {
        command.arg("--use-device-code");
    }
    // Preserve browser/device login interaction while keeping stdout safe to eval.
    let status = command
        .stdout(Stdio::from(io::stderr()))
        .status()
        .map_err(aws_error)?;
    if !status.success() {
        return Err(io::Error::other(format!(
            "aws sso login failed for {label}: {status}"
        )));
    }
    eprintln!("SSO login completed for {label}.");
    Ok(())
}

// With no explicit argument, preserve ambient credentials: identity checks must
// describe the actual identity, including environment credentials that override profiles.
pub(super) fn identity_with_settings(
    explicit: Option<String>,
    settings: &Settings,
) -> io::Result<String> {
    let profile_name = explicit.clone().or_else(|| settings.profile.clone());
    if let Some(profile_name) = &profile_name {
        profile::validate_profile(profile_name)?;
    }
    let make_command = || {
        if let Some(profile_name) = &explicit {
            explicit_command(profile_name, settings)
        } else {
            let mut command = settings.command();
            if let Some(profile_name) = &profile_name {
                command.env("AWS_PROFILE", profile_name);
                command.env_remove("AWS_DEFAULT_PROFILE");
            }
            command
        }
    };
    let output = caller_identity(make_command())?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "AWS identity check failed: {}\n{}\nRun tora aws sso for missing or expired SSO credentials.",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    describe_identity(
        profile_name
            .as_deref()
            .unwrap_or("default (credential chain)"),
        &output,
        make_command,
        settings,
    )
}

pub(super) fn caller_identity(mut command: Command) -> io::Result<Output> {
    command
        .args([
            "sts",
            "get-caller-identity",
            "--query",
            "[Account,Arn,UserId]",
            "--output",
            "text",
            "--cli-connect-timeout",
            "5",
            "--cli-read-timeout",
            "10",
        ])
        .output()
        .map_err(aws_error)
}

/// Formats a successful `caller_identity` output as the status/identity report.
pub(super) fn describe_identity(
    profile: &str,
    output: &Output,
    make_command: impl Fn() -> Command,
    settings: &Settings,
) -> io::Result<String> {
    let text = String::from_utf8_lossy(&output.stdout);
    let fields: Vec<_> = text.trim().split('\t').collect();
    if fields.len() != 3 || fields.iter().any(|v| v.is_empty() || *v == "None") {
        return Err(io::Error::other("unexpected AWS identity response"));
    }
    let region = match &settings.region {
        Some(region) => region.clone(),
        None => {
            let output = make_command()
                .args(["configure", "get", "region"])
                .output()
                .map_err(aws_error)?;
            if output.status.success() {
                String::from_utf8_lossy(&output.stdout).trim().to_owned()
            } else if output.status.code() == Some(1) && output.stderr.is_empty() {
                "(not configured)".into()
            } else {
                return Err(io::Error::other(format!(
                    "AWS region check failed: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                )));
            }
        }
    };
    Ok(format!(
        "Profile: {profile}\nAccount: {}\nARN: {}\nUser ID: {}\nRegion: {region}\n",
        fields[0], fields[1], fields[2]
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::os::unix::process::ExitStatusExt;

    #[cfg(unix)]
    fn output(code: i32, stdout: &str, stderr: &str) -> Output {
        Output {
            status: std::process::ExitStatus::from_raw(code << 8),
            stdout: stdout.as_bytes().to_vec(),
            stderr: stderr.as_bytes().to_vec(),
        }
    }

    #[cfg(unix)]
    #[test]
    fn authenticated_distinguishes_sso_expiry_from_unrelated_errors() {
        assert!(authenticated("dev", &output(0, "", "")).unwrap());
        for expired in [
            "Error loading SSO Token: Token for dev does not exist",
            "An error occurred (ExpiredTokenException) when calling GetRoleCredentials",
            "An error occurred (InvalidGrantException) when calling CreateToken",
            "An error occurred (UnauthorizedException) when calling GetRoleCredentials",
        ] {
            assert!(
                !authenticated("dev", &output(255, "", expired)).unwrap(),
                "{expired}"
            );
        }
        // Partial matches must not open a browser login loop.
        for unrelated in [
            "Error loading SSO Token: permission denied",
            "An error occurred (UnauthorizedException) when calling ListBuckets",
            "Could not connect to endpoint",
        ] {
            assert!(
                authenticated("dev", &output(255, "", unrelated)).is_err(),
                "{unrelated}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn describe_identity_rejects_malformed_sts_and_region_errors() {
        let settings = Settings {
            profile: Some("dev".into()),
            region: Some("ap-northeast-1".into()),
        };
        let unused = || Command::new("/nonexistent");
        for malformed in [
            "123456789012\tarn",
            "123456789012\t\tuser",
            "123456789012\tNone\tuser",
        ] {
            assert!(
                describe_identity("dev", &output(0, malformed, ""), unused, &settings).is_err(),
                "{malformed:?}"
            );
        }

        let no_region = Settings::default();
        let valid = output(0, "123456789012\tarn:aws:sts::1:role/a\tUSER1\n", "");
        // Exit code 1 with stderr is a real CLI error, not an unset region.
        let err = describe_identity(
            "dev",
            &valid,
            || {
                let mut cmd = Command::new("/bin/sh");
                cmd.args(["-c", "echo broken >&2; exit 1", "--"]);
                cmd
            },
            &no_region,
        );
        assert!(err.is_err());

        // Non-1 exit code even with empty stderr is also a CLI error.
        let err = describe_identity(
            "dev",
            &valid,
            || {
                let mut cmd = Command::new("/bin/sh");
                cmd.args(["-c", "exit 2", "--"]);
                cmd
            },
            &no_region,
        );
        assert!(err.is_err());
    }
}
