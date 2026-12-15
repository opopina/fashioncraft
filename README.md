<p align="center">
  <img src="assets/branding/fashioncraft-icon-128.png" alt="" width="112" height="112">
</p>

<h1 align="center">FashionCraft</h1>

<p align="center">
  <strong>オープンソースの3D衣服デザインツール.</strong><br>
  2Dで型紙を描き、縫い合わせ、アバターに着せて、3D空間で衣服のドレープ（布の垂れ方）を確認できます。
</p>

<p align="center">
  <a href="https://github.com/opopina/fashioncraft/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/opopina/fashioncraft?include_prereleases&amp;label=release&amp;color=dd2cce"></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-3a3b40"></a>
  <a href="https://github.com/opopina/fashioncraft/actions/workflows/cpu.yml"><img alt="Tests" src="https://github.com/opopina/fashioncraft/actions/workflows/cpu.yml/badge.svg?branch=main"></a>
  <img alt="Windows, macOS and Linux" src="https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-3a3b40">
  <img alt="Written in Rust" src="https://img.shields.io/badge/Rust-wgpu%20%2B%20egui-3a3b40?logo=rust">
  <a href="https://appimage.github.io/FashionCraft/"><img alt="In the AppImage catalog" src="https://img.shields.io/badge/AppImage-catalog-3a3b40?logo=appimage"></a>
</p>

<p align="center">
  <a href="https://github.com/opopina/fashioncraft/releases/download/v0.2.8/fashioncraft-0.2.8-windows-x64.msi"><img alt="Download for Windows" height="36" src="https://img.shields.io/badge/Windows-Download-dd2cce?style=for-the-badge&amp;labelColor=2c2d31&amp;logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCIgZmlsbD0ibm9uZSIgc3Ryb2tlPSJ3aGl0ZSIgc3Ryb2tlLXdpZHRoPSIyLjQiIHN0cm9rZS1saW5lY2FwPSJyb3VuZCIgc3Ryb2tlLWxpbmVqb2luPSJyb3VuZCI+PHBhdGggZD0iTTEyIDN2MTIiLz48cGF0aCBkPSJNNyAxMGw1IDUgNS01Ii8+PHBhdGggZD0iTTQgMTd2M2gxNnYtMyIvPjwvc3ZnPg=="></a>
  &nbsp;
  <a href="https://github.com/opopina/fashioncraft/releases/download/v0.2.8/fashioncraft-0.2.8-macos-universal.dmg"><img alt="Download for macOS" height="36" src="https://img.shields.io/badge/macOS-Download-dd2cce?style=for-the-badge&amp;labelColor=2c2d31&amp;logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCIgZmlsbD0ibm9uZSIgc3Ryb2tlPSJ3aGl0ZSIgc3Ryb2tlLXdpZHRoPSIyLjQiIHN0cm9rZS1saW5lY2FwPSJyb3VuZCIgc3Ryb2tlLWxpbmVqb2luPSJyb3VuZCI+PHBhdGggZD0iTTEyIDN2MTIiLz48cGF0aCBkPSJNNyAxMGw1IDUgNS01Ii8+PHBhdGggZD0iTTQgMTd2M2gxNnYtMyIvPjwvc3ZnPg=="></a>
  &nbsp;
  <a href="https://github.com/opopina/fashioncraft/releases/download/v0.2.8/fashioncraft-0.2.8-linux-x86_64.AppImage"><img alt="Download for Linux" height="36" src="https://img.shields.io/badge/Linux-Download-dd2cce?style=for-the-badge&amp;labelColor=2c2d31&amp;logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCIgZmlsbD0ibm9uZSIgc3Ryb2tlPSJ3aGl0ZSIgc3Ryb2tlLXdpZHRoPSIyLjQiIHN0cm9rZS1saW5lY2FwPSJyb3VuZCIgc3Ryb2tlLWxpbmVqb2luPSJyb3VuZCI+PHBhdGggZD0iTTEyIDN2MTIiLz48cGF0aCBkPSJNNyAxMGw1IDUgNS01Ii8+PHBhdGggZD0iTTQgMTd2M2gxNnYtMyIvPjwvc3ZnPg=="></a>
</p>

<p align="center">
  <sub>Version 0.2.8 · Windows 10 and 11 (64-bit) · macOS 11 or newer, Apple silicon and Intel · Linux x86-64<br>
  <a href="#download">Other files and first-launch notes</a> · <a href="https://github.com/opopina/fashioncraft/releases">All releases</a></sub>
</p>

<p align="center">
  <img src="docs/screenshots/fashioncraft-workspace.png" alt="FashionCraft 0.2.6 on macOS: a 178 cm avatar in the Relaxed pose wearing a four-layer outfit in the 3D view, the outfit's 28 pattern pieces with numbered seam chips on the 2D board, and the dockable Object browser and Property editor at the right">
</p>

> [!NOTE]
> **FashionCraftは現在、初期アルファ版です.** I型紙の作成から衣服のドレープ表現まで、一連の作業に対応しています。ただし、まだ不安定な部分があります。衣服の密度が高い場合、シミュレーションが遅くなったり、動作が不安定になったり、正常に動作しない場合があります。
不具合を報告する際は、簡単な再現用サンプルを添えていただけると助かります。報告はIssuesからお願いします。
> [Issues](https://github.com/opopina/fashioncraft/issues).

## 主な特徴

- **型紙作成からドレープ表現まで、ひとつの画面で完結** 2Dの型紙作成画面と3Dビューを並べて表示し、GPUによる布シミュレーションを利用できます。一般的なデスクトップ向け3D型紙CADと同じようなワークフローを採用しています。
- **既存の型紙CADとの連携** DXF-AAMAおよびDXF-ASTM形式のインポート・エクスポートに対応。採寸ポイントや.rul拡張子のルールテーブルを使用したグレーディング、原寸大PDF印刷にも対応しています。
- **すぐに衣服を着せられるアバター** 12種類の既成ボディを収録。20か所の採寸値からボディを生成でき、ポーズや歩行に使用できる104ボーンのスケルトンを備えています。
- **3D制作パイプライン向けのエクスポート** OBJ、glTF/GLB、FBX、Alembic、USD/USDZ、ポイントキャッシュ形式に対応。glTF、USD、OBJ、FBXにはファブリックマップも含められます。GPUによるフォトリアルレンダリングも利用できます。
- **普段使用しているAIをアシスタントに** Claude Code、Codex（ChatGPT）、Gemini CLI、Antigravityを、自分のアカウントやAPIキー、ローカルモデルで利用できます。
ドレス、トップス、ポロシャツ・シャツ、アウター、ズボン、ジャンプスーツ、ボディスーツ、ケープ、下着・水着などのパラメトリックな衣服生成（garment_spec）に対応しています。それに加え **ボディコンフォート（X線表示）** (`Alt+8`)による確認も可能です。アシスタントが行った操作は、すべて取り消せます。
- **無料のオープンソース** MITライセンスで公開されており、Windows、macOS、Linuxで利用できます。
- 
### バージョン0.2.8の新機能

今回は修正を中心としたリリースです。新しいツールの追加はありません。

- **報告された不具合の修正：**Deleteキーで選択中の縫い目や2D内部線を削除できるようになり、型紙パーツ自体は保持されるようになりました（#55、#56）。
外観の編集は、初期状態では選択中のパーツに適用されるようになりました（#43）。
装飾用ファスナーが装飾用であると分かる表示に変更されました（#48）。
フリー縫製では角にスナップするようになりました（#44）。
- **製造向けの型紙出力:** 自分で縫い合わせるダーツは、ドリル穴付きの縫製線として印刷されるようになりました。
展開済みのパーツに「折り目」という表示が残らなくなりました。
原寸大印刷では現在選択されているサイズが使用されます。
ボックスプリーツの必要幅が、深さの4倍になるよう修正されました（#65）。
また、あるサイズグループからサイズを削除しても、ほかのグループに影響しなくなりました。
- **実際の型紙CADからのDXF-AAMA/ASTM読み込み：** 実際のCADから出力されたデータを、フィットした曲線やノッチを含めて読み込めるようになりました。
サイズ展開された型紙は、CAD側で作成されたサイズ別の輪郭に従います。
ルールテーブルについては、まだ一部制限があります。詳細はリリースノートを確認してください。
- **衣服関連:** セットインスリーブを使用する衣服（ボンバージャケットやスタンドカラージャケットなど）では、襟バンドが肩から3cmずれた位置で接続されるようになりました。これにより、肩の縫い目が閉じる位置に襟バンドの角が重ならなくなります。
- **変更なし:** Superimposeは0.2.7と同じように動作します。曲線や移動した対象に関する修正（#42）は0.2.9に持ち越されます。
- 
## 動作紹介

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="https://www.youtube.com/watch?v=ugbX1SzTV9I"><img src="docs/media/cargo-promo-poster.jpg" alt="Watch the cargo trousers video on YouTube"></a>
      <p><strong>カーゴパンツ：最初の型紙からランウェイまで</strong> (47 s). 実際の4分20秒の作業を24秒にまとめた映像です。
型紙の作成、縫製、ステッチ付きポケットとボタンの追加、デニム生地の設定、シミュレーション、アシスタントへの依頼までを紹介しています。
その後、同じパンツをBlender Cyclesでレンダリングし、歩行させています。
      <a href="https://www.tiktok.com/@ricoptech/video/7711128682286353682">TikTok</a>.</p>
    </td>
    <td width="50%" valign="top">
      <a href="https://www.youtube.com/watch?v=V25IB4gy7MY"><img src="docs/media/vest-demo-poster.jpg" alt="Watch the vest demo on YouTube"></a>
      <p><strong>2分33秒で作るベスト</strong>, ライブラリからアバターを選び、ポリゴンツールで背面と前面を描き、前面をミラーリングして、縫製とシミュレーションを行います。
        チャコールグレーのウール生地を設定し、ボタンホールにボタンを留めるところまで紹介しています。</p>
    </td>
  </tr>
</table>

このベストは、アプリ内のデモモード（FASHIONCRAFT_DEMO=vest）を使用して録画されています。
同じインターフェースを使用したデモとして、次の3種類も用意されています。
・FASHIONCRAFT_DEMO=outfit：作成したズボンとオーバーシャツ
・FASHIONCRAFT_DEMO=cargo：カーゴパンツ
・FASHIONCRAFT_DEMO=layered：身長178cmのボディに着せた4層構造の衣服
デモは、それぞれのウィンドウ内で必要な言語とレイアウトを設定します。ユーザー自身の環境設定は変更されません。

## ダウンロード

上部のダウンロードボタンから、バージョン0.2.8をダウンロードできます。
[latest release](https://github.com/opopina/fashioncraft/releases/latest):

| System | File | How to install |
|---|---|---|
| **Windows** 10 and 11 (64-bit) | [`fashioncraft-0.2.8-windows-x64.msi`](https://github.com/opopina/fashioncraft/releases/download/v0.2.8/fashioncraft-0.2.8-windows-x64.msi) | ファイルを実行してください。ユーザー単位でインストールされるため、管理者権限は必要ありません。スタートメニューにFashionCraftが追加されます。アンインストールは「設定」→「アプリ」から行えます。|
| | [`fashioncraft-0.2.8-windows-x64-portable.zip`](https://github.com/opopina/fashioncraft/releases/download/v0.2.8/fashioncraft-0.2.8-windows-x64-portable.zip) | インストール不要です。任意の場所に展開し、fashioncraft.exeを開いてください。 |
| **macOS** 11 以降 (Apple silicon and Intel) | [`fashioncraft-0.2.8-macos-universal.dmg`](https://github.com/opopina/fashioncraft/releases/download/v0.2.8/fashioncraft-0.2.8-macos-universal.dmg) | ファイルを開き、FashionCraftをApplicationsフォルダにドラッグしてください。 |
| **Linux** (x86-64) | [`fashioncraft-0.2.8-linux-x86_64.AppImage`](https://github.com/opopina/fashioncraft/releases/download/v0.2.8/fashioncraft-0.2.8-linux-x86_64.AppImage) |実行権限を付与（chmod +x）して実行してください。多くのディストリビューションで動作します。AppImageカタログにも掲載されています。 [AppImage catalog](https://appimage.github.io/FashionCraft/). |
| | [`fashioncraft-0.2.8-linux-x86_64.tar.gz`](https://github.com/opopina/fashioncraft/releases/download/v0.2.8/fashioncraft-0.2.8-linux-x86_64.tar.gz) |展開し、bin/fashioncraftを実行してください。 |

各リリースに含まれるSHA256SUMS.txtとupdate.jsonを使用して、ファイルを確認できます。インストール済みのアプリからも、次の方法でアップデートを確認できます。
・「ヘルプ」→「アップデートを確認…」
・fashioncraft-cli update --check
詳細はアップデートに関する説明を参照してください。[`docs/updates.md`](docs/updates.md)).

初回起動時の注意:

現在、配布ビルドには署名が付与されていません。そのため、初回起動時に警告が表示されます。

- **Windows:** 「WindowsによってPCが保護されました」と表示された場合は、**詳細情報 › 実行**を押してください.
- **macOS:** アプリがブロックされた場合は、「システム設定」→「プライバシーとセキュリティ」を開き、「このまま開く」を選択してください。 **システム設定 › プライバシーとセキュリティ** を開き
  **このまま開く**を選択してください.

グラフィックドライバーがないコンピューター（仮想マシンやリモートデスクトップなど）では、FashionCraftはソフトウェア描画とCPUによるシミュレーションを使用します。動作はしますが、処理速度は遅くなります。

## クイックスタート

1. FashionCraftを起動します。ホーム画面から、新しい空のプロジェクト、テンプレート（Tシャツ、ドレス、スカート、ズボン）、「開く…」、最近使用したプロジェクトを選択できます。
2. テンプレートを選択するか、2Dボード上で型紙パーツを描きます。
3. 縫製ツールを使用して、パーツ同士を縫い合わせます。
4.  **シミュレート** （Spaceキー）を押すと、アバター上で衣服がどのように垂れるかを確認できます。
5. 生地や色を変更し、衣服を3Dツール向けにエクスポートするか、型紙をDXF-AAMA形式で出力します。型紙CADやカッターで利用できます。
また **ウィンドウ › アシスタント** (or the right-hand dock) を開くか、右側のドックからAIアシスタントを呼び出して、次のように依頼することもできます。: *「このアバターに合うデニムスカートを作成し、シミュレーションして、どのような形に垂れるか見せてください。」*

説明文や参考写真から衣服全体を生成することもできます（garment_spec）。
さらに、縫い目の隙間、生地のひずみ、9つのゾーンに分けたボディコンフォート（check_garment）を確認できます。

## 機能一覧

メニューは一般的な衣服デザインソフトと同じ構成になっています。
File（ファイル）、Edit（編集）、3D Garment（3D衣服）、2D Pattern（2D型紙）、Sewing（縫製）、Materials（素材）、Avatar（アバター）、Animation（アニメーション）、Render（レンダリング）、Display（表示）、Settings（設定）、Window（ウィンドウ）。

- **2D型紙:** ・ポリゴン、長方形、楕円、扇形、らせん、フリーハンド図形の作成
・内部線、内部図形、ダーツの作成
・パーツのミラーリング
・ブーリアン演算
・トレース、カット＆ソー、スラッシュ＆スプレッド、結合、展開
・カット線・縫い代線の作成（ボードおよびDXFレイヤー15）
・Tabキーによる数値入力（length / angle または width / height）
・ルーラー、スマートガイド、グリッドスナップ

採寸値からTシャツ、スカート、ズボンを作成できます。
パラメトリックな衣服データ（*_specification.json）の読み込みにも対応しています。
**「ファイル」→「追加」→「衣服」**から読み込めます。
型紙CAD、プロッター、カッター向けにDXF-AAMAおよびDXF-ASTMのインポート・エクスポートが可能です。
DXFおよびSVGの読み込みにも対応しています。
型紙を原寸大のPDFとして印刷できます。家庭用プリンター、印刷所、プロッター、プロジェクターで使用できます。
各ページにはテスト用の正方形、説明ページ、プリンター確認機能が含まれています。
詳細は印刷ガイドを参照してください。 ([printing](docs/printing.md)).

- **グレーディング（サイズ展開）:** ・サイズとグレーディングルールの設定
・許容差付き採寸ポイントの設定
・すべてのサイズを基準サイズに重ねて確認するレビュー機能
・.rul拡張子ルールテーブルへの対応

- **縫製:** ・セグメント縫製
・フリー縫製
・M:N縫製
・自動縫製
・いせ込み
・長さの確認
・プリーツ
・荷重によって破断する縫い目
・破れた縫い目の表現
- **3D 衣服:**・身体上への配置ポイント
・SDF衝突判定を利用したシェル配置
・折りたたみ配置
・重ね合わせ（Superimpose）
・再ドレープ
・腕をまっすぐ下ろしたドレーピング用Aポーズへの自動フィット（手首までの袖に対応）

GPUによる布シミュレーションに対応しています。
摩擦、ピン留め、固定、補強、レイヤー設定が可能です。
また、次の情報をマップで確認できます。

・ひずみ
・応力
・圧力
・**ボディコンフォート（X線表示）**（Alt+8）

9つのゾーンに分けた負荷の高い箇所を表示し、縫い目や装飾パーツが受ける荷重の原因も確認できます。
スチーム表現やパッカリング（縫い縮み）にも対応しています。

- **生地と装飾パーツ:** ・色、ノーマル、ラフネス、ディスプレイスメント、透明度、メタルネスの各マップを備えた生地プリセット
・簡単な作業場でのテストから実際の生地特性を測定
・型紙上または3D衣服上への柄やロゴの配置
・ボタンとボタンホール
・ファスナー
・パイピング
・テープ
・ステッチ
・UVエディター
- **アバター:** 肌、目、髪を備えた12種類の既成ボディを収録しています。
成人（18歳以上）アバターでは、初期状態で自然な素肌が設定されています。
2つのタブ「簡易」と「採寸」を備えたボディ生成機能を搭載しています。
性別、年齢、体格、20か所の採寸値からボディを生成できます。

・cm単位のスライダー
・女性/ 男性の選択
・正面輪郭の表示

MakeHumanのCC0ライセンスの形状データを使用し、NAVER LABS EuropeのAnnyの設定を採用しています。
Annyの104ボーンスケルトンと、手作業で設定されたスキンウェイトを使用しています。

対応するアバターのインポート形式：

・OBJ
・glTF / VRM
・FBX
・USD
・Alembic

インポート時にはスケルトンを自動生成できます。
そのほか、アバターエディター、メジャーによる採寸、周囲寸法の測定、ポーズ設定、BVHモーションに対応しています。

利用できるポーズ：

・休息
・リラックス
・腕を下ろす
・ポーズ
・歩行

  [Anny](https://github.com/naver/anny)
  
- **アニメーション・レンダリング・エクスポート:** ・GPUまたはCPUによるアニメーション記録
・歩行する身体の動きに合わせた布のシミュレーション
・HDRライトと被写界深度に対応したフォトリアルGPUパストレーサー
・OBJ出力（任意で四角形ポリゴンへのリトポロジーと縫い目の結合が可能）
・glTF / GLB
・FBX
・Alembic
・USD / USDZ
・PC2、MDDポイントキャッシュ
・OBJシーケンス
・3Dビューの動画撮影

- **ワークスペース**

ダークモードとライトモードを備えたデスクトップスタジオ風のインターフェースです。
右側にはドッキング可能なドロワーがあり、36pxのアイコンレールと、固定・フライアウト・フローティング表示に対応したパネルを備えています。
利用できるパネル：
・オブジェクトブラウザー
・プロパティエディター
・ボディコンフォート
・アシスタント
・アバター
・ライブラリ
・履歴

2Dと3Dの境界にカーソルを合わせることで、双方向の同期表示ができます。
シミュレーション状態は、次の5段階で表示されます。

・空
・古い
・シミュレーション中
・安定
・一時停止

表示メニュー、情報ヒント付きプロパティ行、英語・スペイン語・簡体字中国語、コマンドパレット、Pythonスクリプト、プロジェクト復旧機能を備えています。
![The avatar library](docs/screenshots/avatar-library.png)

## アシスタントとAIエージェント

**「ウィンドウ」→「アシスタント」** を開き、必要な作業を依頼できます。

アシスタントは衣服全体の情報を把握できます。

・すべての型紙パーツ
・縫い目
・生地
・アバターの採寸値

開いているプロジェクト内で作業を行い、その様子を確認できます。また、シミュレーション後には自分の作業内容をチェックします。
すべての編集操作は、メニューと同じコマンドを通じて実行されるため、Undo（元に戻す）ですべての手順を取り消せます。

利用できるAI:

・**Claude Code**
・**Codex（ChatGPT）**
・**Gemini CLI**
・**Antigravity**

各サービスの自分のアカウントで利用できます。
そのほか、Claude、ChatGPT、GeminiのAPIキーをシステムのキーチェーンに保存して利用する方法や、ローカルモデルにも対応しています。
画像、PDF、表、DXF・SVG形式の型紙を添付できます。
MCPクライアントからFashionCraftを操作することもできます。

 **「設定」→「AIエージェント」→「AIエージェントによるFashionCraftの使用を許可」** 表示された設定情報をClaude Desktop、Claude Code、Cursor、その他のMCPクライアントにコピーしてください。
詳細はAIエージェントとアシスタントを参照してください。 [AI agents and the Assistant](docs/agents.md).

ちなみにですがこの翻訳を描いてる私はやりかたが全くわからなかったので、Chatgptにセッティングを任せました。
まったく分からない場合はAIに聞くのをおススメします。

## ファイル形式

| データ | 読み込み | 保存・エクスポート |
|---|---|---|
| プロジェクト | FashionCraft project JSON (also ClothCraft's) |  `.assets` フォルダを含むプロジェクトJSON |
| 2D型紙| DXF-AAMA、DXF-ASTM（D6673）、DXFの閉じた輪郭（一般的な平面図形）、SVG、パラメトリックな*_specification.json | DXF-AAMA, DXF-ASTM (D6673), 1:1 PDF, SVG |
| アバター| OBJ, glTF/GLB, FBX, USD, Alembic; BVH motion | glTF/GLB, FBX |
| 衣服 | — | OBJ + MTL, glTF/GLB, FBX, Alembic, USD/USDZ, PC2, MDD, OBJ シーケンス|

独自の商用プロジェクト形式には対応していません。オープンな交換形式に対応しています。
詳細は入出力仕様を参照してください。
[input/output contracts](docs/interoperability.md). 

DXF-AAMA/ASTM形式の型紙には、次の情報が含まれます。
・裁断線と縫製線
・ノッチ
・地の目線
・名前
・サイズ
・数量
・単位

サイズ展開された衣服を出力する場合、基準サイズとグレーディングルールを記載した.rulファイルがDXFと一緒に出力されます。
DXFと.rulファイルを一緒に読み込むことで、サイズ展開された型紙を取り込めます。

詳細はグレーディングを参照してください。 ([grading](docs/grading.md)). 

折り線（ミラー線）は出力・再読み込みの両方に対応しています。
ボタンやダーツの頂点用のドリル穴は出力できますが、再読み込みには対応していません。
詳細はDXF-AAMA/ASTMの入出力を参照してください。
[what goes in and out](docs/dxf-aama-astm.md).

## プラットフォームの対応状況
| プラットフォーム| 状況 |
|---|---|
| **macOS** | メインの開発・テスト環境。Appleシリコンでテスト済み。|
| **Windows** |Windows 11（x64）でテスト済み。インストーラーとベストのデモを確認済み。 |
| **Linux** | Arch（Hyprland、NVIDIA）でテスト済み。AppImageはリリース前にCI環境のUbuntu上で起動確認されています。 |

**物理シミュレーションについて:** GPUシミュレーションは、アニメーション記録時にも高速な処理を実現します。
身体が動くと、各ステップでGPUが接触判定を再計算します。そのため、歩行中に脚がズボンを突き抜ける問題が起こりにくくなっています。
ただし、密度の高い衣服では、布が動き続けたり身体に引っかかったりすることがあります。例えば、広げた親指に袖が引っかかる場合があります。
歩行中に曲げた膝へ、少量の布が沈み込むこともあります。
細かいメッシュではCPUによるシミュレーションが遅くなります。
テーラードコート（ブレザー、トレンチコート、ピーコート）は、まだ実験的なプレビュー機能です。
Linux x86では、トレンチコートのラペルの切り込み部分が、macOSよりわずかに狭く垂れる場合があります。

詳細は接触モデルを参照してください。 [the contact model](docs/ogc.md).

## ソースコードからのビルド
Rust stableをインストールした状態で、リポジトリのルートディレクトリから次のコマンドを実行してください。:

```sh
cargo run --release --locked --bin fashioncraft
```
3Dビューを使用するには、wgpuがサポートするグラフィックアダプターが必要です。

対応するAPI：
・Metal
・Vulkan
・DirectX 12
Linuxでは、WaylandまたはX11、Vulkanライブラリ、ファイルダイアログ用のxdg-desktop-portalも必要です。

## 開発への参加

簡単な再現用サンプル、実行した手順、期待していた結果を添えた不具合報告が、特に役立ちます。

コードを変更して提出する場合は、送信前に次のチェックを実行してください。:

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

詳細は[CONTRIBUTING.md](CONTRIBUTING.md) アーキテクチャに関する説明を参照してください。[architecture notes](docs/architecture.md).

## クレジット・ライセンス

FashionCraft は [MIT-licensed](LICENSE)で公開されています。

FashionCraftはRicardo Rivadeneiraによって制作され、AnthropicのAIモデルClaude Opus 5.5が使用されています。
本プロジェクトは、erythrofrおよびClothCraftのコントリビューターによる [ClothCraft](https://github.com/erythrofr/ClothCraft) （MITライセンス）をもとに始まりました。
物理エンジン、ドキュメントモデル、最初のエディターはClothCraftから引き継がれています。著作権表示は [LICENSE](LICENSE);に保持されています。
関係者は [CONTRIBUTORS.md](CONTRIBUTORS.md) に記載されています。
一部の作成ツールとカメラツールは、FireflyTheReal / julienfossのフォークから取り入れられています。詳細は統合に関する説明を参照してください。
([notes](docs/firefly-integration.md)).

同梱されているボディ、肌、目、髪、スキンウェイトは、MakeHumanのCC0ライセンス素材です。

ボディ設定とコンパクトなスケルトンは、NAVER LABS Europeの[Anny](https://github.com/naver/anny) (Apache
2.0). に基づいています。
これらの素材、フォント、その他のサードパーティ素材については、
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)を観覧してください。 アイコンについては、アートワークの記録を参照してください。
[artwork record](assets/branding/README.md).



FashionCraftは、いかなる商用アパレルソフトウェアベンダーとも提携関係にはありません。すべての商標は
それぞれの所有者に帰属します。ワークフローについては、公開されているマニュアルのみに基づいており
（[参考文献](docs/manual-study.md)）、独自のコード、ファイル、アイコン、またはアパレル製品は一切含まれていません。

これは有志による非公式の翻訳です。翻訳にはchatgptとdeepl翻訳を使用しており、つたない知識と中学の頃に使ってた綺麗な辞書が貢献しております。
