use super::{Settings, aws_error, history};
use dialoguer::{Input, Select, theme::ColorfulTheme};
use std::{
    collections::HashSet,
    io::{self, BufRead, IsTerminal, Write},
    process::Stdio,
};

pub(super) fn list(settings: &Settings) -> io::Result<()> {
    let profiles = profiles(settings)?;
    let mut out = io::stdout().lock();
    for profile in profiles {
        writeln!(out, "{profile}")?;
    }
    Ok(())
}

pub(super) fn resolve_profile(profile: Option<String>, settings: &Settings) -> io::Result<String> {
    let profile = match profile {
        Some(profile) => profile,
        None => {
            let mut profiles = profiles(settings)?;
            let recent = history::recent_profiles();
            history::sort_by_recent(&mut profiles, &recent, |p| p);
            if io::stdin().is_terminal() && io::stderr().is_terminal() {
                select_terminal_profile(&profiles, &recent)?
            } else {
                select_profile(
                    &profiles,
                    &recent,
                    &mut io::stdin().lock(),
                    &mut io::stderr().lock(),
                )?
            }
        }
    };
    validate_profile(&profile)?;
    Ok(profile)
}

fn filtered_profiles(profiles: &[String], query: &str) -> Vec<String> {
    let query = query.to_lowercase();
    profiles
        .iter()
        .filter(|p| p.to_lowercase().contains(&query))
        .cloned()
        .collect()
}

fn select_terminal_profile(profiles: &[String], recent: &[String]) -> io::Result<String> {
    let theme = ColorfulTheme::default();
    let mut visible = profiles.to_vec();
    while !profiles.is_empty() {
        let mut items: Vec<String> = visible.iter().map(|p| profile_label(p, recent)).collect();
        items.push("Type a custom profile".into());
        items.push("Search profiles".into());
        let selection = Select::with_theme(&theme)
            .with_prompt("AWS profile (Esc/q to cancel)")
            .items(&items)
            .default(0)
            .interact_opt()
            .map_err(io::Error::other)?
            .ok_or_else(|| io::Error::other("profile selection cancelled"))?;
        if selection < visible.len() {
            return Ok(visible[selection].clone());
        }
        if selection == visible.len() {
            break;
        }
        let query: String = Input::with_theme(&theme)
            .with_prompt("Search profile name (empty to show all)")
            .allow_empty(true)
            .interact_text()
            .map_err(io::Error::other)?;
        visible = filtered_profiles(profiles, &query);
        if visible.is_empty() {
            eprintln!("No matching profiles. Search again or enter a custom profile.");
        }
    }
    Input::<String>::with_theme(&theme)
        .with_prompt("AWS profile name")
        .validate_with(|profile: &String| validate_profile(profile))
        .interact_text()
        .map_err(io::Error::other)
}

pub(super) fn profiles(settings: &Settings) -> io::Result<Vec<String>> {
    // AWS CLI handles config, credentials, default, sso-session sections and custom paths.
    let output = settings
        .command()
        .args(["configure", "list-profiles"])
        .stderr(Stdio::inherit())
        .output()
        .map_err(aws_error)?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "aws configure list-profiles failed: {}",
            output.status
        )));
    }
    let output = String::from_utf8(output.stdout)
        .map_err(|_| io::Error::other("AWS profile names must be valid UTF-8"))?;
    let mut seen = HashSet::new();
    let mut profiles = Vec::new();
    for profile in output.lines().filter(|line| !line.is_empty()) {
        validate_profile(profile)?;
        if seen.insert(profile) {
            profiles.push(profile.to_owned());
        }
    }
    Ok(profiles)
}

pub(super) fn validate_profile(profile: &str) -> io::Result<()> {
    if profile.trim().is_empty() || profile.chars().any(char::is_control) {
        return Err(io::Error::other(
            "profile name must be non-empty and contain no control characters",
        ));
    }
    Ok(())
}

fn read_line(input: &mut impl BufRead) -> io::Result<String> {
    let mut line = String::new();
    if input.read_line(&mut line)? == 0 {
        return Err(io::Error::other(
            "no profile selected (end of input); pass a profile argument for non-interactive use",
        ));
    }
    Ok(line.trim().to_owned())
}

fn profile_label(profile: &str, recent: &[String]) -> String {
    format!("{profile}{}", history::marker(profile, recent))
}

fn select_profile(
    profiles: &[String],
    recent: &[String],
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> io::Result<String> {
    let mut visible = profiles.to_vec();
    loop {
        if profiles.is_empty() {
            writeln!(
                output,
                "No AWS profiles found. Enter a custom profile name."
            )?;
        } else {
            writeln!(output, "Select AWS profile:")?;
            for (index, profile) in visible.iter().enumerate() {
                writeln!(
                    output,
                    "  {}. {}",
                    index + 1,
                    profile_label(profile, recent)
                )?;
            }
            writeln!(output, "  0. Type a custom profile")?;
        }
        if !profiles.is_empty() {
            write!(
                output,
                "Enter number (0 for custom, /text to search, / to reset, q to cancel): "
            )?;
            output.flush()?;
            let selection = read_line(input)?;
            if selection == "q" {
                return Err(io::Error::other("profile selection cancelled"));
            }
            if let Some(query) = selection.strip_prefix('/') {
                visible = filtered_profiles(profiles, query);
                if visible.is_empty() {
                    writeln!(output, "No matching profiles.")?;
                }
                continue;
            }
            match selection.parse::<usize>() {
                Ok(0) => {}
                Ok(index) if index <= visible.len() => return Ok(visible[index - 1].clone()),
                _ => {
                    writeln!(output, "Invalid selection. Try again.")?;
                    continue;
                }
            }
        }
        write!(output, "Profile name: ")?;
        output.flush()?;
        let profile = read_line(input)?;
        match validate_profile(&profile) {
            Ok(()) => return Ok(profile),
            Err(error) => writeln!(output, "{error}. Try again.")?,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_retries_invalid_selection_then_selects() {
        let mut input = &b"garbage\n9\n2\n"[..];
        let mut output = Vec::new();
        let profiles = vec!["default".into(), "dev".into()];
        assert_eq!(
            select_profile(&profiles, &[], &mut input, &mut output).unwrap(),
            "dev"
        );
    }

    #[test]
    fn zero_selects_custom_and_empty_names_retry() {
        let mut input = &b"0\n\n0\ncustom\n"[..];
        assert_eq!(
            select_profile(&["dev".into()], &[], &mut input, &mut Vec::new()).unwrap(),
            "custom"
        );
    }

    #[test]
    fn empty_list_allows_manual_input() {
        assert_eq!(
            select_profile(&[], &[], &mut &b"manual\n"[..], &mut Vec::new()).unwrap(),
            "manual"
        );
    }

    #[test]
    fn eof_and_cancel_abort() {
        for input in [&b""[..], &b"q\n"[..]] {
            assert!(
                select_profile(&["dev".into()], &[], &mut &input[..], &mut Vec::new()).is_err()
            );
        }
    }
}
