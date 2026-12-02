use super::{Settings, auth, history, profile};
use std::{ffi::OsString, io, process::Command};

pub(super) struct Options {
    pub profile: Option<String>,
    pub login: bool,
    pub no_browser: bool,
    pub use_device_code: bool,
    pub command: Vec<OsString>,
}

pub(super) fn run(options: Options, settings: &Settings) -> io::Result<()> {
    let profile = profile::resolve_profile(options.profile, settings)?;
    if options.login {
        auth::ensure_login(
            &profile,
            settings,
            options.no_browser,
            options.use_device_code,
        )?;
    }
    let mut child = Command::new(&options.command[0]);
    child.args(&options.command[1..]);
    settings.configure_profile(&mut child, &profile);
    history::remember(&profile);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(child.exec())
    }
    #[cfg(not(unix))]
    {
        let status = child.status()?;
        std::process::exit(status.code().unwrap_or(1));
    }
}
