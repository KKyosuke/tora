mod auth;
mod exec;
mod history;
mod profile;
mod prompt;
mod settings;
mod ssm;
mod sso;
mod status;
mod sync;
mod tunnel;

use settings::Settings;

use crate::cli::{AwsCommands, AwsProfileCommands};
use std::{io, process::Command};

pub fn run(command: AwsCommands) -> io::Result<()> {
    // Runs on every shell prompt: never load (or fail on) tora's config first.
    if let AwsCommands::Prompt { format } = &command {
        prompt::run(format.as_deref());
        return Ok(());
    }
    let settings = Settings::load()?;
    match command {
        AwsCommands::Logout => auth::logout(&settings),
        AwsCommands::Exec {
            profile,
            select,
            login,
            no_browser,
            use_device_code,
            command,
        } => exec::run(
            exec::Options {
                profile: requested_profile(profile, select, &settings),
                login,
                no_browser,
                use_device_code,
                command,
            },
            &settings,
        ),
        AwsCommands::Profile { command } => match command {
            AwsProfileCommands::List => profile::list(&settings),
            AwsProfileCommands::Sync {
                sso_session,
                region,
                dry_run,
                yes,
                no_browser,
                use_device_code,
            } => sync::run(
                sync::Options {
                    sso_session,
                    region,
                    dry_run,
                    yes,
                    no_browser,
                    use_device_code,
                },
                &settings,
            ),
        },
        AwsCommands::Prompt { .. } => unreachable!("handled before loading settings"),
        AwsCommands::Sso {
            profile,
            select,
            export,
            no_shell,
            no_browser,
            use_device_code,
        } => sso::run(
            sso::Options {
                profile: requested_profile(profile, select, &settings),
                export,
                no_shell,
                no_browser,
                use_device_code,
            },
            &settings,
        ),
        AwsCommands::Ssm {
            profile,
            target,
            select,
            no_browser,
            use_device_code,
        } => {
            // Only the positional argument can be a mistyped instance ID; environment and
            // saved defaults are real profile names.
            ssm::check_profile_argument(profile.as_deref())?;
            ssm::run(
                requested_profile(profile, select, &settings),
                target,
                &settings,
                no_browser,
                use_device_code,
            )
        }
        AwsCommands::Tunnel {
            profile,
            target,
            remote,
            local,
            select,
            no_browser,
            use_device_code,
        } => {
            ssm::check_profile_argument(profile.as_deref())?;
            tunnel::run(
                requested_profile(profile, select, &settings),
                target,
                remote,
                local,
                &settings,
                no_browser,
                use_device_code,
            )
        }
        AwsCommands::Status { profile, select } => {
            let explicit = if select {
                Some(profile::resolve_profile(None, &settings)?)
            } else {
                profile
            };
            status::run(explicit, &settings)
        }
    }
}

/// Profile names for shell completion. Listing profiles does not depend on
/// saved defaults, so a broken tora config cannot hide candidates.
pub(crate) fn completion_profiles() -> io::Result<Vec<String>> {
    profile::profiles(&Settings::default())
}

/// SSO token expiry of the explicit or default profile, for doctor.
/// Ok(None) when no profile is selected; an error when the token has expired.
pub fn sso_expiry(explicit: Option<String>) -> io::Result<Option<String>> {
    let settings = Settings::load()?;
    let Some(profile_name) = explicit.or(settings.profile.clone()) else {
        return Ok(None);
    };
    profile::validate_profile(&profile_name)?;
    status::expiry(&profile_name, &settings).map(Some)
}

// With no explicit argument, preserve ambient credentials: identity checks must
// describe the actual identity, including environment credentials that override profiles.
pub fn identity(explicit: Option<String>) -> io::Result<String> {
    auth::identity_with_settings(explicit, &Settings::load()?)
}

fn requested_profile(profile: Option<String>, select: bool, settings: &Settings) -> Option<String> {
    if select {
        None
    } else {
        profile.or_else(|| settings.profile.clone())
    }
}

fn aws_error(error: io::Error) -> io::Error {
    if error.kind() == io::ErrorKind::NotFound {
        io::Error::new(
            error.kind(),
            "aws CLI not found in PATH; install/configure AWS CLI v2 first",
        )
    } else {
        error
    }
}

/// An AWS CLI command for an explicitly selected profile, ignoring ambient credentials.
fn explicit_command(profile: &str, settings: &Settings) -> Command {
    let mut command = settings.profile_command(profile);
    command.args(["--profile", profile]);
    command
}
