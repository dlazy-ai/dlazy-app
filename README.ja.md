<div align="center">

<img src="public/dlazy.svg" alt="dlazy" width="72">

# dlazy デスクトップ版

[![デスクトップビルド](https://img.shields.io/github/actions/workflow/status/dlazy-ai/dlazy-app/release.yml?label=installers&style=flat-square)](https://github.com/dlazy-ai/dlazy-app/actions/workflows/release.yml)
[![最新版](https://img.shields.io/github/v/release/dlazy-ai/dlazy-app?label=release&style=flat-square)](https://github.com/dlazy-ai/dlazy-app/releases/latest)

### 手元の AI ツールを dlazy に接続

[English](README.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md) · **日本語**

[**デスクトップ版をダウンロード**](https://dlazy.com/ja/desktop) · [使い方](https://dlazy.com/ja/docs/desktop) · [公式サイト](https://dlazy.com)

</div>

---

## 目次

- [仕組み](#仕組み)
- [機能](#機能)
- [ダウンロードとインストール](#ダウンロードとインストール)
- [初めての接続](#初めての接続)
- [キーの変更と設定の復元](#キーの変更と設定の復元)
- [開発者向け情報](#開発者向け情報)

## 仕組み

チームと API キーを選ぶと、dlazy が Claude Code、Codex CLI、Gemini CLI などのローカル設定にゲートウェイの URL とキーを書き込みます。いつものツールをそのまま使え、利用料金は選んだチームの残高から従量制で引き落とされます。「元に戻す」をクリックすると以前の設定に戻せます。

## 機能

| 機能 | できること |
| --- | --- |
| AI ツール | インストール済みのツールを確認し、ツールごとに接続やキーの変更ができます。Claude Code、Codex CLI、Gemini CLI では既存のモデル設定を維持するか、モデルを指定できます。 |
| 指示・MCP・スキル | よく使う指示、MCP サーバー、スキルをまとめて保存し、使うツールを選べます。 |
| ローカルセッション | Claude Code、Codex、Gemini CLI の会話を検索し、Markdown に書き出したり、ターミナルで再開したりできます。会話の内容は端末内でのみ読み取ります。 |
| ローカル使用量 | セッション履歴のトークン数をツール、モデル、プロジェクト別に集計し、入力・出力・キャッシュの内訳を確認できます。 |

**トレイには dlazy アカウントの使用量が表示されます。** macOS と Windows では、アイコンにカーソルを合わせると、チーム残高、直近 24 時間のリクエスト数・料金・トークン数、接続中のツールを確認できます。ウィンドウを閉じてもアプリはトレイに残ります。アイコンをクリックすると再表示でき、パネル右上から終了できます。Linux ではトレイメニューから開いたり終了したりできます。

## ダウンロードとインストール

[ダウンロードページ](https://dlazy.com/ja/desktop)では OS を自動判定します。下の表から最新の安定版を直接ダウンロードすることもできます。

| OS | 形式 | インストールと更新 |
| --- | --- | --- |
| macOS（Apple シリコン・Intel 共通） | [DMG](https://dlazy.com/api/desktop/download/mac) | 自動更新を利用するには、ディスクイメージを開き、dlazy を「アプリケーション」にドラッグしてから起動します。 |
| Windows 10 / 11（64 ビット） | [EXE](https://dlazy.com/api/desktop/download/windows) · [MSI](https://dlazy.com/api/desktop/download/windows-msi) | サイレント更新に対応する EXE を推奨します。一括展開向けの MSI では更新時に権限の確認があります。 |
| Linux（x86_64 デスクトップ） | [AppImage](https://dlazy.com/api/desktop/download/linux-appimage) · [DEB](https://dlazy.com/api/desktop/download/linux-deb) | AppImage に実行権限を付けると起動でき、自動更新も利用できます。Debian / Ubuntu 用の DEB は更新のたびにダウンロードしてください。 |

自動更新は初期設定で有効です。起動の 10 秒後と、その後 30 分ごとに更新を確認します。バックグラウンドでダウンロードし、サイズと SHA-256 を検証した後、ウィンドウがトレイに格納されるとインストールして再起動します。「設定」ではインストールの再試行や自動更新の無効化ができます。表示言語はシステムに合わせるか、Web 版と同じ 10 言語から選べます。

## 初めての接続

1. 「ブラウザーでログイン」をクリックし、ブラウザーで認証してアプリに戻ります。
2. インストール済みのツールを選び、「接続」をクリックします。
3. チームと自分で作成した有効な API キーを選びます。キーがなければ「WEB で作る」から作成し、アプリに戻って一覧を更新します。
4. モデルを設定し、「接続」をクリックしてツールを再起動します。ツールによってはモデルメニューで dlazy を選びます。Antigravity CLI は設定を読み込むため、デスクトップ版の「スタート」から起動してください。

## キーの変更と設定の復元

- 「変更」でキーを切り替えます。失敗した場合は以前の接続設定が維持されます。
- 「元に戻す」でアプリが書き込んだキーを削除できます。接続後に設定ファイルが変更されている場合は、先に確認画面が表示されます。
- ChatGPT Desktop と Codex CLI は `~/.codex` を共有します。一方の接続や復元は両方に反映されます。
- **ログアウト後も設定済みのキーは使われます。** 利用を止めるには各ツールで「元に戻す」をクリックします。ログアウト後も操作できます。

---

## 開発者向け情報

### ローカルでの実行とテスト

Node.js 22.13 以上、pnpm 11.8.0、Rust、各 OS 用の Tauri ビルド依存関係を用意し、デスクトップ版リポジトリのルートで次のコマンドを実行します。

```sh
pnpm install --frozen-lockfile
pnpm dev
```

| コマンド | 用途 |
| --- | --- |
| `pnpm typecheck` | フロントエンドの TypeScript 型チェック |
| `cargo test --locked --manifest-path src-tauri/Cargo.toml` | 設定の書き込みや復元を含む Rust テスト |
| `pnpm build` | 現在の OS 用のインストーラーをビルド |

既定の接続先は dlazy.com です。ローカルでの連携テストでは Web 版とバックエンドを起動し、`DLAZY_DESKTOP_ORIGIN=http://localhost:5180 pnpm dev` を実行します。本番環境には Web 認証ページとバックエンド API が必要です。データベースのマイグレーションはバックエンド起動時に実行されます。

<details>
<summary>言語設定とトレイ・更新用 API</summary>

- 言語と更新の設定はアプリデータディレクトリの `settings.json` に保存されます。コンポーネントでは `t("中文", "English")` を使います。Rust 側でユーザー向けメッセージを追加したら、`src/i18n.ts` に英訳を追加し、`src/messages/` の辞書も更新します。
- トレイは `GET /api/desktop/summary` からアカウントの使用量を取得します。
- `GET /api/desktop/release` は最新安定版の各インストーラーの URL、サイズ、SHA-256 を返します。バックエンドは `DESKTOP_RELEASE_REPO` と任意の `DESKTOP_RELEASE_GITHUB_TOKEN` を使ってリリース用リポジトリにアクセスします。
- `GET /api/desktop/download/{platform}` は最新版を指し、`GET /api/desktop/download/{tag}/{name}` は指定したバージョンのファイルを中継します。

</details>

### インストーラーの公開

1. `main` で `package.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml`、`src-tauri/Cargo.lock` のアプリバージョンを揃えてコミットします。
2. Asale の Actions を起動して dlazy のリリースにファイルをアップロードできるアカウントで、リリース用マシンの GitHub CLI にログインします。`pnpm release` でバージョンを確認し、`main` と `vX.Y.Z` タグをプッシュします。
3. スクリプトは両方のビルドを待ち、成果物を dlazy のリリース下書きに集めます。このリポジトリの `Desktop installers` が Linux 版を、`asale-ai/asale` の `Sign dlazy installers` が指定タグとコミットから Windows 版と macOS 版をビルドします。Windows では Azure Artifact Signing を使い、macOS では Developer ID 署名、Apple の公証、Gatekeeper の検証を行います。
4. 実機で確認してから正式版を公開します。下書きとプレリリースは更新の対象外です。

タグのプッシュ後に中断した場合は `bash scripts/finish-release.sh vX.Y.Z` で再開します。成功した Asale の署名ジョブを再利用する場合は `bash scripts/finish-release.sh vX.Y.Z ASALE_RUN_ID` を実行します。どちらも下書きのみ更新します。

初回署名の前に `asale-ai/asale` の GitHub Actions に以下を設定します。Windows 版 dlazy と Asale Client で共有します。

| GitHub 設定 | 名前 |
| --- | --- |
| Secrets | `AZURE_CLIENT_ID`、`AZURE_CLIENT_SECRET`、`AZURE_TENANT_ID` |
| Variables | `AZURE_ARTIFACT_SIGNING_ENDPOINT`、`AZURE_ARTIFACT_SIGNING_ACCOUNT`、`AZURE_ARTIFACT_SIGNING_CERTIFICATE_PROFILE` |

Azure のサービスプリンシパルに、対象の公開信頼証明書プロファイルで Artifact Signing Certificate Profile Signer ロールを付与します。署名設定の不足、署名の不備、タイムスタンプの欠落があると CI は停止します。Windows では依存関係のインストール後、`pwsh scripts/package-windows.ps1 -NoSign` でパッケージ作成を試せます。
