# tora

<div align="center">

<pre>
 /\___/\    ___  ___  __   _&nbsp;
(=|o o|=)    |  |   | |_) |_|
 (")_(")     |  |___| | \ | |
</pre>

**いつものターミナルに、小さな便利を。**

AWS SSO・自己更新・シェル補完をひとつにまとめる Rust 製 CLI

[![CI](https://github.com/KKyosuke/tora/actions/workflows/ci.yml/badge.svg)](https://github.com/KKyosuke/tora/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/Rust-2024-orange.svg?logo=rust&logoColor=white)](https://rust-lang.org/)
[![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Linux-555555)](#インストール)

[インストール](#インストール) · [AWS クイックスタート](#aws-クイックスタート) · [AWS 詳細ガイド](docs/aws.md) · [開発](#開発)

</div>

`tora` は、日々の作業で繰り返す操作を短いコマンドにまとめるツールです。
AWS プロファイルの生成・SSO ログイン・認証状態確認・Session Manager 接続までをつなぎます。
[usagi](https://github.com/KKyosuke/usagi) の配布・更新方式を参考に、便利なコマンドを少しずつ追加していきます。

## できること

| カテゴリ | やりたいこと | コマンド | 説明 |
| --- | --- | --- | --- |
| AWS 認証・切替 | 接続先を選んでログインする | `tora aws sso [-s]` | 対話選択 → SSO ログイン → 認証用シェル |
| AWS 認証・切替 | 今のシェルの接続先を切り替える | `tora-use [dev]` | 必要なら SSO ログインし、今のシェルの `AWS_PROFILE` を切り替え（要 `tora completion install`） |
| AWS 認証・切替 | SSO セッションを終了する | `tora aws logout` | 全プロファイルの SSO キャッシュをログアウト |
| AWS 確認・表示 | 今の認証状態と SSO 期限を確認する | `tora aws status [-s]` | 現在の認証情報（環境変数含む）や指定プロファイルのアカウント・ARN・SSO 期限を表示 |
| AWS 確認・表示 | プロンプトに接続先を表示する | `tora aws prompt` | プロファイルと SSO の残り時間を高速に出力（例: `dev (52m)`） |
| AWS 実行・接続 | プロファイルを指定して実行する | `tora aws exec [-l] dev -- terraform plan` | 指定プロファイルの環境で実行（`-l` で必要時のみ SSO ログイン） |
| AWS 実行・接続 | EC2 にログインする | `tora aws ssm` | インスタンスを選んで Session Manager で接続（履歴優先） |
| AWS 実行・接続 | RDS などにローカルから接続する | `tora aws tunnel dev` | 踏み台経由でローカルポートを転送（履歴を再利用） |
| AWS プロファイル | プロファイル一覧を見る | `tora aws profile list` | 設定済みプロファイルを一覧表示 |
| AWS プロファイル | SSO のプロファイルをまとめて作る | `tora aws profile sync` | アクセスできる全アカウント・ロールのプロファイルを差分確認後に生成 |
| 基本機能 | 環境の問題を調べる | `tora doctor` | インストール・補完・AWS 認証・SSO 期限を診断 |
| 基本機能 | 既定値を保存する | `tora config set aws.profile dev` | プロファイル・リージョンを設定 |
| 基本機能 | 更新確認・最新版への更新 | `tora update [-c]` | 更新有無の比較、または配布バイナリを検証して自己更新 |
| 基本機能 | コマンド入力を楽にする | `tora completion install` | シェルを判定して補完と `tora-use` を設定 |

## 目次

- [インストール](#インストール)
- [AWS クイックスタート](#aws-クイックスタート)（詳細は [docs/aws.md](docs/aws.md)）
- [使い方・更新](#使い方更新)
- [環境診断と設定](#環境診断と設定)
- [シェル補完](#シェル補完)
- [開発](#開発)
- [リリース](#リリース)

## インストール

次のワンライナーで公開済みの最新リリースをインストールできます。
Rust のインストールは不要です。Bash、curl、tar と SHA-256 計算ツール
（`sha256sum` または macOS 標準の `shasum`）を使用します。

```sh
curl -fsSL https://raw.githubusercontent.com/KKyosuke/tora/main/scripts/install.sh | bash
```

既定の配置先は `~/.tora/bin/tora` です。インストール時に `$SHELL` を判定し、
Zsh は `${ZDOTDIR:-$HOME}/.zshrc`、Bash は `~/.bashrc` とログイン用設定ファイル
（既存の `.bash_profile` → `.bash_login` → `.profile` の順、なければ `.bash_profile`）へ
PATH と `TORA_HOME` を自動設定します。再実行時は管理ブロックを更新するため重複しません。
既存の設定とシンボリックリンクは維持します。

新しいターミナルを開くと `tora` が使えます。今のシェルですぐ使う場合は、
インストール完了時に表示されるコマンドを実行してください（既定の配置先なら以下）。

```sh
export PATH="$HOME/.tora/bin:$PATH"
```

| OS | アーキテクチャ | 要件 |
| --- | --- | --- |
| macOS | Apple Silicon / Intel | — |
| Linux | x86_64 | glibc 2.35 以降 |

Windows、Linux ARM64、musl / Alpine は現時点では対象外です。

<details>
<summary>配置先・バージョンを指定する</summary>

配置先やインストールする版を指定する場合：

```sh
curl -fsSL https://raw.githubusercontent.com/KKyosuke/tora/main/scripts/install.sh | TORA_HOME="$HOME/.local/share/tora" bash -s -- --version v0.1.0
```

`TORA_HOME` を変更した場合も、その配置先をシェル設定へ保存します。
Bash/Zsh 以外、`HOME` 未設定、書き込み不可、管理ブロックの破損などで自動設定できない場合は、
バイナリのインストールを完了したうえで警告と PATH の設定先を表示します。
その場合は実行時にも同じ `TORA_HOME` を設定し、`$TORA_HOME/bin` を PATH に追加してください。
PATH で扱えないコロン・改行を含む配置先は使用できません。
`TORA_VERSION=v0.1.0 bash scripts/install.sh` による指定もできます。

</details>

## AWS クイックスタート

AWS CLI v2 を PATH に配置した状態で利用します。各コマンドの詳しい仕様・設定例・履歴・安全性については
**[AWS ガイド（docs/aws.md）](docs/aws.md)** を参照してください。

```sh
# 1. プロファイル管理
tora aws profile sync                         # SSO の全アカウント・ロールから ~/.aws/config を生成
tora aws profile list                         # 設定済みプロファイル一覧

# 2. 認証・プロファイル切替
tora aws sso -s                               # プロファイルを選び直して認証用シェルを起動
tora-use dev                                  # 今のシェルの AWS_PROFILE を切り替え（要 completion install）
tora aws logout                               # 全プロファイルの SSO セッションを終了

# 3. 確認・プロンプト
tora aws status                               # 現在の認証先と SSO 残り時間を確認
tora aws prompt                               # シェルプロンプト用に短く出力（例: dev (52m)）

# 4. 実行・Session Manager 接続
tora aws exec -l dev -- terraform plan        # 必要時のみ SSO ログインしてコマンド実行
tora aws ssm dev                              # インスタンスを選んで Session Manager で接続
tora aws tunnel dev                           # 踏み台経由でローカルポートを転送
```

## 使い方・更新

```sh
tora --help
tora --version
tora update --check               # 更新せずに現在と最新版を比較（-c でも可）
tora update                       # 最新の安定版を導入
tora update --version v0.2.0      # 指定版を導入（再インストール・ダウングレードも可、-v でも可）
tora completion zsh               # 補完スクリプトを標準出力へ
```

`update` は `TORA_HOME/bin/tora`（既定は `~/.tora/bin/tora`）から実行してください。
ソースビルドや別の配置先のバイナリは自己更新を拒否します。
更新時は実行中のバイナリに埋め込んだインストーラーを使います。
`update -c` / `--check` はソースビルドからも利用でき、インストール先の作成・ロック取得・
バイナリのダウンロードを行いません。最新版への HTTPS リクエストには `curl` を使います。
最新版と同じ場合・手元の方が新しい場合も区別して表示します。通信エラーや
未公開リリースは終了コード 1、確認成功は更新の有無にかかわらず 0 です。
`-c` / `--check` と `-v` / `--version` は併用できません。

環境変数 `TORA_VERSION` は `tora update` では無視し、指定には `-v` / `--version` を使います。

<details>
<summary>更新の検証・ロックの仕組み</summary>

インストーラーは最新版のタグを一度だけ解決し、同じタグからアーカイブ、SHA-256、
バージョン情報を取得します。内容・チェックサム・実バイナリのバージョンを検証し、
同一ファイルシステム内の rename で置き換えます。検証失敗時は既存バイナリを保持します。
チェックサムは配布中の破損検知のためのもので、独立した署名ではありません。

同時更新は `$TORA_HOME/update.lock` で拒否します。通常の終了・シグナルでは自動解放します。
強制終了などでロックが残った場合は、他のインストーラーが動いていないことを確認してから
空の `update.lock` ディレクトリを `rmdir` で削除してください。

</details>

## 環境診断と設定

```sh
tora doctor                       # 複数の問題と修復手順をまとめて表示
tora doctor --profile dev         # 指定プロファイルの認証を確認（-p でも可）
tora config                       # 保存先と設定済みの既定値を表示
tora config set aws.profile dev
tora config set aws.region ap-northeast-1
tora config get aws.profile
tora config unset aws.region
```

`doctor` は実行中のバイナリの配置、PATH の優先順、更新に必要なツール、
Bash/Zsh の補完設定、AWS CLI v2、STS による実際の認証状態を確認します。
問題があっても残りの診断を続け、すべて正常なら終了コード 0、要対応なら 1 を返します。
自動修復・SSO ログインは行いません。AWS CLI 自身の認証情報の更新は通常どおり行われます。
`-p` / `--profile` または既定のプロファイル（環境変数・`aws.profile`）があれば、認証の結果に
`tora aws status` と同じ SSO トークンの期限と残り時間を加えます。期限切れは認証の項目 1 件として
要対応になり、判定できない場合は `unknown` と表示して失敗にはしません。
補完は `tora completion install` が保存したカスタムパスにも対応します。
親シェルが補完を読み込み済みか、手動の補完設定が有効かは判定できません。

設定ファイルは `$TORA_HOME/config`（既定 `~/.tora/config`）です。
`aws.profile` と `aws.region` だけを保存し、AWS の設定ファイルや認証情報は変更しません。
tora が AWS の設定ファイルを書き換えるのは、明示的に実行した
[`tora aws profile sync`](docs/aws.md#sso-のアカウントからプロファイルを生成するtora-aws-profile-sync) の管理ブロックだけです。
`config list` は `config` と同じ動作、`config get` は未設定なら終了コード 1 です。
書き込みは同じディレクトリの一時ファイルから置き換え、同時書き込みは
`config.lock` ディレクトリで拒否します。強制終了でロックが残った場合は、
他の設定変更が動作していないことを確認して空のディレクトリを削除してください。
プロファイル・リージョンの優先順位は [docs/aws.md](docs/aws.md#プロファイルリージョンの優先順位と履歴) を参照してください。

## シェル補完

```sh
tora completion install
```

親プロセス名から Zsh / Bash を判定し、判定できなければ `$SHELL` を参照します。
どちらでも判定できない場合は選択メニューを表示します。ラッパーや別のシェル経由で
起動する場合は `-s zsh` / `--shell zsh` または `-s bash` / `--shell bash` で対象を明示できます。

1. 既存の tora 補完設定を確認します。
2. 未設定なら保存先を尋ねます。Enter で既定の `$TORA_HOME/completions/zsh` または
   `bash`（`TORA_HOME` 未設定時は `~/.tora/completions/` 配下）を選べます。
   保存先はファイルのパスです。相対パスと `~/` も指定できます。
3. 変更対象のファイルを表示し、確認後に補完の読み込み設定を追加・更新します。
   確認の既定値は「いいえ」で、キャンセル時はファイルを変更しません。

| シェル | 読み込み設定を追加するファイル |
| --- | --- |
| Zsh | `$ZDOTDIR/.zshrc`（環境変数 `ZDOTDIR` 未設定時は `~/.zshrc`） |
| Bash | `~/.bashrc` と、ログイン時に使われる設定ファイル |

Bash のログイン用設定は `.bash_profile` → `.bash_login` → `.profile` の順で
最初に存在するファイルを使い、どれもなければ `.bash_profile` を作成します。
二重に読み込まれても、同じシェルでは一度だけ補完を登録します。
Zsh の `ZDOTDIR` を使う場合は、実行前に環境変数として export してください。

新しいシェルを開くと `tora ` や `tora aws ` の後に Tab で候補を補完できます。
Zsh では説明も表示できます。現在のシェルで有効にするコマンドは完了時に表示します。
補完はシェル起動時に PATH 上の `tora` から生成するため、更新後の新しいシェルにも追従します。
設定ファイルの途中で `return` / `exit` する場合は、追加した管理ブロックをその前に移してください。

Zsh / Bash では、プロファイルを指定する位置で Tab を押すと
`aws configure list-profiles` で得られるプロファイル名を補完します。対象は
`tora aws sso` / `tora aws exec` / `tora aws status` / `tora aws ssm` / `tora aws tunnel` のプロファイル引数、
`tora doctor -p` / `--profile`、`tora config set aws.profile` の値です。`tora aws exec` の
`--` より後（実行するコマンド）では補完しません。AWS CLI が見つからない・失敗した場合は
エラーを表示せず、プロファイル名の候補を出さないだけです。Tab のたびに AWS CLI を呼ぶため、
候補の表示までに少し時間がかかることがあります。
設定済みの場合も `tora completion install` の再実行は不要で、tora の更新後に新しいシェルを開けば有効になります。
ただし読み込み設定（保存先のファイル）自体が変わる更新、たとえば
[`tora-use`](docs/aws.md#今のシェルのプロファイルを切り替えるtora-use) の追加・更新では再実行が必要です。`tora doctor` が知らせます。
fish / powershell / elvish はプロファイル名の補完に対応していません。

再実行時は保存済みのパスを使い、同じ内容なら何も変更しません。
変更があれば `# >>> tora completion >>>` から `# <<< tora completion <<<` までを更新し、
それ以外の内容と既存ファイルの権限、設定ファイルのシンボリックリンクを保持します。
手書きの `source <(tora completion zsh)` などを検出した場合は、重複を避けるため停止します。
その設定を使い続けるか、手動で削除してから実行してください。確認対象は上記の設定ファイルと
保存先です。プラグインや別ファイルから読み込まれた設定を網羅的に検出するものではありません。

```sh
tora completion install --shell zsh --path ~/.config/tora/completion.zsh
# 自動化用。対象シェルを指定し、表示される変更を承認する場合のみ使用（-s / -p / -y も利用可能）
tora completion install --shell bash --yes
# 既存の補完スクリプト出力も利用可能（fish / powershell / elvish にも対応）
tora completion zsh
```

`-p` / `--path` で移動した場合は管理ブロックの参照先を更新し、古いファイルは残します。
非対話実行では `-s` / `--shell` と `-y` / `--yes` が必要です。

## 開発

リポジトリ内での `cargo run` / `cargo run --release` / `cargo test` は
Cargo runner (`scripts/run-dev.sh`) を通し、本番のインストール環境から分離します。
最適化の有無では区別しないため、`--release` でも開発用の保存先になります。

| 対象 | Cargo 経由の開発実行 | インストール済み tora |
| --- | --- | --- |
| 設定・履歴・補完ファイル | `<repo>/.cache/dev/tora/` | `$TORA_HOME`（既定 `~/.tora/`） |
| シェル起動設定 | `<repo>/.cache/dev/home/` | 通常の `HOME` / `ZDOTDIR` |
| AWS 設定・SSO キャッシュ | `<repo>/.cache/dev/home/.aws/` | 通常の AWS 設定先 |

インストーラーが export した `TORA_HOME` も、Cargo 実行時には開発用へ置き換えます。
`HOME`、`ZDOTDIR`、一時ファイル・XDG の保存先も `.cache/dev/` 配下になります。
本番の AWS プロファイル・リージョン・アクセスキー・設定ファイル指定などの `AWS_*` 環境変数は
引き継がず、インスタンスメタデータ経由の認証も無効にします。
開発用の AWS 設定と SSO ログインは別途必要です。例えば：

```sh
./scripts/run-dev.sh "$(command -v aws)" configure sso
cargo run -- aws sso dev
cargo run -- config set aws.profile dev
cargo run -- completion install --shell zsh --yes
```

子プロセスから `tora` を呼ぶ場合も、その Cargo 実行で使った開発バイナリを優先します。
`cargo run -- update` は既存の配置チェックで拒否され、本番バイナリを置き換えません。
`cargo run -- update --check` によるバージョン確認は利用できます。

この分離は **Cargo runner を通る実行**が対象です。`target/debug/tora` などの直接実行は
通常の環境を使うため、開発時は `cargo run` または `./scripts/run-dev.sh target/debug/tora ...` を使ってください。
リポジトリ外から `--manifest-path` だけで起動すると Cargo がこの設定を読まない場合があります。
その場合は `--config /path/to/tora/.cargo/config.toml` も指定してください。
任意の外部コマンドや、明示的に指定した絶対パスへのアクセスを制限するサンドボックスではありません。
配布バイナリと通常の `tora` の保存先・動作は変更しません。

```sh
cargo run -- --help
cargo build
bash scripts/check.sh              # CI・リリースと共通の検証
```

- `src/cli.rs`: コマンドと引数の定義。便利コマンドは `Commands` に追加します。
- `src/main.rs`: コマンドの実行と終了コード。
- `src/paths.rs`: 保存先とインストール済みバイナリの判定を共通化。
- `src/aws.rs`: `tora aws` のディスパッチと共通エントリーポイント。
- `src/aws/`: AWS 機能ごとのモジュール（`auth.rs`, `profile.rs`, `sso.rs`, `exec.rs`, `status.rs`, `prompt.rs`, `ssm.rs`, `tunnel.rs`, `sync.rs`, `settings.rs`, `history.rs`）。
- `tests/aws/`: AWS CLI・シェルを模擬する機能別の Rust 結合テスト。
- `src/config.rs` / `src/doctor.rs`: 既定値の保存と環境診断。
- `tests/helpers.rs`: 設定・接続先確認・ログアウト・診断・更新確認の結合テスト。
- `src/update.rs`: 埋め込みインストーラーによる自己更新。
- `src/completion.rs`: 補完スクリプトの生成・インストールと、プロファイル名の動的補完。
- `tests/completion.rs`: 補完のインストールと実際の Bash での補完の結合テスト。
- `docs/aws.md`: `tora aws` の詳細ガイド。
- `scripts/install.sh`: 初回インストールと更新で共用する処理。
- `scripts/tests/`: ネットワークを使わないインストール・失敗時の回帰テスト。

`Cargo.lock` をコミットして依存を固定します。Python テストの一時ファイルは
リポジトリ内の `.cache` に作成します。

## リリース

GitHub の **Actions → Release PR → Run workflow** でブランチに `main`、
`bump` に `major` / `minor` / `patch` を選ぶと、次の流れでリリースします。

1. 最新 main の `Cargo.toml`・`Cargo.lock` を更新し、共通テスト・lint を実行
2. `release/vX.Y.Z` の PR を作り、squash auto-merge を有効化
3. PR の必須 CI が成功すると自動マージ
4. main のバージョン増加を Auto Release が検知し、同じコミットへタグを作成
5. 3環境のビルド・検証が成功すると GitHub Release を公開

```sh
gh workflow run release-pr.yml --ref main -f bump=patch
```

usagi と同じく、Actions secret **`RELEASE_PR_TOKEN`** が必要です。
このリポジトリの **Contents: Read and write** と **Pull requests: Read and write** を持つ
専用の fine-grained PAT を登録してください。トークンの利用者にもリポジトリへの書き込み権限が必要です。
未登録なら PR やブランチを作る前に停止します。リポジトリの auto-merge を有効にし、
main の必須チェックとして `test` を設定してください（tora では設定済み）。

専用トークンで PR 作成とマージ後の push イベントを発生させ、CI の手動承認を不要にします。
標準の `GITHUB_TOKEN` で作ったタグに別ワークフローの起動を依存させず、
Auto Release から reusable な Release ワークフローを直接呼び出します。
[GitHub のトークンとワークフロー起動の仕様](https://docs.github.com/en/actions/concepts/security/github_token)。

PR 作成ワークフローの Summary に PR リンクを表示します。既存の同名ブランチは上書きしません。
手動でマージしたバージョン更新 PR も自動リリースの対象です。バージョンが同じ場合は公開せず、
引き下げ・Cargo.lock との不一致はエラーになります。

ローカルからは `python3 scripts/release.py patch --check --auto-merge` で同じ PR を作成できます。
`--auto-merge` を省略すると PR 作成までで停止しますが、マージ後のリリースは自動です。
以下はローカルでの基本的な操作です。

最新の main と同じコミットの、未コミット変更がないチェックアウトで実行します。
Python 3、Rust/Cargo、Git、認証済みの GitHub CLI (`gh auth login`) と
リポジトリへの push・PR 作成権限が必要です。

```sh
python3 scripts/release.py
```

`major` / `minor` / `patch` を次のバージョン表示から選ぶと、
`Cargo.toml`・`Cargo.lock` を更新し、`release/vX.Y.Z` ブランチにコミット・push して
main 向けの PR を作成します。種類を直接指定するワンライナーも使えます。

```sh
python3 scripts/release.py patch
```

既存のリリースブランチやタグがある場合は上書きせず停止します。
途中で失敗した場合は変更とブランチを保持します。`git status` を確認して復旧してください。
push 済みで PR 作成だけ失敗した場合は、そのブランチで `gh pr create --base main` を実行できます。

PR のマージ後は Auto Release がタグを作成するため、通常は手動のタグ push は不要です。
手動で作成した `vMAJOR.MINOR.PATCH` タグの push からも同じ Release ワークフローを実行できます。

`.github/workflows/release.yml` がタグと Cargo のバージョンの一致、テスト、lint を確認し、
以下のアセットを生成します（各アーカイブに `.sha256` と `.version` が付属）。

- `tora-macos-arm64.tar.gz`
- `tora-macos-amd64.tar.gz`
- `tora-linux-amd64.tar.gz`

全ビルド完了後、すべてのアセットを draft release にアップロードしてから公開します。
GitHub の標準リリースノートを自動生成します。`vMAJOR.MINOR.PATCH` の安定版のみ対応します。
公開済みタグ・アセットは変更せず、修正は新しいバージョンとして出してください。
失敗した場合は該当 Actions run の失敗ジョブを再実行してください。
同じコミットの既存タグは再利用し、別コミットのタグは上書きせず停止します。
残っている draft はアセットを再アップロードして公開を再開できます。
公開済みの Release はアセットを変更せず成功として終了します。

GitHub Actions と `contents: write` 権限が必要です。公開ワンライナーの利用には
リポジトリと Release が公開されている必要があります。
