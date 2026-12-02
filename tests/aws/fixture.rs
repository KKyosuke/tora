use std::{
    fs,
    io::Write,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_ID: AtomicU64 = AtomicU64::new(0);
pub struct Fixture(pub PathBuf);

impl Fixture {
    pub fn new() -> Self {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target/aws-tests")
            .join(format!(
                "{}-{}",
                std::process::id(),
                NEXT_ID.fetch_add(1, Ordering::Relaxed)
            ));
        fs::create_dir_all(&path).unwrap();
        let fixture = Self(path);
        fixture.script(
            "aws",
            r#"#!/bin/sh
printf '%s\n' "$@" >> "$CALLS"
# whoami/status pass an explicit profile before the subcommand.
if [ "$1" = --profile ]; then shift 2; fi
if [ "$1" = configure ] && [ "$2" = get ]; then
  case "$3" in
    sso_session) value=$SSO_SESSION ;;
    sso_start_url) value=$SSO_START_URL ;;
    *) value= ;;
  esac
  [ -n "$value" ] || exit 1
  printf '%s\n' "$value"
  exit 0
fi
if [ "$1" = configure ]; then
  printf '%s' "$PROFILES"
  exit "${LIST_STATUS:-0}"
fi
if [ "$1" = ssm ] && [ "$2" = describe-instance-information ]; then
  printf '%s' "$SSM_INSTANCES"
  exit "${SSM_STATUS:-0}"
fi
if [ "$1" = ec2 ]; then
  printf '%s' "$EC2_NAMES"
  [ -n "$EC2_STATUS" ] && printf 'AccessDenied\n' >&2
  exit "${EC2_STATUS:-0}"
fi
if [ "$1" = ssm ] && [ "$2" = start-session ]; then
  printf 'session:%s:%s:%s\n' "$AWS_PROFILE" "$4" "${AWS_ACCESS_KEY_ID-unset}"
  exit "${SESSION_STATUS:-0}"
fi
if [ "$1" = sts ]; then
  if [ -n "$AWS_ACCESS_KEY_ID$AWS_SECRET_ACCESS_KEY$AWS_SESSION_TOKEN$AWS_SECURITY_TOKEN$AWS_DEFAULT_PROFILE" ]; then
    printf 'credential environment was not cleared\n' >&2
    exit 9
  fi
  if [ "${CHECK_STATUS:-1}" = 0 ]; then
    printf '%s\n' "${IDENTITY-123456789012	arn:aws:sts::123456789012:assumed-role/AWSReservedSSO_Admin_0123/alice	AROAEXAMPLE:alice}"
  fi
  printf '%s\n' "${CHECK_ERROR-Error when retrieving token from sso: Token has expired and refresh failed}" >&2
  exit "${CHECK_STATUS:-1}"
fi
if [ "$1" = sso ] && { [ "$2" = list-accounts ] || [ "$2" = list-account-roles ]; }; then
  input=
  while [ $# -gt 0 ]; do
    case "$1" in --cli-input-json) IFS= read -r input < "${2#file://}"; shift ;; esac
    shift
  done
  printf '%s\n' "$input" >> "$HOME/sso-input"
  case "$input" in
    *'"accessToken": "'"${SSO_TOKEN:-cached-token}"'"'*) ;;
    *) printf 'An error occurred (UnauthorizedException) when calling the ListAccounts operation: Session token not found or invalid\n' >&2; exit 254 ;;
  esac
  case "$input" in
    *accountId*)
      id=${input#*'"accountId": "'}; id=${id%%'"'*}
      printf '%s\n' "$SSO_ROLES" | while IFS= read -r line; do
        case "$line" in "$id	"*) printf '%s\n' "${line#*	}" ;; esac
      done ;;
    *) printf '%s' "$SSO_ACCOUNTS" ;;
  esac
  exit 0
fi
if [ "$1" = sso ] && [ "$2" = login ] && [ -n "$LOGIN_CACHE" ] && [ "${LOGIN_STATUS:-0}" = 0 ]; then
  printf '%s' "$LOGIN_CACHE_CONTENT" > "$LOGIN_CACHE"
fi
printf 'login output: $(touch injected)\n'
printf 'login profile: %s\n' "$AWS_PROFILE" >&2
exit "${LOGIN_STATUS:-0}"
"#,
        );
        fixture.script("session-manager-plugin", "#!/bin/sh\n");
        fixture.script("shell", r#"#!/bin/sh
printf 'shell:%s:%s\n' "$1" "$AWS_PROFILE"
printf 'credentials:%s:%s:%s:%s:%s\n' "${AWS_ACCESS_KEY_ID-unset}" "${AWS_SECRET_ACCESS_KEY-unset}" "${AWS_SESSION_TOKEN-unset}" "${AWS_SECURITY_TOKEN-unset}" "${AWS_DEFAULT_PROFILE-unset}"
printf 'config:%s:%s\n' "$AWS_CONFIG_FILE" "$AWS_SHARED_CREDENTIALS_FILE"
exit "${SHELL_STATUS:-0}"
"#);
        fixture
    }

    pub fn script(&self, name: &str, body: &str) {
        let path = self.0.join(name);
        fs::write(&path, body).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    pub fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_tora"));
        command
            .arg("aws")
            .args(args)
            .current_dir(&self.0)
            .env("PATH", &self.0)
            .env("TORA_HOME", self.0.join("tora"))
            .env("SHELL", self.0.join("shell"))
            .env("CALLS", self.0.join("calls"))
            .env("PROFILES", "default\ndev\ndefault\n")
            .env_remove("AWS_PROFILE")
            .env("AWS_CONFIG_FILE", self.0.join("config"))
            .env("AWS_SHARED_CREDENTIALS_FILE", self.0.join("credentials"))
            .env("AWS_ACCESS_KEY_ID", "old-key")
            .env("AWS_SECRET_ACCESS_KEY", "old-secret")
            .env("AWS_SESSION_TOKEN", "old-token")
            .env("AWS_SECURITY_TOKEN", "old-token")
            .env_remove("AWS_DEFAULT_PROFILE")
            .env_remove("AWS_REGION")
            .env_remove("AWS_DEFAULT_REGION")
            .env_remove("CHECK_STATUS")
            .env_remove("CHECK_ERROR")
            .env_remove("LIST_STATUS")
            .env_remove("LOGIN_STATUS")
            .env_remove("IDENTITY")
            .env_remove("SSO_SESSION")
            .env_remove("SSO_START_URL")
            .env("HOME", &self.0)
            .env_remove("SHELL_STATUS")
            .env(
                "SSM_INSTANCES",
                "i-0bbb\tConnectionLost\tUbuntu\tip-10-0-0-2\n\
                 i-0aaa\tOnline\tAmazon Linux\tip-10-0-0-1\n\
                 mi-0ccc\tOnline\tWindows\tonprem\n",
            )
            .env("EC2_NAMES", "i-0aaa\tweb\ni-0bbb\tNone\n")
            .env_remove("SSM_STATUS")
            .env_remove("EC2_STATUS")
            .env_remove("SESSION_STATUS");
        command
    }

    pub fn calls(&self) -> String {
        fs::read_to_string(self.0.join("calls")).unwrap_or_default()
    }

    pub fn input(&self, args: &[&str], input: &str) -> Output {
        let mut child = self
            .command(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub const SESSION_CACHE: &str = "a9993e364706816aba3e25717850c26c9cd0d89d"; // SHA-1 of "abc"
pub const START_URL: &str = "https://example.awsapps.com/start";
pub const START_URL_CACHE: &str = "e8be5486177c5b5392bd9aa76563515b29358e6e";

pub fn write_sso_cache(f: &Fixture, name: &str, content: &str) {
    let dir = f.0.join(".aws/sso/cache");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(format!("{name}.json")), content).unwrap();
}

pub fn write_aws_config(f: &Fixture, path: &str, content: &str) {
    let path = f.0.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

pub fn ssm_calls(f: &Fixture) -> Vec<String> {
    f.calls()
        .lines()
        .filter(|line| {
            matches!(
                *line,
                "sts"
                    | "describe-instance-information"
                    | "describe-instances"
                    | "start-session"
                    | "login"
            )
        })
        .map(str::to_owned)
        .collect()
}
