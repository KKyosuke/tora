use crate::cli::InstallShell;
use std::{ffi::OsStr, fs, io, path::Path, process::Command};
use tempfile::TempDir;

/// Keep the user's startup configuration and add a badge before each prompt.
/// The shell deletes its private startup directory after reading it; on exec
/// failure, TempDir removes it when this function's caller returns.
pub fn configure(command: &mut Command, shell: &OsStr) -> io::Result<Option<TempDir>> {
    let name = Path::new(shell).file_name().and_then(OsStr::to_str);
    let shell = match name {
        Some("zsh") => InstallShell::Zsh,
        Some("bash") => InstallShell::Bash,
        _ => return Ok(None),
    };
    let directory = tempfile::Builder::new().prefix("tora-shell-").tempdir()?;
    command.env("TORA_SHELL_INIT_DIR", directory.path());
    match shell {
        InstallShell::Zsh => {
            fs::write(
                directory.path().join(".zshenv"),
                include_str!("../scripts/shell/zshenv"),
            )?;
            let original = std::env::var_os("ZDOTDIR");
            command.env(
                "TORA_ZDOTDIR_SET",
                if original.is_some() { "1" } else { "0" },
            );
            command.env("TORA_ORIGINAL_ZDOTDIR", original.unwrap_or_default());
            command.env("ZDOTDIR", directory.path());
        }
        InstallShell::Bash => {
            let rc = directory.path().join("bashrc");
            fs::write(&rc, include_str!("../scripts/shell/bashrc"))?;
            command.arg("--rcfile").arg(rc);
        }
    }
    Ok(Some(directory))
}

/// Quote one literal value for Bash/Zsh without evaluating its contents.
pub fn quote(value: &str) -> String {
    format!("'{}'", value.replace(char::from(39), "'\\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configures_zsh_and_bash_only() {
        let mut zsh = Command::new("/bin/zsh");
        let dir = configure(&mut zsh, OsStr::new("/bin/zsh"))
            .unwrap()
            .unwrap();
        assert!(dir.path().join(".zshenv").is_file());
        assert!(
            zsh.get_envs()
                .any(|(k, v)| k == "ZDOTDIR" && v == Some(dir.path().as_os_str()))
        );

        let mut bash = Command::new("/bin/bash");
        let dir = configure(&mut bash, OsStr::new("/bin/bash"))
            .unwrap()
            .unwrap();
        assert!(dir.path().join("bashrc").is_file());
        let args: Vec<_> = bash.get_args().collect();
        assert_eq!(
            args,
            [
                OsStr::new("--rcfile"),
                dir.path().join("bashrc").as_os_str()
            ]
        );

        let mut sh = Command::new("/bin/sh");
        assert!(configure(&mut sh, OsStr::new("/bin/sh")).unwrap().is_none());
    }
}
