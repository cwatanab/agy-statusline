# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.3.6] - 2026-12-30

### Added & Upstream Sync
- **アップストリーム v0.3.6 同期（キャッシュ堅牢化 & クロスプラットフォーム対応）**:
  - `STATUSLINE_CACHE_DIR` の末尾セパレータ正規化（`/`・`\` 両対応）および Windows デフォルトキャッシュ先（`%TEMP%\agy-statusline-cache`）への整合。
  - `write_cache_atomic` に親ディレクトリ自動作成とシンボリックリンク / ReparsePoint 親ディレクトリ拒否ガードを追加し、キャッシュ安全性を強化。
  - 非 Linux 環境（Windows / macOS）でも `PATH` 直接走査で `tailscale` 実行ファイルを検出し、60 秒キャッシュ付きで Tailscale IPv4 を取得可能に対応。
  - CLI フラグ互換性を拡充（`-version`, `version`, `-legend`, `-c`, `-classic`, `classic` 等）。
- **パフォーマンス最適化**:
  - レンダラー（`src/render.rs`）のセグメント・バッジ描画をフラットアリーナバッファ方式（`seg_arena` / `badge_arena` + 再利用 `scratch`）および `write_shorten_path` 直接書込へ刷新し、1 フレームあたりのヒープ確保回数を大幅削減。
  - キャッシュ読込（`read_small_file_no_symlink`）および `/sys/class/power_supply` 読込（`read_small_trimmed`）をスタックバッファ化。
- **バージョン表記・凡例の更新**:
  - CLI バージョンフラグ（`-v`, `--version`）および凡例（`--legend`）を `v0.3.6` に更新。

## [0.3.5] - 2026-12-10

### Added & Upstream Sync
- **アップストリーム v0.3.5 同期（ANSI/制御文字サニタイズ & キャッシュ堅牢化）**:
  - JSON パーサーに `\uXXXX`（サロゲートペア対応）アンエスケープおよび ANSI CSI シーケンス・制御文字サニタイズ（`sanitize_str`）を統合。制御文字非含有時はゼロアロケーション高速パス（`Cow::Borrowed`）を維持しつつ、Git ブランチフォールバックにも同サニタイズを適用。
  - クォータリセット残り時間のライブカウントダウンキャッシュ（`tick_countdown`）を導入。`STATUSLINE_CACHE_DIR` 環境変数、UID 別の `gemini` / `3p` プール分離（`agy_quota_{pool}_{5h|wk}_reset_{uid}`）、一時ファイル経由のアトミック書込、破損キャッシュ・負経過時間の自己修復、および非シンボリックリンク通常ファイル検証（FIFO ハング防止）を実装。
  - ホスト情報取得で `/proc/sys/kernel/hostname` の直接読み込みと、Tailscale インターフェース存在時の 60 秒キャッシュ付き IPv4 取得（`agy_ts_ip_{uid}`）に対応。
- **パフォーマンス最適化**:
  - `/proc/meminfo`・`/proc/loadavg` のスタックバッファ読込＆早期打ち切り、および `is_3p_model` のゼロアロケーション化を実装。
- **バージョン表記・凡例の更新**:
  - CLI バージョンフラグ（`-v`, `--version`）および凡例（`--legend`）を `v0.3.5` に更新。

## [0.3.4] - 2026-11-19

### Added & Upstream Sync
- **アップストリーム v0.3.4 同期 (`Session Cost Telemetry Badge`)**:
  - `cost.total_usd`（フォールバック: `cost.total_cost_usd`）、`cost.subagent_usd`、`cost.estimated` をゼロコピーでパースし、セッションコストバッジを表示。
  - `write_usd` / `format_usd` による単一ステップ丸め（二重丸め防止、`<$0.0001`、`$0.00995` 未満は小数第4位、それ以上は小数第2位、指数表記対応）を実装。
  - 閾値カラーリング（`$1.00` 以上: 黄、`$5.00` 以上: 赤）および `--no-cost` 抑制フラグを接続。
- **バージョン表記・凡例の更新**:
  - CLI バージョンフラグ（`-v`, `--version`）および凡例（`--legend`）を `v0.3.4` に更新し、凡例内容をアップストリームに整合。

## [0.3.3] - 2026-10-09

### Fixed & Upstream Sync
- **アップストリーム v0.3.3 同期**:
  - Windows インストーラーの UTF-8 BOM 除去および完了メッセージの Pure ASCII 化（各種 Windows コードページでの構文解析エラー防止）。
  - カスタムインストールパス指定時の引用符トリム（`Trim("\"'")`）およびコマンド照合時のスラッシュ正規化フォールバック（`\` と `/` の混在対応）。
- **バージョン表記の更新**:
  - CLI バージョンフラグ（`-v`, `--version`）および凡例（`--legend`）の表示を `v0.3.3` に更新。

## [0.3.2] - 2026-10-04

### Fixed & Harmonized
- **コンテキストウィンドウ・トークンメトリクスの整合化 (PR #85)**:
  - コンテキスト使用トークン数（`CTX_USED`）の計算式をアクティブな使用率（`used_percentage`）およびコンテキスト上限（`context_window_size`）と完全同期：`round(used_percentage * context_window_size / 100)`。
  - セッション全体の累積出力トークン数により、`22.9%` の使用率表示の横に `512.9K/1.0M`（約48.9%相当）と表示されてしまっていた計算上の不整合を解消。
  - アクティブなコンテキストウィンドウのパーセンテージ、プログレスバー、トークン分数が100%数学的に一致し、セッション全体の累積トークン数は専用の `total: IN/OUT` バッジに分離して正確に表示。
- **動的ボックス枠組み & ANSI エスケープ長の適正化 (PR #84)**:
  - ANSI エスケープシーケンス削除処理（`visible_len`）を強化し、すべての CSI 制御シーケンスを確実に除去して端末幅超過による予期せぬ折り返しや枠崩れを防止。
  - テレメトリの個別非表示フラグ（`--no-state`, `--no-vim`, `--no-branch`, `--no-model`, `--no-dir`, `--no-conv`, `--no-account`, `--no-host`, `--no-version`, `--no-context`, `--no-tokens`, `--no-cost`, `--no-sys`, `--no-artifacts`, `--no-subagents`, `--no-tasks`, `--no-sandbox`, `--no-quota`, `--no-power`）をサポート。
  - 全ヘッダー抑制時のヘッダー折りたたみ（Header Collapse: 1行目を非表示にし、バッジ行を `╭─` で開始）および全要素抑制時のクリーンな空出力（0バイト）を実装。

## [0.2.6] - 2026-09-25

### Added & Improved
- **Stdin 起動時のフォールバック耐性 (PR #74)**: PowerShell や Bash で起動時に標準入力 (stdin) が空または遅延した場合に即座に exit せず、最小限のアイドルステータスライン（`{}` 相当、`READY` 表示）を描画するフォールバック処理を導入。

## [0.2.5] - 2026-09-11

### Added & Improved
- **Vim エディタモード表示 (Issue #62)**: LINE1 にアクティブな Vim モード（`NORMAL`, `INSERT`, `VISUAL`, `VISUAL LINE`, その他）の動的バッジを追加。Classic ANSI（`[NORMAL]`等）および Nerd Font モード双方に対応し、`--legend` にも記載。
- **モデル別クォータ判定の整合性**: モデル名（Claude, GPT, OpenAI）に応じた3PクォータとGeminiクォータの自動選択ロジックを同期。
- **サブエージェント表示の適正化**: サブエージェント数が 0 の場合はバッジを非表示にし、1件以上起動している時のみ即時表示。

### Fixed & Hardened
- **電源・AC電源検出エンジンの堅牢化 (Issue #70)**:
  - AC電源接続時やバッテリー非搭載デスクトップ環境でバッテリーアイコン（`🔋 BAT`）に固定されてしまう不具合を解消。
  - ワイヤレスマウスやキーボード等の周辺機器デバイス（`scope: Device`、`hidpp_*` 等）がホストのAC電源判定を上書きしないよう除外フィルタを実装。
  - 主電源（`type: Mains`）、USB-PD充電器（`online: 1`）、およびバッテリー充電状態（`Charging`, `Full`, `Not charging`）を総合評価してAC電源を判定。
  - テスト用環境変数 `STATUSLINE_POWER_SUPPLY_DIR` をサポートし、自動テストカバレッジを拡充。
- **Classic モードでの AC バッジ重複解消**: `make_badge` でアイコン名とラベルが一致する場合に `AC AC` と重複表示されないよう正規化。
- **テストスイート拡充**: 16件の公式 JSON フィクスチャの追加、Vim モード・電源検出・サブエージェント非表示・Classic バッジ正規化の単体テストおよび往復テストを追加。

## [0.2.3] - 2026-09-04

### Added & Improved
- **コンテキストウィンドウ & トークン消費量表示**: `ctx` バッジ内に現在のトークン消費量およびコンテキストウィンドウ上限値（`(${CTX_USED}/${CTX_LIMIT})`）の表示を追加（Classic ANSI および Nerd Font モード双方に対応）。
- **高精度なコンテキストメトリクス抽出**: アクティブなコンテキストトークン数（`total_tokens` / `total_input_tokens`）を正確に追跡し、`context_window_size` が未指定の場合のパーセンテージからの逆算フォールバック処理を追加。
- **ヒューマンフォーマット丸め処理の改善**: `human_format` における `K` および `M` 単位の丸め精度を向上（四捨五入の適正化）。
- **整数パース & セグメント描画の最適化**: ゼロアロケーションなバイト直接整数パースとセグメント装飾のバッファ直書きにより、パース＆描画速度をさらに約12%向上。

### Fixed & Hardened
- **ワイド画面での不要な改行分割を防止 (Issue #59)**: Classic モードでのパッキング判定を枠線パディングなしの端末幅（`cols - 1`）へ修正し、ワイドバー（20/15セグメント）の切り替え閾値を 235 カラムへ調整。

## [0.2.2] - 2026-08-07

### Added
- パース・レンダリング性能を測定する統合マイクロベンチマークテスト (`tests/perf_benchmark.rs`) を追加。

### Changed
- **60倍の高速化**: ゼロコピー JSON パーサー (`ParsedInput<'a>`) とヒープアロケーションフリーなパース処理を導入。
- **シングルバッファレンダリング**: レンダリング時の中間配列割り当て (`Vec<String>`) および重厚な `format!` マクロを撤廃し、直書きストリーミングエンジンへ刷新。
- **ゼロプロセス Git ブランチ取得**: 外部 `git.exe` プロセス起動による遅延を解消し、`.git/HEAD` を直接参照する超高速探査アルゴリズムを導入 (実行速度 〜6.2ms)。
- **バイナリサイズ削減**: プロファイル設定およびリンク最適化によりバイナリサイズを約 30% 削減 (`287KB` → `203KB`)。

### Fixed
- JSON 文字列（パスやダブルクォート等）の `\` エスケープシーケンス（`\\`, `\"`, `\n` 等）がパース時にアンエスケープされずそのまま出力される不具合を修正。`Cow<'a, str>` によるスマートアンエスケープによりエスケープ非検出時は Zero-Allocation 高速性を維持。

## [0.2.1] - 2026-07-29

### Fixed
- Windows環境において、Gitコマンド実行時に Clink が自動インジェクトされ失敗する問題（`Unable to inject Clink.` エラー）を防ぐため、`CLINK_NOINJECT=1` を付与して無効化・抑止する処理を追加。

## [0.2.0] - 2026-07-08

### Added
- WindowsホストからLinux (musl) へのクロスビルド用設定（.cargo/config.toml）を追加。
- バーチャート（コンテキストおよびAPIクォータ）にUnicode縦分割ブロック要素（▏▎▍▌▋▊▉█）を導入し、1/8ステップ（1.25%刻み）の繊細で滑らかなプログレス描画に対応。

### Changed
- ワイド表示時も含めて右パディングを廃止し、すべての情報を左詰めで一列に表示するシンプルなレイアウトに統一。
- ゲージ表示（コンテキストおよびAPIクォータ）の長さを20文字から10文字に半減。
- クォータバー（Limit）とコンテキストサイズ（使用率）の色分け規則を、割合（使用量）に応じた警告色（赤・黄・緑）に変更。
- VCSブランチ名（vcs_str）の表示位置をモデル名の右隣に固定。

### Removed
- 電源ステータス表示（バッテリーおよびAC接続情報）を完全に削除。
- ホスト名（hostname）およびTailscale IPアドレス（tailscale_ip）の表示と取得処理を完全に削除。
- バージョン情報、アカウント名、プラン名、カレントディレクトリ、会話IDの表示を完全に削除。
- 画面幅によるナロー/ワイドの分岐およびモデル名切り詰め処理を完全に廃止し、常にすべての詳細情報を左詰めで一列に表示するレイアウトに統一。
- 各表示要素（モデル名、VCS等）の装飾カラーコードを削除し、デフォルトテキスト色に統一。

[0.3.5]: https://github.com/cwatanab/agy-statusline/compare/v0.3.4...v0.3.5
[0.3.4]: https://github.com/cwatanab/agy-statusline/compare/v0.3.3...v0.3.4
[0.3.3]: https://github.com/cwatanab/agy-statusline/compare/v0.3.2...v0.3.3
[0.3.2]: https://github.com/cwatanab/agy-statusline/compare/v0.2.6...v0.3.2
[0.2.3]: https://github.com/cwatanab/agy-statusline/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/cwatanab/agy-statusline/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/cwatanab/agy-statusline/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/cwatanab/agy-statusline/compare/v0.1.0...v0.2.0
