# AWS ガイド

`tora aws` は、AWS CLI v2 をベースにプロファイル管理・SSO ログイン・認証状態確認・コマンド実行・Session Manager 接続をひとまとめに扱います。

## 目次

- [コマンド一覧](#コマンド一覧)
- [プロファイル・リージョンの優先順位と履歴](#プロファイルリージョンの優先順位と履歴)
- [1. 認証とプロファイル切替](#1-認証とプロファイル切替)
  - [認証用シェルを開く（`tora aws sso`）](#認証用シェルを開くtora-aws-sso)
  - [今のシェルのプロファイルを切り替える（`tora-use`）](#今のシェルのプロファイルを切り替えるtora-use)
  - [SSO セッションを終了する（`tora aws logout`）](#sso-セッションを終了するtora-aws-logout)
- [2. 認証状態の確認とプロンプト表示](#2-認証状態の確認とプロンプト表示)
  - [認証状態と SSO 期限を確認する（`tora aws status`）](#認証状態と-sso-期限を確認するtora-aws-status)
  - [シェルプロンプトに表示する（`tora aws prompt`）](#シェルプロンプトに表示するtora-aws-prompt)
- [3. コマンド実行とインスタンス接続](#3-コマンド実行とインスタンス接続)
  - [プロファイルを指定してコマンドを実行（`tora aws exec`）](#プロファイルを指定してコマンドを実行tora-aws-exec)
  - [Session Manager でインスタンスに接続（`tora aws ssm`）](#session-manager-でインスタンスに接続tora-aws-ssm)
  - [踏み台経由でポートを転送（`tora aws tunnel`）](#踏み台経由でポートを転送tora-aws-tunnel)
- [4. プロファイル管理](#4-プロファイル管理)
  - [プロファイル一覧を表示する（`tora aws profile list`）](#プロファイル一覧を表示するtora-aws-profile-list)
  - [SSO のアカウントからプロファイルを生成する（`tora aws profile sync`）](#sso-のアカウントからプロファイルを生成するtora-aws-profile-sync)

## コマンド一覧

| カテゴリ | コマンド | 説明 |
| --- | --- | --- |
| 認証・切替 | `tora aws sso [-s] [PROFILE]` | 必要なら SSO ログインして認証用シェルを起動 |
| 認証・切替 | `tora-use [-s] [PROFILE]` | 今のシェルの `AWS_PROFILE` を切り替え（要 `tora completion install`） |
| 認証・切替 | `tora aws logout` | 全プロファイルの SSO セッションキャッシュをログアウト |
| 確認・表示 | `tora aws status [-s] [PROFILE]` | 現在の認証情報（または指定プロファイル）のアカウント・ARN・リージョン・SSO 期限を表示 |
| 確認・表示 | `tora aws prompt [-f TEMPLATE]` | プロファイルと SSO 残り時間を高速に出力（プロンプト埋め込み用） |
| 実行・接続 | `tora aws exec [-s] [-l] [PROFILE] -- <CMD>` | 指定プロファイルの環境でコマンドを実行（`-l` で必要時のみ SSO ログイン） |
| 実行・接続 | `tora aws ssm [-s] [-t ID] [PROFILE]` | Session Manager でインスタンスに接続 |
| 実行・接続 | `tora aws tunnel [-s] [-t ID] [-r HOST:PORT] [-l PORT] [PROFILE]` | 踏み台インスタンス経由でローカルポートを転送 |
| プロファイル管理 | `tora aws profile list` | 設定済みプロファイルの一覧を表示 |
| プロファイル管理 | `tora aws profile sync` | SSO の全アカウント・ロールから `~/.aws/config` にプロファイルを生成 |

## プロファイル・リージョンの優先順位と履歴

- **プロファイルの優先順位**: 明示した引数 → 空でない `AWS_PROFILE` → 空でない `AWS_DEFAULT_PROFILE` → `tora config` の `aws.profile` 保存値。
  - `sso` / `exec` / `ssm` / `tunnel` はすべて未設定なら選択メニューを表示します。
  - `status` は未設定なら現在のデフォルト認証チェーンを確認します（プロファイルを選びたい場合は `-s` / `--select`）。
  - `-s` / `--select` は環境変数と保存値を無視して選択メニューを表示します（プロファイル引数との併用は不可）。
- **リージョンの優先順位**: `AWS_REGION` → `AWS_DEFAULT_REGION` → `tora config` の `aws.region` 保存値 → AWS CLI 側の設定。
  - 選んだリージョンは子プロセス・認証用シェル・`-e` / `--export` の出力に反映します。親シェルの環境は変更しません。
- **プロファイル履歴**: `sso` の認証確認・ログイン成功時および `exec` / `ssm` / `tunnel` の実行直前に、選択したプロファイル名を `$TORA_HOME/aws-profile-history`（既定 `~/.tora/aws-profile-history`）へ最大 20 件保存します。
  - 選択メニューでは最近使った設定済みプロファイルを上に表示し、直前のものに `(last used)`、それ以前に `(recent)` を付けます。
  - 履歴に認証情報は保存しません。設定から削除された名前は一覧に追加しません。`aws profile list` の出力順は変わりません。
  - 履歴の読み取り失敗時は通常順で表示し、保存失敗時も処理を続けます。ファイルを削除するとリセットできます。

---

## 1. 認証とプロファイル切替

AWS CLI v2 を PATH に配置し、`aws configure sso`（または `aws configure sso-session` + `tora aws profile sync`）でプロファイルを設定してください。

### 認証用シェルを開く（`tora aws sso`）

```sh
tora aws sso                       # 現在のプロファイルで認証確認 → 必要ならログイン → シェル
tora aws sso -s                    # プロファイルを選び直して認証用シェルへ（--select と同じ）
tora aws sso dev                   # プロファイルを指定して認証用シェルへ
exit                               # 元のシェルに戻る
```

ログイン後は、Zsh / Bash のプロンプトに黄色の `[aws:プロファイル名]` が表示されます。
`exit` で元のシェルに戻ると、表示と環境も元に戻ります。

```sh
tora aws sso dev --no-shell                         # 認証確認・必要なログインのみ実行
tora aws sso dev --no-browser --use-device-code     # 別デバイスのブラウザーで認証
```

<details>
<summary>プロファイル選択・認証用シェルの動作</summary>

`dialoguer` による選択メニューは Enter で確定、Esc / q でキャンセルできます。
「Type a custom profile」で手入力でき、プロファイルがない場合も手入力できます。
「Search profiles」で名前の部分一致検索ができます（大文字・小文字は区別しません）。
検索語を空にすると一覧全体に戻ります。検索後も手入力・キャンセルできます。
標準入力がターミナルでない場合は番号選択になります（0 で手入力）。
番号選択では `/dev` のように入力して検索、`/` で検索解除できます。

一覧取得には `aws configure list-profiles` を使うため、`~/.aws/config`、
`~/.aws/credentials` のほか `AWS_CONFIG_FILE` / `AWS_SHARED_CREDENTIALS_FILE` も
AWS CLI のルールに従って扱います。認証確認には `aws sts get-caller-identity --profile ...` を使い、
成功すればブラウザーを開かずに進みます。AWS CLI が更新可能な認証情報は自動更新します。
未ログイン・期限切れなど既知の認証エラーの場合だけ、
`aws sso login --profile ...` を実行します。通信障害・設定不備など、
その他のエラーは表示して停止します。確認・ログイン時も後述の競合する環境変数を外します。
[詳細は AWS 公式ドキュメント](https://docs.aws.amazon.com/cli/latest/userguide/cli-configure-sso.html)。

認証確認またはログイン成功後、現在のターミナルで `$SHELL -i`（未設定なら `/bin/sh -i`）を起動し、
`AWS_PROFILE` を設定します。選択したプロファイルより優先される既存の
`AWS_ACCESS_KEY_ID`、`AWS_SECRET_ACCESS_KEY`、`AWS_SESSION_TOKEN`、
`AWS_SECURITY_TOKEN`、`AWS_DEFAULT_PROFILE` は子シェルから外します。
Zsh / Bash では、プロンプトの先頭に黄色の `[aws:プロファイル名]` を同じ行で表示します。
既存のプロンプトや設定ファイルを維持し、`exit` で元のシェルに戻ると表示も消えます。
それ以外のシェルではプロファイル設定のみ行います。
元のシェルの環境は変わりません。シェル設定ファイルで AWS 環境変数を再設定している場合は、
その設定が優先されるので `tora aws status` や `aws sts get-caller-identity` で確認してください。
認証用シェルを開くだけでは認証期限は延長されません。残り時間は `tora aws status` で確認し、
期限切れ時は `tora aws sso` を再実行してください。

</details>

### 今のシェルのプロファイルを切り替える（`tora-use`）

`tora completion install` で設定した Bash / Zsh では、シェル関数 `tora-use` が使えます。
子プロセスである `tora` は親シェルの環境を変えられないため、`tora aws sso --export` の
出力をシェル関数が評価して、今のシェルの `AWS_PROFILE` を切り替えます。

```sh
tora-use dev                    # 必要な場合だけ SSO ログインし、AWS_PROFILE=dev に切り替え
tora-use                        # プロファイルを検索・選択（AWS_PROFILE や保存値があっても選択）
tora-use -s                     # --select と同じく対話選択
tora-use --no-browser dev       # --no-browser / --use-device-code も指定可能
```

- ログインの失敗・選択のキャンセル時は環境を変えず、0 以外で終了します。
  `set -e` / `set -u` を有効にしたシェルでも使えます。
- 成功時は `tora aws sso -e` / `--export` と同じく、アクセスキー環境変数を解除して `AWS_PROFILE`
  （リージョンを設定済みなら `AWS_REGION` / `AWS_DEFAULT_REGION`）を設定します。
- プロファイル名は Tab で補完できます。
- 同名のエイリアス・コマンドがあれば定義しません。`sh`（POSIX モードの Bash）でも定義しません。
- 既存の補完設定は、`tora completion install` を再実行すると最新の `tora-use` 定義へ更新されます。
  更新が必要な場合は `tora doctor` が知らせます。

<details>
<summary>シェル関数を使わずに現在の Bash / Zsh へ反映する</summary>

認証成功時のみ出力するシェル文を評価できます。認証メッセージ・選択メニューは標準エラーに出力します。

```sh
if tora_aws_env=$(tora aws sso dev --export); then
  eval "$tora_aws_env"
fi
unset tora_aws_env
```

`-e` / `--export` はシェルを起動せず、上記のアクセスキー環境変数を解除して
`AWS_PROFILE` を設定する文を出力します。失敗時には何も出力しません。

</details>

### SSO セッションを終了する（`tora aws logout`）

```sh
tora aws logout
```

`aws sso logout` を呼びます。対象は特定のプロファイルだけでなく、
**全プロファイルの SSO トークンと SSO 由来の一時認証情報のキャッシュ**です。
親シェルの環境変数は変更しません。
[AWS CLI の logout 仕様](https://docs.aws.amazon.com/cli/latest/reference/sso/logout.html)。

---

## 2. 認証状態の確認とプロンプト表示

### 認証状態と SSO 期限を確認する（`tora aws status`）

```sh
tora aws status                    # 現在の認証情報（環境変数チェーン含む）と SSO 期限を確認
tora aws status dev                # 指定プロファイルの認証状態を確認
tora aws status -s                 # プロファイルを選んで確認（--select と同じ）
```

```text
Profile: dev
Account: 123456789012
ARN: arn:aws:sts::123456789012:assumed-role/AWSReservedSSO_Admin_0123/alice
User ID: AROAEXAMPLE:alice
Region: ap-northeast-1
SSO expires: 2026-11-16T09:30:00Z (3h 12m remaining)
```

- 自動ログインは行いません。未ログイン・期限切れの場合は `tora aws sso` を案内して終了コード 1 で終了します。
- **引数なしの `tora aws status`**: 現在の環境変数のアクセスキーを維持して AWS の認証チェーンを使うため、
  `AWS_ACCESS_KEY_ID` 等がプロファイルより優先される場合も実際の接続先をそのまま表示します。
  プロファイルが一切未設定の場合は `Profile: default (credential chain)` として確認し（対話メニューは開きません）、
  プロファイルが設定されている場合は SSO トークンの期限と残り時間も表示します。
- **プロファイル明示（`tora aws status dev`）または `-s` / `--select`**:
  競合するアクセスキー環境変数を外し、選んだプロファイルの認証状態と SSO 期限を確認します。
- 未設定のリージョンは `(not configured)` と表示します。

<details>
<summary>SSO 期限の求め方</summary>

通信障害・設定不備など、未ログイン・期限切れ以外のエラーは表示して停止します。

SSO 期限は `aws configure get` で `sso_session`（なければ `sso_start_url`）を取得し、
`~/.aws/sso/cache/` にある対応するキャッシュファイルの `expiresAt` から求めます。
`sso-session` を使う設定と、プロファイルに `sso_start_url` を直接書く従来の設定の
両方に対応します。時刻はキャッシュの記録どおり（UTC）に表示します。
SSO を使わないプロファイルやキャッシュが見つからない場合など、判定できなければ
`unknown` と表示し、失敗にはしません。キャッシュからは期限だけを読み取り、
トークンの値は表示・出力しません。

`sso-session` を使う設定では、表示される期限は現在のアクセストークンのものです。
SSO セッションが続く間は AWS CLI が自動更新するため、
`refreshed automatically while the SSO session lasts` と表示します。
SSO トークンの期限後も、取得済みのロール認証情報が有効な間は認証に成功し、
期限は `(expired)` と表示されます。

</details>

### シェルプロンプトに表示する（`tora aws prompt`）

`tora aws prompt` は、現在のプロファイルと SSO の残り時間をプロンプト用に短く出力します。

```sh
tora aws prompt                                  # dev (52m)
tora aws prompt --format '{profile}:{remaining}' # dev:52m（-f でも可）
```

| 状態 | 出力 |
| --- | --- |
| SSO トークンが有効 | `dev (52m)` / `dev (3h 12m)` / `dev (<1m)` |
| 期限切れ | `dev (expired)` |
| SSO を使わない・期限を判定できない | `dev` |
| プロファイルが未設定 | 何も出力しない |

プロンプトは毎回実行されるため、AWS CLI もネットワークも使わず、AWS の設定ファイル
（`AWS_CONFIG_FILE` または `~/.aws/config`）と SSO キャッシュを直接読みます（目安 2ms）。
選択メニューは出さず、標準エラーにも出力せず、常に終了コード 0 で終了します。
プロファイルは空でない `AWS_PROFILE`、`AWS_DEFAULT_PROFILE`、`aws.profile` の保存値の順で決めます
（tora の設定ファイルが壊れている場合は保存値を使わず、エラーも表示しません）。
保存値は tora のコマンドだけが使い、シェルで直接実行する `aws` には反映されない点に注意してください。
`-f` / `--format` では `{profile}` と `{remaining}`（判定できなければ空）を置き換えます。

残り時間と `expired` の判定は `tora aws status` / `tora doctor` と同じく現在のアクセストークンの期限です。
`sso-session` を使う設定では約 1 時間ごとに `expired` になりますが、SSO セッションが続く間は
次の `aws` 実行時に AWS CLI が自動更新します。`expired` のままコマンドが失敗する場合は
`tora aws sso` でログインしてください。設定ファイルのパスは `~` だけを展開します（`$HOME` などは展開しません）。

<details>
<summary>starship / zsh / bash の設定例（本番プロファイルを赤で表示）</summary>

例では名前に `prod` を含むプロファイルを本番として赤で表示します。条件は環境に合わせて変えてください。

starship（`~/.config/starship.toml`）: 組み込みの `[aws]` と重複する場合は `[aws] disabled = true` にします。

```toml
[custom.tora_aws]
command = "tora aws prompt"
when = 'tora aws prompt | grep -qv prod'
shell = ["sh"]
format = "[☁ $output]($style) "
style = "bold yellow"

[custom.tora_aws_prod]
command = "tora aws prompt"
when = 'tora aws prompt | grep -q prod'
shell = ["sh"]
format = "[☁ $output]($style) "
style = "bold red"
```

zsh（`~/.zshrc`）:

```zsh
setopt PROMPT_SUBST
tora_aws_prompt() {
  local out=$(tora aws prompt)
  [[ -n $out ]] || return 0
  out=${out//\%/%%}  # プロファイル名の % をプロンプトの書式として解釈させない
  case $out in
    *prod*) print -rn -- "%F{red}[$out]%f " ;;
    *) print -rn -- "%F{yellow}[$out]%f " ;;
  esac
}
PROMPT='$(tora_aws_prompt)'$PROMPT
```

bash（`~/.bashrc`）:

```bash
tora_aws_prompt() {
  local out
  out=$(tora aws prompt)
  [ -n "$out" ] || return 0
  case $out in
    *prod*) printf '\001\033[31m\002[%s]\001\033[0m\002 ' "$out" ;;
    *) printf '[%s] ' "$out" ;;
  esac
}
PS1='$(tora_aws_prompt)'$PS1
```

</details>

---

## 3. コマンド実行とインスタンス接続

### プロファイルを指定してコマンドを実行（`tora aws exec`）

```sh
tora aws exec dev -- terraform plan
tora aws exec dev -- aws sts get-caller-identity
tora aws exec -- terraform plan                 # プロファイルを検索・選択して実行
tora aws exec -s -- terraform plan              # 環境変数・保存値を無視して選び直す（--select と同じ）
tora aws exec -l dev -- terraform plan          # 必要な場合だけ SSO ログインしてから実行（--login と同じ）
tora aws exec -sl -- terraform plan             # 選び直し + 必要時のみログイン
```

`--` 以降をコマンドと引数として、そのまま実行します。シェルによる追加の解釈は行いません。
子プロセスに `AWS_PROFILE` を設定し、認証用シェルと同じアクセスキー環境変数を解除します。
元のシェルの環境は変わりません。標準入出力・標準エラー出力を引き継ぎ、
対応プラットフォーム（macOS / Linux）ではプロセスを置き換えるため、終了コードと
シグナル終了もそのまま呼び出し元に伝わります。

既定では既存の認証情報を使い、自動で SSO ログインは行いません。
`-l` / `--login` を付けると、実行前に `tora aws sso` と同じ方法で認証を確認します。
有効ならそのまま実行し、未ログイン・期限切れなど既知の認証エラーの場合だけ
`aws sso login` を実行します。その他のエラーやログイン失敗時は、コマンドを実行せずに
0 以外で終了します。認証確認・ログインのメッセージは標準エラー出力へ書き出すため、
子コマンドの標準出力はそのままパイプに渡せます。

`-s` / `--select`、`-l` / `--login`、`--no-browser`、`--use-device-code` は `--` より前に指定します
（`--` 以降は子コマンドの引数です）。`--no-browser` / `--use-device-code` には
`-l` / `--login` が必要です。

```sh
tora aws exec -l dev -- aws s3 ls | sort
tora aws exec -l --no-browser dev -- terraform plan
```

パイプ入力を子コマンドへ渡す場合は、プロファイルを明示して選択操作を省略してください。

### Session Manager でインスタンスに接続（`tora aws ssm`）

```sh
tora aws ssm                              # プロファイル → インスタンスを選んで接続
tora aws ssm dev                          # プロファイルを指定してインスタンスを選択
tora aws ssm -s                           # プロファイルを選び直してインスタンスを選択
tora aws ssm dev -t i-0123456789abcdef0   # 接続先を指定（一覧取得を省略）
```

```text
? Instance (Esc/q to cancel) ›
❯ batch-worker  i-0bbb222  Online          Amazon Linux  (last used)
  web-1         i-0aaa111  Online          Amazon Linux  (recent)
  bastion       i-0ccc333  ConnectionLost  Ubuntu
  Search instances
```

AWS CLI v2 に加えて [Session Manager プラグイン](https://docs.aws.amazon.com/systems-manager/latest/userguide/session-manager-working-with-install-plugin.html)
（`session-manager-plugin`）が必要です。見つからない場合はログイン前に停止します。
プロファイルの決定と認証は `tora aws sso` と同じです。認証情報が有効ならログインを省略し、
必要な場合だけ SSO ログインします（`-s` / `--select` / `--no-browser` / `--use-device-code` も同様）。
インスタンス ID はプロファイル引数ではなく `-t` / `--target` で指定します。

一覧には `aws ssm describe-instance-information` で取得した、Session Manager 管理下の
インスタンスを表示します。EC2 の `Name` タグは `aws ec2 describe-instances` で補い、
取得できない場合はホスト名を表示します。Online のものを先にして名前順（大文字・小文字を区別せず、名前なしは最後）に並べます。
「Search instances」で名前・ID・プラットフォームを部分一致検索できます。
標準入力がターミナルでない場合は番号選択（`/text` で検索、`q` でキャンセル）になります。

接続先は `$TORA_HOME/aws-ssm-history` に、プロファイルごとに直近 20 件まで保存します。
次回は Online のものと Online 以外のものそれぞれで、最近使ったものを上に表示します。
直前の接続先に `(last used)`、それ以前の接続先に `(recent)` を付けるため、
直前の接続先が Online なら Enter だけで再接続できます。
直前の接続先がすでに存在しない場合は、`(last used)` を付けません。
プロファイルと接続先の履歴は、セッションを開始する直前に保存します（選択をキャンセルした場合は保存しません）。

接続時は tora のプロセスを `aws ssm start-session --target ...` に置き換えるため、
終了コードやシグナルもそのまま伝わります。番号選択で標準入力から読み込んだ残りの入力は
セッションに渡らないため、セッションへ入力を流し込む場合は `-t` で接続先を指定してください。

### 踏み台経由でポートを転送（`tora aws tunnel`）

```sh
tora aws tunnel dev -t i-0123456789abcdef0 -r mydb.xxxx.ap-northeast-1.rds.amazonaws.com:5432
tora aws tunnel dev                       # 2回目以降: 履歴から転送先を選ぶだけ
tora aws tunnel dev -r db.internal:3306 -l 13306   # ローカルポートを指定
```

```text
? Port forwarding (Esc/q to cancel) ›
❯ mydb.xxxx.ap-northeast-1.rds.amazonaws.com:5432  via i-0123456789abcdef0  (last used)
  cache.internal:6379  via i-0123456789abcdef0  (recent)
  Enter a new remote host
Forwarding localhost:5432 -> mydb.xxxx.ap-northeast-1.rds.amazonaws.com:5432 via i-0123456789abcdef0 with profile "dev".
Connect to localhost:5432 while the session runs; press Ctrl+C to stop.
```

Session Manager のポート転送（`AWS-StartPortForwardingSessionToRemoteHost`）で、
踏み台インスタンスから到達できるホスト（RDS など）へローカルポートを転送します。
プロファイルの決定・認証・Session Manager プラグインの確認・インスタンスの選択は
`tora aws ssm` と同じです（`-s` / `--select` / `--no-browser` / `--use-device-code` も同様）。

- `-r` / `--remote HOST:PORT`: 転送先。ホスト名か IPv4 アドレスとポート（1-65535）を指定します。
  `-` で始まる値、空白・制御文字などを含む値は AWS を呼ぶ前に拒否します。
- `-t` / `--target ID`: 踏み台インスタンス。省略時は、同じプロファイルで同じ `--remote` を
  使ったことがあれば直前の踏み台を使い（その旨を表示）、なければインスタンス一覧から選びます。
- `-l` / `--local PORT`: ローカルポート。省略時はリモートと同じポートを使い、
  使用中なら空いているポートを選びます。指定したポートが使用中ならログイン前に停止します。
  どちらの場合も接続先の `localhost:<port>` を表示します。

`--remote` を省略すると、そのプロファイルで使った転送先（踏み台と接続先の組）を新しい順に表示し、
選ぶだけで前回と同じ転送を開始します。「Enter a new remote host」または履歴がない場合は
接続先を入力し、続けてインスタンスを選びます。`-t` を指定した場合は、そのインスタンス経由の履歴だけを表示します。
標準入力がターミナルでない場合は番号選択（`0` で新規入力、`q` でキャンセル）になります。

転送先は `$TORA_HOME/aws-tunnel-history` に、プロファイルごとに直近 20 件まで保存します。
使った踏み台は `tora aws ssm` の接続先履歴にも記録します。履歴は転送を開始する直前に保存し、
選択をキャンセルした場合は保存しません。
接続時は tora のプロセスを `aws ssm start-session` に置き換えるため、Ctrl+C で転送を終了でき、
終了コードもそのまま伝わります。

---

## 4. プロファイル管理

### プロファイル一覧を表示する（`tora aws profile list`）

```sh
tora aws profile list
```

`aws configure list-profiles` の結果から重複を除き、元の順序で一覧表示します。

### SSO のアカウントからプロファイルを生成する（`tora aws profile sync`）

IAM Identity Center（SSO）でアクセスできるアカウントとロールから、`~/.aws/config` の
プロファイルを生成します。tora が AWS の設定ファイルを変更するのはこのコマンドだけです。
事前に `aws configure sso-session` で `[sso-session 名前]` を作成してください。

```sh
tora aws profile sync --dry-run            # 生成する内容を標準出力に表示（ファイルは変更しない）
tora aws profile sync                      # 差分を表示し、確認後に書き込む
tora aws profile sync --sso-session corp -r ap-northeast-1   # --region でも可
tora aws profile sync -y                   # 自動化用。表示される変更を承認する場合のみ使用（--yes でも可）
```

```ini
# >>> tora aws sync corp >>>
# Generated by tora aws profile sync --sso-session corp. Edits inside this block are overwritten.
# Define a profile with the same name outside this block to keep your own settings.

[profile Prod-AdministratorAccess]
sso_session = corp
sso_account_id = 111111111111
sso_role_name = AdministratorAccess
region = ap-northeast-1
# <<< tora aws sync corp <<<
```

<details>
<summary>生成ルールと安全性</summary>

- プロファイル名は `<アカウント名>-<ロール名>` です。アカウント名の空白・記号・ASCII 以外の文字は
  `-` にまとめます（英数字・`_`・`.` は保持）。残らない場合はアカウント ID を使います。
  名前が同じになる別アカウントには `<アカウント名>-<アカウントID>-<ロール名>` を使います。
- `region` は `-r` / `--region`、未指定なら sso-session の `sso_region` です。
- sso-session が 1 つならそれを使い、複数ある場合は選択メニュー（非対話では `--sso-session` が必要）を表示します。
- アカウント一覧は `aws sso list-accounts` / `aws sso list-account-roles` で取得します。
  SSO キャッシュのアクセストークンは `$TORA_HOME/tmp`（権限 700）の一時ファイル経由で AWS CLI に渡し、
  コマンドライン引数や出力には含めません。中断で残った一時ファイルは次回の実行時に削除します。
  トークンがない・残り 10 分未満・拒否された場合だけ `aws sso login --sso-session 名前` を
  1 回実行します（`--no-browser` / `--use-device-code` も使えます）。
- 書き換えるのは `# >>> tora aws sync 名前 >>>` から `# <<< tora aws sync 名前 <<<` までの
  管理ブロックだけで、sso-session ごとに別のブロックです。ブロック外（`~/.aws/credentials` を含む）に
  同名のプロファイル（`[profile "名前"]` のような引用符付きも含む）があれば生成せず、
  スキップした名前を表示します。
  SSO で見えなくなったアカウント・ロールのプロファイルはブロックから削除されます。
- 書き込み前に管理ブロックの差分を表示し、確認します（既定は「いいえ」）。`-y` / `--yes` で確認を省略し、
  ターミナルでない場合は `-y` / `--yes` がなければ AWS に問い合わせる前に終了します。
- `AWS_CONFIG_FILE` を尊重します。書き込みは同じディレクトリの一時ファイルから置き換え、
  確認中にファイルが変更された場合は書き込みません。既存の権限とシンボリックリンクは保持します。
  改行コードは既存ファイルに合わせ（1 行目が CRLF なら CRLF）、ブロック外の内容はバイト単位で変更しません。
- マーカーが壊れている・重複している場合は変更せずに終了します。修復してから再実行してください。

</details>
