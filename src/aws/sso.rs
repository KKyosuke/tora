use super::{Settings, auth, history, profile};
use std::{
    io::{self, Write},
    process::Command,
};

pub(super) struct Options {
    pub profile: Option<String>,
    pub export: bool,
    pub no_shell: bool,
    pub no_browser: bool,
    pub use_device_code: bool,
}

pub(super) fn run(options: Options, settings: &Settings) -> io::Result<()> {
    let profile = profile::resolve_profile(options.profile, settings)?;
    auth::ensure_login(
        &profile,
        settings,
        options.no_browser,
        options.use_device_code,
    )?;
    history::remember(&profile);
    if options.export {
        writeln!(
            io::stdout().lock(),
            "{}",
            settings.export_statement(&profile)
        )?;
    } else if options.no_shell {
        eprintln!("To use this profile in your current Bash/Zsh shell:");
        eprintln!("  {}", settings.export_statement(&profile));
    } else {
        return open_shell(&profile, settings);
    }
    Ok(())
}

fn open_shell(profile: &str, settings: &Settings) -> io::Result<()> {
    let shell = std::env::var_os("SHELL")
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "/bin/sh".into());
    let mut command = Command::new(&shell);
    let _startup = crate::shell::configure(&mut command, &shell)?;
    command.arg("-i");
    settings.configure_profile(&mut command, profile);
    eprintln!("Opening shell with AWS_PROFILE={profile:?}. Type exit to return.");
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Replace tora so terminal signals, job control and exit status belong to the shell.
        Err(command.exec())
    }
    #[cfg(not(unix))]
    {
        let status = command.status()?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other(format!("shell failed: {status}")))
        }
    }
}
