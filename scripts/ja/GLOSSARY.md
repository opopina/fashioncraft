# Japanese Localization Glossary

FashionCraft の日本語 UI 翻訳で使用する用語集です。

## 翻訳方針

- 画面 UI を優先して日本語化する。
- 直訳にこだわらず、自然で分かりやすい日本語を使う。
- 用語の統一を重視し、この用語集に定めた訳語を基本的に使用する。
- 実際の機能や表示内容によって意味が異なる用語は、文脈に応じて訳し分ける。
- 以下の訳語は翻訳時の基準とし、独自の判断で別の訳語に変更しない。

## 基本用語

| English | 日本語 |
|---|---|
| Pattern | 型紙 |
| 2D Pattern | 2D型紙 |
| Pattern outline | 型紙の輪郭 |
| Garment | 服 |
| Garment template | 服のひな形 |
| Piece | パーツ |
| Panel | パーツ |
| Fabric | 生地 |
| Fabric type | 生地の種類 |
| Material | 素材 |
| Grain | 地の目 |
| Grain line | 地の目線 |
| Warp | たて糸 |
| Weft | よこ糸 |
| Bias | 斜め方向 |
| Sewing | 縫い合わせ |
| Sew | 縫い合わせる |
| Seam | 縫い目 |
| Seam allowance | 縫い代 |
| Stitch | ステッチ |
| Boundary | 境界線 |
| Edge | 辺 |
| Notch | 合印 |
| Dart | ダーツ |
| Pleat | プリーツ |
| Hem | 裾 |
| Lining | 裏地 |
| Cut | 裁断 |
| On fold | わ裁ち |
| Mirrored pair | 左右対で裁断 |
| Avatar | アバター |
| Simulation | シミュレーション |
| Simulate | シミュレーション開始 |
| Arrange / Arrangement | 配置 |
| Arrangement point / Anchor | 配置点 |
| Workspace | 作業画面 |
| Workspace profile | 作業画面の設定 |
| Project | プロジェクト |
| Template | ひな形 |
| Settings | 設定 |
| Preferences | 環境設定 |
| Tool | ツール |
| Tool row | ツールバー |
| Select / Selection | 選択 |
| Arrange on body | 体に配置 |
| Preview | プレビュー |
| Particle distance | 粒子間隔 |
| Remesh | メッシュを再生成 |
| Mesh | メッシュ |
| Render | 描画 |
| Export | 書き出し |
| Import | 読み込み |
| Save as | 名前を付けて保存 |
| Undo | 元に戻す |
| Redo | やり直し |

## Sewing 関連

Sewing は、型紙の境界同士を接続する機能を指す。一般的な裁縫・縫製工程全般ではなく、FashionCraft 内の縫い合わせ機能として訳す。

| English | 日本語 |
|---|---|
| Sewing | 縫い合わせ |
| Segment sewing | 線分の縫い合わせ |
| Free sewing | 自由な縫い合わせ |
| Auto sewing | 自動縫い合わせ |
| Sewing audit | 縫い合わせの確認 |

## 文脈によって訳し分ける用語

### Seam

基本訳は「縫い目」とする。ただし、実際の機能が縫い合わせの関係や操作を指す場合は、文脈に応じて「縫い合わせ」などに訳し分ける。

- 縫い目や線の表示：縫い目
- 縫い合わせの関係・操作：縫い合わせ
- Seam allowance：縫い代

### Stitch

基本訳は「ステッチ」とする。ただし、装飾線・縫製工程・操作など、実際の機能に応じて訳し分ける。

- 装飾線やステッチの表示：ステッチ
- Stitch two edges：2辺を縫い合わせる

### Drape / Re-drape

Drape は用途によって意味が異なるため、次の2つを区別する。

- 衣服をアバターに配置・シミュレーションした状態：着装状態
- 布の性質や形状について述べる場合：布の垂れ方

Re-drape は名詞ではなく操作を表すため、「着装状態を引き継いで配置し直す」とする。

## メニュー名・暫定訳

| English | 日本語 | 備考 |
|---|---|---|
| Materials | 素材・装飾 | 暫定訳。実際のメニュー内容を確認したうえで最終決定する。 |

## 翻訳時の補足

- 「Fabric」は「生地」、「Material」は「素材」として区別する。
- 「Piece」と「Panel」は、どちらも「パーツ」に統一する。
- 「Pattern」は「型紙」とする。「柄・模様」を意味する場合は文脈に応じて区別する。
- 「Avatar」は「アバター」とする。FashionCraft で衣服を配置・シミュレーションする対象として使用する。
- 「Preview」は「プレビュー」とする。
- 「Settings」と「Preferences」が同じ設定画面を指す場合は、画面上での呼び分けが必要か確認する。
- 「Cut」は裁断を指す場合に「裁断」とし、画面上の削除操作とは区別する。
- 「On fold」は「わ裁ち」とする。必要に応じて初回表示で「布を折って裁断」と補足する。
- 「Hem」は通常「裾」とするが、袖など別の部位を指す場合は対象部位に合わせる。
- 「Render」は画面表示の文脈では「描画」とする。画像生成機能などを指す場合は実際の用途を確認する。
- 「Arrange on body」は「体に配置」とする。
