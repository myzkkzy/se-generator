# 開発技術の選定

2026年12月27日時点の情報で比較した。

## 結論

**Tauri 2とRustを採用する。** 音を作る部分をRustの独立した部品にし、アプリの画面とMCPサーバーの両方から呼び出す。画面はHTML、CSS、TypeScriptで作る。

決め手は次の3点。

1. 音を作る部分、画面とのやり取り、MCPサーバーを、すべて同じRustの部品でつなげられる
2. 配布サイズが小さく、Windows 11では追加のインストールがいらない
3. 主なライブラリの利用条件がゆるやかで、ソースコードを公開する場合も、しない場合も選べる

処理速度は決め手にならなかった。JavaScriptでも目標の0.1秒に十分収まる。

## 候補の比較

| 観点 | Tauri 2 + Rust | Electron + TypeScript | WPF + C# | JUCE + C++ |
| --- | --- | --- | --- | --- |
| 音の処理速度 | 十分（実測） | 十分（実測） | 十分と見込む（未測定） | 十分と見込む（未測定） |
| 配布サイズ | 小さい | 大きい | .NETを同梱すると大きい | 小さいと見込む（未測定） |
| 画面の作りやすさ | 画面案のHTMLを生かせる | 画面案のHTMLを生かせる | 作り直しになる | 作り直しになる |
| 音の部品の充実度 | 必要なものはそろう | 再生は容易。加工は自作が増える | 充実している | 最も充実している |
| MCPの公式SDK | あり（Tier 1） | あり（Tier 1） | あり（Tier 1） | なし |
| 利用条件 | MIT、Apache-2.0など | MIT | MITが中心 | AGPLv3か、JUCEの利用契約 |
| 学びやすさ | Rustの習得が必要 | 最も易しい | 易しい | 難しい |

## 比較の根拠

### 音の処理速度

画面案と同じ計算をJavaScriptとRustに移し、プリセット24種と最も長い音を各60回作って、所要時間の中央値を比べた。

| 音 | 長さ | JavaScript | Rust |
| --- | --- | --- | --- |
| 24種と最長の音の中央値 | ― | 1.1ミリ秒 | 0.4ミリ秒 |
| 爆発 | 1.43秒 | 5.2ミリ秒 | 2.2ミリ秒 |
| 最も長い音 | 3.66秒 | 10.3ミリ秒 | 5.3ミリ秒 |

測定はLinuxのクラウド環境（Node.js 22、Rust 1.100、32 kHz、モノラル）で行った。Windowsで値を変えてから音が鳴るまでの時間は含まないため、#8の試作で確かめる。

### 配布サイズ

- 同種のデータベース管理アプリを比べた例では、Windows用インストーラーがTauriで約12 MB、Electronで約201 MBだった。別々のアプリなので、差は目安とする（[HackerNoon](https://hackernoon.com/six-months-with-tauri-the-benefits-and-the-bill)）
- Tauriは画面の表示にWindowsのWebView2を使う。Windows 11には最初から入っている（[Tauri公式](https://v2.tauri.app/distribute/windows-installer/)）
- WPFは、使わない部分を削って小さくする機能に対応していない（[Microsoft公式](https://learn.microsoft.com/en-us/dotnet/core/deploying/trimming/incompatibilities)）

### 利用条件

- JUCEは、売上が年2万ドルまでなら無料の契約がある。それを超えると有料になり、契約を結ばない場合はAGPLv3に従う（[JUCE公式](https://juce.com/get-juce/)）
- Tauriの主な部品は次の表のとおり。いずれも、アプリ全体のソースコードの公開を求めない

| 部品 | 用途 | 確認した版 | 利用条件 |
| --- | --- | --- | --- |
| tauri | アプリの土台 | 2.13.1 | Apache-2.0またはMIT |
| cpal | 音の再生と録音 | 0.18.2 | Apache-2.0 |
| hound | WAVの読み書き | 3.5.1 | Apache-2.0 |
| rmcp | MCPサーバー（第3版） | 3.17.0 | Apache-2.0 |
| vorbis_rs | OGG書き出し（第2版） | 0.5.6 | BSD-3-Clause |
| symphonia | 素材の読み込み（第2版） | 0.6.1 | MPL-2.0（この部品を改変して配布する場合は、その部分の公開が必要） |

Tauriは3.0のアルファ版が出ているが、安定版の2系を使う。

### MCPの公式SDK

Rust、TypeScript、C#のSDKは、いずれも公式の区分で最上位のTier 1にある。C++の公式SDKはない（[MCP公式](https://modelcontextprotocol.io/docs/sdk)）。

## 構成

```mermaid
flowchart TD
    ui["画面<br>TypeScript"] --> app["アプリ本体<br>Tauri 2"]
    app --> engine["音を作る部分<br>Rustの独立した部品"]
    mcp["MCPサーバー（第3版）<br>rmcp"] --> engine
    app --> play["再生<br>cpal"]
    engine --> wav["WAV書き出し<br>hound"]
```

| フォルダ | 内容 |
| --- | --- |
| `crates/engine` | 音を作る部分。画面やWindowsの機能に依存させない |
| `apps/desktop` | アプリ本体と画面 |
| `apps/mcp` | MCPサーバー（第3版で追加） |

- 試聴と書き出しには、同じ計算で作った音を使う。聴いた音と書き出した音が食い違わない
- 画面には、音そのものではなく波形の表示に必要なデータだけを渡す
- 音を作る部分は、画面を起動せずに自動テストできる

## 注意点と対策

- **Rustは習得に時間がかかる**：Rustで書くのは音とファイルの処理に絞り、画面はTypeScriptで作る
- **Windows以外で作ったインストーラーは検証が少ない**：公式の推奨に従い、WindowsかGitHub ActionsのWindows環境で作る
- **画面の表示がWebView2の更新に影響される**：公開前に、その時点の最新のWindows 11で確認する

## 見直す条件

次のどれかに当てはまったら、選び直す。

- #8の試作で、値を変えてから0.1秒以内に試聴が始まらず、改善の見込みもない
- Rustを保守できる人を確保できない。この場合はWPF + C#を第一候補とする
- VSTなど、音楽制作ソフトのプラグインとしても提供することになった。この場合はJUCEを再検討する

## まだ決めていないこと

- 画面で使うフレームワーク（#10で決める）
- MCPサーバーを独立したプログラムにするか、アプリに組み込むか（F3-05の「画面との連動」に関わるため、第3版で決める）
