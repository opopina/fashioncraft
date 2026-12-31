# Garment spec: the model describes, FashionCraft builds

`garment_spec` (`src/garment_spec.rs`) turns a short description of a garment into a sewn,
placed and simulated pattern in one tool call. A model reads the description off a photo or a
request; the compiler drafts every piece from the avatar's own measurements with pattern-making
transformations, so the model never places a point by coordinates. Afterwards the model makes two
or three corrections at most, from the check and a screenshot.

It replaces the old way of making a garment from a photo: draft the nearest base, then sculpt it
point by point. On a red gown from a reference photo that took 129 steps, 4.58 M input tokens and
18 minutes of model time, and still lacked the cowl, the ruching and the fit.

## The spec

Every field is optional; a spec says only what it knows.

| Field | Values | Default |
|---|---|---|
| `kind` | `dress`, `top`, `skirt`, `bodysuit` (also read: `leotard`, `swimsuit`, `one_piece`), `jacket` (`bomber`, `hoodie`, `coat`, `blazer`, `trench`, `peacoat`), `trousers` (`pants`, `cargo`, `shorts`), `jumpsuit` (`overalls`), `cape` (`cloak`), `underwear` (`boxer_briefs`, `boxers`, `trunks`, `briefs`, `panties`, `bikini_bottom`, `bralette`, `bikini_top`, `bikini`, `underwear_set`, `bra`, `strapless_bra`, `long_line_bra`), `polo` (`polo_shirt`, `shirt`, `button_up`), `waistcoat` (`vest`, `gilet`: see [Menswear](#menswear-the-waistcoat-27-december-2026)), `corset` (`stays`, `pair_of_bodies`, `waspie`; `1860` and `closed_front` name its block: see [Corsets](#corsets-25-december-2026)) | `dress` |
| `silhouette` | `fitted` (close, straight skirt), `a_line`, `fit_and_flare` (full skirt), `shift` (loose) | `a_line` |
| `length` | tops: `crop`, `waist`, `hip`; dresses and skirts: `mini`, `knee`, `midi`, `ankle`, `floor` | `hip` for tops, `knee` otherwise |
| `length_cm` | instead of `length`: the skirt from the waist down, or a top from the shoulder | |
| `neckline` | `round`, `scoop`, `v`, `square`, `sweetheart`, `cowl`, `boat`, `straight` | `round` |
| `neckline_depth_cm` | how far it drops below its ends; a cowl: how far its folds fall | by neckline and straps |
| `straps` | `sleeveless`, `wide_straps`, `spaghetti`, `halter`, `strapless`, `short_sleeves`, `long_sleeves` | `sleeveless` |
| `bodice` | `plain`, `darts`, `ruched`, `crossed`, `gathered` | `darts` (`plain` for a shift) |
| `ruching` | a ruched or crossed front's length over the back's, gathered into the side seams, 1 to 2.5 | 1.5 ruched; crossed fronts are not gathered unless it is given |
| `skirt` | `plain`, `gathered`, `high_low`, `tiers`, `ruffle_hem` | `plain` |
| `tiers` | 2 to 4 | 3 |
| `high_low_cm` | how much shorter the front is at the centre | 35 % of the skirt below the hip |
| `slit` | `{position, height_cm}`: `left`, `right` (side seams), `front`, `back`, `front_left`, `front_right` (over a leg); the wearer's side. `side` is read as `position`; any other field gets an error that lists the positions | |
| `closure` | `none`, `back_zip`, `side_zip`, `front_buttons` (drawn closed) | `none` |
| `fabric` | a preset (`cotton`, `jersey`, `wool`, `denim`, `leather`, `silk`, `linen`, `nylon`, `stretch`); satin, charmeuse, chiffon, crepe, georgette and organza are cut from silk, a knit from jersey, Lycra, spandex and elastane from stretch | light woven cotton; stretch knit for a bodysuit and underwear |
| `color_rgb` | `[r, g, b]` | off-white |
| `leg_cut` | a bodysuit's or briefs' leg openings at the side: `low`, `classic`, `high` | `classic` |
| `style_cuts` | style lines and colour blocks, up to 8, applied in order (see below); dresses, tops, skirts and bodysuits only | none |
| `sleeve_style` | jackets and jumpsuits: `set_in`, `raglan` | `set_in` |
| `collar` | jackets, jumpsuits, capes: `none`, `band_rib`, `hood`, `stand`; jackets and jumpsuits with set-in sleeves and polos: `polo_rib`, `shirt_collar`; jackets with set-in sleeves and a `single_breasted` or `double_breasted` front: `lapel` (see Tailored coats, experimental in v0.2.7) | `none`; `polo_rib` for a polo |
| `lapel` | with `collar: lapel`: `notched`, `peaked` | `notched` |
| `belt` | jackets: `true` belts the coat at the waist | none |
| `cuffs` | jackets, jumpsuits and polos: `none`, `rib` | `none` |
| `hem_band` | jackets: `none`, `rib`, `waistband`; trousers: `waistband` | `none` |
| `front_opening` | jackets, jumpsuits, capes: `closed`, `zip`, `open`; jackets with `collar: lapel`: `single_breasted`, `double_breasted`; polos: `placket`, `single_breasted`, `closed` | `closed`; `open` for a cape; `placket` for a polo |
| `placket` | polos: `{depth_cm, width_cm, buttons}` | 13 cm (scaled), 3 cm, 2 buttons; buttoned to the hem: 3.5 cm, a button about every 9 cm |
| `tipping_stripes` | polos: 1 to 3 `{color_rgb, width_mm, offset_mm}`, 8 to 15 mm wide, 0 to 30 mm in from the collar's and cuffs' outer edge; at the edge or 8 mm or more in from it, and 8 mm or more apart | none |
| `pockets` | `none`, `patch`, `cargo` (see below); jackets: `welt` | `none` |
| `underwear` | which underwear `kind: underwear` is: `boxer_briefs`, `briefs`, `bralette`, `bikini`, `bra` (see below and [Lingerie](#lingerie-the-underwired-bra-26-december-2026)) | `briefs` |
| `bra` | which bra `underwear: bra` is: `full`, `strapless`, `long_line` (underwired), `demi` (on a partial band), `soft` (no wire), `triangle`, `sports` | `full` |
| `brief` | which brief `underwear: briefs` is: `hipster`, `classic`, `bikini`, `thong`, `tanga`, `boy_shorts`, `french_knickers`; on a `bodysuit`, a teddy (`classic`: a separate gusset) or cami-knickers (`french_knickers`) (see [Lingerie](#lingerie-the-underwired-bra-26-december-2026)) | `hipster` |
| `girdle` | which girdle `underwear: girdle` is: `roll_on`, `high_waisted` | `roll_on` |
| `pouch` | boxer briefs and briefs: `flat`, `contoured`, `full` | `contoured` for boxer briefs, `flat` for briefs |
| `corset` | which historical block a `corset` is: `corset_1860` (an 1860 closed-front corset) | `corset_1860` |
| `waist_reduction_cm` | a corset's waist taken in below the body's waist girth, 0 to 25 | the block's own reduction, 5 cm on a 1.75 m body |

The tool also takes `mode` (`add` or `replace`), as `draft_garment` does.

A style named as the kind fills in that style's usual fields where the spec says nothing, before
the spec is read (`garment_spec::resolve_style`), and the spec is written back under the
canonical kind with those fields:

| Written | Read as |
|---|---|
| `bomber` | `jacket`, `length: crop`, `front_opening: zip`, `collar: band_rib`, `cuffs: rib`, `hem_band: rib`, `straps: long_sleeves` |
| `hoodie` | `jacket`, `collar: hood`, `cuffs: rib`, `hem_band: rib`, `fabric: jersey`, `front_opening: closed`, `straps: long_sleeves` |
| `coat` | `jacket`, `length: knee`, `front_opening: zip`, `straps: long_sleeves` |
| `blazer` | `jacket`, `length: hip`, `front_opening: single_breasted`, `collar: lapel`, `lapel: notched`, `pockets: welt`, `fabric: wool`, `straps: long_sleeves` |
| `trench` | `jacket`, `length: knee`, `front_opening: double_breasted`, `collar: lapel`, `lapel: notched`, `belt: true`, `pockets: welt`, `fabric: cotton`, `straps: long_sleeves` |
| `peacoat` | `jacket`, `length: hip`, `front_opening: double_breasted`, `collar: lapel`, `lapel: notched`, `fabric: wool`, `straps: long_sleeves` |
| `blazer`, `trench`, `peacoat` asking for a zipped, closed or open front, another collar, raglan sleeves or a hem band | `jacket`, their length and fabric, `front_opening: zip` and `collar: none` unless given, `straps: long_sleeves`; no lapels, welt pockets or belt |
| `jacket` | `front_opening: zip`, `straps: long_sleeves` |
| `shorts` | `trousers`, `length: mini` |
| `cargo` | `trousers`, `pockets: cargo` |
| `pants` | `trousers` |
| `overalls` | `jumpsuit` (bib overalls unless `straps` asks for sleeves or wide straps) |
| `cloak` | `cape` |
| `underwear` | `underwear: briefs` unless given, `fabric: stretch`, `pouch` (`contoured` for boxer briefs, `flat` otherwise) |
| `boxer_briefs`, `boxers`, `trunks` | `underwear`, `underwear: boxer_briefs`, `fabric: stretch`, `pouch: contoured` |
| `briefs`, `panties`, `bikini_bottom` | `underwear`, `underwear: briefs`, `fabric: stretch`, `pouch: flat` |
| `bralette`, `bikini_top` | `underwear`, `underwear: bralette`, `fabric: stretch` |
| `bra`, `underwired_bra` | `underwear`, `underwear: bra`, `bra: full`, `fabric: stretch` |
| `strapless_bra` | `underwear`, `underwear: bra`, `bra: strapless`, `fabric: stretch` |
| `long_line_bra`, `longline_bra`, `bustier` | `underwear`, `underwear: bra`, `bra: long_line`, `fabric: stretch` |
| `demi_bra`, `half_cup_bra`, `partial_band_bra` | `underwear`, `underwear: bra`, `bra: demi`, `fabric: stretch` |
| `soft_bra`, `soft_cup_bra` | `underwear`, `underwear: bra`, `bra: soft`, `fabric: stretch` |
| `triangle_bra`, `triangle_cup_bra` | `underwear`, `underwear: bra`, `bra: triangle`, `fabric: stretch` |
| `sports_bra`, `sport_bra` | `underwear`, `underwear: bra`, `bra: sports`, `fabric: stretch` |
| `thong`, `brazilian` | `underwear`, `underwear: briefs`, `brief: thong`, `fabric: stretch`, `pouch: flat` |
| `tanga`, `g_string` | `underwear`, `underwear: briefs`, `brief: tanga`, `fabric: stretch`, `pouch: flat` |
| `boy_shorts`, `boyshorts` | `underwear`, `underwear: briefs`, `brief: boy_shorts`, `fabric: stretch`, `pouch: flat` |
| `french_knickers`, `tap_pants` | `underwear`, `underwear: briefs`, `brief: french_knickers`, `fabric: stretch`, `pouch: flat` |
| `hipster`, `bikini_brief`, `classic_brief` | `underwear`, `underwear: briefs`, `brief: hipster` / `bikini` / `classic`, `fabric: stretch`, `pouch: flat` |
| `girdle`, `roll_on` | `underwear`, `underwear: girdle`, `girdle: roll_on`, `fabric: stretch` |
| `high_waisted_girdle` | `underwear`, `underwear: girdle`, `girdle: high_waisted`, `fabric: stretch` |
| `teddy`, `body_shaper` | `bodysuit`, `brief: classic`, `leg_cut: high`, `fabric: stretch` |
| `cami_knickers`, `camiknickers` | `bodysuit`, `brief: french_knickers`, `fabric: stretch` |
| `waspie`, `waist_cincher` | `corset`, `corset: waspie` |
| `waistcoat`, `vest`, `gilet` | `waistcoat`, `straps: sleeveless`, `front_opening: single_breasted`, `pockets: welt`, `fabric: wool` |
| `bikini`, `underwear_set` | `underwear`, `underwear: bikini`, `fabric: stretch`, `pouch: flat` |
| `polo`, `polo_shirt` | `polo`, `collar: polo_rib`, `front_opening: placket`, `fabric: jersey`, `straps: short_sleeves`, `cuffs: rib` |
| `shirt`, `button_up` | `polo`, `collar: shirt_collar`, `front_opening: single_breasted`, `fabric: cotton`, `straps: long_sleeves` |

So `{"kind": "bomber", "front_opening": "open"}` is an open cropped bomber, and
`{"kind": "bomber", "straps": "sleeveless"}` a sleeveless one; a tailored style's `belt` (the
trench's) is filled in unless the spec says `false`. Values the schema reserves
for later (`sleeve_style: two_piece` or `kimono`, `cuffs: shirt_cuff`) are read and refused with
an error that says they are not built yet; the tool's schema does not list them. So are lapels
on a zipped, closed or open front, a `single_breasted` or `double_breasted` jacket without
`collar: lapel`, lapels on a jumpsuit or cape and welt pockets on anything but a jacket.
`front_opening: placket` is built on polos only, and `single_breasted` on polos and on jackets
with lapels; elsewhere they are refused with an error that says so, as are `lapel` and `belt: true` on
anything but a jacket (`belt: false` is accepted anywhere), lapels with raglan sleeves and a
`hem_band` under a tailored front. The v3 fields on a dress, top, skirt or bodysuit are an error (`collar`,
`cuffs` and `front_opening` are a polo's too), as are `placket` and `tipping_stripes` on anything
but a polo, the legacy `closure` on a v3 kind (it takes `front_opening`) and `style_cuts` on a v3
kind or a polo.

The garment's fabric is named by its preset: a spec cut from `stretch` makes a template whose
fabric id is `stretch`, every piece cut from it and its colour keyed by it, so `piece_detail` and
`scene_summary` report the fabric asked for (it was `woven-reference` whatever the preset, before).

### Style cuts

Each entry of `style_cuts` cuts the front or the back in two along a line from a point on one edge
to a point on another and sews the two parts back together along it:

| Field | Values | Default |
|---|---|---|
| `on` | `front`, `back`, `both` | `front` |
| `from_edge`, `to_edge` | two different edges: a family (`shoulder`, `neck`, `armhole`, `side`, `hip`, `waist`, `hem`, `leg`, `crotch`, or an earlier cut's line `style-N`) found on the pattern's right half, or a segment's full name (`side-left`) | required |
| `from_t`, `to_t` | 0 to 1 along that edge: from its upper end down; along `shoulder`, `neck`, `hem`, `waist` and `crotch` from the centre outward | 0 |
| `curve_cm` | how far the line bows at its middle: positive away from the piece's middle, negative toward it | straight |
| `symmetric` | mirrored on the other half too | `true` |
| `color_rgb` | the cut-off panel's colour | the garment's |
| `fabric` | the cut-off panel's preset | the garment's |

The piece cut is the bodice's front or back (a dress's skirt when both edges are there, a skirt's
pieces for a skirt). The smaller part is the cut-off panel, named after the piece and the cut
(`bodice-front-style-1-right`, its mirror `…-left`); the larger keeps the piece's name. Given a
colour or fabric other than the garment's, the panels of one cut are cut from a contrast fabric
of their own (`contrast-1`, `contrast-2`…, with the preset's properties and its own colour), so
they render and drape as that fabric; otherwise the cut is a style line in the same cloth.

A navy gymnastics leotard with white panels from each shoulder down to the side seam, the line
bowed 5 cm toward the middle so it meets the side seam at a wider angle:

```json
{"kind": "leotard", "neckline": "scoop", "leg_cut": "high", "color_rgb": [20, 32, 72],
 "style_cuts": [{"on": "both", "from_edge": "shoulder", "from_t": 0.5, "to_edge": "side",
                 "to_t": 0.7, "curve_cm": -5, "color_rgb": [245, 245, 245]}]}
```

An unknown edge, a `t` outside 0 to 1, a line that crosses the outline (a dart, or past a curved
edge), one that cuts off less than about 15 cm², one that runs within 8 mm of another edge
along all but a tenth at each end (the panel between would be a sliver), one that meets an edge
at under 15° (its panel would end in sliver triangles; a negative `curve_cm` turns its end away
from the edge), or a cut that cannot be mirrored is an error that
says so (and lists the piece's edges); nothing is half built. Cut-off panels are meshed twice as
fine as the rest, so a panel's narrow point is not one sliver triangle.

## What the compiler does

A dress is a bodice and a skirt joined at the waist; a top is the bodice carried down to its
length; a skirt is the skirt alone, its waist a little under the body's so it stays up.

- **Bodice block.** Bust and waist girths, the shoulder line (the shoulder joints and 9 cm), the
  underarm, the bust and waist heights and the torso's girth every 2 cm all come from the avatar
  (`Body::measure`). The underarm is the armhole's depth (a fifth of the bust with ease, deeper
  for a wide sleeve), held 6.5 cm above the waist at the least and 1 cm under the avatar's own
  armpit at the most (`Body::underarm_y`, the highest horizontal section in which an upper arm
  is a loop of its own). On a curvy short-waisted body the armhole's depth from the bust alone
  reached into the waist and the bodice was refused ("This avatar's waist is too close to its
  underarm"). Ease: 8 cm at the bust (3 cm strapless, 10 cm for a shift), 3 cm at the
  waist. The difference between bust and waist is taken in at the side seams, up to 2.5 cm a
  quarter, and the rest by a waist dart in each quarter, front at the bust point, back halfway to
  the side. The darts are cut into the
  waist line and sewn shut, so the bodice's waist is exactly as long as the skirt's.
  A shift has no waist darts: it hangs straight from the underarm, its waist as wide as its bust,
  and the skirt (or a top's hem) widens to the hip below; its bust dart is a third of a fitted
  bodice's, since its ease leaves room over the bust (cut out to the hip from the underarm and
  with a full dart, its side seams stood out in fins under the arms).
  Bust darts (`bust-dart-right`, `bust-dart-left`, in the side seams) are cut only on a woven
  front over a contoured bust: never on a knit (`jersey`, `stretch`), which stretches over it,
  nor where `Body::bust_projection` is 2.5 cm or less (`BUST_DART_PROJECTION`). The projection
  is how far the torso's horizontal sections reach forward at the bust (the furthest within
  10 cm of the bust girth's height) over the least far 6 to 16 cm under that (the ribcage).
  Measured: a made man 0.8 cm, a 180 cm man with muscle 0.85 and weight 0.7 (101 cm chest,
  86 cm waist) 1.0 cm, a heavy man 0.0 cm, the mannequin 2.1 cm, a made woman of average cup
  2.2 cm, the same with cup size 0.9 5.7 cm, the mannequin reshaped to 168 cm and 104/62/111 cm
  5.6 cm. The muscular man's athletic taper from chest to waist was read as a bust before (a
  quarter of bust minus waist) and cut two 14 cm darts into a jersey tee. A woman whose bust
  stands 2.5 cm or less over her ribcage now gets no bust dart either: that is the threshold
  asked for, not a measured fit criterion.
- **Necklines.** Each half is one cubic curve from the centre to the neck point (or a strap's
  root); `square` has a corner. A `cowl` is the front's neckline raised into an arc above its
  ends, so the edge between the straps is longer than the body under it and falls forward; the
  front is cut on the bias (45°) and starts 8 cm clear of the torso. This is the extra length at
  the centre front that slashing and spreading gives, drawn directly. Between narrow straps the
  arc rises 1.5 times the depth asked: one only as high as the depth stood up against the upper
  chest like a collar, because the straps pull its ends back round it; this one folds forward over
  the straps' roots and hangs about the depth asked. It falls as one fold, not yet the two or
  three nested folds of a real cowl (spreading the straps' roots apart instead left the neckline
  flat).
- **Straps.** `spaghetti` (2 cm) and `halter` (3 cm, at the neck) straps are cut on the bodice
  and sewn front to back at the shoulder line. Under them the side seam starts 2 cm over the bust
  and the straps leave the front 6 cm over it, plus the side dart's lift (a sleeveless armhole's
  depth put the side seam 4 cm under the bust of the 161 cm avatar: it stood out in fins under the
  arms and the bust's side showed). The straps are as much shorter, so the waist stays put. `sleeveless` keeps the block's shoulders, and
  `wide_straps` narrows them to 6.5 cm. Sleeves are set in as `draft_garment`'s shirt sets them:
  a cap eased into the armhole and wrapped round the arm to start. Long sleeves run to the
  wrist: every MakeHuman body rests in the straight-arm draping A-pose (the forearm continues the
  upper arm with 4° of elbow flexion; see [avatar_maker](#the-straight-arm-draping-a-pose)), so a
  tube along the shoulder → wrist line reaches the wrist. A long sleeve and its cuff are, at
  rest, as long as the arm along its joints (shoulder to elbow to wrist, the shorter arm's) less
  `WRIST_GAP` (2 cm): the 2D outline is the cloth's rest geometry and never depends on where the
  sleeve starts in 3D (both sleeves are cut alike). Until 30 November 2026 a sleeve that had to
  start lower on a bulky arm to clear it was cut that much shorter (`start` was subtracted from
  its length); once the cap's seams pulled it up onto the shoulder, a 180 cm muscular man's rib
  cuffs ended halfway up his forearms, stretched 48 %. Each sleeve now starts with its cap at
  the shoulder joint (up to 2 cm above it, or 4 mm below; and as much higher again as its cuff
  starts below its hem, so the two end where their rest length says), its tube widened (up to 1.7 times)
  and lifted off the arm's axis away from the torso (up to 3.5 cm) until every point inside its
  outline and its cuff's strip is 1.5 cm clear of the avatar's vertices
  (`presets::sleeve_on_arm_fitted`; the corners beside the cap are not cloth and are not
  checked). Its hem is round the wrist with ease: `Body::wrist_girth` (the
  forearm's section 2 cm above the wrist) + 8 cm, at least 23 cm on a 1.75 m body (what a hand
  passes through) and at most 0.85 of the width. The tube narrows toward the hem
  (`PanelWrap::taper_per_m`, a cone about the same axis) so the hem still starts wrapped 150°
  each way round the forearm, its underarm edges below it, and never nearer the arm's axis than
  the wrist's radius + 2.2 cm, nor than the arm's own vertices round the hem reach from its axis
  plus 1.5 cm (a muscular forearm is not the wrist's girth over 2π). The sleeve's width is
  `Body::upper_arm_girth` (the section halfway from shoulder to elbow) + 6 cm when that is more
  than the 28 cm (scaled) + 6 cm it was. Wrapped as wide at the wrist as at the cap, a narrow hem's edges
  started above the forearm and its seam would have closed over it. (On MakeHuman's bent source
  pose a straight tube ran into the forearm, and long sleeves stopped 4 cm above the elbow.)
- **Strapless.** The edge runs 7 cm above the bust and closes a centimetre under the body's girth
  there (a tenth under it for a knit); the side seam curves out over the bust. A strapless top
  cut short closes the same way at its hem.
- **Ruched and crossed.** A ruched front is made `ruching` times longer between the underarm and
  the waist and gathered into the side seams (eased seams), so the extra length falls in
  horizontal folds. Crossed fronts run from each shoulder across to the opposite waist, the
  wearer's left one over the other on an outer layer; the one beneath is tacked to it all along
  the waist, out to both side seams, and only the one over is sewn to the skirt. They are
  gathered at the sides only when `ruching` is given (gathered crossed fronts tangled on the
  mannequin). A `gathered` bodice is wider at the waist and gathered into the waist seam.
- **Skirt block.** Waist, hip (from the hip girth with ease) and hem. The hem widens with the
  silhouette (none for fitted and shift, 18 % of the length below the hip for A-line, 45 % for
  fit-and-flare), and never less than what passes round the legs as the avatar stands (the
  answer says when it was widened). `gathered` makes the skirt 1.6 times the waist, gathered into
  it; a gathered skirt on its own is 1.4 times and hangs from an interfaced waistband 4 cm deep.
  `high_low` curves the hem: the back keeps the length asked, the sides rise 45 % of
  `high_low_cm`, the front centre all of it. `tiers` splits the length into tiers, each 1.4 times
  as wide as the one above and gathered onto it; `ruffle_hem` hangs an 18 cm ruffle 1.8 times
  as full.
- **Bodysuit.** The bodice block carried past the hip to the crotch, a front and a back. Cut
  from `stretch` (the default) it is 6 % smaller than the body's bust, waist and hip girths
  (negative ease; the stretch preset passes 40 % at the reference pull, and the check's strain
  limit for it is 25 %, for jersey 16 %, from each preset's extension), from `jersey` to the
  body's girths, and neither has darts: the knit takes the body's shape. A woven one keeps the
  fitted bodice's ease and a bust dart in the side seam. All are cut with the bodice's extra
  length from the shoulders, and the armhole 1.5 cm deeper than a bodice's (scaled with
  height). The side seam runs from the underarm to the waist and
  on to the outer hip, where the leg opening starts: at the hip (`classic`), 55 % of the way up
  to the waist (`high`) or a third of the way down to the crotch (`low`). Each leg opening is
  one cubic curve down to a crotch 6.5 cm across (scaled with height): scooped in on the front,
  fuller over the seat on the back, both arriving steeply so the crotch is a narrow strip. The
  crotch lies 7.5 cm (scaled with height) below where the legs part (the floor plus the
  inseam the avatar editor measures), what the cloth needs to reach under the body to the seam
  in the middle. Front and back crotches are sewn to each other as stiffly as the shoulders: the
  crotch holds the garment down against them. The pieces start flat 3 cm in front of and behind
  the body between 10 cm under the crotch and the shoulders, so they start clear of the thighs
  and the groin (the toes, which keep a dress's front 38 cm out, are far below).
- **Style cuts.** Applied once every piece is drafted and sewn. The outline is split at the
  line's two ends (a curved edge by de Casteljau, so both parts keep its exact shape), each part
  takes the outline on its side and the line, and every seam that sewed an edge now cut in two
  sews both parts in its place, one after the other along the edge (an M:N seam): shoulder,
  armhole, side and sleeve seams stay as they were. The line is sewn panel to piece. The panel
  starts half a centimetre away across the line, as a slit's two sides do. A symmetric cut is
  mirrored geometrically: the line's ends are reflected about the centre line and found again on
  the mirrored edges.
- **Slits.** A seam left unsewn from the hem up. On the side seams the seam is split at the
  slit's height; at the front, the back or over a leg the skirt piece is cut there and sewn above
  the slit only.
- **Placement.** Fronts start flat 38 cm in front of the body's axis, backs 15 cm behind it (clear
  of the mannequin's toes and heels); a bodice with spaghetti or halter straps starts 3 cm clear of
  the torso instead, measured from the avatar, so the strap pair reaches over the shoulder as it
  closes (from further out, a 161 cm avatar's straps met beside her arms); outer layers 1.2 cm
  further out, a skirt a centimetre below
  its bodice and the two sides of a cut half a centimetre apart, so nothing starts touching; the
  seams pull them together when the simulation runs. The seams are twice as stiff as a new seam
  (the shoulders four times): the whole garment hangs from them at once, and at the default a few
  millimetres stayed open where seams meet.

Right and left in piece and segment names are the pattern's as seen from the front, as in every
drafted base: the wearer's left side seam is `side-right`. The spec's slit side is the wearer's.

## The straight-arm draping A-pose

Every MakeHuman body rests in the straight-arm draping A-pose: the bundled mannequin
(`assets/makehuman/mannequin.obj`, `measurements.json`) and every body `MacroTargets::make`
builds. MakeHuman's base mesh holds the upper arms 39.6° out from the sides (pitch −0.4°) but
bends the forearms 46.9° forward at the elbow, the wrist 18.5 cm in front of the shoulder and the
fingertips 31.7 cm. `avatar_maker::straighten_rest_forearms` builds Anny's 104-bone rig on the
morphed body and skins it with `rest_forearm_rotations`: each forearm (`lowerarm01`) swings about
its elbow hinge, in the plane it bends in, until 4° of flexion are left
(`REST_ELBOW_FLEXION_DEG`); the wrist keeps at most 5° of its 14° palmar bend
(`REST_WRIST_FLEXION_DEG`); and the forearm twists, shared by `lowerarm01` and `lowerarm02`, so
the index knuckle leads the little finger's (thumbs forward, palms toward the thighs; under 1° on
the base mesh). The upper arms do not move. Joint helpers move rigidly with the bone nearest
their joint (as `Sidecar::posed` moves landmarks), other helpers with the bone nearest them, so
the hair, eyes and other fitted parts follow; the floor is found after it, so the feet stay on
y = 0 and the height is unchanged. On the mannequin the result is abduction 39.6°, elbow
flexion 4.0° and the wrist 1.35 cm in front of the shoulder (`tests/straight_arm_pose.rs` checks
these on the mannequin and on made women, men, a child and a heavy body). A rig built again on
the straightened body has its bones where the straightening posed them (largest drift 0.0000 mm,
`avatar_maker::tests`), and straightening twice changes nothing. One endpoint needed care: Anny's
mid-forearm twist joint was the midpoint of an upper-arm vertex and a little-finger vertex,
which bracket mid-forearm only in the bent source pose; it is now always placed on the elbow →
wrist line at its stored fraction (0.497), 4.9 mm from the old midpoint on the source pose.
`assets/makehuman/base.obj`, `macro-targets.bin` and `anny-rig.bin` are untouched; the mannequin
is written by `cargo run --locked --no-default-features --example prepare_mannequin`
(deterministic; only the 3,882 forearm and hand vertices differ from the source-pose extraction,
and `measurements.json` gains `rest_pose`). The pose presets start from it: `Rest`, `Arms down`
(straight arms 12° out, 5.6 cm clear of torso and thighs), `T-pose` (89.6°, no forearm
compensation), `Relaxed` (14.7° out, elbows bent 27.6°) and `Step`; `Arms forward` is no longer
offered but still opens in older projects.

## Bench

`leotard-colorblock` (the navy leotard above) was added with GarmentSpec v2; the table below is
the 2026-11-28 GPU run, before it. Its CPU run is in "Bodysuit on the CPU" below.

`cargo run --release --bin spec-bench -- --gpu` builds every spec in
`evals/garment-specs/bench.json` on the mannequin, simulates it without a window until the cloth
is at rest (the check's thresholds) or 10 simulated seconds (`--seconds`), and checks it as
`check_garment` does. It writes `report.md`, `report.json`, each pattern as an SVG and each
drape as an OBJ to `output/spec-bench`.

On 2026-11-28 (1.75 m mannequin, GPU, at most 25 simulated seconds) all 23 were simulated, 22
came to rest, 21 passed the check, and all 310 seams closed. Wall time was 6–76 s a garment,
11.7 s median.

| Spec | Seams closed | Widest gap, mm | At rest, s | Strain spots | Wall, s | Check |
|---|---|---|---|---|---|---|
| dress-default | 16/16 | 3.1 | 6.75 | 0 | 17.0 | ok |
| sheath-square-midi | 16/16 | 2.4 | 4.0 | 0 | 10.6 | ok |
| slip-v-midi | 12/12 | 2.5 | 5.0 | 0 | 11.7 | ok |
| cowl-slip-knee | 12/12 | 2.5 | 22.25 | 0 | 48.4 | ok |
| strapless-sweetheart-flare | 12/12 | 3.5 | 4.0 | 2 | 8.0 | ok |
| halter-v-ankle | 16/16 | 2.4 | 3.25 | 0 | 7.3 | ok |
| boat-shift | 12/12 | 4.3 | 3.75 | 0 | 7.6 | ok |
| short-sleeve-a-line | 22/22 | 3.8 | 6.0 | 2 | 14.7 | ok |
| long-sleeve-flare-ankle | 22/22 | 3.3 | 5.25 | 1 | 13.7 | ok (sleeves to the elbow; to the wrist since B15, see below) |
| tiered-sundress | 24/24 | 3.2 | 5.75 | 0 | 12.8 | ok |
| ruffle-hem-scoop | 20/20 | 3.3 | 6.0 | 0 | 15.0 | ok |
| high-low-v | 16/16 | 2.6 | 5.75 | 0 | 13.9 | ok |
| dirndl-sweetheart | 14/14 | 2.9 | 8.75 | 0 | 28.9 | ok |
| wrap-dress | 16/16 | 3.9 | no | 2 | 76.0 | still moving at 25 s (4 cm/s) |
| side-slit-gown | 16/16 | 2.6 | 5.0 | 0 | 12.3 | ok |
| red-gown | 11/11 | 3.8 | 3.5 | 1 | 8.8 | ok |
| top-cami | 8/8 | 1.6 | 4.0 | 0 | 8.1 | ok |
| top-crop-ruched-bandeau | 2/2 | 0.5 | 4.75 | 2 | 9.3 | slides down: 18 % strain at the hem, the bust covered 4 cm |
| top-tee | 14/14 | 3.0 | 4.5 | 3 | 10.3 | ok |
| skirt-pencil-back-slit | 5/5 | 0.8 | 4.0 | 0 | 7.2 | ok |
| skirt-a-line-midi | 4/4 | 1.3 | 3.5 | 0 | 6.9 | ok |
| skirt-tiered-ankle | 12/12 | 3.9 | 6.25 | 1 | 14.6 | ok |
| skirt-gathered-mini | 8/8 | 4.0 | 3.25 | 0 | 5.8 | ok |

Strain spots count small spots too; the check fails only on spots over 1 % of a piece or past
twice the limit. The check also says when the bust shows (the cloth reaches less than 5 cm over
the bust points beside them) and when a bodice's side seam stands off the body in a fin (2 cm
further than the cloth on both sides of it); `report.json` gives both measures per spec. When
they came in, boat-shift and top-tee showed 3 cm fins under the arms: a shift's bodice spread out
to the hip from the underarm, and its full bust dart folded out at the side seam (see the bodice
block); both pass since. The first run of the bench, before any of these fixes, simulated 18 of
23 and passed 4.

### Wrist-length sleeves on the CPU (29 November 2026)

With the straight-arm draping A-pose and wrist-length sleeves (release `spec-bench`, CPU, 8 s
cap): `long-sleeve-flare-ankle` 22/22, 2.9 mm, at rest 5.0 s, ok; `hoodie-raglan` 22/22, 3.2 mm,
5.0 s, ok; `jumpsuit-zip` 25/25, 5.0 mm, 1.75 s, ok; `cape-stand` 10/10, 3.3 mm, 3.5 s, ok;
`boxer-briefs-pouch` 16/16, 2.9 mm, 2.25 s, ok; `bikini-set` 12/12, 1.7 mm, 1.5 s, ok.
`bomber-cropped-leather` closes 27/27 (4.1 mm, at rest 2.25 s) but its stand collar is strained
9.4 % at the attach, over leather's 8 % (borderline: with the same 25 cm woven cuffs it passed in
an earlier run). `leotard-colorblock` closes 11/11 with nothing inside but is still moving at the
cap (1.0 cm/s on average, up to 10 cm/s at the back); its pattern is unchanged and nothing of it
comes within 7.3 cm of the moved forearms and hands.

### Bodysuit on the CPU (2026-11-29)

`spec-bench` without `--gpu` (CPU VBD, `--profile test`, two Rayon threads, at most 8 simulated
seconds) on the 1.75 m mannequin:

| Spec | Seams closed | Widest gap, mm | At rest, s | Inside body | Check |
|---|---|---|---|---|---|
| leotard, scoop, high leg (no cuts) | 7/7 | 1.8 | 3.0 | 0 | fails: strain 33 % at the front crotch, 29 % at the back hip |
| leotard-colorblock (straight line) | 11/11 | 3.0 | 1.25 | 0 | fails: strain 40–83 % in the white panels near their point at the side seam, 27–31 % at the legs |

Every seam closes and nothing starts in or ends up inside the body, but the check fails on
strain for both. The check's limit (8 %) is a woven's: a stretch bodysuit is cut 6 % smaller
than the body and is meant to stretch onto it, so some of that strain is the design. The panels'
peaks sit at their narrow point, where the shoulder-to-side line meets the side seam at about
17°. The same panel with a line bowed 2 cm toward it was a few millimetres wide near its point,
strained past 1000 % and left its seams 8 mm open. Such lines are now refused, and panels are
meshed twice as fine. Earlier, with the stretch bodysuit cut without the bodice's extra length
from the shoulders and 3.5 cm under the crotch, the top hung 4 cm under the shoulder line and the
crotch strained 45–52 %. Not yet measured: the GPU bench, longer simulations, and how a
leotard's strain compares with a real Lycra garment's.

## GarmentSpec v3: jackets, trousers, jumpsuits, capes

The blueprint is [garment-archetypes-blueprint.md](garment-archetypes-blueprint.md); the code is
`src/garment_spec/outerwear.rs` (jacket, cape, and the bands, hood, cuffs, pockets and zipper they
share) and `src/garment_spec/lower.rs` (trousers, jumpsuit). Each compiles to named polygon
pieces in a `GarmentTemplate` v2, as the other kinds do; no document format changed.

- **Jacket shell.** Two front halves (`bodice-front-right`, `bodice-front-left`, the pattern's
  right being the wearer's left as everywhere here) and a full back (`bodice-back`), drafted at
  the shoulder line with 14 cm of ease at the bust (a jumpsuit's 10 cm, a cape's 20 cm), no
  waist shaping, the side seam straight from the underarm to the hem (to the hip's width, flared
  below it on a coat), and the bodice's extra length from the shoulders. Lengths: `crop` ends at
  the waist (its band on it), `waist`, `hip` (default), and `mini` to `floor` from the dress
  lengths; `length_cm` from the shoulder. `closed` and `zip` sew the centre front shut; `zip`
  also draws a zipper (`TrimKind::Zipper`, through `add_trim`'s engine) down each half's
  `front-center`; `open` leaves it unsewn. `straps: sleeveless` makes a vest (the armholes left
  free; cuffs are then left out with a note). The shell (a jacket's or a jumpsuit's) starts
  wrapped half round the torso (`outerwear::TorsoWrap`): front and back each bent on half an
  elliptical cylinder about the centre line, as draft_garment's skirts start, its half width
  the shoulder joints' and 2 cm, its depth the torso's reach (arms left out) and 3 cm, deepened
  until a quarter of the ellipse is 2 cm longer than the piece's half width (so a front's and the
  back's sides never start overlapping) and until every point of the piece is 2 cm clear of the
  avatar's vertices. Bands sewn to a wrapped piece share its wrap. Started flat in front of and
  behind the body, the shell's underarm corners lay over the slanting upper arms and front and
  back closed through them.
- **Set-in sleeves** are the dress's: a cap eased into each armhole, wrapped round the arm, long
  ones running to 2 cm above the wrist with their cuff and narrowing to it. A jacket's or jumpsuit's sleeve is 0.34 × the
  height scale + 6 cm across (40 cm on the 1.75 m mannequin): at 36 cm the tube wrapped over the
  slanting upper arm closed under it on one side only. With rib cuffs the sleeve is shortened by
  the cuff (on a short arm the cuff gives up depth, down to 2 cm) and the cuff starts in the
  sleeve's own wrap below its hem, so the sleeve's clearance check covers both.
- **Raglan sleeves.** The shell's neckline is split at 80 % (front) and 70 % (back) of its
  length from the centre and a straight `raglan-right`/`raglan-left` runs from there to the
  underarm, replacing the shoulder and armhole; no shoulder seam. The sleeve's top is the two
  neck portions cut away (`neck-front`, `neck-back`), and its diagonals reach underarm points
  placed so each is exactly as long as the shell's (`allow_ease: false`, equal to 1e-8). The
  sleeve is as wide as a set-in jacket sleeve at the underarm (and at least a third of the bust),
  its hem round the wrist with ease as a long set-in sleeve's but at least 0.70 of the width
  (at most 0.85; 0.9 short): started over the arm, the hem's front and back edges must hang
  below the forearm for the underarm seam to close under it. Cut 23 cm round (0.58 of the
  hoodie's 40 cm) they started level with the forearm on either side of it and the seam stayed
  7 cm open there; at 0.65 and 0.75 it closed within a tenth of a second. Below the underarm, a long sleeve and its cuff run down the straight arm to 2 cm above
  the wrist, measured from where the underarm corner sits on the arm (level with the shell's),
  the cuff giving up depth down to 2 cm first; short ones stop by the upper arm, as before. A
  long sleeve's ellipse narrows down the sleeve (`taper_per_m`) so that at the cuff's foot the
  hem's half still takes the quarter ellipse with 3 cm to hang below the forearm's sides. The sleeve
  starts wrapped over the upper arm (`raglan_placement`): its frame's y down the arm, half an
  ellipse about the centre of its width over the arm and the rest of the width hanging straight
  down in front of and behind it, its underarm corners level with the shell's; of the ellipses
  and lifts off the arm's axis that keep it (and its cuff) 3 cm clear of the avatar's vertices,
  the least lift, then the narrowest, then the shallowest. Started flat beside the arm hanging
  straight down, its hem began by the wrist and its underarm caught on the elbow; started flat
  over the arm, its underarm seam closed across the top of the arm.
- **Bands.** Straight strips: rib cuffs 0.90 of the sleeve's hem from a knit (`jersey`,
  `stretch`; at 0.85 a jersey hoodie's cuffs were stretched 17.8 %, past jersey's 16 % limit)
  and as long as the hem, not eased, from a woven (gathered to 0.85, a leather cuff was smaller
  than the arm near the elbow and could not close round it), 5.5 cm deep; a rib hem
  band 0.90 of the hem and 5.5 cm, a rib neck band 0.92 of the neckline and 2.8 cm, a stand
  collar 1.0 and 3.6 cm, a jacket's waistband 1.0 and 4 cm (all depths scaled with height).
  One band per front half and one for the back; each starts a centimetre from its edge in that
  piece's plane and is sewn to it with ease (a rib, or any band on a curved edge); the bands'
  ends are sewn to each other at the sides (or shoulders), and at the centre front unless the
  front is open. With raglan sleeves the back neck band also runs over both sleeves' tops. The
  ribs are cut from the garment's own fabric: a rib label does not give them a knit's
  calibrated elasticity.
- **Hood.** Two side panels, each its side's neckline long (centre front to centre back,
  sleeve tops included on a raglan) at the base, 30 cm high (scaled; the blueprint's 20 cm left
  no room for the head), its crown curved out behind; the crowns are sewn to each other
  (mirror images, `allow_ease: false`), each base to its neckline with ease, the face edges free.
  Each starts flat beside the head, turned a quarter about the vertical with its face edge
  forward, its base level with the neckline's top over the shoulders and centred front to back
  on the head, 3 cm clear of the avatar: the crown closes over the head. Started flat behind the
  head, a base's front end had to come round the neck while the fronts' neckline was dragged
  back to it.
- **Pockets.** `patch` (14 × 15 cm) and `cargo` (16 × 19 cm) on a jacket's fronts, low above the
  hem; on trousers `cargo` (14 × 19 cm) over each front thigh halfway between the crotch and the
  knee, 3 cm from the outseam where the leg is narrowest beside it (the pocket's bottom; left
  out with a note on trousers too short for it), and `patch` on the seat. Nearer the outseam a
  cargo pocket strained past cotton's 8 % where the leg curves round to the seam; 16 cm wide,
  its inner edge lay over the front of the thigh, where the leg presses on it, and its stitching
  shook (still moving after 14 simulated seconds). They are stitched on
  three sides through `add_detail`'s patch-pocket engine (an internal stitching line on the host)
  and laid flat 8 mm outside it; pieces it makes are named "Patch pocket", "Cargo pocket" and so
  on, with the engine's ids.
- **Trousers.** Four leg panels (`front-right`, `front-left`, `back-right`, `back-left`; the
  `-right` pair covers the wearer's left leg) from the waist down: a quarter of the waist with
  2.5 cm of ease, of the hip with 4.5 cm, the crotch 1.5 cm under where the legs part, front and
  back crotch extensions of a sixteenth and a tenth of the hip with ease (draft_garment's
  trousers' proportions), a cubic J from the hip down to each crotch fork, the back's centre 2.5 cm
  higher at the waist. The outseam is straight from the waist to the hip and on to the hem, the
  inseam straight from the fork; both are cut where the length falls (`mini` 9 cm below the
  crotch, `knee`, `midi`, `ankle` by default; `length_cm` from the waist). The back's outseam is
  the front's and its inseam the front's moved over by its longer crotch, so inseams and outseams
  are exactly equal front to back; the fronts (and the backs) are mirror images, so the centre and
  crotch seams are too (all `allow_ease: false`). `hem_band: waistband` adds an interfaced front
  and back waistband across both legs' waists (the legs start that much lower); cargo trousers
  are cut wider at the hem. Where the waist with its ease is wider than the hip (a heavy or
  apple-shaped body) the outseam runs straight down from the waist past the hip, as wide as the
  waist, with a note; such trousers were refused before ("The waist is wider than the hip").
  The panels start flat in front of and behind the legs, 3 cm clear of
  every vertex of the avatar in their height and width (the dress's planes without vertices),
  each crotch fork 1.5 cm off the centre line.
- **Jumpsuit.** With `short_sleeves`, `long_sleeves` or `wide_straps`: a jacket's shell to the
  waist (a zip or closed front; `open` is zipped instead, with a note) whose hem halves are sewn
  to the four legs' waists, each exactly as wide (`allow_ease: false`), the legs starting a
  centimetre under it. Sleeveless (the default, and `overalls`): bib overalls, the trousers with
  a bib on the fronts' waist from the waist to 4 cm over the bust, two 3.2 cm straps standing up
  from its corners, sewn there and, at their far ends, to a 3.2 cm stretch of each back's waist
  10 cm from the centre; a bib pocket with any `pockets`. A jumpsuit has no separate waistband.
- **Cape.** The shell without sleeves or armholes, its shoulder line raised 2.5 cm over the
  avatar's and running on 8 cm past the shoulder point, then straight down the side to a hem
  wide enough that the line stays 3 cm outside every vertex of the arms and hands all the way
  down (on MakeHuman's source pose the bent forearms reached forward to the hands: with the hem
  only as wide as the arms' widest, front and back closed round a forearm and snagged on it). Front and back are
  sewn along the shoulder and down the side to the hem; the front is left open (`closed` or
  `zip` sew it) below a clasp at the throat, its front edges' top 3 cm sewn (`front-clasp`):
  open to the neck, a cape whose sides close outside the arms slid back off the shoulders to the
  floor. The pieces start flat in front of and behind everything the avatar has from the hem to
  30 cm over the shoulder line. A `stand` or `band_rib` collar or a `hood` go on as on a
  jacket.

What is not built yet: tailored two-piece sleeves and kimono sleeves (lapels, single- and
double-breasted fronts, welt pockets and a belt are, see Tailored coats; the corset has had its own
block since 25 December 2026, see Corsets); cuffed shirt sleeves with plackets; trouser darts, a fly, belt loops
and a separate jumpsuit waistband; style cuts on the v3 kinds. Rib bands are the garment's fabric,
not a calibrated rib knit. The hood's height and the raglan's width are proportions of the
body's height, not head or arm measurements, which `Body` does not have. The starting wraps
(shell, raglan sleeves, hood) are measured against the avatar's vertices when they are given;
without them the shell's comes from the body's measured reach and the raglan's and the hood's
from proportions of its height.

### v3 on the CPU (29 November 2026)

`tests/garment_spec_v3.rs` builds every v3 bench spec on the 1.75 m mannequin and on the
mannequin reshaped to 161 cm, checks that it compiles, that its sewing audit is valid with no
length mismatch on a seam not allowed to ease, that it starts clear of the avatar
(`check_vbd_initialization`), and that four CPU VBD steps keep it finite while the widest seam
gap shrinks; it drapes the bomber and the raglan hoodie on the CPU for 0.3 simulated seconds and
asserts that every seam is under 1 cm and no cloth is inside the body. The drape on the CPU
(`spec-bench` without `--gpu`, release build, two Rayon threads, at most 8 simulated seconds,
1.75 m mannequin), first as the v3 kinds were merged, then with the starts and drafting values
described above (branch `t3/outerwear-drape-polish`):

| Spec | Seams closed | Widest gap, mm | At rest, s | Inside body | Wall, s | Check |
|---|---|---|---|---|---|---|
| bomber-cropped-leather, before | 15/27 | 91.9 | 5.75 | 0 | 134.7 | fails: the sleeves' underarm and the side seams stay 8–9 cm open |
| bomber-cropped-leather, after | 27/27 | 3.3 | 1.5 | 0 | 35.1 | ok |
| hoodie-raglan, before | 10/22 | 94.0 | no (8 s) | 0 | 351.6 | fails: side and raglan seams stay about 9 cm open |
| hoodie-raglan, after | 22/22 | 3.4 | 3.25 | 0 | 122.8 | ok |
| trousers-cargo, before | 12/12 | 3.1 | 4.5 | 0 | 252.8 | fails only on one small spot: 8.8 % strain over 1.0 % of a cargo pocket (limit 8 % for cotton) |
| trousers-cargo, after | 12/12 | 3.5 | 4.75 | 0 | 261.9 | ok |
| jumpsuit-zip, before | 17/25 | 92.8 | 3.25 | 0 | 233.1 | fails: the sleeves' underarm and the side seams stay 8–9 cm open |
| jumpsuit-zip, after | 24/25 | 7.8 | 1.75 | 0 | 123.2 | fails: the right shoulder seam's neck end is 7.8 mm open (closed is under 6 mm), 42.8 % strain at the back's corner there |
| cape-stand, before | 7/9 | 76.7 | 3.0 | 0 | 149.8 | fails: the side seams (shoulder line run down to the hem) stay 7.7 cm open |
| cape-stand, after | 10/10 | 3.0 | 3.75 | 0 | 169.1 | fails on one spot: 16.6 % strain at the back's right neck corner (0.0 % of the piece over 8 %; a spot at twice the limit counts) |
| leotard-colorblock (line bowed −5 cm) | 11/11 | 3.1 | 7.0 | 0 | 306.0 | ok, as before |

Before, the jackets', the jumpsuit's and the cape's side and underarm seams came to rest about an
arm's thickness apart. Probed seam by seam, every open seam of the bomber and the jumpsuit met at
the underarm corner, which started at the chest's width a few centimetres under the armpit,
inside the outline of the mannequin's slanting upper arm; front and back closed through the arm
and snagged on it (a v1 top with long denim sleeves did the same on one side, so it was the
geometry, not the fabric). The cape's side seams closed round the (then bent) forearms. Each fix above
was tried on the bench before it was kept; the outcome of a sleeve's underarm is decided in the
first tenth of a simulated second, so short runs told them apart. With 36 cm sleeves the
jumpsuit closed one underarm and not the other, the solver's order choosing which; with 40 cm
both close.

What is left: the jumpsuit's right shoulder seam and the cape's back, both at the back piece's
right neck corner, where the shoulder seam's end meets the neckline. The corner is one small
triangle of the back's mesh on one side and a sliver on the other (the outline is mirror
symmetric; the meshes are not), and the side that fails carries the garment's weight there: the
jumpsuit's whole denim body hangs from its shoulders with no neck band to hold the neckline (the
bomber, with the same shell and a band, closes both). The jumpsuit's gap was still closing
(20 mm at 0.1 s, 10.6 mm at 1 s) when it came to rest; lowering the shell's start by 3 or 5 cm
opened it further (12 and 10 mm). Both are reported as they stand.
The leotard row is the bench spec run alone on the same settings with the drafting values now in
the code (the full bench run that started it was stopped at its 30-minute limit before writing
it); `tests/garment_spec_v3.rs` drapes it again on the CPU and asserts the check passes.

Before this branch the leotard with a straight line (`to_t` 0.7, no `curve_cm`) failed at 40–83 %
in its white panels near their point on the side seam: the line met the side seam at about 19°.
Bowing it 5 cm toward the middle widened that angle; a 1.5 cm deeper armhole and 7.5 cm under the
crotch (6 cm before) took the remaining armpit strain in the small panels from 40–48 % to 28–32 %
and the crotch out of the most strained spots (32.6 % before, now under 25 %).

## Corsets (25 December 2026)

`kind: corset` (`src/garment_spec/corset.rs`, the gusseted blocks in `corset_gusset.rs`, the
stays in `stays.rs`) drafts a historical corset or stays from the avatar's own
measurements: eighteen blocks from the two volumes and five from Powell's *Lingerie Design* (the table below; the bras from the same book are under Lingerie), the `corset_1860` (also written
`1860` or `closed_front`) by default, a ten-panel closed-front corset of the 1860s with a wooden busk
and a laced back, cotton corded. The method is
Mandy Barrington's (*Stays and Corsets: Historical Patterns Translated for the Modern Body*, Focal Press
2016, and *Volume 2*, Routledge 2019), re-expressed in original code: the gores' widths are held as
shares of the body's girth at the bust, waist and hip lines, **taken in** as the blocks take a body in
(2 cm at the bust and the hip, 5 cm at the waist on a 1.75 m body, scaled with height; `waist_reduction_cm`
replaces the waist's), and nothing is copied from the books (they give the widths in centimetres for each
size; the shares hold to a percent or so across every size). The blueprint's earlier sketch of a corset
(`cathrin`-motivated, six princess panels) is superseded by this block.

![The 1860 closed-front corset's gores as drafted for the 1.75 m mannequin, laid out as cut
](images/corsets/corset-1860.svg)

Each block's pattern is kept in `docs/images/corsets/` as `corset-<block>.svg` beside the block
draped on the mannequin (`tests/garment_spec_corset.rs`, `write_every_block`, ignored), to show one
against another.

| Block (`corset`) | Also read as | Panels | Measured at | Taken in (bust, waist, hip) | Source |
|---|---|---|---|---|---|
| `corset_1860` | `1860`, `closed_front` | 10 | bust, waist, lower mid-hip | 2, 5, 2 cm | Vol. 1 |
| `corset_1830` | `1830`, `corded` | 8 | bust, waist, lower mid-hip | 2, 5, 0 cm | Vol. 2 |
| `corset_1890_riding` | `riding` | 14 | under-bust, waist, high mid-hip | 2, 5, 0 cm | Vol. 1 |
| `corset_1890_wasp` | `wasp`, `wasp_waist` | 14 | bust, waist, lower mid-hip | 2, 5, 2 cm | Vol. 1 |
| `corset_1890_black` | `1890_black` | 8 | bust, waist, hip | 2, 5, 0 cm | Vol. 2 |
| `corset_1890_bridal` | `bridal` | 12 | bust, waist, lower mid-hip | 2, 5, 2 cm | Vol. 2 |
| `corset_1905_plunge` | `plunge`, `1905` | 8 | bust, waist, lower mid-hip | 2, 5, 2 cm; the fronts 2 cm apart at the bust | Vol. 2 |
| `corset_1915_skirted` | `skirted`, `1915` | 14 | bust, waist, hip | 3, 5, 0 cm | Vol. 2 |
| `corset_1820` | `1820`, `gusseted` | 10 (a back and a front a side, two bust gussets, a hip gusset) | bust, waist, hip | 1, 2, 0 cm, with 3.5 cm of room at the bust and 2.5 at the hip | Vol. 1 |
| `corset_1875` | `1875`, `quilted` | 12 (as the 1820, and a front hip gusset) | bust, waist, hip | 2, 5, 2 cm, with 2 cm of room at the hip | Vol. 1 |
| `stays_1598` | `1598`, `pair_of_bodies` | 4 and 2 straps | underarm, waist | 2, 5 cm | Vol. 2 |
| `stays_1680` | `1680`, `cream_silk` | 6 and 2 straps | underarm, waist | 2, 5 cm | Vol. 2 |
| `stays_1735` | `1735`, `corset_bodice` | 8, a stomacher and 2 straps | underarm, waist | 2, 5 cm | Vol. 1 |
| `stays_1760_brocade` | `1760_brocade`, `brocade` | 6 and 2 straps | underarm, waist | 2, 5 cm | Vol. 2 |
| `stays_1760_strapless` | `1760_strapless`, `strapless` | 10 | underarm, waist | 2, 5 cm | Vol. 2 |
| `stays_1776` | `1776`, `half_boned` | 4 and 2 straps | underarm, waist | 2, 5 cm | Vol. 1 |
| `stays_1785` | `1785`, `chertsey` | 8 and 2 straps | underarm, waist | 2, 5 cm | Vol. 1 |
| `stays_1793` | `1793`, `short_stays` | 6 and 2 straps | bust, waist | 2, 5 cm | Vol. 1 |
| `waspie` | `waist_cincher` | 12 | under-bust, waist, high mid-hip | 2, 5, 2 cm | Powell, *Lingerie Design* (see [Lingerie](#lingerie-the-underwired-bra-26-december-2026)) |
| `corset_1900_sbend` | `sbend`, `s_bend`, `1900` | 14 | bust, waist, hip | 2, 5, 2 cm | Powell (see Lingerie) |
| `corset_1900_sbend_dress` | `sbend_dress`, `corset_dress` | 14 | bust, waist, hip; skirted a drop below the hip | 2, 5, 2 cm | Powell (see Lingerie) |
| `corset_1900_sbend_crotch` | `sbend_crotch`, `corset_with_crotch` | 14 and briefs | bust, waist, hip | 2, 5, 2 cm | Powell (see Lingerie) |
| `corset_shoulders` | `corset_with_shoulders`, `new_look` | 8, straps | bust, waist; to the hip | 2, 5 cm | Powell (see Lingerie), on the stays engine |

The first eight are gored corsets built the same way from a block table (`Style` in `corset.rs`): the
rows they measure on (the under-bust line is halfway from the bust to the waist, the mid-hip
halfway from the waist to the hip, the lower mid-hip three quarters of the way, the high mid-hip
2 cm above the mid-hip, as the books set them on the basic block), each gore's share of the half
girth at each row, how each gore sits about its guide line (the books distribute a width "two
thirds to the left of line A"; the 1830's third gore lies left of its line at the waist and right
of it at the hip, a sheared panel), and where each gore's top and bottom corners lie: so many
centimetres beyond a row, a share of the way to the bust or the hip line, above the waist (the
1905's plunge, halfway from the waist to the bust less 1 cm), toward the underarm (the 1830's and
the 1890s' high backs: the books' basic-block bust line lies at the underarm, their point-to-point
line at the bust), or below the hip as a share of the waist-to-hip drop (the 1915's skirt reaches a
whole drop below it, the books' "above knee line", and falls straight from the hip rather than
flaring along the gore's edge). Where a top or bottom corner lies inside the rows (the 1905's
front, whose top is below the bust; the 1830's and 1860's gores that end at the hip row) the row
corner is left out of the outline. A top asked for above the underarm is kept only within 6 cm of
the centre lines; at the sides, where the A-pose arms hang close beside the torso, the tops are
held under the arm and no more than 1 cm over the bust (equalising may still raise them 2 cm).
The 1830's straps, the 1915's suspenders and its front slit (sewn to the waist only, the front
seam gaped 3 cm and the skirt slid 8 cm, so it is sewn whole) are not built, and the answer says so.

![The laced 1860 corset draped on the mannequin reshaped to the corset's own girths (65 cm waist, 84 cm bust), from the avatar's left front
](images/corsets/corset-1860-on-the-mannequin-three_quarter_left.png)

![The same drape from the back: the eyelets and the cord laced spirally down the centre back
](images/corsets/corset-1860-on-the-mannequin-back.png)

![The 1890 wasp-waist corset on the reshaped mannequin
](images/corsets/corset-1890-wasp-on-the-mannequin-three_quarter_left.png)

![The 1915 deep skirted corset on the reshaped mannequin
](images/corsets/corset-1915-skirted-on-the-mannequin-three_quarter_left.png)

![The 1776 half-boned stays on the reshaped mannequin: straps over the shoulders, tabs spreading over the hips, the back laced
](images/corsets/stays-1776-on-the-mannequin-three_quarter_left.png)

![The 1680–1700 cream silk corset bodice from the back: the narrow laced back and the side panel's long tabs
](images/corsets/stays-1680-on-the-mannequin-back.png)

Every block draped is kept beside its pattern (`write_every_block`, ignored): a three-quarter view
and the back of each, and the 1860's draped mesh as an OBJ. The
pictures are the headless software rasterizer's, flat-shaded and orthographic; the pale lines down
the gores are the seams' few millimetres still open, with the avatar showing through.

- **Gores.** Five gores a side (`panel-1-right`… `panel-5-right`, the centre back to the centre front,
  and their `-left` mirrors), laid out on a frame as wide as the widest half-girth (the hip): the back
  gore against the centre back, the front gore against the centre front, the others centred on their own
  vertical lines, the middle one on the frame's centre and the rest evenly between their neighbours'
  inner waist corners. Each is a wedge, wide at the bust and the hip and narrow at the waist (the 1860
  block's front gores narrow again below the waist), so neighbouring gores do not touch in the flat and
  the waist line is spread across the frame: cut apart like this, sewn they bow opposite ways and the
  seams curve in space, which is the corset's three-dimensional shape (the trick of a cup made from
  gores, as the underwear's pouch). The gores' top corners start 0.5 cm above the fullest bust and
  their bottom corners where the block sets them (the front's to the hip line, the back's a little below
  its own hip line); the edges run straight between the stations, and neighbouring edges are made
  **exactly** as long above and below the waist corner by lengthening the shorter at its top corner (never
  more than 2 cm above the bust, as the arm hangs close beside the torso there) and the rest of the way
  at its bottom corner, as the books "transfer" a measurement from one panel to the next. The top and
  bottom edges are shallow cubics bowing 4 mm. The centre back is left unsewn; the centre front is sewn
  shut (`busk`).
- **Channels and the lacing.** Each gore carries a bone channel down its middle and its waist line as
  internal lines; the centre-back gores carry a 1 cm eyelet channel at the edge with an `eyelets` line
  through the eyelet positions, the front gores a `busk` channel line. **The back is laced shut** with a
  [lacing](lacing.md) (`back-lacing`): one cord through the eyelets (every 2.5 cm down the back from 3 cm
  under the top edge, 5 mm in from each centre-back edge, so every eyelet is a mesh vertex) laced
  spirally, a bar straight across at each pair and a diagonal up to the next, tied with just the cord
  each stretch needs when the two centre-back edges touch (1 cm across the rows, the pitch along), the
  cord 5000 N/m per stretch. The bars hold the back shut pair by pair; the cord pulls only as the back
  opens further, so the corset is a closed tube; untie the lace (Lace mode, or `tied: false`) to open it.
  Without the lacing the start, bent round the body, is a sheet that flattens out and slides off the body
  (observed: with the back open, the centre-back gore swung round to the side within a second and the
  corset fell in front of the avatar). Laced criss-cross instead (two strands of diagonals and no bars,
  the helper's default for a boot or a bodice), the lower back, where the edge curls round the hip, opened
  to 20 mm with every diagonal at its rest length: a diagonal's cord spans the pitch along the edge as
  well as the gap across it, and a curled edge shortens the chord it spans. Not kept for the corset.
- **Gusseted blocks (`corset_gusset.rs`).** The 1820 and the 1875 have a back and a front panel a
  side, shaped not by seams but by gussets set into slits: a panel is cut with a narrow slit (1 cm
  wide at its base, a little wider at the measurement row, running on to the edge) and the gusset
  is a wedge as wide at the row as its table says, its sides exactly as long as the slit's; sewn,
  the slit opens to take it. Two bust gussets a side rise from the under-bust line to the top edge
  (the 1875's widths are calculated, as the book does, from the front's waist and what the half
  bust leaves), a hip gusset drops from the waist to the hem in the back's parallel-sided slit,
  and the 1875 has a front hip gusset, a wedge between the back and the front from the waist down.
  The side seam's two edges are made exactly as long on the outlines as built. The top edge runs
  under the arms above the bust line, and a figure whose chest there is larger than its bust (the
  mannequin's is 3 cm larger: a small bust on a broad ribcage) would have the top, cut to the bust,
  tight there: the side tops move apart to cut the top to the girth at their height when that is
  larger (`Body::girth_at`). The block's bust and hip reductions scale with the waist reduction
  asked for, so `waist_reduction_cm: 0` cuts the corset to all three of the body's girths. The
  gussets start over their slits on outer rings (the bust gussets on the base ring enlarged by
  their gap all round, since an outer ring only deeper would touch the front's at the body's side,
  where a slit may lie; two over neighbouring slits that overlap in the flat take the next ring;
  one that would cross a centre line starts a gap short of it), the 1875's front hip gusset in the
  gap between the panels' side edges on the first outer ring, fitted band by band down its height.
  Not built: the 1820's straps, the 1875's cording and quilting (the panels are stiffened as
  interfaced cloth); the answer says so.
- **Stays (`stays.rs`, 26 December).** The eight stays and corset bodices of 1598 to 1793 are cut on
  the books' female basic block: a back panel laced at the centre back, a front panel, up to three
  panels between, straps over the shoulders and tabs below the waist that spread over the hips. The
  panels' widths are shares of the reduced half girths on the block's bust line and the waist; the
  block's lines are the avatar's: its "bust line" is the underarm, the across-back line halfway from
  the nape (the shoulder line beside the neck) to it, the shoulder line halfway again less 2 cm, the
  across-chest line a tenth of the nape-to-waist above the underarm, and the hip lines divide the
  waist-to-hip drop. The 1793's widths are laid on the fullest bust (its point-to-point line). A
  block's top widths are laid on the bust girth, or on the chest at the underarm where that is
  larger (the mannequin's is), so the top is not cut tight. Each block's table (`StaysStyle`) gives,
  beyond the shares, its panels' top and hem corner heights on those lines, their bows, how many
  tabs each hem is cut into, the back's neck edge, shoulder point and strap seat, the front's strap
  point, landing and neckline, whether the front is sewn or laced (the 1735 over a stomacher held
  2 × its share apart, the 1793 2 cm apart at the top closing to the waist) and the straps' width.
  Neighbouring edges are made exactly as long above the waist (the longer side's top corner comes
  down its edge, through its row corner if it must; the shorter's goes up, never into the arm);
  below it the seams run on only where neither panel has tabs. Tabs are grown on (the 1598's are
  sewn on in the book), separated by 6 mm slits from 8 mm under the waist, the hem flaring 15 % of
  its depth beyond the waist corners. Corners near the body's side are held under the arm, and a
  panel across the side dips under it. Straps are straight strips as wide as the back's seat, as
  long as the path over the avatar's shoulder (rays from behind, above and in front at the strap's
  distance from the neck, plus 2 cm), sewn to the seat and to the front's landing; they are not
  stiffened. **The start:** a corset's ring cannot hold cloth that rises above the armpit beside
  the arm, so the backs and fronts start as the bodice does, flat sheets 3 cm behind and in front
  of the body (pushed out until every point clears the surface, arms included, the halves and
  neighbours a layer apart; a right front is turned about the vertical so its frame runs from the
  centre front outward, and a left piece is the same outline placed the other way), the straps
  flat above the shoulders, and the side panels (within a third of the half girth of the body's
  side) bent round the side on the ring as the gores are; the sheets start outside the ring where
  it reaches behind or in front of them. Not built: the 1598's shaped bust bones, the 1680's,
  1735's, 1760s' and 1793's full boning (the panels are stiffened as interfaced cloth), the
  1760 brocade's grown-on straps (cut separately here), the 1785's stepped back panel and
  decorative front lacing, the 1776's and 1785's diagonal bones; the 1735's stomacher is tacked to
  the fronts' top corners and lies over the lacing rather than behind it.
- **Reduction and the avatar.** The avatar mesh does not compress: a corset cut 5 cm under the waist
  closes only on an avatar reshaped to the corseted girths, and the answer says so (a 65 cm waist and an
  84 cm bust for the 1.75 m mannequin; `waist_reduction_cm: 0` cuts it to the body's own waist instead).
- **Start.** Every gore is interfaced (`strengthened_panels`, ten times stiffer: the stand-in for bones
  and cording, so the gores hold their shape) and starts bent round the body on one elliptical ring
  about the centre line, from the centre back round past the side to the centre front, both halves on it
  (the left half's mirrored points walk the other way round). The ring is as wide as the torso's side
  plus 4 mm where the ring must pass between the torso and the arms (from the side tops' height up to
  the top, the side found by rays cast through the avatar's surface from the centre line; below, a
  wider body, a wide waist beside the elbow or the hips, is cleared by the ring's flare, not its
  width), and as deep as half the body's reach plus 8 mm. On that width the clear ring that costs the
  cloth the least travel is taken, searching depth (the front and back move out: a full bust needs it)
  against a flare toward the hem of up to 9 cm (the hem widens all round: the hips, and the thighs
  spread in the A-pose under a skirt, need it; 1 cm of flare counts as 1.5 cm of depth), and only when
  nothing on that width clears is the ring widened a step; a ring must also be at least as long round
  as the frame is wide, or a half's pieces would run on flat past the centre front into the other
  half's. **Clear** means every sample point of every piece, on the ring it actually starts on, lies
  at least 4 mm off the avatar's surface, measured exactly against the mesh (`MeshCollider`, arms
  included: the armpit gap is a few millimetres wide, and a test against the vertices alone let a
  ring pass between them through the faces). The ring starts further behind the back the deeper it
  is (12 cm per metre of depth), since an ellipse curves forward along a flat back faster than the
  back does. Neighbouring gores overlap where they lie from the centre back, so they start on rings
  12 mm apart, alternately, the left half one ring further out; an outer ring is concentric with the
  base ring, as wide as it at the top and a gap wider at the hem, and a piece whose top lies below
  the frame's starts where its ring has already grown. The side tops are capped at the arm-free
  height: 1 cm under the underarm, and lower where the arms still hang within 3.5 cm of the torso's
  side there (rays again), room for a side seam's two edges and a gusset's outer ring between them.
  The ring is a tenth to a fifth larger round than the sewn corset (a body is not an ellipse), and
  the seams close it onto the body. `Body` carries the surface it was measured from (`surface`) for
  these tests.
- **Measured (`tests/garment_spec_corset.rs`, CPU, 24 iterations, 1.75 m mannequin):** on the mannequin
  reshaped to a 65 cm waist and 84 cm bust the 1860 corset rests after 1.25 simulated seconds where it was
  drafted (mean height within 3 cm), every sewn seam closed to 4.6 mm and no cloth in the body; the
  laced back rests 10 mm open on average across its pairs of eyelets (the two rows 1 cm apart, the edges
  meeting), the cord pulling 7 N at most, and no strain spot (with tacks in place of the lace, before 25
  December, the eyelets' triangles strained 35 %). On the mannequin as it is the cord pulls 17 N and the
  back stays 11 mm open while the gore seams and the busk open to 9 mm: the body does not give, so the
  cord carries the 5 cm reduction and the seams take the strain; the reduction is not lost. The check reports "the
  bust shows" on the reshaped body (the cloth reaches 3 cm over the bust point where the check wants 5 for
  a bodice): the 1860 top edge rides just over the bust.
- **Every block, measured (`every_block_compiles_is_sewn_cleanly_and_starts_clear`,
  `every_block_drapes_laced_shut_on_the_mannequin`):** each block compiles on the mannequin and the
  161 cm reshape, passes the sewing audit with a seam between neighbouring gores and the busk, all
  exactly equal and none eased, starts clear of the avatar and sums to the reduced half waist. Cut
  to the mannequin's own waist and draped with the editor's step (dt 1/60, 16 iterations) for
  2.5 s, every block rests within 4 cm of where it was drafted (the riding corset 3.9 cm down, the
  rest under 3 cm), its laced back 10.5–11.5 mm open on average (the rows of eyelets 1 cm apart),
  the cord pulling 6–22 N at most, no cloth in the body, and its seams close to 5–7 mm but for the
  1830's sheared third gore (11.9 mm) and the 1905's small back gore beside its wide second
  (13.8 mm). The gusseted blocks (26 December): the 1820's seams close to 8.7 mm and it slides
  5.3 cm down (a strapped design built without its straps, its top cut 7 cm over the bust line,
  above the mannequin's armpit; the limit for it is 6 cm); the 1875's close to 3–4 mm along the
  side seam but its two corners open, the top one under the arm to 15.7 mm (the limit for the
  gusseted blocks is 20 mm): the seam joins the back's straight edge to a front edge leaning 4 cm
  to the waist, and the seam's end carries the top edge's pull (widening the top brought it from
  18 to 14–16 mm; sliding the pieces round the ring to start the seam nearly shut, or lowering the
  side tops, did not close it). A plain ring could not start the 1915's skirt
  clear of the legs, spread in the A-pose, so a ring may flare up to 9 cm toward the hem when it
  must.
- **The stays, measured (26 December, cut to the mannequin's own girths, 2.5 s):** all eight
  compile on both avatars, sew cleanly, start clear and drape; their widest seam gaps are 15–30 mm,
  at the ends of the seams by the shoulders and armholes (the 1760 strapless's side-back seam, on
  the shoulder blades, 30 mm; the 1598's and 1776's under 15 mm) and the straps' seams 5–20 mm;
  they settle 2–6 cm as the straps take up; the backs rest 10–12 mm open and the cords pull 10–42 N
  (the 1793's front lace the most). The limits for the stays are 30 mm and 7 cm.
- **Across the body's shapes (`every_block_drafts_across_the_size_range`, 26 December):** all
  eighteen blocks drafted on the mannequin reshaped to six figures (80/62/84 cm at 1.55 m, 94/76/100 at
  1.68, 112/94/118 at 1.75, 124/104/130 at 1.90, an apple 102/98/100 at 1.70 and a pear 86/70/112
  at 1.65) compile, pass the sewing audit with every seam exactly equal, start clear of the avatar
  (the OGC initial-intersection check) and sum to the reduced half waist at the waist line. What
  it took: the exact surface test (a 1.55 m figure's arm lay 5.7 mm from the ring's vertices and
  through its faces), the torso's width by rays (the apple's waist beside its elbow was classed as
  arm by the vertex test, and no ring fitted), the ring at least as long as the frame (the pear's
  frame is its half hip, and on a ring sized to its ribs the fronts ran past the centre front into
  each other), the cheapest of depth and flare (the large figure's riding corset took a 43 cm deep
  ring where 9 cm of flare served), the hand counted as arm and the piece's own ring tested (a
  piece whose top lies below the frame's was tested a gap too large).
- **Limits.** The stays' straps are straight strips sewn at both ends (the books tie them), their
  tabs grown on, their stiffening the interfacing; the 1735's stomacher lies over the lacing.
  The corset is not among `evals/garment-specs/bench.json`'s specs: `tests/crossing_lines.rs` pins
  that set's count and (on Linux) its meshes, and the corset's gores, whose waist line crosses
  their bone and eyelet channels, mesh on the crossing-lines path rather than the plain one that
  set guards. Ending the waist line short of each channel puts them on the plain path but moves
  the mesh vertices along the waist, and with them the drape (a seam then stayed 11 mm open and
  the corset slid 3 cm): the crossing lines are kept.
  Bones are stood in for by the interfacing and drawn as channels only; the lacing cord keeps the
  length it was tied with between each pair of eyelets (it does not slide through them). The ring start is loose and relies on the lacing to hold the tube shut; the side tops start a few
  millimetres from the upper arms' inner surfaces (the A-pose arms hang close beside the torso just
  above the bust). The gusseted blocks' side seam opens 14–16 mm at its top corner (above). The corset's lacing is built in its compiler from the eyelet
  positions; the general helper (`LaceEdges`, and the Lace mode's click-through-the-eyelets) is in
  [lacing](lacing.md).

## Polos and shirts (Pattern Compiler P1, 30 November 2026)

`kind: polo` (`src/garment_spec/polo.rs`) is a top's block (the bodice front and back to the
hip, plain, hanging straight from the underarm unless `silhouette: fitted`; set-in sleeves)
finished by three operators of its own. `polo` and `polo_shirt` fill in a ribbed collar, a
placket, short sleeves with ribbed arm bands and jersey; `shirt` and `button_up` a shirt collar,
a front buttoned to the hem, long sleeves and cotton (and the summary says "shirt"). Necklines
other than round or V are drawn round, with a note; a round one drops 4.5 cm (scaled) at the
centre front unless `neckline_depth_cm` says otherwise, as a collar band needs (on the dress's
7.5 cm the straight rib collar was pulled down into the U and its seam stayed a centimetre
open). The neckline is widened (its neck points
moved out 2 mm at a time) until it is at least `Body::neck_girth` (the neck's section 3 cm over
the shoulder line) + 10 cm round: on the 180 cm muscular man the drafted neckline was no longer
than his neck, and the collar sewn to it held the neck of the shirt stretched 60 % round it.

- **Placket** (`front_opening: placket`). A slit is cut down the centre front of `bodice-front`
  from the neckline: the neckline's two halves are cut at ± half the placket's width (de
  Casteljau on their curves) and the outline closes through `slit-left`, `slit-base` and
  `slit-right`. `placket-over` (layer 1, started 1.2 cm in front of the front) is sewn to
  `slit-right` (the wearer's left, as a man's polo laps) and `placket-under` (layer 0, 6 mm
  behind) to `slit-left`; both are as wide as the slit, so they overlap all along it. The under
  placket's foot is sewn to `slit-base` and the over one's two foot corners are tacked to it
  (`placket-box-1`, `-2`: a box tack). Buttons (`placket-button-N`, 11 mm) are trims on the under
  placket's centre line and buttonholes (`placket-buttonhole-N`, vertical, 14 mm) on the over
  one's at the same points, each pair fastened by a tack named as the fasten command names them
  (`fasten:<button>:<hole>`), so the overlap is held closed in the simulation and unfastening
  works as on any garment. Defaults: 13 cm deep (scaled with height), 3 cm wide, 2 buttons.
- **Buttoned front** (`single_breasted`). The same slit run down to the hem: the front comes
  apart into `bodice-front-right` and `bodice-front-left` (every seam that sewed the front sews the
  half that has the segment), each with its placket sewn along `front-edge-right` or
  `front-edge-left`; 3.5 cm wide, a button about every 9 cm (3 to 10).
- **Polo collar** (`collar: polo_rib`). One piece as long as the neckline chain, from the centre
  of the under placket's top round the back to the centre of the over placket's (seam
  `collar-attach`, eased by a fraction of a millimetre at most where the neckline's curves are
  measured more finely in the template), its free edge 10 % longer than that, its ends slanting
  out (`POLO_FLARE`: cut straight, the folded fall was stretched 12.5 % across half the collar
  round the neck's base), 2.2 cm of stand under 5.0 cm of fall (scaled), with an
  internal line `roll-line` between them carrying a `LineFold` of 330° and strength 5: the fall
  turns down over the outside of the stand. It starts as an upright elliptical ring round the
  neck (`PanelWrap` with `half_width_m`, its middle at the centre back, its ends stopping apart
  at the front), the least lifted above the highest point of its neckline chain, then the
  narrowest, then the least moved forward or back that keeps every point 1.2 cm clear of the
  avatar's vertices. The fold is left
  to the simulation (the start is unfolded): a template has no field for a pre-folded start, and
  `transfer::fold_about_line` works on a live state, not on a compiled spec.
- **Shirt collar** (`collar: shirt_collar`). `collar-stand` (3.0 cm) sewn to the same chain and
  `collar-fall` (4.5 cm) sewn to its top along `collar-roll`, which carries a `SeamFold` of 330°
  and strength 12; both start in the same ring, the fall 5 mm above the stand. Jackets and
  jumpsuits with set-in sleeves take either collar too (without plackets); raglan sleeves are
  refused for them, since the chain does not run over a raglan's top.
- **Tipping** (`tipping_stripes`). Each stripe is a strip of its own cut from the garment's fabric
  in its colour (`tipping-1`… fabrics), and the rib between the outer edge and a stripe, or
  between two stripes, a strip of the garment's colour; strips are sewn to each other and to the
  rest of the band in order, meshed to their width (up to 12 mm), and start 3 mm apart in the
  band's own placement, their ends following the band's (a polo collar's slant). On the collar
  they run along the fall's free edge (the roll line stays at least 5 mm inside the rest of the
  collar); on ribbed cuffs along their free edge, each strip closed into a ring like the cuff. A
  band too shallow for them (a short sleeve's 3 cm arm band) has none, with a note; a shirt
  collar takes none either. Every strip, stripe or rib between, is at least 8 mm wide
  (`polo::MIN_STRIP_MM`): with 4 mm stripes 4 mm apart the strips shook at up to 1.8 m/s after
  2 simulated seconds on the CPU and dragged the sleeves up to the shoulders, while 8 mm ones
  settled (cuffs and their strips under 8.2 % strain). Real tipping is often 3 to 6 mm: that is
  a limit of the solver at this mesh size, not of the pattern.
- **Sleeves and cuffs.** As the other kinds' (see Straps), with ribbed cuffs (5.5 cm on a long
  sleeve, a 3 cm arm band on a short one, scaled) sewn under the hem by `outerwear::cuff_on`. A
  knit rib is 0.90 of the hem, but never shorter than the arm it must pass divided by 0.97, and
  never longer than the hem: under a short sleeve the upper arm (`Body::upper_arm_girth`); on a
  long sleeve the forearm at its fullest (`Body::forearm_girth`, the largest of eight sections
  between elbow and wrist), and the long sleeve's hem is widened to that too. A sleeve hung from
  the armhole of an arm abducted 40° rides up the forearm as it settles (5 to 7 cm for a plain
  jersey top on the muscular man, the existing sleeve block): a cuff sized for the wrist ended
  9 cm up his forearm, stretched 31 %.

- **Seams.** The shoulders and every seam of the collar and the plackets are sewn eight times
  as stiff as a new seam (`HELD_STIFFER`; other compiled seams are twice, shoulders four times):
  the folded collar pulls on them, and at the shoulders' stiffness the collar's seam stayed
  10.5 mm open and the shoulders 6.3 mm after 6 s on the muscular man. Seam stiffness is a
  penalty, not a guarantee that a seam closes.

What a polo does not have yet: a separate collar band facing, interfacing (`CutInfo` is left at
its defaults), a placket folded double, women's right-over-left lapping, side vents, a shirt's
cuffs with their own plackets, and a placket on jackets. The roll is folded by the simulation,
not at the start.

## Tailored coats: lapels, breasted fronts, welts and a belt (3 December 2026)

> **Experimental in v0.2.7.** Tailored lapel coats (`blazer`, `trench`, `peacoat`, and jackets with `collar: lapel` and `single_breasted` / `double_breasted`) ship as an experimental preview in `v0.2.7`: all 6 man/woman tailored cases assemble collision-free without OGC errors, reset deterministically, and meet the opt-in 25 s GPU strain/comfort settle checks, while interactive step budgets (`<= 5 s`) can leave the back collar (`collar-upper`) standing upright instead of forming a smooth turned crescent fall and pre-buttoned `TorsoWrap` fronts bowed forward over the chest. Multi-stage collar/front settling is scheduled for `v0.2.8`.

`collar: lapel` with `front_opening: single_breasted` or `double_breasted` on a jacket (and the
`blazer`, `trench` and `peacoat` styles) builds a tailored front on the jacket's shell
(`src/garment_spec/outerwear.rs`, `tailor_fronts`); no document format changed. The proportions
are textbook tailoring (a roll line from the break point through a point the collar's stand
beyond the neck point, an 8–10 cm lapel, a 2 cm single-breasted and a 7 cm double-breasted
extension); nothing was taken from any program's code or data.

- **Fronts.** The shell is drafted open, then each front is cut over: from the hem it runs on past
  the centre line by the extension (`3.5 cm ×` the height scale on single-breasted notched fronts
  so the overlap stays lapped during initial assembly, `2.0 cm ×` on narrower single-breasted
  peaked fronts so the steeper roll line keeps the peak tip clear of the armhole and collar leaf,
  and `7.0 cm ×` double-breasted) to a straight `front-edge-*` up to the break point, the top
  button's height (just over the waist single-breasted, midway between bust and waist
  double-breasted, at least 15 cm × the height scale under the neck point and 22 cm × the
  height scale over the hem). Above it the front ends along the roll line (`roll-*`, from the
  break point toward a point 2.5 cm beyond the neck point on the shoulder line) to where the
  gorge meets it, 3 cm under that point, and along the gorge (`gorge-*`) to the neck point.
  Tailored side seams (`side-right`, `side-left`) use shoulder stiffness (`4×`).
- **Lapels** (`lapel-right`, `lapel-left`). Each is a piece of its own, drafted in the roll
  line's coordinates as the lapel is cut (`lapel-edge-*`, slightly convex, to its point,
  `lapel-top-*` to the outer notch corner, an unsewn `lapel-notch-*` ledge ~1.1–1.4 cm inward to
  `q_collar = gorge.lerp(q, 0.54)` for a crisp V-notch, `lapel-gorge-*` back to the roll line, and
  `lapel-roll-*`), then turned over the roll line onto the chest, where it starts: reflected across
  the roll line, so it lies as the lapel lies on a coat. It is sewn to its front along the roll
  line with no ease (`lapel-*-roll`, equal to 1e-8), and the seam carries a fold (`SeamFold`,
  330°, sewn at `HELD_STIFFER` = 8×). Over flat or pectoral chests, fold strength scales from
  reference cotton stiffness by `sqrt(0.00003 / bend_warp)` clamped to `[3.0, 8.0]` (`3.27` for
  wool, `8.0` for cotton); over contoured busts (`bust_projection > BUST_DART_PROJECTION`), notched
  and double-breasted fronts scale that base by `1.55×` clamped to `[4.0, 8.0]` (`5.06` for wool,
  `8.0` for cotton), while single-breasted peaked wool keeps full strength `8.0`. A notched lapel's
  point lies 4.5 cm (scaled) under the gorge along the roll line (`8.0 cm` wide) and its notch 4 cm
  in from it; a single-breasted peaked lapel keeps `7.4 cm` lateral width and `4.0 cm` gorge width
  while its point rises 0.5 cm past the gorge (`+0.01 m` extra width when double-breasted),
  starting more than 3 cm higher on the chest than the notched one. The first build cut the lapels
  on the fronts and folded them from flat by an internal line: the under front's lapel then started
  under the over front and could not turn out through it, and the over front's turned out to
  anywhere from 12° to 85° from the chest in 0.45 s.
- **Layers.** From the body out, each on the under front's wrap made larger all round (so each
  starts that far outside the one under it everywhere) and on a simulation layer above it: the
  under front (`bodice-front-left`, layer 0), its lapel (6 mm out, layer 1), the over front
  (`bodice-front-right`, the wearer's left, lapped as a man's coat, `LAYER_GAP` = 12 mm out,
  over twice the 3 mm contact radius, layer 2) and its lapel (24 mm out, layer 3). The under
  front's lapel cannot start outside the over front: its roll seam runs under the over front from
  its break point (on the wearer's left, under the overlap) up to where the two roll lines cross,
  so it starts between the two fronts, at least 4 mm from each as measured (6 mm nominally; the
  mesh's chords take the rest), as its foot lies under the over front on a coat.
- **Buttons.** 22 mm buttons are sewn below the break point every 10 cm (scaled), 2 rows
  single-breasted, 3 double-breasted, those that fit 8 cm over the hem: one column on the centre
  line (buttons on the under front, horizontal buttonholes in the over one), or two columns
  2.5 cm in from the over front's edge (on the wearer's right the under front's buttons through
  the over front's buttonholes, on the wearer's left the over front's buttons through
  buttonholes in the under front's extension). Double-breasted coats take 17 cm of torso ease
  (vs 14 cm single-breasted) to accommodate the 14 cm front overlap and belt; single-breasted
  notched coats widen `b.hip` to `(body.hip + 1.30 * ease) / 4` when `body.hip > body.bust` and
  mark front/back sleeve seams snug to avoid waist roll. Tailored coats default `render_thickness_mm`
  to `(thickness * 3000).clamp(1.8, 2.8) mm` with a `[232, 235, 240]` slate fallback appearance
  so lapelled fronts and folded collars read cleanly head-on. Each button/hole
  pair places a constrained 10 mm horizontal internal line (`button-bar-*`) on both fronts so
  triangulation puts exact mesh vertices at `centre ± (5 mm, 0)`, and fastens them with
  vertex-exact `fasten:<button>:<hole>:{a,b}*` tacks at those two endpoints (`3` pairs / `6` tacks
  / `3000 N/m` per button on notched and double-breasted coats; `2` pairs / `4` tacks / `2000 N/m`
  on narrower single-breasted peaked fronts, all unfastened together). Every compiled tack
  resolves to `terms.len() == 2 <= 4`, keeping CPU and GPU VBD (`gpu_vbd::four_terms`) bit-for-bit
  lossless with zero edge-projection drift and clean OGC pair exclusion across layers 0 and 2.
- **One-piece crescent tailored collar** (`collar-upper`). A single curved crescent panel (simulation
  `layer = 3`, meshed at `12 mm` target edge) is sewn with no ease (`collar-upper-attach`, equal to
  `1e-8` in the sewing audit) along the full gorge-and-neckline chain (`lapel-gorge-left` →
  `gorge-left` → 6 straightened `bodice-back` neckline segments → `gorge-right` →
  `lapel-gorge-right`), stepping back `notch_cut` along the free outer edge so each wing opens a
  visible V-notch above `lapel-notch-*`: single-breasted notched coats use `half_neck_angle = 30°`
  with a cosine-tapered stand (`2.6 -> 1.7 cm`), `4.5 -> 4.9 cm` fall, `notch_cut = 2.9 cm`, and
  `taper_per_m = 1.5`; single-breasted peaked coats use `26°`, `2.8 -> 2.4 cm` tapered stand,
  `4.5 cm` fall, `notch_cut = 3.2 cm`, and `taper_per_m = 1.4`; and double-breasted coats isolate
  their own `lapel_collar_double` helper (`26°`, uniform `2.8 cm` stand, `4.5 cm` fall,
  `notch_cut = 3.0 cm`, `taper_per_m = 1.4`). The stand-to-fall turn is driven by an internal 7-point
  curved `"roll-line"` (`LineFold` at 330°, inset `1.0 cm` from `end-a`/`end-b` to avoid sliver
  triangles across the crease, strength `(18.0 * 0.00018 / bend_warp).clamp(16.0, 90.0)`: `18.0`
  for wool and `90.0` for cotton) so opposing adjacent triangles share exact crease vertices and
  receive automatic OGC exclusion across the bend. `collar-upper` starts on an upright
  outward-flaring elliptical ring (radial clearance `COLLAR_CLEAR = 15 mm` from avatar and drafted
  torso/lapel/sleeve shells). On broad-necked avatars (e.g. adult male builds)
  the jacket block's neckline is widened from the avatar's neck half-width plus 1.5 cm (scaled),
  keeping the shoulder seam at least 5.5 cm wide so the collar and shoulders do not pinch the neck.
- **Welt pockets** (`pockets: welt`): `welt-right` and `welt-left`, 14 × 2.2 cm (scaled), cut in
  their front's frame 2 cm over the hip (at least 7 cm over the hem), 3 cm in from the side seam
  and 4 cm clear of the buttons and the over front's edge (a welt 6 mm from that edge held it,
  and the buttons by it, off the under front). Each starts 8 mm outside its front on its wrap made
  that much larger and a simulation layer above it, is stitched along its ends and bottom to an
  internal line on the front (`welt-*-stitch`, exactly as long), and is meshed near its own
  height (18 mm, one row of triangles with no interior vertices) with its top edge left open like
  a patch pocket (meshed at 7 mm with three top tacks, fine interior vertices fought OGC
  self-contact against the coarser front and rolled hip-length blazer fronts upward toward the
  chest).
- **Belt** (`belt: true`): 4.8 cm (scaled) wide and as long as the closed shell is round at its
  middle line (the back's and the fronts' half widths there, twice: the coat has no waist
  shaping, 107.5 cm on the 1.75 m mannequin) plus 2π × the 1.2 cm layer gap for the over front
  it rides on (115.0 cm). Its middle line is at the waist or, on a buttoned front, midway between
  the two rows of buttons round the waist where it clears both buttons by 1 cm (scaled): on the
  double-breasted trench coat 1.2 cm over the waist. Lying on the middle row's buttons, its edge
  pried a button's layers apart (a rim tack ended 10.3–11.5 mm open in three of ten exploratory
  runs; laid between the rows, 7.3–8.4 mm in five of five). It is cut in three pieces: the
  back's (`belt`, interfaced like a waistband), its middle at the centre back, and a half for each
  front (`belt-right`, `belt-left`; the compiler interfaces only the piece named `belt`, so these
  are the coat's cloth), each as long as the shell is round under it with its share of the ease.
  The halves are closed edge to edge at the centre front (`belt-closing`; the overlap and buckle
  are not modelled) and sewn to the back's piece at the sides (`belt-side-right`,
  `belt-side-left`), all three seams as stiff as the lapels' roll seams, on the layer above
  everything else. The pieces start on an upright elliptical ring round the coat at that height,
  grown from round the over front and the back until every point of the shell's wrapped pieces
  and of the avatar's torso near its height is inside it and every point of the sleeves, the
  cuffs and the rest of the avatar (the arms) outside it, each 15 mm from it (sampled every
  centimetre, so at least 8 mm as the test measures the meshes; the sleeves are sampled whether
  or not the avatar's vertices are given): the back's piece from the ring's back, the halves from
  its front, 1 cm apart at the centre. The shell starts far wider than its waist (its fronts'
  centre 0.38 m and its back's −0.31 m in z, the avatar 0.2 m deep there; the ring is about
  1.86 m round), and the pieces cover the ring's front and back, so the start's gaps are at the
  sides, where the ring runs outside the shell's open side seams; the belt's side seams close
  outside the coat's. Cut in one piece, its middle at the centre back, the belt left its ends
  some 42 cm apart at the front, and its closing pulled them in through the shell's side
  openings within 20–30 ms, before the side seams had closed (in 20–25 ms), whatever the ring's
  width or depth or the closing's stiffness (two or eight times a new seam's): the belt's front
  ended under the coat's fronts and pinched in its side seams, its closing 70–255 mm open. A ring
  that closed round a sleeve would trap the arm: where an arm leaves no room, the belt is left out
  with a note. Five belt loops tack the belt's middle line to the coat: to the back at the centre
  and 0.8 of the back's half width out on each side (`belt-loop-back`, `belt-loop-right`,
  `belt-loop-left`), and to each front 0.7 of its half width out from the centre line, well
  outside the 7 cm double-breasted overlap (`belt-loop-front-right` on `bodice-front-right`,
  `belt-loop-front-left` on `bodice-front-left`), each where the belt has gone as far from the
  centre back (or the centre front) as the shell has, its ease shared out evenly. Each loop adds
  a 10 mm vertical internal line (`belt-loop-*-bar`) on both pieces so its tack also resolves to
  exact mesh vertices (`terms.len() == 2 <= 4`).
- **2D board layout.** `into_template` arranges panels whose `layout_2d` is `None` into compact
  wrapped rows (`MAX_ROW_WIDTH = 1.90 m`, `COL_GAP = 0.08 m`, `ROW_GAP = 0.10 m`), preserving any
  explicit `layout_2d` already set, so 13–15 piece coats no longer stretch into a single 4.5 m
  ribbon on the 2D drafting board.
- `hem_band` is refused under a tailored front; patch and cargo pockets are drawn as on any
  jacket. A `blazer`, `trench` or `peacoat` whose spec asks for a zipped, closed or open front,
  another collar, raglan sleeves or a hem band is not tailored: it is the zipped coat a blazer
  was before (zipped and without a collar unless the spec says otherwise), with neither welt
  pockets nor a belt added. `belt: false` is accepted on any kind.

`tests/garment_spec_tailoring.rs` compiles (a) a trench coat (double-breasted, notched, belt,
welts), (b) a hip-length blazer (single-breasted, peaked, welts) and (c) a peacoat
(double-breasted) on the 1.75 m mannequin, the 1.61 m petite mannequin, `Man · medium`, and
`Woman · medium`. Each passes the sewing audit (no length mismatch on a seam not allowed to ease;
the lapels', the one-piece crescent collar's, the welts' and the belt's seams exact), has every
compiled `tack:` seam lossless on GPU (`terms.len() <= 4`), wraps its 2D pattern board into compact
rows (`<= 2.15 m` wide), and starts with no OGC intersection (`check_vbd_initialization`). On
8 December 2026 (`cargo test --release --locked --features desktop --test garment_spec_tailoring`),
all `11/11` CPU tests pass and all `6/6` opt-in 25-second `GpuVbd` (`f32`) cases (`gpu_vbd_25s`)
settle without OGC halts and survive `simulation.reset`:

| Observed 8 Dec 2026 run | Collar drop | V-notch (R, L) | Max seam gap | Strain (`p99` / peak / `over30`) | `collar-upper` | Lapel angles (R / L) | Comfort (`neck` / `peak p95`) |
|---|---|---|---|---|---|---|---|
| CPU `trench` · mannequin (1.21 s) | — | — | `1.0 mm` (`collar-upper-attach`), `7.0 mm` (tacks) | — | `6.8 %` | `8°` / `17°` | — |
| CPU `blazer` · `Man · medium` (3.0 s) | `28.8 mm` | `21.4, 23.5 mm` | `3.06 mm` (`side-right`) | `8.9 %` / `30.6 %` (`0.00 %`) | `17.0 %` | `37.1°` / `4.3°` | `2.69 / 2.69 kPa` |
| CPU `blazer` · `Woman · medium` (3.0 s) | `27.3 mm` | `15.1, 17.7 mm` | `3.03 mm` (`sleeve-left-underarm`) | `4.4 %` / `10.2 %` (`0.00 %`) | `10.2 %` | `20.1°` / `5.9°` | `1.59 / 1.82 kPa` |
| CPU `trench` · `Man · medium` (2.2 s) | `36.3 mm` | `41.6, 19.5 mm` | `2.76 mm` (`sleeve-left-front`) | `3.7 %` / `9.9 %` (`0.00 %`) | `9.1 %` | `20.7°` / `19.3°` | `3.75 / 3.75 kPa` |
| CPU `trench` · `Woman · medium` (2.2 s) | `32.0 mm` | `13.3, 24.7 mm` | `3.09 mm` (`sleeve-right-front`) | `3.8 %` / `12.0 %` (`0.00 %`) | `12.0 %` | `28.5°` / `0.2°` | `2.03 / 10.05 kPa` |
| GPU 25 s `blazer-notched` · `Man · medium` | `30.1 mm` | `21.1, 20.0 mm` | `3.13 mm` (`side-right`) | `7.1 %` / `29.8 %` (`0.00 %`) | `13.0 %` | — | `2.51 / 2.51 kPa` |
| GPU 25 s `blazer-peaked` · `Man · medium` | `35.8 mm` | `17.2, 30.7 mm` | `2.65 mm` (`sleeve-right-front`) | `7.8 %` / `28.8 %` (`0.00 %`) | `7.3 %` | — | `1.38 / 2.20 kPa` |
| GPU 25 s `trench` · `Man · medium` | `33.3 mm` | `29.5, 29.8 mm` | `2.69 mm` (`sleeve-left-front`) | `6.5 %` / `16.5 %` (`0.00 %`) | `11.5 %` | — | `4.33 / 4.33 kPa` |
| GPU 25 s `blazer-notched` · `Woman · medium` | `27.8 mm` | `17.0, 15.1 mm` | `3.01 mm` (`sleeve-left-underarm`) | `3.8 %` / `11.3 %` (`0.00 %`) | `11.3 %` | — | `1.67 / 1.67 kPa` |
| GPU 25 s `blazer-peaked` · `Woman · medium` | `28.5 mm` | `18.2, 17.4 mm` | `3.13 mm` (`sleeve-right-front`) | `6.0 %` / `16.5 %` (`0.00 %`) | `11.9 %` | — | `2.07 / 6.86 kPa` |
| GPU 25 s `trench` · `Woman · medium` | `25.7 mm` | `21.5, 27.6 mm` | `3.69 mm` (`sleeve-right-front`) | `5.7 %` / `21.4 %` (`0.00 %`) | `21.4 %` | — | `6.27 / 11.74 kPa` |

What is not built yet: the lapels' and collar's undersides (facings, an under collar) and
interfacing, a lapel's buttonhole, flap and breast pockets, a belt's buckle and overlap, belted
cuffs, storm flaps, epaulettes, vents, two-piece sleeves and women's right-over-left lapping. The
folds' angle and strength and button-bar tack counts are tuned on the CPU and GPU solvers, not
calibrated against real cloth.

## Seeded starts: neck bands, and the trench's fragility (12 December 2026)

A drape's outcome must not hang on differences far below the solver's error. The platforms'
maths libraries round `sin`, `cos` and `asin` differently in the last binary digit, which is
enough to move every piece's 3D start (`PanelWrap::bend`) and a tailored collar's outline, so
the same spec draped on Linux and on an Apple M1 gave a trench V-notch of 9.5 and 41.6 mm. The
tests now also drape from seeded starts fixed beforehand (seeds 1–8, uniform noise of at most
1e-9 m and 1e-6 m per coordinate).

- **Neck bands over set-in sleeves** (`collar: band_rib` or `stand`): the back piece runs 3 cm past
  each shoulder onto the fronts' neckline (`neck-join-right` / `-left`), so the band's joins
  (`collar-front-right-plus`, `collar-back-minus`) lie on the fronts and no band corner sits at
  the neck point, and every piece of the band starts 12 mm (`LAYER_GAP`) out from its host's
  surface. Cut to end at the shoulder seams and started in their host's surface, a band corner
  could be caught between the front's and the back's shoulder edges as they closed from 36–40 cm
  apart. Over the seventeen starts (`neck_bands_under_all_seeded_perturbations`, `#[ignore]`),
  the leather bomber, the nylon bomber and a stand-collar jacket go from 5, 2 and 4 starts with a
  seam over 10 mm after 0.5 s to 1, 0 and 1. Raglan necklines are built and drape as before.
- **Tailored coats are unchanged and the trench is still fragile:** unperturbed on Linux x86,
  Man's right V-notch mouth is 9.5 mm (10 asked); over 34 starts every check of its guard holds
  on 24 (`trench_guard_under_seeded_perturbations`, `#[ignore]`, prints the table). Interfacing
  the lapels and upper collar with the existing 10x stiffening settled them on all 34 starts but
  held more seams open and broke the blazer's guard, so it was not kept (`docs/handoff.md`).

## Lingerie: the underwired bra (26 December 2026)

`kind: bra` (`src/garment_spec/lingerie.rs`, reached through `kind: underwear` with
`underwear: bra`) drafts an underwired bra from the avatar's own measurements, after the bra
chapter of Pamela Powell's *Lingerie Design: A Complete Course* (Laurence King, 2016), re-expressed
in original code: the book's constructions are followed in their principles and the geometry is
drafted from the body; no text, table or figure of it is copied. Three blocks: `bra` (also
`underwired_bra`; `bra: full`), `strapless_bra` (`bra: strapless`) and `long_line_bra`
(`longline_bra`, `bustier`; `bra: long_line`). Each is cut from `stretch` unless `fabric` says
otherwise, 6 % under the body's girths as the other underwear is.

![The full bra's pieces as drafted for the 1.75 m mannequin](images/lingerie/bra.svg)

![The full bra draped on the mannequin, from its left front
](images/lingerie/bra-on-the-mannequin-three_quarter_left.png)

**Sizing.** The book sizes the band from the underbust (the inch measure brought up to an even
band size) and the cup from the bust less the underbust, an inch a cup from A, and takes the
underwire those sizes wear: a size for each cup over a B, so a 34B, a 32C and a 36A share a wire.
The avatars' torsos narrow smoothly from the bust to the waist with no crease to find, so the
underbust is read 7.5 cm (at 1.75 m, scaled) under the bust line; the mannequin measures 85.9 cm
over 75.1 cm and is cut a 34D on a 129 mm wire (the wire's inside diameter is the trade's rule of
thumb, about 97 mm for a 30 wire and 4 mm more a size; the book's wire table is not reproduced).
The summary says the size. Across the six-figure sweep the blocks run from a 32DD (80/62/84 at
1.55 m) to a 48DD (124/104/130 at 1.90 m); the apple figure, whose bust stands 3.5 cm over its
underbust, is a 44A.

**The cup** is three pieces a side, drawn from the wire's circle (radius `r`) about the bust
point, which lies 9 cm from the centre line at 1.75 m, further on a full bust, measured along the
body's contour at the bust line by rays from the front:

- `lower-front-cup` and `lower-side-cup`: the two quarters under the bust line, each spread half
  the breast's width increase `w` along the bust line (`w` is a quarter of the bust less a quarter
  of the underbust, the book's rule; 2.7 cm on the mannequin), their `centre` seams bowed out by
  as much: two convex edges sewn together stand out as a dome, as the corsets' gores and the boxer
  briefs' pouch do. Their `wire` arcs are the circle's own quarters.
- `top-cup`: the two upper quarters, their centres `w` apart, joined across the apex (a notch
  there matches the lower cups' centre seam); its `wire-bridge` edge rises 1.3 cm off the bust
  line at the front and its `wire-side` arc runs up to the wire's tail at the side, 36° above the
  bust line (the book's limit, beyond which the wire digs in). A strap tab 1.5 cm wide rises 2 cm
  off the circle 55° above the bust line on the side quarter; the `neckline` slopes from the tab
  down to the bridge, bowed out a tenth of its length, and the `armhole` scoops from the tab to
  the tail. The strapless block rounds the top cup off instead: a neckline rising to a point near
  the side quarter's top and falling to the tail.

**The band** (`band-front`, symmetric about the centre front, and `band-back`, about the centre
back) is built round the circle as the book builds it from the wire: the cups' circles are cut
out of the front, the bridge between them (what the contour length to the bust point leaves of
the wire's radius, kept between 1.2 and 3 cm: 2.2 cm on the mannequin) rising 1.3 cm over the
bust line, the wings beside them level with the wire's tails, the quarter bust along the top out
to the side seam and the quarter underbust along the bottom, which dips a centimetre under the
wire and rises half a centimetre at the side seam and one at the centre front. The quarters are
measured from the centre front with the bridge inside them (the book lays them out from the
wire's circle and takes the knit's stretch off; here the knit's 6 % negative ease is the band's
whole girth, so it grips as the briefs' waist does: a first draft with the bridge added on top
of the quarters gave the knit its ease back, and the band sat a centimetre off the body with a
percent of stretch). The back repeats
the quarter bust and quarter underbust from the side seam to the centre back; its top edge runs
level from the side seam to the strap seat (1.5 cm, centred where the straps fall) and curves down
to the hooks, 5 cm up the centre back from the bottom. The hooks are not modelled: the back is one
piece and closes. The long-line block runs both pieces down to the waist (or at least 4 cm under
the wire on a figure whose waist lies no lower), the quarter girth there along the bottom, and
its hooks 8 cm tall.

**Straps** (the full block) are strips 1.5 cm wide laid flat over the avatar's shoulders, as the
stays' are: as long as the path from the back seat up over the shoulder and down to the tab,
measured on the avatar by rays, plus 2 cm, their ends sewn to the tab's top and the seat. They
fall six tenths of the way along the shoulder from the neck, or over the tab when that is nearer.

**Start.** The band starts bent half round the ribcage on the underwear's elliptical cylinder
(front and back, 2 cm clear of the avatar); the cups start on concentric rings outside its front,
the top cup and the lower front cup two layers (2.4 cm) out, the lower side cup, which overlaps
the lower front cup across the apex when flat, a layer further, and the left cups a layer outside
the right ones (the top cups, opened by `w`, reach past the bridge toward the centre front); the
lower front cup starts 4 mm under the top cup, which shares its ring; every cup is checked 4 mm
clear of the avatar's surface and pushed out a layer at a time if not.

**Measured** (`tests/garment_spec_lingerie.rs`): the three blocks compile on the 1.75 m mannequin
and on the mannequin reshaped to 161 cm with the pieces above (ten with straps, eight without),
twenty seams (sixteen) each exactly as long on both sides and none eased, and start clear of the
avatar; and they draft on the six figures of the corsets' sweep. Draped on the mannequin as the
editor drapes (1/120 s, 24 iterations, friction 0.3, up to 2.5 s), the full bra closes every seam
to 0.5 mm or less with no cloth in the body; its top cups rest centred 2.2 cm over the bust line
and reach forward to the body's front, its straps' seams close to 0.6 mm. The strapless bra closes its seams to 0.9 mm but slides 22 cm
down the torso, the long-line bra (seams 0.5 mm) 8 cm, to where the hips widen: held by nothing but
the band's grip, on a rigid body whose girth narrows from the bust to the waist. The sliding
diagnostic (`how_the_strapless_bra_slides`, `LINGERIE_FRICTION`) shows the band tight (2–6 % hoop
stretch after it lands) and still sliding at friction 0.3, 0.5, 0.6 and 0.8, holding at 3; the
three fabric–skin measurements the owner supplied (see [fabrics.md](fabrics.md#friction-against-the-skin-26-december-2026))
put a knit on dry skin at 0.3–0.6, so no coefficient within evidence holds it. Why the solver's hold
falls short of Coulomb's estimate (the drive down the taper over the friction is the taper's slope
over μ, about 0.24 over 0.8 at worst) is open; the band rests 8–12 mm off the surface while in
contact. A stiffer band fabric (an elastic or powernet band, as a real one is) is the next thing to
try.

### The other cup styles (30 December 2026)

Four more bras from the book's survey of styles and its drafting chapter, on the same sizing
(`bra: demi`, `soft`, `triangle`, `sports`; the kind words `demi_bra`, `soft_bra`,
`triangle_bra`, `sports_bra`), re-expressed as the underwired bra is: the book's principles,
the geometry drafted from the body.

- **The demi bra on a partial band** (`demi_bra`): the book's demi cup is about three-quarter
  coverage, its neckline an inch over the bust point, its wire about an inch and a half shorter
  than a regular one; its partial band starts at the side of the cup with no band under it, the
  support coming from the wires, and the book pairs the two. Here the top cup's neckline and the
  bridge's top sit 2.5 cm over the bust line in one continuous line (`DEMI_NECK`), the strap tab
  rising from where that line meets the cup's circle; the wire's tail is cut to 5° over the bust
  line (`DEMI_TAIL_DEGREES`: the 3.8 cm come off the tail), so the back band's top is lower
  too; and the band's front is three pieces joined only through the cups: a `bridge` between the
  cups' inner lower quarters, reaching 8 mm under the circles with its bottom rising 1.5 cm to
  the centre front, and a `wing` a side from the lower side cup (which the wing holds from 50°
  below the bust line round to the tail; the rest of that cup's wire edge is free, channelling
  only) out to the side seam, the side seam and the back's bottom raised a centimetre
  (`PARTIAL_RAISE`). Twelve pieces, twenty seams.
- **The soft-cup bra** (`soft_bra`): the book's soft bra has no underwire, all its support from
  the band, which "can extend up the underarm to the strap" with the back panel running into
  the cup at the underarm. Here the underwired draft's cups and band are kept (the wire's circle
  still draws the cups) with no wire, and the band's wing goes on up along the cup's armhole and
  its tab's outer edge to the strap, its side seam 2 cm higher (`EXT_RISE`), the back band's
  side with it; the cup's armhole is a seam to the extension instead of a free edge. Ten pieces,
  twenty-four seams. The book means it for A to C cups; it is drafted for any size.
- **The triangle-cup bra** (`triangle_bra`): the book's triangle cup is as wide and as tall as
  twice the bust radius with the bust point midway, its bottom edge an inch and a third under
  the line of its corners and the underarm corner dropped an inch, shaped by a vertical seam
  over the bust point or by gathers, its bottom on a narrow band an elastic runs through, thin
  straps; for A and B cups. Here the wire's radius `r` stands for the bust radius: each cup is
  two halves (`inner-cup`, `outer-cup`) whose centre seams bow out by half the breast's width
  increase, so sewn they stand out as a dome, the bottom edge sagging `TRIANGLE_SAG` (3.3 cm)
  to the bust point's column, the outer corner 2 cm lower; the band is a 2 cm strip
  (`TRIANGLE_BAND`) just under the cups' bottoms, each cup's seat on it as long as its bottom
  edge measures (so the sagging bottom lies onto the straight band) or, where the band has not
  the room between the centre front and the side seam, what fits, the bottom gathered onto it
  (the 32DD figure gathers 10 mm); 1 cm straps from the cup's tab (5 mm on each half) over the
  shoulder to the band. Drafted for any size as a design. Eight pieces, ten seams.
- **The sports bra** (`sports_bra`): the book's sports bra integrates band and cups, has no
  findings (pulled on over the head), a racer back so the straps cannot fall off the shoulders,
  and pushes the breast to the chest wall. Here a `front` from a band 4 cm under the underbust
  line up to a neckline 6 cm over the bust line, scooped from the centre front to the strap
  roots (3 cm wide, four tenths along the shoulder as the bralette's) with the armhole scooped
  from the root to the side seam just over the bust line; a `back` whose two strap seats sit
  side by side at the centre back 8 cm over the bust line, its top edge scooping from the
  seat's outer corner to the side seam (the racer); the straps over the shoulders at the front
  roots' line, sewn at the back to the seats at the centre, so they slant inward across the
  back; no closure; both panels cut 10 % under the body (`SPORTS_EASE`) where the other
  underwear is cut 6 %. Four pieces, six seams.

**Measured** (`tests/garment_spec_lingerie.rs`, the bra tests now over seven blocks): each
compiles on the mannequin and the petite reshape with the pieces and seams above, sewn
cleanly (the triangle cups' bottoms allowed their gathers) and clear of the avatar, and drafts
on the six sweep figures. Draped on the mannequin as the editor drapes (1/120 s, 24 iterations, friction 0.3, up to
2.5 s): the demi bra closes every seam to 2.1 mm with its cups centred on the bust line (0.4 cm
over it) and reaching to the body's front, no cloth in the body; the soft-cup bra to 1.9 mm,
its cups 1.6 cm over the bust line and 0.2 to 0.4 cm short of the body's front; the triangle
bra to 2.3 mm, its cups resting 3 cm under the bust line (held by the thin straps and the
narrow band on the rigid taper, as the strapless blocks slide); the sports bra settles in
1.2 s with every seam closed to 1.6 mm. None is cup-checked but the demi and soft (the full
bra's rule: a top cup within 6 cm of the bust line's height and 2 cm of the body's front), which
both pass it; the triangle and sports bras are checked for closed seams and no cloth in the
body, their rest reported.

**Not built:** the book's balconette, cone, moulded and mastectomy bras and its nursing bra;
the sports bra's front zip; the partial band on the full cup (the book allows it: here it is the
demi's); the off-the-shoulder corset of the foundations chapter (the centre front and centre
back panels manipulated into a shoulder band round the arms, with a full-headed sleeve): the
stays engine's straps run over the shoulder and it has no piece that passes outside the
shoulder point, so the band would be a new piece type with its own start, not a table entry.

### The S-bend corsets

Powell's foundations chapter builds its corsets on a four-panel princess sloper (the
close-fitting sloper with the darts moved into the seams, the side seams taken in, the centre
back 1 cm in at the waist). Four of them are re-expressed on the corset engines, so they draft
from the avatar's girths, lace, sweep the six figures and drape as the historical blocks do
(`corset.rs`, `stays.rs`; the corset table lists them):

- **S-bend corset** (`kind: corset` with `corset: corset_1900_sbend`; `sbend`, `s_bend`, `1900`):
  the book's Belle Époque block with bust and hip panels: a heart-shaped neckline over the bust,
  a centre-front panel 3 cm wide at the waist, two bust panels shaped by darts, a side panel, two
  back panels and a centre-back panel with 2.5 cm taken in, hip yokes under the side panels, the
  hem a centimetre lower at the centre front and higher at the side, laced tightly. On the gored
  engine: seven gores a side from the bust row to the hip line, their shares narrow at the front
  (9–12 %) and wide at the side and back (15–20 %), the front tops raised over the bust (the
  centre-front corner 55 % of the way to the underarm, the side 30 %), the hem shaped, the
  corsets' reductions. Not built: the hip yokes, the bust panels' darts and the tighter lacing.
- **S-bend corset dress** (`corset_1900_sbend_dress`; `sbend_dress`, `corset_dress`): the book
  lengthens the corset from the hipline to the hem with equal fullness added to every panel;
  here the gores run on a whole waist-to-hip drop below the hip along their own lines (as the
  1915 skirted corset's do), which gives the flare the gores' slopes allow and no more.
- **S-bend corset with a crotch** (`corset_1900_sbend_crotch`; `sbend_crotch`,
  `corset_with_crotch`): the book lays the brief sloper's lower hipline on the corset's hipline
  and reshapes the leg and crotch there. Here briefs are hung from the S-bend's hem
  (`corset::hang_briefs`): the hem is split between back and front gores where their bottoms,
  flattened as the template measures them, sum nearest half of it; the briefs' front waist is
  cut as long as the front gores' hems and the back's as long as the back gores', the back's side
  seam kept as long as the front's (`underwear::Hung` with a back quarter of its own), and each
  chain of hems is sewn to its waist edge.
- **Corset with shoulders** (`corset_shoulders`; `corset_with_shoulders`, `new_look`): the book's
  hourglass with shoulders (the side seams curved in a centimetre at the waist and out over the
  hips, Dior's New Look), its darts moved into nine panel seams, with cap sleeves, a collar or a
  lapel as options. On the stays engine, whose blocks reach the shoulders: four panels a side
  from the bust row to the hip line (even shares, the waist 24/26/26/24 %), the back panel rising
  to the shoulder and the front to a strap point, 4 cm straps over the shoulders, sewn at the
  centre front and laced at the back, no tabs. Not built: the sleeves, collar and lapel, the
  optional hip panel; the panels are stiffened as interfaced cloth, as the stays are.
- The off-the-shoulder corset (the centre-front and centre-back panels manipulated into a
  shoulder band, with a full-headed sleeve) is not built.

![The S-bend corset laced on the mannequin, from the left front
](images/corsets/corset-1900-sbend-on-the-mannequin-three_quarter_left.png)

All four compile on both avatars and on the six figures of the sweep, sew cleanly, start clear
and meet the reduced waist. Laced shut on the mannequin as the corsets are (2.5 s): the S-bend
rests 1.2 cm under its draft with its seams closed to 4.6 mm and the back open 11 mm on average,
the dress 1.6 cm with seams to 7.4 mm, the S-bend with a crotch 1.2 cm with the briefs' four hem
seams closed to 4–7 mm and the gusset's to 14 mm, and the corset with shoulders 0.6 cm with its
back open 13 mm; its straps pull the front panel up and open the top of the side-front seam to
36 mm (the drape test allows it 40 mm, the stays 30), the rest of that seam closed to a few
millimetres. A first start of the hung briefs a centimetre under the hem cut the gores' rings on
the pear figure (they now start 3 cm under it), and their left seams, sewn by the right's rule,
opened 5 cm with the gaps peaking at every gore's ends: the left gores are the right's outlines
placed mirrored, so their bottoms run the other way along the chain and are marked reversed.

### The brief family

`underwear: briefs` with `brief` (or the words `thong`, `tanga`, `boy_shorts`, `french_knickers`,
`hipster`, `bikini_brief`, `classic_brief`) cuts the briefs block (`underwear.rs`, `bottom`) to the
brief family of the book's second chapter, re-expressed on the block's own grid (the gusset, the
side seams, the leg curves scooped in front and fuller behind, the elliptical start) rather than
the book's: the book draws each brief on a box of the crotch depth by half the hip, the waist and
top-hip quarters marked on it, the crotch split a third to the front and two thirds to the back,
and derives the family from that sloper by moving its waist, its leg curves and its back.

- **Hipster** (the default, and what `briefs` built before): the waist 45 % of the way from the hip
  to the natural waist, leg openings as `leg_cut` says (classic at the hip).
- **Classic**: the basic brief at the natural waist (the body's girth there), low leg openings.
- **Bikini**: the waist 10 cm (scaled) under the natural waist, high-cut leg openings.
- **Thong**: the waist 4 cm under the natural waist, side seams 2.5 cm long, the front's leg edges
  cut high to the gusset, and the back hollowed to a V: from the side seam's end its edge runs in
  almost along the waist, then turns down to the gusset's width at the crotch.
- **Tanga** (G-string): the same waist and side seams, the back a T: a band as deep as the side
  seam and a strip of the gusset's width straight down to the crotch.
- **Boy shorts**: the boxer-briefs block (side fronts with the fronts of the legs, a back with the
  backs of the legs, the gusset, an interfaced elastic waistband) with the waist 60 % of the way up
  from the hip and the legs 3.3 cm below the crotch.
- **French knickers** (tap pants): boy shorts at the natural waist, the legs 5 cm below the crotch
  and a third wider, as the book's slash-and-spread flares them.

![The thong draped on the mannequin, from behind](images/lingerie/thong-on-the-mannequin-back.png)

The thong's and tanga's backs hold, respectively, 56 % and 37 % of the hipster's back area on the
mannequin (the test flattens the curved edges to measure them). All seven compile on both avatars
and on the six figures of the sweep, sew cleanly and start clear. Draped on the mannequin as the editor drapes (up to 2.5 s), each
closes its seams to 0.6 mm (the legged blocks' waistband seams to 2.2 mm) with no cloth in the
body and rests within 2.5 cm of the waist it was drafted for (the gusset and the hips hold it; the
tanga settles the most, 2.3 cm).

### Teddies, the waspie and the girdles

The book's bodies and foundations, re-expressed on the blocks that already fit the body, as the
owner asked for them ahead of its slips and camisoles:

- **Teddy** (`kind: teddy`, `body_shaper`: `bodysuit` with `brief: classic`, high-cut legs, stretch):
  the bodysuit block as the book's body-shaper draft (a knit sloper carried to the crotch): the side
  seams taken in 1.5 cm at the underarm, 6 mm at the waist and 3 mm at the hip (half on each piece),
  and a separate crotch gusset, 6.5 by 10 cm, set between the front's and the back's crotch edges
  (each gives up half the gusset's length), its sides free in the leg openings
  (`bodysuit.rs`). The book's optional soft bra cup and back yoke are not cut.
- **Cami-knickers** (`kind: cami_knickers`: `bodysuit` with `brief: french_knickers`): the book's
  close-fitting sloper joined to the French knickers sloper at the hipline: the bodice ended at the
  hip line with a hem, and French knickers hung from it (`underwear::bottom` with `Hung`: their
  waist line is the hip line, a quarter of it as long as the hem's half, no waistband, no lift,
  the back's waist straight), the side seams taken in as the teddy's.
- **Waspie** (`kind: waspie`, `waist_cincher`: `corset` with `corset: waspie`): the book's wide belt
  from under the bust to the high hip, 12.5–15 cm deep, drawn on the four-panel princess sloper
  with the side panels split in half, boned beside the seams, laced at the back, the powernet's
  stretch taken out at the waist. On the gored engine: the under-bust and high-mid-hip rows (about
  16 cm apart on the mannequin), six even panels a side, the corsets' reductions (2, 5 and 2 cm),
  closed at the front and laced at the back as the 1860 is; five eyelets a side. It appears in the
  corset table and runs through every corset test (the sweep, the laced drape).
- **Girdles** (`kind: girdle`, `roll_on`; `high_waisted_girdle`): the book's full girdle, drafted
  on the body's lines (under the bust, the waist, the top hip halfway to the hip, the low hip and
  the tops of the thighs) with each girth less the powernet's measured stretch (a fifth in its
  example), a non-stretch control panel shaped like a diamond over the tummy, side front panels to
  the side seams and a back panel, the hem shorter in front and curving down behind; the roll-on
  follows it from the waist down. Here (`lingerie.rs`, `girdle`): the body's girths at those
  lines (the thigh line's read as 92 % of the hip's, the book's example), cut 12 % under the body
  (the stretch knit is softer than powernet), a `panel-front` whose sides run as a diamond (3 cm
  half width at the top, 4.5 at the waist, 7 at the top hip, 6 at the low hip, 3.5 at the thighs,
  scaled), `side-front-right` and `-left` out to the side seams (started a gap in from both
  seams, the same polylines moved along x, so the seams are exactly as long), and a `panel-back`;
  the hem level across the front, 1.5 cm lower at the side seams and 3 cm at the centre back; the
  thigh line 2.5 cm under the crotch. The control panel is cut from the same knit (the book's is
  woven); zippers, garters, boning and control bands are not modelled.

![The roll-on girdle and the teddy draped on the mannequin, from the left front
](images/lingerie/girdle-on-the-mannequin-three_quarter_left.png)
![](images/lingerie/teddy-on-the-mannequin-three_quarter_left.png)

All five compile on both avatars and on the six figures of the sweep, sew cleanly and start
clear. Draped on the mannequin (2.5 s): the teddy closes its seams to 1.9 mm and the
cami-knickers to 2.3 mm, both hanging from the shoulders where they were drafted; the roll-on
girdle's seams close to 8.2 mm and the high-waisted girdle's to 10.3 mm (the control panel's
seams, pulled by the 12 % reduction), the roll-on resting within a centimetre of its waist line
and the high-waisted girdle 4 cm under its under-bust line, held by the hips; no cloth in the
body. The waspie, laced shut on the mannequin as the corsets are, rests 2.3 cm under its draft
with its seams closed to 3.8 mm and the back open 10.9 mm on average, and drafts on the six
figures.

**Limits.** The strapless and long-line blocks slide on the rigid mannequin (above). The briefs'
elastic edges, the thong's string waist and the French knickers' gathers are not modelled: the
waist is the knit's own edge, or an interfaced band on the legged blocks. The cup is
drafted for a body whose breast the wire's circle fits: the avatars are rigid, so the cup lies on
the chest's shape rather than lifting it, and the dome the lower cups give stands or folds as the
knit settles. Underwires, hooks, elastic edges, padding, power bars,
collars, the bridge's stabiliser and the fabric's stretch direction are not modelled; the band's
girths are the knit's 6 % under the body, not the book's stretch deductions. The soft cup, demi,
balconette, triangle, bullet and sports blocks, the partial band, the brief with added fullness,
the retro thong, the body-shaper leggings, the slips and camisoles, petticoats, the
off-the-shoulder corset and the crinoline, bustle and pannier of the other chapters are not
built.

## Menswear: the waistcoat (27 December 2026)

The menswear blocks are re-expressed from three tailoring books read together, Aldrich's *Metric
Pattern Cutting for Menswear* (5th ed., 2011), Jungclaus's *Modern Men's Tailoring* and Poulin's
*Tailoring Suits, the Professional Way*: the method of each block is followed in its principles,
the geometry is drafted from the avatar's own measurements, and nothing of the books is copied.
The owner asked for a representative sample, not every pattern; the waistcoat comes first because
all three books give it and the jacket engine already had a sleeveless, buttoned shell.

**The waistcoat** (`kind: waistcoat`, `vest`, `gilet`; `outerwear.rs`, `waistcoat_fronts`) is cut
over the jacket engine's open shell as the tailored jackets' fronts are, with its own fronts in
place of lapels:

- Aldrich draws the classic waistcoat on the nape-to-waist and scye-depth lines with half the
  chest plus 5 cm of ease, its front edge running 14 cm below the waist to the point and the back
  hem 7.5 cm below it, a back dart 2.5 cm wide at the waist, a front dart and a side seam shaped
  4 cm in at the waist; Jungclaus builds his single-breasted vest on the centre-back and shoulder
  lines (the depth of scye a sixteenth of the height plus an eighth of the chest), a 2.5 cm side
  seam take-in and 1.5 cm darts, the opening from a point halfway between the chest and waist
  lines, a 10 cm drop to the tip; Poulin's formula sets the opening at half the front length
  from the nape, the fronts lapped an inch, six buttons 2 in apart, four welt pockets.
- Here the jacket block is cut with 8 cm of ease round the chest (the books' 5 to 9), the back
  ends 25 cm (scaled) over the crotch, where it covers a trousers' waistband set a body rise of
  28 cm over it, the fronts run on to points 6.5 cm lower at the front edge, the V runs straight from the neck point to the top button, which lies half the front's
  length from the neck and no lower than 4 cm over the waist, the fronts lap 1.25 cm past the
  centre, buttons sit 5 cm apart from the top button down to 5 cm over the points (five on the
  mannequin and the muscular man), and 1.5 cm is taken in at the waist on each side seam of
  every piece (the books' darts, taken at the seam: the back's side seams are reshaped to match
  and the side seams sewn as two-segment chains), two welt pockets 8 cm over the back's hem. The
  buttons are fastened as the jackets' are (the shared `fasten` helper: a button bar on both
  fronts, tacked at its ends).
- The neck point sits at the neck base, where the neck meets the shoulder, measured on the
  avatar (`neck_base`: the neck column's narrowest slice over the shoulder line, then the first
  slice under it 2 cm wider, a centimetre out; a fifth of the neck girth without vertices), and
  the fronts' and the back's neck points are raised to the body's top there; the shoulder seam
  ends a centimetre past the shoulder tip. The jacket shell's own neck point lands on a
  muscular man's trapezius 13 cm from the centre, where a jacket's collar hides it and a
  collarless waistcoat slides.
- The fronts are interfaced as the books' are (Poulin's wigan over the foreparts): stiffened as
  a corset's gores are. `front_opening: open` cuts the fronts to meet at the centre, unlapped
  and unbuttoned, for a waistcoat worn open.
- Not built: the chest welts, the back darts and the back's centre seam, the facings and lining,
  the back belt and buckle, the collar and lapel options. The back is cut whole with its side
  seams shaped; the books' back dart would shape it further over the blades.

![The waistcoat draped on the slim man, from his left front
](images/menswear/waistcoat-on-the-man-three_quarter_left.png)

**Measured** (`tests/garment_spec_menswear.rs`): the waistcoat compiles on the muscular man
(180 cm, muscle 0.85, weight 0.7, made from MakeHuman's targets) and on the mannequin into its
two fronts, back and two welts with five buttons, is sewn cleanly and starts clear, and drafts on a
slim man (172 cm), the muscular man and the heavy man of the polo tests, whose waist is wider than
his hip. The men are posed with their upper arms 30° out from their sides (the rig's pose on the
made bodies' 40° A-pose; `MENSWEAR_ARMS` changes it, `MENSWEAR_APOSE` keeps the A-pose), for the
reason under *what it took*. Draped on the slim man as the editor drapes, put on open and
buttoned after two seconds (the editor's fasten edit), it settles by 3 s with its seams closed to
7 mm, its back hem 2 cm and its front points within half a centimetre of where they were drafted,
no cloth in the body; the buttons' tacks stay up to 18 mm open, the top one most, the interfaced
fronts a centimetre or two short of closing over the chest. `MENSWEAR_MAN=muscular` drapes it on
the muscular man instead, where it does not pass (below).

What it took. A first draft hemmed 7.5 cm under the measured waist, as Aldrich's seat line is:
the measured waist of a man is the torso's narrowest girth, which on the muscular man lies high
and on the heavy man up under his chest (his hem came out above his underarm); a second, 10 cm
over the fullest hip, still ended at the muscular man's navel (his fullest hip is at the iliac
crest); the hem is set 25 cm over the crotch and the waist shaping kept 10 cm under the underarm.
Started buttoned, the fronts folded up over the chest and stayed there: the shell's front and back
start a body's depth apart and close over the shoulders in the first tenth of a second (the
engine's known violent start, which jackets ride out), the short fronts swing up, and the buttons
tack the swung-up flaps together (one button, they recover; two, half; five, a tent). Fewer tack
pairs, a wider lap, softer shoulder and side seams and a longer vest were tried: only length
helped (a 55 cm vest hangs), which a waistcoat cannot have. Worn open the fronts swing and fall
back; so the drape puts the waistcoat on open and buttons it after two seconds, as a vest is worn,
and the fronts are interfaced, without which they fold again when buttoned.

The owner's picture of that first drape, on the muscular man, still showed the fronts crossed
over each other with a fold at the lap, and a second day went into why (27 December). Traced
with the fronts' positions every tenth of a second: the shell's start is a body's depth of snap
(on the muscular man its shoulder seams begin 45 cm open and its side seams 22 cm, and close in
the first tenth of a second at 3–4 m/s); the free fronts of a waistcoat are flung open by it, the
over front swinging out over one arm, and when the buttons are fastened from that uneven opening
the under front is dragged across under the over front, which is the crossed picture. Two
drafting faults compounded it: the shell's neck point sat on the trapezius edge, 13 cm from the
centre, so the collarless neck had nothing to hold (fixed: the neck base above), and the shoulder
seam ran 4 cm past the shoulder tip (fixed: the tip). Neither alone drapes the waistcoat on the
muscular man, whose chest and arm roots in the A-pose hold the armholes up; the mannequin, with
its arms nearer its body, draped it cleanly from the first (fronts at the centre while open, the
buttons closing to 2.5 mm), which pointed at the arms. Tried and failed: starting the shell 6 cm
over the shoulders (the fronts fly further), tapering the start's wrap to the shoulders' width at
the top (the torso wrap is already narrower than the pieces on a man, and the taper vanished),
tilting the pieces (an ellipse-bent sheet cannot be tilted without its side seams parting or
crossing: the start would need a bend over the shoulder the template's wraps do not have),
buttoning from the start on every figure (the snap drags the fronts 10–18 cm up over the chest
and the buttons lock the fold), unbuttoning after the snap and buttoning again, fastening the
lowest button alone through the start (it locks the ride-up too), and the arms lowered to the
rig's 12° preset (the hanging upper arm then stands where the side seams start, and they close
through it). What drapes: the slim man with his upper arms 30° out, open and then buttoned,
which the drape test and the pictures now use; the muscular man's waistcoat still rides on his
arm roots at every arm angle (points 6–14 cm high). A sleeveless garment on a rigid avatar
depends on the arms' pose in a way the sleeved ones do not; a gentler start for the shell (the
seams brought together over time, or a start bent over the shoulders) is the engine work that
would free it. Friction is the other lever: with the scene's coefficient raised from 0.3 to
0.55, the textile-on-dry-skin range of the owner's papers (`MENSWEAR_FRICTION`, a diagnostic),
the muscular man's waistcoat buttons too (points 1 cm from drafted, seams 7 mm, tacks 13 mm) and
the slim man's lap loses most of its crumple, though his open fronts still drift before the
buttons close. The skin-friction half of the owner's soft-mannequin branch (measured
textile-on-skin coefficients, off by default there) would bring that to the editor; the tissue
half would not move this garment, which presses the body with nothing but its own weight.

## Menswear: the classic trousers (27 December 2026)

**The classic trousers** (`kind: suit_trousers`, `slacks`; `pleated_trousers`; or `kind:
trousers` with `trousers: classic` or `pleated`; `lower.rs`, `classic_legs`) are re-expressed from
Aldrich's classic trouser block, Jungclaus's pants and Poulin's trouser formula read together,
drafted from the avatar's own measurements with nothing of the books copied:

- Aldrich drafts from the seat, the trouser waist (4 cm under the natural waist), the body rise,
  the inside leg and a bottom width, on a crease line: the front a quarter of the seat wide with a
  fork a sixteenth of the seat past its fork line, the back fork half as far again, the back two
  centimetres wider than the front at knee and hem and 1.5 cm wider still at the knee, the back
  waist raised and darted, a crutch-ease wedge opened at the back fork, the waistband a separate
  strip; Jungclaus builds on the break line (the crease) with the crotch line a quarter of the hip
  plus a pleat's depth from the side, a slanting seat seam, two back darts, and transfers the
  front's seam lengths to the back so the inseams and outseams match; Poulin's formula sets the
  forepart a quarter of the waist across the top and a quarter of the seat across the crotch,
  half the bottom at the hem, a waistband, a small front pleat for normal waists and the trouser
  cut on the centre line so the legs can be widened or narrowed evenly.
- Here the waistband tops a body rise of 28 cm (scaled) over the crotch and the trouser waist is
  measured on the body there (the band cut to it exactly, 4 cm deep); the seat is the fullest hip;
  the crotch line lies a centimetre under the crotch, the knee line half the inside leg and 5 cm
  under it, the hem at the ankle (or `length`: knee, midi, mini for shorts). The front fork runs a
  sixteenth of the seat past its fork line, the back's half as far again; the front is a quarter
  of the seat wide, the back two centimetres wider; each hem is 0.45 of the seat round (the books'
  22.6 cm half width on a 102 seat, 20 in on 40, 46 cm on 102), the back's two centimetres wider
  than the front's each side, the knees 1.5 cm wider still; the crease halves each panel at the
  crotch line and the hem and is drawn front (from the hip, or the waist when pleated) and back
  (from the crotch). The front's centre slants a centimetre at the waist; the back's waist is
  raised 3.5 cm at the seat seam (Aldrich's raise and crutch wedge together) and taken in by a
  2.5 cm dart 12 cm long; the back's hip, waist and fork heights are set so every outseam and
  inseam measures the same on both panels (Jungclaus's transfer), so the seams are sewn without
  ease. The fly is the fronts' centre seam above the fork curve, zipped, its J topstitched on the
  left front; slanted side pocket mouths run from 5 cm in on the waist to the side seam 18 cm
  under it; a 14 cm jetted pocket mouth crosses each back dart 7 cm under the waist. `pleated`
  adds two pleats (3 and 2 cm) to each front, drawn at the waist and eased into the front band,
  which is cut to the trouser waist; `cuffs: turn_up` cuts the hems' last 4 cm as turn-up bands
  of their own in the legs' surface, their ends sewn front to back (a band laid over the leg
  outside it snapped into a ring round the shin at the start and held the hem 8 cm up, the leg
  ruched above it), left out of shorts.
- Not built: the fly facing and shield, pocket bags and facings, the waistband's closure and
  belt loops, the back's second dart, dress provision, the hem's 1 cm back curve; pleats are
  eased fullness, not folds, and a turn-up is one layer, not a fold.

![The suit trousers draped on the slim man, from his left front
](images/menswear/suit-trousers-on-the-man-three_quarter_left.png)

**Measured** (`tests/garment_spec_menswear.rs`): both trouser blocks compile on the muscular man
and the mannequin into four leg panels and a two-piece waistband (the pleated ones with four
turn-up bands), with back darts and a zipped fly and no buttons, sewn without ease but for the
pleated fronts' band, starting clear, and draft on the slim, muscular and heavy men (the heavy
man's 130 cm trouser waist is his seat). Draped on the slim man the suit trousers settle in 2.7 s
with every seam closed to 6 mm, the waistband 2.4 cm and the hems 2.2 cm under where they were
drafted (cut to the measured trouser waist, the band slides down the rigid body until it is as
wide as the band; with 2 cm of ease it slid 5 cm). The pleated trousers with turn-ups settle in 3.2 s with every seam closed to 5 mm, the
waistband 4.1 cm and the hems 3.5 cm under where they were drafted, the legs hanging straight
with a soft break over the turn-ups.

What it took. The turn-ups were first bands laid over the legs outside the hems, as a sleeve's
cuff is: the start snapped each into a ring round the shin and held the hem 8 cm up, the leg
ruched above it (the owner's picture), while the same pleated trousers without them hung 3 cm
under drafted; cut in the leg's surface instead they hang. A waistband with 2 cm of ease slid
5 cm down the slim man before his seat stopped it; cut to the trouser waist exactly it rests
2.4 cm down, and the pleated one, its fronts gathered onto it, 4.1.

## Menswear: the classic shirt (27 December 2026)

**The classic shirt** (`kind: shirt`, `button_up`; a polo with `collar: shirt_collar`,
`front_opening: single_breasted` and `cuffs: shirt_cuff`; `polo.rs`, `yoke`, and the shirt
branches of `compile`, `bodice_pieces` and `finish_polo`) is re-expressed from Aldrich's classic
shirt block (*Metric Pattern Cutting for Menswear*) and Jungclaus's shirt, shirt sleeve and
collar (*Modern Men's Tailoring*), drafted from the avatar with nothing of the books copied:

- Aldrich drafts the classic shirt from the neck size, chest, scye depth, back neck to waist,
  half back, shirt length (81 cm on the 100 cm chest), sleeve length and cuff size (24 cm): the
  body half the chest and 12 cm wide, a back yoke a fifth of the scye depth and 2 cm deep with
  optional pleats at its line, a 1.5 cm button stand and a 3.5 cm facing, side seams that end
  20 cm over the hem and a shaped hem; its own low-capped sleeve, cut less the cuff and the yoke's
  width. Jungclaus builds the shirt from the seventh cervical vertebra with the depth of scye a
  sixteenth of the height and an eighth of the chest, a quarter of the chest and 2 cm each side,
  a 6 cm yoke dropping 1 cm at the armhole (the shoulder seam may move 4 cm forward onto it),
  a shaped hem; his sleeve half the circumference of scye wide, pleated into a cuff 6 cm deep
  and 26 cm round with a 13 cm vent, and his shirt collar a stand and a turndown.
- Here the polo engine's shirt collar (a stand and a fall sewn at the roll seam, the neckline
  widened to the neck's girth and ease) and front buttoned to the hem (over and under plackets)
  stand, and the shirt adds: 16 cm of ease round the chest (the books' 24 and 8); the hem 2 cm
  over the crotch at the centre, rising 5 cm at the sides in a shirttail curve and running
  straight across the last 4 cm where the front is cut open; a back yoke 7 cm deep at the
  centre back, cut across the whole back under its neck point so the shoulder seams move to it
  and each sleeve is sewn to the yoke's and the back's parts of its armhole in one chain; shirt
  cuffs 6 cm deep and the wrist plus 6 cm round (never under the forearm, which a sleeve hung
  from a lowered arm rides up), the sleeve's hem cut 4 cm wider and pleated (eased) into them,
  a 13 cm vent and two pleats drawn, a button on each cuff.
- Not built: the yoke's pleats and the shoulder seam moved onto it, the front facing, the
  sleeve placket's pieces, the collar's styles, side slits; the pleats into the cuff are eased
  fullness.

![The classic shirt draped on the slim man, from his left front
](images/menswear/shirt-on-the-man-three_quarter_left.png)

**Measured** (`tests/garment_spec_menswear.rs`): the shirt compiles on the muscular man and the
mannequin into two fronts, a back and its yoke, the plackets, the collar's stand and fall, two
sleeves and two cuffs, with its buttons down the front, every seam exact but the sleeves eased
into their armholes, the sleeves pleated into their cuffs and the collar stand eased onto the
neckline, and drafts on the slim, muscular and heavy men. Draped on the slim man buttoned from
the start, it settles with every seam closed to 3 mm, its button tacks within 2 mm, the back hem
where it was drafted and the front hems 3 to 4 cm under, the placket down the centre, no cloth
in the body. The polo test that builds the same shirt from its fields still passes, with the two
cuffs the `shirt` style now adds.

What it took. Put on open and buttoned after two seconds, as the waistcoat must be, the shirt's
fronts drifted apart and the buttons dragged them across the chest in an uneven bundle (the
owner's first picture): a shirt's long fronts ride out the shell's start as a jacket's do, so
only the waistcoat is opened first. Buttoned from the start it still carried a fold from the
collar across the chest, in linen as in cotton: tops start on fixed planes 38 cm in front of the
chest and 15 behind the back (`bodice_z`), the fronts snap onto the body in the first tenth of a
second and the buttons lock the folds the snap makes. The shirt now starts a clearance off the
torso's own reach, front and back (as the narrow-strap tops do; the back also behind a heavy
man's waist, which the fixed plane cut through), and hangs smooth.

## Menswear: the suit jacket (27 December 2026)

**The suit jacket** (`kind: suit_jacket`, `suit`; a jacket with `sleeve_style: two_piece`,
`collar: lapel` and a buttoned front; `outerwear.rs`, `side_bodies`, `two_piece_sleeves`) is
re-expressed from Aldrich's classic suit jacket block and suit two-piece sleeve block (*Metric
Pattern Cutting for Menswear*), Jungclaus's single-breasted jacket, jacket sleeve and collar
(*Modern Men's Tailoring*) and Poulin's coat and sleeve formulas (*Tailoring Suits, the
Professional Way*), on the engine's tailored jacket, with nothing of the books copied:

- Aldrich drafts the classic suit jacket on the scye depth, back neck to waist, half back and
  chest, half the chest and 10 cm wide, 76 cm long on the 100 cm chest: a centre back seam
  taking 1.5 cm in at the waist, a side body between a seam 2.5 cm forward of the back width's
  line and the forepart's seam a sixth of the chest further on (19 of the 60 cm half width),
  both seams shaped at the waist, a front dart, two buttons, a breast welt and hip pockets, and
  a two-piece sleeve whose top sleeve is drawn from the armhole's measured curves with 2 to 3 cm
  of fullness and whose under sleeve is 2 cm narrower each side of the seams, the cuff 29 cm.
  Jungclaus builds the jacket from the seventh vertebra with a depth of scye a sixteenth of the
  height and an eighth of the chest, a back seam, a side part between the back width and the
  width of scye, a 1.5 cm waist take-in on each seam, a 3.5 cm lap, an 8 cm lapel; his sleeve
  half the circumference of scye and 1 cm wide, the top sleeve's seams 2 cm either side of the
  fore line and a quarter of the head's depth down the hind one, 3.5 cm of fullness. Poulin's
  formula scaffolds the coat on a working scale of half the chest and 4 in, the back's seam 1 in
  in at the waist, the side body's seams from the back pitch and under the arm, a 1.5 in lap and
  three buttons, and his sleeve on the chest scale with the under sleeve 2.5 in narrower.
- Here the tailored jacket stands (the shell with 14 cm of ease, lapels rolled from the top
  button, the upper collar, buttons, welt pockets) and the suit adds its length, the hem 5 cm
  under the crotch (the books' 76 to 81 cm from the nape), and **the two-piece sleeve**
  (`two_piece_sleeves`): the engine's long set-in sleeve cut at a fore seam a fifth of the
  width from the underarm line and a hind seam 15 % short of it, the top sleeve two thirds of
  the round, the under sleeve's fore side carried across the underarm line by the cone's
  development so it has no seam there, the left sleeve's pieces the right's mirrored (cut the
  same way round on both arms, the two sleeves twisted the jacket the same way), each armhole
  sewn to the top sleeve's half of the head and the under sleeve's part below it in one chain,
  three buttons at each hind seam's hem. Both pieces start on one closed tube round the arm
  (`presets::sleeves_on_arm_closed`: the top piece's centre over the arm, the under piece's
  under it, the tube's radius the two widths over 2π grown until both clear the body and the
  shell, its head levelled with the bodice's shoulder tip, the slack of a grown tube split
  between the two seams). A closed tube round the arm root reaches into the armpit, where a
  hanging arm leaves no room (on the set-in sleeve's lifted, open tube the under sleeve started
  inside the arm; on its own tube round the arm, in the armpit; started further down the arm
  until clear, its cap seams dragged the armholes out along the arms): **the suit jacket is
  put on with the arms raised** (`crate::dressing`, `garment_spec::dressing_degrees`: the
  upper arms turned to 60° out by the rig's bone angle, the garment measured on the body at
  rest and placed round it raised, the arms brought down over 1.6 s by the animation recorder
  with every seam that starts open pulling with at most 6 N until it shuts, `docs/sewing.md`).
- **The side body is not sewn yet.** The books' side body spans a fifth of the chest at the
  armhole, between the back width and the forepart's seam. The shell draws its shoulder at its
  flat width, so its armhole is a 7 cm slant of pattern width from the shoulder tip to the side:
  a front seam cut there meets the armhole up by the shoulder tip, the side body comes out a tall
  sliver that must start clear of the arm root, and its wrap, grown to clear it, started through
  the sleeve (`side_bodies`, `side_body_wrap`: the cut of both strips, their join along the side
  seam and the wrap search are written and kept, unwired). It needs the shell's scye reworked,
  a front pitch an eighth of the chest forward of the side, which is engine work on the top block
  every sleeved garment shares; the centre back seam waits on the same pass.
- Not built: the side body (above), the centre back seam, the front dart, the breast welt
  and the hip pockets' flaps, the sleeve's elbow curve and vents, the lining and facings, a
  shoulder pad.

![The suit jacket draped on the slim man, from his left front
](images/menswear/suit-jacket-on-the-man-three_quarter_left.png)

- Measured (28 December 2026, `tests/garment_spec_menswear.rs`, the slim man, 4.5 s on the
  CPU, put on with the arms raised): the jacket rests within 2.5 cm (back hem), 3.9 and 6.1 cm
  (fronts) of where it was drafted, every seam within 2.8 mm and the buttons' tacks within
  5.6 mm, the sleeves on the arms and the fronts hanging straight; a horizontal fold at the
  midriff remains, the mark of the shell's snap in the first tenth of a second (the quiet
  sewing of `docs/sewing.md` removes it on a garment put on as it stands, but does not
  combine with the arms coming down). Held up until the seams were shut, the sleeves carried
  the body 10 to 20 cm up the torso; sewn quietly with the arms up and then let go, it jumped
  there; the dressing lowers the arms from the first tenth of a second with every open seam's
  pull capped at 6 N. On the set-in jacket the same man's arms 30° out (47° by bone angle)
  carried the jacket 10 cm up the body in 4.5 s and 14 in 9; at the test's 15° (32° by bone
  angle) a set-in jacket rests where drafted.

## Menswear: the double-breasted suit and the overcoat (28 December 2026)

Both on the suit jacket's machinery (`double_breasted_suit`, `overcoat`: style words of
`resolve_style`; `outerwear.rs`), with nothing of the books copied:

- **The double-breasted suit jacket** (`kind: double_breasted_suit`): the suit jacket with
  the engine's double-breasted front and peaked lapels (`tailor_fronts`, `lapel_collar_double`),
  the suit's 14 cm of ease round the chest, the fronts lapped 7 cm past the centre, six
  buttons in two columns 4.5 cm either side of the centre, no cuff buttons (the two-piece sleeve carries them), welt
  pockets, wool, the engine's set-in sleeves, put on as it stands and sewn quietly (`docs/sewing.md`).
  Re-expressed from Jungclaus's
  double-breasted jacket (the front edge 6 cm past the centre at the waist and 7 at the hem,
  buttons 4.5 cm either side of the centre in rows 12 cm apart, a 10 cm peak lapel) and Aldrich's
  double-breasted front (button lines 5 cm either side of the centre, a 2 cm button stand) and
  reefer collar; Poulin's base collar formula covers "coats having a long revers, such as the
  two-button style and the double-breasted". The engine's lap and rows are a peacoat's
  (`DB_EXTENSION` 7 cm, `BUTTON_ROWS`); the lapel's width is the engine's.
- **The overcoat** (`kind: overcoat`): the double-breasted suit cut to the knee with the
  engine's coat ease of 17 cm, on Aldrich's basic overgarment block ("a block developed to create classic coats":
  half the chest and 10 cm wide, the scye 4.5 cm deeper than its depth, the back a half back
  and 3 cm) and Jungclaus's double-breasted coat (half the height and 30 cm from the nape,
  the front edge 11 cm past the centre, buttons 9.5 cm either side in rows 18 cm apart, a
  peak lapel). Here the lap and the button columns stay the jacket's (7 cm, 4.5 cm); an
  overcoat's hem 2 cm under the knee (`Length::Knee`); set-in sleeves. The overgarment
  block's deeper scye is not drawn: the shell's armhole is the jacket's.
- Why set-in sleeves, not the suit's two-piece: a two-piece sleeve needs the dressing start,
  and dressed with the arms raised both double-breasted blocks were thrown about within a
  third of a second (side seams half a metre open, cloth at 7 to 20 m/s) with every cap tried
  on their open seams, all of them, the sleeves' only, or the suit's ease instead of the
  coat's; the lapped front, four layers deep at the centre, is left loose by the capped seams
  while the body moves and tangles. Set in and sewn quietly as they stand, they close.
- Not built: the coat's deeper scye and its fly front, flap pockets, a back vent, a velvet
  collar; Jungclaus's raglan coat and Aldrich's easy-fitting overgarment block; the two-piece
  sleeve on either (the dressing start, `docs/sewing.md`, #107).

![The double-breasted suit jacket draped on the slim man, from his left front
](images/menswear/double-breasted-suit-on-the-man-three_quarter_left.png)

![The overcoat draped on the slim man, from his left front
](images/menswear/overcoat-on-the-man-three_quarter_left.png)

Measured on the slim man (`tests/garment_spec_menswear.rs`, CPU, 4.5 s, put on as they stand
and sewn quietly, the sleeves set in last): the overcoat rests its back hem +7.8 cm and its
fronts +9.5 and +8.7 cm from the draft, widest seam 5.1 mm, the buttons' tacks 8.2 mm; it
rests high because its
shell starts clear of the hands beside the thighs (its shoulder seams 54 cm open against the
suit's 41) and closing them draws the whole coat up the body, so its test allows 10 cm. The
double-breasted suit rests +3.1, +4.5 and +4.1 cm with its tacks within 1.5 mm and every
other seam within 3 mm, but its right sleeve rests 8 cm from its armhole at the back and
open along its own underarm seam: the
sleeve's tube snaps shut round the arm in the first steps of the sewing and twists, where the
single-breasted suit's sleeve, started a centimetre away, closes (`docs/sewing.md` lists the
starts tried). The drape test holds that sleeve's seams as a known fault until the start
changes (#106, #109).

## Womenswear: the basic bodice (28 December 2026)

`kind: bodice` (`bodice_block`), or `bodice: block` on a top, builds the close-fitting bodice
block in `src/garment_spec/womenswear.rs`, re-expressed from the women's pattern-cutting
books the owner supplied, with nothing of them copied:

- **The frame and the armhole** follow Aldrich's close fitting bodice block (*Metric Pattern
  Cutting for Women's Wear*, 4th ed., "The Close Fitting Bodice Block", pp. 14–15, and
  "Shaping the Waist", p. 27): a rectangle half the bust and 5 cm wide, the scye depth, the
  waist and the hip squared across from the centre back; the back neck a fifth of the neck
  size less 2 mm wide and rising 1.5 cm to the neck point; the back shoulder a centimetre
  longer than the front with a 1 cm dart 5 cm long at its middle; the back width's vertical
  half a centimetre out, the chest's vertical half the chest and half the dart in from the
  centre front, the side seam halfway between them; the back shoulder's level a fifth of the
  scye depth less 7 mm under the nape and the front's 1.5 cm lower; the bust point halfway
  along the front's width and 2.5 cm under the scye line; the bust dart from the front neck
  point to it, the chart's dart wide; the front armhole's pitch a third of the way up the
  chest's vertical; the armhole clearing the corners of the verticals and the scye line by
  2.5 cm (back) and 2 cm (front); the waist taken in a sixth of the shaping at each side seam,
  3.5 twelfths in the back dart and 4.5 in the front's, the darts on the halves of the back
  width's and the chest's verticals.
- **The darts' legs are trued equal** as Bray folds and cuts them (*Dress Pattern Designing*,
  "The Bodice Block", ch. II, and its dart manipulation, ch. VI), **the bust dart and the
  front waist dart stop 2 cm short of the bust point** as Armstrong's working pattern
  (*Patternmaking for Fashion Design*, "the basic pattern set", dart point ⅝ in. below the
  bust point) and Aldrich's refinements do, and **the bust dart is turned to the underarm**
  about its point, as Aldrich's toile and Bray's underarm dart have it (the shoulder, the
  armhole and the side seam above the dart turn until the dart's far leg lies on its near one,
  and the wedge opens at the side seam 6 cm under the scye line): drafted and draped with the
  block's dart at the neck point, its 24 cm mouth crumpled the neckline into a collar and
  rested 5 cm open. The back's side seam is bent where the front's dart leaves it, so the two
  are exactly as long. Bray's proportions agree with Aldrich's within a
  centimetre at the reference size (half the bust and 5, a 7–7.5 cm shoulder dart, the back
  width's vertical plus 2 cm for the shoulder point); Armstrong's draft, driven by diagonals
  from the centre front waist (shoulder slope, bust depth, strap), was consulted and not
  followed; Erwin's *Practical Dress Design* has no draft and gave only ease tolerances;
  Stringer's *Pattern Drafting for Dressmaking* body foundation (a quarter of the bust and 3
  cm of tolerance on the front) was consulted for its underarm dart from the front length
  less the back length.
- **Every length is the avatar's own.** The bust, the waist and the hip are the body's girths;
  the neck width is the engine's neck point on the shoulder line, which on the mannequin
  draws a neckline 38 cm round against a neck base of 37 (`neck_base`: the horizontal
  section 2 cm under the shoulder line, where the neck meets the shoulders; the engine's
  neck girth, taken 3 cm above the line, reads 47 there because the mannequin's sections
  above the line reach the jaw). Widening the neck to the base and a centimetre was tried
  and undone: it moved the shoulder seams out past the arms' roots, and the arms came out
  through the shoulder seams of the sleeveless bodice while the princess dress's back neck
  splayed at its zip. The shoulder seam is the engine's neck point to its shoulder tip;
  the back width is the distance between the shoulder joints less 2 cm (the joints sit inside
  the deltoids, where the sleeve seams run) and the chest 2 cm narrower, as Aldrich's chart
  has them; the scye depth follows the chart's rule by size (21 cm at a 88 cm bust, half a
  centimetre a size, scaled by height) and is kept a centimetre under the armpit; the bust
  dart is 1 cm and 1.2 times the bust's projection over the ribcage (`Body::bust_projection`:
  7 cm at a 5 cm projection, the chart's dart at size 12), between 2 and 10 cm; the nape to
  the waist and the front neck point to the waist over the bust are measured along the
  body's 5 cm profile, as a tape takes them (the avatar's vertices are too sparse down the
  back for a finer line), and the front's top line sits above the back's by the front's extra
  length, Aldrich's "front shoulder to waist". A bodice hung from the shoulders sits above
  the shoulder line and loses length going round the body, so the nape to the waist is at
  least the vertical drop and the engine's measured 6 cm (`Block::shoulder_length`): drafted
  to the back's measured length alone (37 cm on the mannequin) the block's waist rested 7 cm
  above the body's; at 41 cm it rests within 2.
- **Pieces:** `bodice-front` and `bodice-back`, each cut whole, sewn at the shoulders (the
  back's in two lengths round its dart), the sides, and in six darts: the bust darts, the back
  shoulder darts and a waist dart each side of each piece. A round neckline, sleeveless; the
  block refuses other necklines and straps until its sleeve is drafted (Aldrich's one-piece
  sleeve, next). To the waist by default (`length: waist`); cut longer, the sides are shaped
  at the waist and run out to the hip without waist darts.

![The basic bodice draped on the mannequin, from her left front
](images/womenswear/bodice-on-the-mannequin-three_quarter_left.png)

![The basic bodice with its one-piece sleeves draped on the mannequin, from her left front
](images/womenswear/bodice-long-sleeves-on-the-mannequin-three_quarter_left.png)

Measured on the mannequin (`tests/garment_spec_womenswear.rs`, CPU, sewn quietly): the block
is drafted for a 86 cm bust and 10 of ease, a 70 cm waist and 6, back width 33.2, chest 31.2,
shoulder 12.2, scye depth 22.0, a 3.6 cm bust dart, 41.2 cm from the nape to the waist (the
hang; the profile measures 37.2) and the same at the front; it settles in 2 s with its front
waist +1.6 cm and its back waist −0.6 cm from the body's, every seam and dart within 1.4 mm
and no cloth in the body. The petite avatar's block (84/67, 38.5 cm back and 41.7 front) and
the six figures of the sweep (busts 80 to 124 cm, an apple and a pear) compile, are sewn
cleanly and start clear.

With its sleeves (`straps: long_sleeves`) on the mannequin: the head 14 cm high on a 42 cm
armhole and 34 cm wide (the petite avatar's 13 on 40, 32 wide), the sleeve to 2 cm above
the wrist; it settles in 4 s with its front waist +2.3 cm and its back waist +0.5 cm from the
body's, every seam within 3.4 mm, the sleeves hanging from the shoulder tips. Sewn with the
shell's seams, the sleeves pinned the shoulder tips to the arms within a tenth of a second
while the neck ends of the shoulder seams were still 15 cm apart, and those hooked on the
neck and rested 4 to 6 cm open; the quiet sewing now sets the sleeves in after the shell
(`docs/sewing.md`), as a tailor does.

### The tailored skirt block

`kind: fitted_skirt` (`pencil_skirt`, `tailored_skirt`; `a_line_skirt`), or `skirt: block` on
a skirt, builds Aldrich's tailored skirt block ("The Tailored Skirt Block", pp. 78–79, and its
adaptations, pp. 80–86), re-expressed from the figure in `womenswear::skirt`:

- **The block.** The hip and 3 cm of ease round, the side seam 1.5 cm forward of the hip's
  half (the back a quarter of the hip and 1.5, the front a quarter); the waist to the hip the
  body's own; the side waist points raised 1.25 cm and the side seams bowing out half a
  centimetre to the hip bone; the waist a centimetre eased onto a straight band 4 cm deep. The
  waist's reduction from the hip (the book's 13 cm at size 12) is shared in the book's
  proportions: the back's side seam a quarter, the front's a little more, the two back darts
  together four thirteenths and the front dart two, no dart wider than 3.5 cm (the book's
  2.5 for a small waist, Armstrong's 1⅜ in. at most) and the rest to the side seam; the back
  darts at the thirds of its waist, 14 and 12.5 cm long, the front's a third of the way in
  from the side, 10 cm long. Below the hip the block is straight; a hem narrower than the
  avatar's stance is widened to clear it, as the engine's skirts are.
- **Its adaptations by the silhouette** (the book's straight skirt, basic A-line and extra
  flare): `fitted` keeps the block; `a_line` closes half of each dart into flare at the hem
  (the dart's angle times the length below its point) and adds 2.5 cm at each side seam's
  hem; `fit_and_flare` closes the darts whole. The book opens the flare at the darts' lines
  and the panels swing; here the two pieces keep their shape and the flare is taken at the
  side seam, the same width at the hem.
- Bray's standard skirt block (strips spread at the knee by a tenth of the hip, the waist
  reduction into a side dart and two back darts) and Armstrong's basic skirt (the darts from
  a chart by the hip's excess over the waist) were consulted; Aldrich's is followed for its
  made-to-measure form.
- **Pieces:** `skirt-front` and `skirt-back` with their darts, `waistband-front` and
  `waistband-back`. Knee-length by default (`length: knee`), wool.

![The fitted skirt draped on the mannequin, from her left front
](images/womenswear/fitted-skirt-on-the-mannequin-three_quarter_left.png)

![The A-line skirt draped on the mannequin, from her left front
](images/womenswear/a-line-skirt-on-the-mannequin-three_quarter_left.png)

Measured on the mannequin (`tests/garment_spec_womenswear.rs`, CPU, sewn quietly): the block
is drafted for a 102 cm hip and 3 of ease, a 70 cm waist and 1, a 22.3 cm hip depth, the side
seams taking in 4.5 cm each and the darts 2.6 cm; the fitted skirt settles in 2.7 s with its
band's top 0.5 cm under the waist and its hem within 0.6 cm of its drafted length (2 cm under
the knee), every seam within 4.8 mm; the A-line, its darts 1.3 cm and the rest in the flare,
within 0.9 and 1.3 cm with its seams within 5.5 mm. The petite avatar and the six figures of
the sweep compile, are sewn cleanly and start clear. Found drafting it: the band takes the
top of the skirt's length (drafted to the whole length the hem rested 5 cm low), and every
seam of a front and back pair, the side seams from the waist to the hip and from the hip to
the hem, must be congruent for the audit, so the two pieces take in the same at the side,
flare the same and widen the same for the stance, and a dart's point sits on its mouth's
perpendicular bisector though the waist slants.

### The tailored trouser block

`kind: fitted_trousers` (`tailored_trousers`), or `trousers: block`, builds Aldrich's classic
tailored trouser block for women ("The Classic Tailored Trouser Block", pp. 98–99) as a
second set of numbers on the classic trousers' draft in `lower.rs` (the men's block from the
same author's menswear volume, re-expressed for the suit trousers): the construction is one,
the frame a body rise over the crotch, the fork a sixteenth of the hip and half a centimetre
past the fork line and the back's half as much again, the front a quarter of the hip and
half a centimetre wide, the centre front slanted a centimetre, the back's seam lengths
transferred from the front's. The women's numbers: a 2 cm dart on each front's crease, 10 cm
long; two 2 cm darts on each back at the thirds of its waist, 12 and 10 cm long, where the
men's has one of 2.5; the back's centre raised 2 cm (the men's 3.5); the back a centimetre
and a half wider than the front at the hip and a centimetre at the knee and hem (the men's
two); the knees 1.3 cm wider than the hems; the hems 0.47 of the seat round (the book's 22 cm
bottom width on a 94 cm hip; the men's 0.45). The crease halves each panel as the men's does:
the book's crease, a twelfth of the hip and 1.5 cm from the fork line, falls within half a
centimetre of it. The waistband, the zipped fly, the creases and the back pocket mouths are
the classic draft's. Bray's and Armstrong's books have no trouser draft; Aldrich's is the
source.

![The fitted trousers draped on the mannequin, from her left front
](images/womenswear/fitted-trousers-on-the-mannequin-three_quarter_left.png)

Measured on the mannequin (`tests/garment_spec_womenswear.rs`, CPU, sewn quietly): drafted
for a 78 cm trouser waist 28 cm over the crotch and a 102 cm seat, the waistband 4 cm deep,
102 cm from its top to the hem, 46 cm round each hem; the trousers settle in 2.5 s with the
band's top 0.3 cm over its line and both hems 1.9 cm above the ankle, every seam within
6.8 mm. The petite avatar and the six figures of the sweep compile, are sewn cleanly and
start clear, and the men's suit and pleated trousers draft and drape exactly as before the
draft's darts and waistband chains were generalised.

### The strapless foundation

`kind: strapless_foundation` (`foundation`), or `straps: strapless` on the block, builds a
strapless foundation on the bodice block's frame (`womenswear::strapless`), re-expressed from
Armstrong's strapless princess foundation (*Patternmaking for Fashion Design*, "Strapless
foundation and interconstruction", and her contouring guidelines) and Aldrich's strapless
lingerie block (p. 108–109), with Bray's rule for low-cut tops (the bust dart deepened, the
side seams tightened) in agreement:

- **Closer than the block.** The bust's ease is cut from the block's 10 cm to 4 at the side
  seams (Aldrich's 1.5 cm at each), the top edge a centimetre closer again at each side seam
  (her 1 cm at the top edge), the waist cut to the body's own girth with no ease (Armstrong's
  waist stay is cut an inch short of the pattern's waist; the engine has no stay, and a
  woven waist cut an inch under the body's could not shrink to it and gaped 13 mm at every
  seam instead); the waist darts close into the panel
  seams with half a centimetre more on each leg under the bust (Armstrong's semi-fit contour
  of 3/16 in.); the bust dart is absorbed into the front panel seam, whose two edges are
  drawn convex by a third of the dart's width and stand out in a dome, as the corsets' gores
  and the bra's cups do. The top edge runs from 6 cm over the bust point at the centre front
  (Armstrong's 3 in. bust circle) to 7 over the bust at the panel seam, to the underarm at the
  side, and slopes down the back to 15 cm over the waist at the centre back, where it is
  zipped.
- **Pieces:** a front on the fold, side fronts, side backs and backs, seven panels, all
  interfaced (the engine's strengthened panels, as the corsets' gores are boned); the seams
  the panel seams, the side seams and the zipped centre back. Armstrong's boning on every
  seam, her top-edge stay holding ⅛ in. of ease a section and her waist stay an inch short
  are not modelled: the engine has no bone channels or stays, and the interfacing stands
  for the firm foundation.
- **Held by cut alone** on the rigid mannequin, and started 4 cm high: as the seams draw
  the panels round the body they are dragged down the belly and hips, and placed where it
  is drafted the foundation settled 4 cm under the waist, with 4 cm of waist ease or none
  (the lingerie note's strapless bra starts 8 cm high for the same reason). The drape test
  holds the waist to the body's and reports where the top edge rests.

![The strapless foundation draped on the mannequin, from her left front
](images/womenswear/strapless-foundation-on-the-mannequin-three_quarter_left.png)

Measured on the mannequin (`tests/garment_spec_womenswear.rs`, CPU, sewn quietly): the panel
seams take in 3.9 cm (front) and 3.2 (back) at the waist and the side seams 1.3, the front
seam's dome 1.2 cm; the foundation settles in 1.5 s with its waist 1.6 cm under the body's
and its top edge 5.9 cm over the bust line at the centre front (drafted at 6), every seam
within 8.9 mm. The petite avatar and the six figures of the sweep compile, are sewn cleanly
and start clear; the panels start a centimetre and a half apart and the dome's bulges
further, since panels touching edge to edge in one plane are refused by the contact model.

### The princess-line dress

`kind: princess_dress` (`princess`), or `bodice: princess` on a dress, builds the princess line
on the block's frame (`womenswear::princess`), re-expressed from Aldrich's princess line
(p. 114: the bust dart to the centre shoulder, the panel lines through the waist darts'
bases, flare 3.5 cm at the panel seams, 5 at the side seams and 2 at the centre back), Bray's
princess dress on the panel bodice (*More Dress Pattern Designing*, Plates 1–2: the panel's
shoulder point half the shoulder from the neck point, the waist point on the dart, the skirt
seams ruled up into the bodice above the hip) and Armstrong's princess-line dress (the
styleline from the shoulder dart's leg to the bust point and the waist dart, the panels
pivoted at the bust point):

- **The seams.** The front seam starts at the shoulder's middle: the front panel's shoulder
  is the block's with its bust dart closed (turned about the dart point) and the side front's
  is the block's own, so the dart's angle opens between the two panels' seam edges at the
  shoulder and closes at the dart point, 2 cm under the bust point, where both edges are as
  long; above it the edges are drawn convex by a third of the dart's width, as the
  foundation's are. The seam runs through the waist dart's legs, closes again at the hip, and
  flares to the hem. The back seam starts at the shoulder dart's legs and runs to a point on
  the waist dart's line as far from both legs as from both waist points, so its two edges are
  equal, then through the waist dart and the hip to the hem. The side seams are the block's
  to the hip and flare below; the centre back is zipped and flares 2 cm.
- **The panels:** a front on the fold, side fronts, side backs and backs, seven, from the
  shoulders to the hem with no waist seam; the block's neckline and armholes, its one-piece
  sleeve when `straps` asks (the sleeve is set into the side panels' armholes). Knee-length
  by default.

![The princess dress draped on the mannequin, from her left front
](images/womenswear/princess-dress-on-the-mannequin-three_quarter_left.png)

Measured on the mannequin (`tests/garment_spec_womenswear.rs`, CPU, sewn quietly): the panel
seams take in 3.6 cm (front) and 2.8 (back) at the waist and the side seams 1.6, the front
seam's dome 1.2 cm, 107 cm from the shoulder line to the hem; the dress settles in 3 s with
both hems within 3 cm of their drafted length (2 cm under the knee), every seam shut but the
neck corner of the right shoulder seam, 2 cm open, and the zip's top, 1 cm, where the back
neck's two halves meet; the drape test holds the dress to 25 mm with that said. The petite
avatar and the six figures of the sweep compile, are sewn cleanly and start clear. Found
drafting it: the side panels start 4 cm nearer the centre than they are drafted, a layer in
front of and behind their neighbours. Set out beside the front panel at the block's own
place, their shoulder straps spanned the arm's root, the arm pushed them outside as the
seams drew the panels round, and each arm came out through the top of the panel seam
instead of the armhole, the seam's top 9 cm open (the owner saw it in the picture before
the trace named it); inside the root, the armhole edge wraps round the arm as the
one-piece block's does.

### The empire-line dress

`kind: empire_dress` (`empire`), or `bodice: empire` on a dress, builds the empire line on the
block's frame (`womenswear::empire`), re-expressed from Armstrong's Classic Empire bodice and
empire foundation (*Patternmaking for Fashion Design*, the contouring chapter and the torso
foundations: the empire line squared from the centre front tangent to the 3 in. bust circle,
¾ in. lower at the centre front, the midriff's height ¾ in. less at the side and 1¼ in. less
at the centre back, the dart legs contoured under the bust, the lower section's darts
widened at the line), Aldrich's high-waisted camisole dress (p. 110: the waist shaped 2 cm
front and back under the bust, the skirt flared 7 cm at the dart openings, 6 at the side
seams and 4 at the centre front and back) and Bray's brassiere-top petticoat (*More Dress
Pattern Designing*, ch. VIII: the join well above the natural waist, the skirt flared by
slashing to the dart point):

- **The bodice** is the block's upper part (the shared `tops`: the neckline, shoulders, back
  shoulder darts, armholes and the bust dart turned to the underarm) cut off on the empire
  line, 7.6 cm under the bust point and dipping 2 cm at the centre front and at the side, 3
  at the centre back, and fitted there to the body's under-bust girth and 2 cm of ease,
  shared between front and back as the bust's widths are: the side seams take in a further
  1.2 cm at the line (Armstrong's side ease), and the block's excess over the target goes
  into a dart under each bust, pointing to 2 cm under the bust point, and under each shoulder
  blade, 6 cm long, no dart wider than 5 cm.
- **The skirt** hangs from the line: its top is the bodice's edge with the darts closed (a
  length to the dart's line and a length from it, so the seam's two sides are exactly as
  long), its sides flare 6 cm and the dart's line 7 at the hem, taken together at the side
  seam, the centre back 4; the hem is widened when the skirt would be narrower than the hip
  and its ease at the hip line or than the avatar's stance.
- **Pieces:** an upper front and an upper back, a skirt front and a skirt back, all on the
  fold (a seam at the centre back opened 4 cm at the neck under the skirt's pull), the centre
  back's flare taken at the sides, closed by a zip drawn in the left side seam; the block's
  neckline and armholes, and its one-piece sleeve when `straps` asks. Knee-length by default.

![The empire dress draped on the mannequin, from her left front
](images/womenswear/empire-dress-on-the-mannequin-three_quarter_left.png)

Measured on the mannequin (`tests/garment_spec_womenswear.rs`, CPU, sewn quietly): the bodice
is cut off 8 cm under the bust point and fitted there to 73 cm (the under-bust and 2 of ease)
with darts 37 and 36 mm wide, the skirt flaring 23 cm at each side to the hem; the dress
settles in 3.5 s with both hems within 0.6 cm of their drafted length and every seam within
3.1 mm. The petite avatar compiles, is sewn cleanly and starts clear; of the six figures of
the sweep, the one whose waist sits within a centimetre or two of its bust point is refused
with that said, and the rest draft. Found drafting it: a seam at the centre back opened 4 cm
at the neck under the skirt's pull (the backs are cut on the fold and the dress zips at the
side), and the neck measurement described above.

Not built: the easy fitting block, the two-piece sleeve, the neckline and dart variations
(Aldrich's dart rotations about the bust point, Armstrong's dart-manipulation principle), the
front waist lowered 1 cm at the centre (the skirt's waist would have to follow), and the
lingerie, princess and empire adaptations, which the dress blocks will take up; of the
skirt, the gored, pleated and panel skirts and the skirt block on a dress (`kind: dress`
with `skirt: block` is refused for now).
### The evening gown

`kind: evening_gown` (`ball_gown`, `gown`), or `bodice: gown` on a dress, builds the
eveningwear classic on the strapless foundation (`womenswear::gown`), re-expressed from Dawn
Cloake's full skirt on a bodice (*Cutting and Draping Party and Eveningwear*, Batsford 1998,
"Full skirt on bodice": a strapless dress with a lowered, shaped waistline and a fully
gathered skirt, cut to any length from a ballerina mini to full length, on the dress block
with the fully contoured strapless panel-line bodice; the lowered waistline drawn on, the
princess flare lines drawn on the skirt, the skirt panels traced off separately and slashed
and spread to double their width from the upper edge to the hem), with her princess-line rule
for a hem (8 cm each side of the side and panel seams doubles a 96 cm hem) and her strapless
chart (the no-armhole strapless block, very snug, boned on or near the main seams):

- **The bodice** is the foundation's seven panels (`strapless_cut`, shared with the
  foundation, whose output is unchanged) run on below the waist to a lowered line: 6 cm
  under the waist at the centre front, where it comes to a point, 4.5 at the front panel
  seams, 3.5 at the side seams and 3 at the back panel seams and the centre back, on a
  1.75 m body. The body is wider there than at the waist: its girth at the line's mean
  depth with 2 cm of ease, less the foundation's waist, is shared equally among the six
  seam edges of each half (15 mm each on the mannequin, whose line is 85.3 cm round), the zipped centre back
  staying straight. Every seam carries a second edge below the waist, congruent with its
  partner's. The panels are interfaced as the foundation's are.
- **The skirt** is seven panels matching the bodice's, each top the bodice edge under it
  stretched across 1.6 times (the engine's fullness for a skirt gathered onto a bodice, in
  place of Cloake's doubling: hers is cut for the fabric and the gathers, and 1.6 is what the
  engine's eased seams have carried on the generic gathered dress), gathered onto it in an
  eased seam; each seam edge flares 8 cm to the hem, Cloake's amount, so the hem is 1.6
  times the lowered line and fourteen flares round, 2.48 m on the mannequin, the skirt's tops 1.36 m; to the
  floor, 1.5 cm over it, unless `length` says otherwise. The skirt's seams continue the
  bodice's: the panel seams, the side seams and the centre back, zipped through both.
  Every skirt panel takes a layer of its own behind its neighbour, since at 1.6 times the
  body they would overlap in one plane.
- **Not modelled:** Cloake's boning and stays (the interfacing stands for them, as in the
  foundation); her lowered waistline drawn by eye on the stand is five numbers here; the
  hem is plain, with no facing and no train; the slashed-and-spread panel of the book is a
  straight-sided panel here, its fullness taken by the seam's gathers; no petticoat.

![The evening gown draped on the mannequin, from her left front
](images/womenswear/evening-gown-on-the-mannequin-three_quarter_left.png)

Measured on the mannequin (`tests/garment_spec_womenswear.rs`, CPU, sewn quietly):
the lowered line is 85.3 cm round, 15 mm let out at each of its six seam edges a side; the
skirt's tops 1.36 m round, gathered 1.6 times onto it, the hem 2.48 m. The gown settles in
4 s with its front hem 3.7 cm and its back hem 1.8 cm under the drafted 1.5 cm over the
floor, the point of its waistline 3.4 cm under the drafted 6 cm below the waist and its top
edge 4.0 cm over the bust line at the centre front (drafted at 6): the skirt's weight drags
the foundation down the body until the hips hold it, and starting it 2 cm higher again
leaves it where it was with the top edge a centimetre lower. Every seam is within 11 mm, the
widest the back panel seams, as the foundation's are. The petite avatar and the six figures
of the sweep compile, are sewn cleanly and start clear; the two skirt side fronts and the
two side backs would meet at the centre on the apple figure's waist in one plane, so every
skirt panel but the front has a layer of its own.

### The bias-cut slip dress

`kind: bias_dress` (`slip_dress`, `bias_cut_dress`, `bias_slip`), or `bodice: slip` on a
dress, builds Armstrong's slip dress with a slinky skirt on the block's frame
(`womenswear::slip`), re-expressed from *Patternmaking for Fashion Design*, "Patternmaking
for bias-cut dresses" (Vionnet's bias: as it stretches in length its width decreases, the
crossgrain hangs longer, the stretch does not return; the slip dress: a bra gathered under
the bust over a princess bra lining, the princess bra top ¼ in. above the 3 in. bust arc
and sloping lines to the centre back, a back strapless band with its darts closed and
blended; the empire skirt on the true bias, drafted from the torso foundation by closing the
waist darts, the darts' intake and an inch quartered at the hip and doubled at the hem, the
side seam from the hip's outermost point through that mark, the hem parallel to the hip
line; the bias allowed to stretch overnight with weights and the side seams and hem recut by
the stretch; the bra-tops on the lengthwise grain, both skirts' bias running the same way),
with Cloake's note that bias clings and falls softly and Erwin's that a narrow slip cut on
the bias is unsatisfactory while a full evening dress cut so fits the hips snugly and flares
below:

- **The bra-top** is the block's frame over the bust: its edge 4.5 cm over the bust point at
  the centre front and at the straps' roots (Armstrong's quarter inch over the bust arc),
  the straps the engine's spaghetti straps, 2 cm wide, rooted over the bust points and sewn
  at the shoulder line's middle front to back; the back a band 6 cm deep at the centre back
  rising to the straps and the underarm. All the block's dart control closes under the bust,
  as Armstrong's gathered bra has it: the side region of the front is turned about the bust
  point by the bust dart's angle (8.3° on the mannequin), and the under-bust line is
  fitted to the body's girth there with 2 cm of ease, as the empire line is, in a dart under
  each bust and each shoulder blade up to 6 cm wide, the rest taken in at the side seams,
  the same on both pieces so they stay congruent (on the mannequin darts 52 mm wide in front and 38 behind, the side seams taking in 2.1 cm, nothing left over). The under-bust seam
  dips 2 cm at the centre front and at the sides and 3 at the centre back, as the empire's.
- **The skirt**, front and back on the fold with their grain at 45°: its tops the under-bust
  line with the darts closed, straight down to the hip, let out equally on both pieces to
  the hip and 2 cm of ease, then straight to the hem by Armstrong's flare (the block's waist
  darts and an inch, halved at each side seam edge: 7.4 cm on the mannequin, a 1.34 m hem), the hem
  level, to mid-calf unless `length` says otherwise. The engine's cloth is orthotropic, so a
  45° grain gives the skirt the bias's give along the body: it stretches under its own
  weight as the book has it stretch overnight, and nothing is trimmed for it; the drape test
  reports the drop.
- **Zipped** in the left side seam through the bra-top and the skirt.
- **Not modelled:** the gathered outer bra over the princess lining (one layer stands for
  both, darted where hers gathers), the twist bodice, the all-in-one dress and the method
  that measures the stretch first; the recut after the hang; a hem facing.

![The bias-cut slip dress draped on the mannequin, from her left front
](images/womenswear/bias-dress-on-the-mannequin-three_quarter_left.png)

Measured on the mannequin (`tests/garment_spec_womenswear.rs`, CPU, sewn quietly):
the bra-top's bust dart closes under the bust in a 52 mm dart (38 behind), the side seams
take in 2.1 cm at the under-bust line, the skirt is let out 8.1 cm a side to the hip and
flares 7.4 cm at each side seam edge to a 1.34 m hem. The dress settles in 3 s with both
straps shut (every seam within 2.4 mm), its bra-top's edge 2.5 cm under the bust line at the
centre front (drafted 4.5 cm over the frame's bust point) and its hems 3.4 (front) and 3.1
cm (back) under mid-calf: the bias skirt stretching under its own weight, as Armstrong hangs
it to do, and the dress hanging on its under-bust seam rather than its straps (straps 2 cm
shorter at each end left it 1.3 cm lower). Found drafting it: a strap's two ends sewn with
their ends crossed, or meeting on the shoulder's slope, locked 15 cm apart on one side with
the strap caught under the shoulder; met 3 cm above the shoulder line and sewn straight, both
shut in 0.3 s. The petite avatar compiles, is sewn cleanly and starts clear; of the six
figures of the sweep, the one whose waist sits within a centimetre or two of its bust point
is refused with that said, and the rest draft.

### The tailored jacket

`kind: tailored_jacket` (`womens_suit_jacket`, `womens_suit`), or `bodice: block` on a
jacket, cuts the suit jacket's machinery (`outerwear.rs`: the tailored shell with 14 cm of
ease, the fronts cut over with notched lapels rolling from the top button, the upper collar,
welt pockets and the two-piece sleeve put on with the arms raised, `docs/sewing.md`) to the
women's tailored block (`outerwear::womens_cut`, `shape_waist`), re-expressed from Aldrich's
tailored jacket blocks (*Metric Pattern Cutting for Women's Wear*, "The tailored jacket
blocks": the close-fitting block on the scye depth and 3 cm, half the bust and 8, half the
back width and 1, the shoulder and 1.5 including 0.5 of ease, the 7 cm dart, no allowance for
shoulder pads; her standard waist shaping, 1.5 cm at the back seam, 1.5 to 2 at each side
seam edge and darts; her close-fitting tailored jacket with its back seam, panel line, side
seam moved 2.5 cm back and reefer collar) and Armstrong's jacket foundation (the torso
foundation enlarged, room for a quarter-inch pad), with Cloake's dressmaker jacket (the dress
block widened half a centimetre at the seams and the shoulder lengthened 0.5 cm) read beside
them. Cut to a modern line rather than the books' defaults where they date it:

- **The shoulder** ends at the measured shoulder point and Aldrich's 0.5 cm of ease
  (`WOMENS_SHOULDER_EASE`), with no extension and no pad: the men's suit jacket's block
  carries 2 cm of extension each side. The armhole is deepened from there for the sleeve as
  the men's is (`armhole_for`).
- **The waist** is shaped in 2.5 cm at each side seam edge (`WOMENS_WAIST_IN`, Aldrich's
  side-seam share rounded up for the back seam and darts the engine's shell does not cut): a
  waist point on each front and on the back, the side seams sewn as two lengths, as the
  waistcoat's are; 10 cm less round at the waist than at the bust.
- **The lapel** is four fifths of the men's (6.4 cm, `WOMENS_LAPEL`); the fronts lapped as
  the suit's, two buttons, welt pockets.
- **Hip length**, 3 cm under the hip line, against the suit's seat length; the hem let out
  for a figure whose hip is wider than its bust, as the single-breasted suit's is.
- **The numbers a tailored jacket is compared by** are in every tailored jacket's notes, the
  men's cut and the women's alike: the shoulders point to point against the body's, the ease
  round the bust, the waist round against the body's, the hem round, the lapel's width. The
  owner's regression for the alterations work, the mannequin reshaped toward the male
  proportions and the women's jacket compared with the men's, is a comparison of these.
- **Not modelled:** the bust dart (the shell carries none: the fronts hang from the
  shoulders with the jacket's ease over the bust, as the men's do), the back seam, the panel
  line, the front dart, a shoulder pad, the lining and facings, the sleeve's elbow curve and
  vents, as on the men's suit.

![The tailored jacket draped on the mannequin, from her left front
](images/womenswear/tailored-jacket-on-the-mannequin-three_quarter_left.png)

Measured on the mannequin (`tests/garment_spec_womenswear.rs`, CPU, put on with the arms
raised and buttoned after 2 s): the shoulders 36.2 cm point to point against the body's 35.2 (the men's block would cut
39.2), 14 cm of ease round the bust, the waist 90 cm round over the body's 70, the hem 122
cm round, the lapel 6.4 cm wide. Put on with the arms raised it is dressed in 1.8 s with
every seam within 1.1 mm; buttoned at 2 s and settled at 4 s it rests with its back hem 1.9
cm and its front hems 0.8 and 1.9 cm up from where it was drafted, every seam within 1.2 mm
(the collar's attachment the widest), the sleeves on the arms and the fronts hanging
straight, with the midriff fold of the shell's first-tenth snap that the men's suit shows.
The petite avatar (shoulders 33.9 over 33.0, the waist 89 over 67, the lapel 5.9) and the
six figures of the sweep compile, are sewn cleanly and start clear; the sleeve caps are
sewn with ease, as the engine's set-in sleeves are, and listed so in the test.

### Fitting the figure: the alterations

`alterations` on a spec alters a drafted block for the figure as the fitting books alter a
paper pattern (`src/garment_spec/fitting.rs`): by the books' own amounts in centimetres, or
with `alterations: "figure"` by amounts measured from the avatar against the standard figure
the blocks are drafted for. Re-expressed, nothing copied, from Aldrich's chapter 15 (*Metric
Pattern Cutting for Women's Wear*, "Drafting blocks and fitting for individual figures": the
numbered fitting problems and their slashes), Rustin's figure types (*How to Draft a Pattern*,
2014: the rounded back, the swayed back with a full seat, the curved spine, her standard
shoulder slant), Zieman's pivot-and-slide changes (*Pattern Fitting with Confidence*), the
*Vogue Sewing Book of Fitting, Adjustments, and Alterations* (1972: the posture test, the
erect and rounded back fitted at the neck and shoulder seams), *The Perfect Fit* (Singer: the
minor and major adjustments with their limits) and *The Tailoring Book* (DK): the four
fitting books the owner supplied on 27 December 2026, read with Rustin and Aldrich.

**The alterations**, each signed as the books give it (positive for the squarer, fuller,
higher or more forward figure) and kept within what the books allow one alteration, beyond
which the figure needs another remedy:

- `shoulder_slope_cm` (±2.5): square (positive) or sloping shoulders. The shoulder tip is
  raised or lowered, the shoulder line tapering to nothing at the neck point, the armhole and
  the underarm moved the same so the armscye keeps its measure (Aldrich 10 and 11, The Perfect
  Fit's minor adjustment). On the bodice block and the dresses with its shoulders (the empire
  line), the shells of jackets, coats and jumpsuits.
- `forward_shoulders_cm` (±1.5): the shoulder seam brought forward: the front's shoulder line
  lowered and the back's raised by the amount, the armhole blended (Aldrich 13, The Perfect
  Fit's forward-thrust shoulders).
- `round_back_cm` (−2 to 5): the high back line, 11.5 cm under the shoulder line, opened at
  the centre back tapering to the armhole (Aldrich 17, The Perfect Fit's rounded back). The
  bodice's shoulder dart takes the extra shoulder length; a shell's back shoulder is eased
  onto the front's, as Vogue lets it out.
- `bust_height_cm` (±5): the bust point raised or lowered in the frame, the darts and the
  panel seams drawn to it (Aldrich 14 and 15); every block on the frame, the strapless ones
  and the bias slip included.
- `upper_arm_cm` (−3 to 7.5): the one-piece sleeve opened up its centre line, the head drawn
  across the gap, and the underarm lowered four tenths of it (Aldrich 2: about a centimetre
  for the usual 2 to 3 cm); the bodice block's and the empire line's sleeves (the princess
  dress's sleeve widens, its own armhole is not lowered).
- `sway_back_cm` (−2 to 3): skirts and trousers: the back waist lowered at the centre back,
  tapering to nothing at the side (Aldrich 22; The Perfect Fit lowers it up to 2 cm, more
  meaning a flat-seat alteration); jackets and coats: the back shortened below the waist at
  the centre back (Aldrich's one-piece dress and jacket folded across the waistline). A
  jumpsuit's legs leave the sway to their shell.
- `abdomen_cm` and `seat_cm` (±2.5): length added at the centre front or the centre back waist
  of skirts and trousers, tapering to the side (Aldrich 20), the waistband lifted over it, the
  darts redrawn.
- `bust_fullness_cm` (−2.5 to 5, 2.5 cm a cup size): a bust fuller than the standard figure's
  for its girth. Vogue's large-cup slash and Aldrich 18 on the bodice block's front: down the
  front through the bust point, the side moved out by half the amount from the armhole down
  (the armhole's lower half going with it, so the sleeve is drafted to the armhole as
  altered); across through the bust dart, the front below it dropped by the same half, the
  dart deepened by it and the centre front lengthened with it (Zieman's deeper dart, half an
  inch a cup, "adds the needed length to the centre front"); both darts redrawn to their
  length on their bisectors. The back is not touched, so the front's hem hangs the half
  lower at the side, as the books' adjusted front does. The bodice block only: the dresses
  on its frame draw their own fronts and say the alteration does not apply.
- `thigh_cm` (−3 to 5): fuller or thinner thighs than the standard figure's for the hip. The
  Perfect Fit's full thighs and Zieman's quarter at each edge: a quarter of the amount at each
  outseam and inseam of both trouser drafts on the crotch line, blended from the hip line to
  the hem and into the crotch seam (the fork moves with it, the crotch curve half way), the
  outseam given a point on the line to bend at (Aldrich 21: waist through the thigh point to
  the knee) rather than the whole leg slid; the skirt block's side seams out from the hip
  point to the full quarter at the thigh line and so to the hem (Aldrich's skirt remedy). On
  the classic draft the widening is drawn into the draft before the back's hip point and fork
  are solved, so the bent seams stay exactly as long front and back (a first version moved
  the drawn outlines and eased the difference), and the left legs' seam chains are listed in
  their travel order, the right's reversed (listed as the right's, the four-edge chain sewed
  the left leg twisted in the drape, its outseam 17 to 39 cm open, where the three-edge chain
  had passed); on the casual draft the back's lines are the front's moved over, so they stay
  equal of themselves. Shorts leave it out and say so.

**The mechanics.** Five paper operations on the drafted outlines before they are sewn
(`fitting::shoulder`, `open_centre`, `lower_underarm`, `spread_from` for a slash across the
outline spread by a vector, `thigh` for the leg and skirt seams, which adds the thigh point):
a set of outline points moves by an amount that tapers to nothing where the slash ends, a
cubic's control points by the mean of its ends'; darts are redrawn on their mouth's
perpendicular bisector at their length (`true_darts`) and the back shoulder trued to the
front's through its dart (`true_shoulder`).
Every operation is a set of moves of named outline points, the same data a grading point rule
is: the grading branch (`feature/auto-grading`, PR #105) refits a drawn template between two
bodies by girths and lengths through point rules, and this module alters a drafted block for
a figure's shape through point moves, so the two can later share one mechanism, the figure
analysis sizing a refit's shape rules. Nothing is shared between the branches now.

**The figure analysis** (`fitting::Figure::of`) reads from the avatar the shape measures the
blocks do not draft from: the shoulder slope (the top of the surface over each shoulder joint
within 5 cm of its depth, and the neck point where the shoulder's top turns up into the neck
steeper than 60°), how far the shoulder joints sit ahead of the hip's middle, the back's
stand at the blades (14 cm under the shoulder line) from the nape-to-waist chord, the hollow
of the back at the waist from the blades-to-seat chord, the front's and the back's lengths
from the waist to the hip less the drop (over the abdomen and the seat), the upper arm's
girth and the bust level under the shoulder line, how much longer the front of the torso's
section at the bust level is than the back of it (split at the section's mid-depth, the arms
left out: the bust carried in front, which the frame's equal split of the bust between back
and front does not see; half the excess over the standard's is the fullness), and the thigh
round its fullest part (the longest section of the leg in the 12 cm under the crotch) against
the standard's for the hip, every cut taken through the triangles so a coarse mesh reads as a
fine one. Each is compared with the **standard figure**, the
mannequin as it stands (`fitting::STANDARD`, pinned by the test: shoulders 13.8° over 12.4 cm
with the arms raised in the A-pose it was made in, every body read in its own pose; the back
2.9 cm out at the blades and 6.3 cm hollow at the waist; 0.2 cm over the drop in front and
1.9 behind; an upper arm of 27.1 cm at an 86 cm bust, growing a centimetre a 4 cm size as
Aldrich's chart does; the bust level 21.4 cm down; the front 1.1 cm *shorter* than the back
round the bust level, its chest flattest at the centre, in proportion to the bust; a thigh
of 58.5 cm at a 102 cm hip, in proportion to the hip), and the difference, within the
limits, is the alteration. `Figure::describe` says them in a fitter's words, the measure beside the
standard's; the notes say what was altered and by how much. The men's blocks take the amounts
too (their shells), and `figure` reads a man against the mannequin's standard.

Measured (CPU, `tests/garment_spec_womenswear.rs`):

- `the_mannequin_is_the_standard_figure`: the mannequin's measured alterations are all under
  0.1 mm. The petite reshape reads 2.7° squarer (5 mm at the tip) and otherwise within 7 mm,
  its thighs 3.8 cm thinner for its hip (the limit's 3). The made woman's front is 3.4 cm
  longer than her back round the bust (the standard −1.1: a fullness of 2.2 cm), her thigh the
  standard's for her hip; the made man's front 1.4 cm longer (a rounder chest than the
  mannequin's reads 1.3 cm of fullness: the measure is the front's share of the girth, not
  the breast), his thighs 2.3 cm thinner for his hip.
  The typical woman made from MakeHuman's targets at 165 cm reads shoulders of 23.0° over
  15.2 cm (9° more sloping than the mannequin: the limit's 2.5 cm), the joints 1.9 cm further
  forward, the back 1.7 cm flatter at the waist; the made man at 178 cm 19.4° over 18.0 cm,
  the blades 0.5 cm fuller, the back 2.9 cm flatter at the waist, the seat 1.1 cm shorter
  over the drop.
- `every_block_takes_the_alterations`: every block with the sample (shoulders lowered 1.5 and
  brought forward 0.8, the back opened 2, the bust point raised 2, the sleeve widened 3, the
  sway 1.5, the abdomen and seat 1.5 cm, the bust a cup fuller at 2.5, the thighs 3) compiles,
  is sewn cleanly and starts clear of the mannequin, and says so; the sleeve comes out 33.9 mm
  wider (the 30 and the head's growth with the lowered armhole), the skirt front's centre
  15 mm longer and the skirt back's unchanged (seat and sway cancel), its half hem 7.5 mm
  wider, the trouser front's centre 15 mm longer and its width on the crotch line 15 mm more
  with a thigh point on the outseam, the bodice back's centre 20 mm longer, the bodice front's
  12.5 and its half waist 12.5 mm wider, the jacket back's 5 (the 20 less the sway's 15).
- `the_tailored_jacket_meets_the_mens_cut_on_a_male_figure`, the owner's regression: a body
  made from MakeHuman's targets at 172 cm as a typical woman of 30, then the same settings
  with the gender alone moved to the midpoint and to a man. On the man (bust 99, waist 89,
  hip 105 cm, shoulders 37.7, a bust projection of 1.0 cm) the women's tailored jacket reads
  shoulders 38.7 cm, 14 cm of ease round the bust, the waist 103 cm over the body's 89, the
  hem 125, the lapel 6.3; the men's suit jacket on the same body 41.7, 14, 113, 132, 7.9. On
  the woman (92/74/104, shoulders 33.1, projection 3.3) the women's cut reads 34.1, 14, 96,
  125, 6.3 and the men's 37.1, 14, 106, 132, 7.9. The body-driven numbers agree: the same
  ease, the shoulders apart by exactly the men's block's 2 cm extension a side less the
  women's 0.5 of ease; the cut's own choices stay what they are on any body: the waist shaped
  10 cm, the lapel four fifths, the hem 7 cm less round at hip length than the men's at seat
  length. The test holds the agreement and the differences. The women's cut does not read
  the bust projection or the hip into its ease or its shaping; that is a finding, not a
  fault: a jacket cut to the men's block's numbers on a woman's body is what the modern
  women's suit is, and a woman's shape enters through the alterations (`figure` on the made
  woman: the shoulder tips lowered 2.5 cm, the shoulder seams brought forward 1.5 cm, the back shortened over the blades 0.4 cm, the centre back lengthened below the waist 1.8 cm, the centre back waist lowered for the seat 0.7 cm; on the made man: the shoulder tips lowered 1.6 cm, the back lengthened over the blades 0.7 cm, the centre back lengthened below the waist 2.0 cm, the centre back waist lowered for the seat 1.2 cm).
- Draped with the sample alterations (`WOMENSWEAR_ALTERED=1` on the drape test; the sample
  alters the mannequin's own fit, so the blocks fit it a little worse than unaltered; the
  numbers are with the bust a cup fuller and the thighs 3 cm in the sample): the fitted skirt
  rests its waistband 0.3 cm under where it was drafted and its hems 0.9 cm, the widest seam
  4.7 mm open (the waistband's side); the tailored jacket (before the two were added), dressed
  with the arms raised and buttoned, rests its hems 2.3 to 2.6 cm above where they were
  drafted with the widest seam 2.0 mm open (the left lapel's roll), as the unaltered jacket
  does within a centimetre; the sleeved bodice rests its front waist 4.6 cm above where it was
  drafted and its back waist 2.1, the widest seam 3.7 mm, so the drape test's 4 cm waist
  allowance fails it by 6 mm: the bust point raised and the shoulders lowered on a figure
  whose bust and shoulders are the standard's shorten the front as the books say they will
  on the wrong figure, and the fuller bust's extra front length (1.25 cm) lowers the hem at
  the side but not where the front waist is measured at the centre (the unaltered bodice's
  result is above); the fitted trousers, widened 3 cm at the thigh with the thigh points on
  their outseams, rest their waistband 0.6 cm and their hems 2.4 cm above where they were
  drafted (the waist raised 1.5 cm for the abdomen and the seat lifts them), every seam
  closed to 5.8 mm (the waistband's end). The switch is a diagnostic, not part of the suite.

**Not modelled, and limits:** the blocks named take the alterations; the engine's older top
block (`bodice_pieces`), the lingerie, corsets, polos and shirts take none and say so in a
note. Hip-shape and neckline alterations, the uneven figure (one shoulder lower than the
other), shoulder pads; the fuller bust on the dresses drawn on the bodice frame (Vogue divides
it between a princess line's front and side front), the thigh on the A-line and other skirt
adaptations' flare (the block's side seam only), The Perfect Fit's separate inner- and
outer-thigh slides. `figure` reads the body in its pose, so a body
whose arms are raised reads squarer shoulders than it stands with: the alterations are
resolved on the body at rest before a dressing. The standard figure is the mannequin, with
its own posture, hollow back and all; a body is fitted toward it, not toward an ideal.

## A start round a shrunk body (29 December 2026, `#109`)

Every garment starts on wraps placed clear of the body as it stands: a sleeved shell's is a
half-ellipse deep enough to clear the arm roots, so its shoulder seams start tens of centimetres
open and the closing from that far is what snaps the shell shut (`docs/stitch-energy.md`).
Houdini Vellum's drape moves the body instead of the cloth: "Inflate Collisions" deflates the
collision object and inflates it over time when the material has a hard time wrapping round it.
`src/shrunk_start.rs` does the same, on the engine the animation recorder already has for a
moving body:

- **The shrunk body** (`shrunk_body`, `SHRINK_M` = 3 cm): every vertex of the avatar's surface
  is drawn toward the point of its bones it is skinned to (`Rig::new`, the avatar's own weights:
  an arm toward its own axis, the torso toward the spine) by the shrink, never nearer than
  `LEAST_RADIUS_M` = 1.2 cm (fingers and wrists are thinner than the shrink). The joints are not
  surface vertices and stay where they are, so the measured shoulders, arms and wrists are the
  full body's. Measured, the shrunk mannequin's bust is about 2π × 3 cm = 19 cm smaller.
- **Placement** (`compile`): the garment is measured on the full body (`Body::measure`: the
  girths, heights and joints the rest geometry comes from) and placed round the shrunk one:
  the start body (`start_body`) takes only the shrunk body's depth extent and profile, which
  set where the wraps start, and `garment_spec::compile` sees the shrunk vertices, so the
  torso wraps and the sleeves start at the shrunk body's reach plus the usual clearance.
  Measured on the mannequin, the widest seam at the start as it stands against round the body shrunk 3 cm: blazer 47.5 → 42.0 cm, bomber 37.1 → 31.7, jumpsuit with long sleeves 36.9 → 34.0; the polo (53.0) and a dress with long sleeves (53.1) do not move, since a bodice starts on fixed planes (`bodice_z`), not at the body's reach. The gain is about twice the shrink at the most, because the torso wrap's half width is the shoulder joints' (unchanged) plus its clearance and only its depth follows the body.
- **Growth** (`put_on`): the seams close on the shrunk body for at most the sewing time (less
  once every seam is under `SHUT_M` = 5 mm), then the body is blended from shrunk to full on a
  smooth curve over the growth time, in steps no vertex of it moves more than
  `avatar_animation::BODY_STEP_M` = 1.5 mm in (the step shortened as the recorder shortens its
  own, its iterations scaled down to `MIN_ITERATIONS`), the solver's obstacle refreshed before
  each (`VbdSolver::set_obstacle`), so the body pushes the cloth out and never passes through
  it; it ends on the full body exactly, and the solver goes on from there.
- **Measured** (CPU, `tests/shrunk_start.rs`): the bomber on the mannequin, two seconds at 60 Hz: as it stands its seams start 37.1 cm open, the fastest vertex reaches 7.3 m/s and the widest seam ends 3.4 mm; round the body shrunk 3 cm they start 31.7 cm open, shut (under 5 mm) at 0.10 s, reach 9.1 m/s, stand 3.7 mm at the end of a 1 s growth and 3.4 mm at the end; shrunk 6 cm, 30.6 cm open, shut at 0.15 s, 13.3 m/s, 3.9 and 3.5 mm. So a shrunk body alone does not give a gentle start: the shell still snaps shut in a tenth of a second from thirty centimetres, faster the deeper the shrink, and ends where it did; its seams start a few centimetres closer, not a few centimetres open, because the shoulder seams' opening is the two wraps' depths, set by the body's reach plus the arm-root clearance, and a shrink of a few centimetres takes only itself off each. What the growth does give is a body that pushes the cloth out without passing through it, which a start placed at the shrunk body's surface (a conformal start, not written) could use together with the capped stitch energy.
- **Not done:** the headless agent and the editor do not offer the shrunk start yet (the engine
  function and its tests are the deliverable here); the made-to-measure blocks and the
  raised-arm dressing live on `feature/made-to-measure`, where a shrunk arm may make the
  raised-arm start of a two-piece sleeve unnecessary; that comparison waits there.

### Paired with the dressing (29 December 2026)

The shrunk start was folded into the made-to-measure branch to be tried with the raised-arm
dressing (`docs/sewing.md`, `src/dressing.rs`), on the suit jacket (a two-piece sleeve, put
on with the arms raised) and the double-breasted suit with set-in sleeves (whose right sleeve
twists at the standing start and is held as a known fault) and with two-piece sleeves (which
the plain dressing throws about). Three pairings, measured on the slim man
(`tests/garment_spec_menswear.rs`, `MENSWEAR_SHRUNK=3`, `MENSWEAR_SHRUNK_CAP=1`,
`MENSWEAR_SHRUNK_STAND=3`; `dressing::compile_shrunk`, `run_shrunk`,
`compile_shrunk_standing`, `run_shrunk_standing`):

| pairing | suit jacket, two-piece | double-breasted, set-in | double-breasted, two-piece |
|---|---|---|---|
| arms raised, shrunk 3 cm, sewn quietly on the still body, then grown back while the arms come down | every seam within 2.2 mm, but the jacket rests 26 cm up the body | every seam within 3.8 mm, the twisted sleeve shut, the jacket 27 cm up | a face degenerated during the growth; stopped |
| arms raised, shrunk 3 cm, the seams under the dressing's 6 N cap while the body grows and the arms come down | rests 11 to 18 cm up, the welt 26 mm open, the cloth at 9.5 m/s | thrown about: 32 cm open, the solver's separation lost | the same, the cloth at 45 m/s |
| standing, shrunk 3 cm, sewn quietly on the still body, then grown back | the two-piece sleeves cannot start clear of the arms | the sleeve 80 mm open after the growth, the front caught in the body | the sleeves cannot start clear |

Against the branch's own starts: the suit jacket dressed plainly rests within 6 cm with its
seams at 2.8 mm; the double-breasted suit sewn quietly as it stands rests within 5 cm with
every seam shut but the twisted sleeve. What the pairing shows: the shell's start opens only
a centimetre less round the shrunk body (418 mm against 430), since the torso wrap's half
width is the shoulder joints' and only its depth follows the body; a sleeve's tube starts as
open as ever, since its wrap radius has a floor of 7.5 cm; sewing with the arms raised and
still closes everything, the twisted sleeve included, and hoists the jacket to where it sits
with the arms up, which the growth and the lowering do not bring down; and a body growing
under capped seams while the arms move is worse than either alone. The shrunk start stays
as the engine function it is, with its tests; the known fault stays held; the start that
would close the double-breasted suit's sleeve without the hoist is the capped stitch energy
of #107 on a sleeve started round a shrunk arm with a smaller wrap floor, not tried here.

## Underwear and swimwear

`kind: underwear` (or one of its words, see the style table above) builds boxer briefs, briefs,
a bralette or a bikini (`src/garment_spec/underwear.rs`), each compiled to named polygon pieces in
a `GarmentTemplate` v2 as the other kinds are; no document format changed. They are cut from
`stretch` unless `fabric` says otherwise, 6 % under the body's girths (a jersey to them, a woven
4 % over them), with no darts. The constructions adapt the part structure and proportions of
four MIT FreeSewing designs (see `THIRD_PARTY_NOTICES.md`); no FreeSewing code or file is
included.

- **Boxer briefs** (`bruce`): `back` (the seat and the backs of both legs in one), `front-right`
  and `front-left` (side fronts with the fronts of the legs), `gusset`, `waistband-front` and
  `waistband-back`. The waist line is low, as bruce's: 35 % of the way from the hip up to the
  waist, its girth the torso's own there. The legs end 9 cm below the crotch, 0.56 of the hip
  round with ease. The gusset (6.5 cm across at the front, 7.5 cm at the back, 10 cm long) is
  sewn to the front's crotch edge, to the back's (`crotch`) and along its sides to the side
  fronts' inner edges (`gusset-right`, `gusset-left`), which run on down the inner thigh as the
  inseams: bruce's inset seam. `pouch: flat` sews the two side fronts down a straight
  `centre-front` seam. `pouch: contoured` (the default) or `full` sets a `pouch` piece between
  them (`pouch-right`, `pouch-left`): its sides bow out by 1.8 cm (3 cm for `full`), widest 70 %
  of the way down, and the side fronts' edges are their mirror image across the chord, bowing
  the other way, so both seams are exactly as long and the two convex edges stand out in a dome
  over the groin, as a cup is made from gores. The waistband is interfaced, as a trousers' is:
  waistband elastic is much stiffer than the knit (see below).
- **Briefs** (`uma`, `umbra`): `front`, `gusset`, `back`, from a waist line 45 % of the way up
  from the hip. The side seams are short; `leg_cut` sets how high the leg openings rise at the
  side as a bodysuit's do (`classic` at the hip, `high` halfway to the waist line, `low` a third
  of the way down to the crotch), and the openings curve down to the gusset, scooped along the
  crease of the leg in front and fuller over the seat behind. The gusset's sides are part of the
  leg openings. `pouch: contoured` or `full` (umbra's bulge) splits the front into a pouch and
  two side fronts as on boxer briefs.
- **Bralette** (`bee`): `cup-right` and `cup-left` on `band-front` (an underbust band 7.5 cm under
  the bust, 3.5 cm deep), `band-back`, and `strap-right` and `strap-left`. Each cup's base sags
  2 cm under the straight band edge it is sewn to, its chord as much narrower than the band's half
  as it takes for the curve to be as long (the band's half is then set to the curve's flattened
  length, so the seam is exact); the neckline rises steeply from the band and runs across to a
  2.2 cm strap cut on at the apex, 9 cm over the bust point. The strap is sewn at the shoulder
  (`shoulder-right`, `shoulder-left`, weight-bearing) to a back strap, which is sewn to the back
  band (`strap-right-back`). bee ties its triangles with cords; this one is sewn.
- **Bikini**: the bralette and the briefs in one template.

Every piece starts bent half round the body on an elliptical cylinder about the centre line, as
a jacket's shell does: the bottoms' front and back about the pelvis (the sides 2.5 cm beside
the widest of thighs and hips, the hands left out), the bralette's about the ribcage (the sides
beside the shoulder joints). Each half is deepened until a quarter of it is 2 cm longer than its
pieces reach from the centre line and every point of them is 2 cm clear of the avatar's
vertices; in front of the groin the vertices count 2.5 cm further forward (`GROIN_BULGE`), so the
bottoms also start clear of a male body's bulge, which neither avatar models. Neighbouring pieces
in one wrap start 4 mm apart; a pouch's side fronts start apart by twice its bow.

Underwear hangs from nothing but its waist, which made the bottoms' drafting a question of where
the waist comes to rest. On the CPU (release `spec-bench`), every seam closes within a tenth of a
simulated second while the garment falls; then the closed waist settles where friction holds it.

- Started at its waist line, boxer briefs (then mid-rise, a waistband cut from the knit) landed
  5–9 cm lower, on the hip's widest girth, the waist strained 35 %. Briefs fell 5–6 cm. Both
  bottoms now start 8 cm (on a 1.75 m body) above the line they are drafted for (`START_LIFT`);
  15 cm made boxer briefs fall faster and further.
- A longer way under the crotch (20 cm instead of 15) did not raise them: the whole garment
  fell, the gusset 8–13 cm under the crotch. The bottoms take 17.5 cm (2.5 cm of the front, 10
  of the gusset, 5 of the back).
- With the band cut from the knit, traced every 0.05 s, the closed waist slid steadily down at
  about 17 cm/s, over the hip's widest girth and on toward the crotch: the knit's hoop tension is
  too small for friction to hold even this light a garment. Cut 12 % under the body it slid all
  the same; at bruce's low rise, 6 % under the body (88 % of the hip's girth), it reached the
  crotch. Interfaced (ten times stiffer), the band stops where the body's girth is its length,
  within 3 cm of the line it was drafted for.
- The bralette's first neckline curved from the band straight in to the strap and covered the
  bust only 1 cm above its point 3 cm toward the middle (the check wants 5 cm); rising steeply
  first and with the apex 9 cm over the point instead of 7, it covers 6.5 cm.

### Underwear on the CPU (29 November 2026)

`spec-bench` without `--gpu` (CPU VBD, release build, two Rayon threads, at most 8 simulated
seconds, 1.75 m mannequin):

| Spec | Pieces | Seams closed | Widest gap, mm | At rest, s | Inside body | Wall, s | Check |
|---|---|---|---|---|---|---|---|
| boxer-briefs-pouch | 7 | 16/16 | 2.9 | 2.25 | 0 | 63.8 | ok |
| bikini-set | 9 | 12/12 | 1.7 | 2.75 | 0 | 48.7 | ok |

The boxer briefs' only strain spots are three single-triangle small spots where the gusset,
inseam and crotch seams meet (42.9 % beside the front left's gusset side, 36.6 % at the front
right's inseam, 35.1 % at the back's crotch), each under 1 % of its piece and under twice the
stretch knit's 25 % limit; their waistband rests at 0.96–1.02 m, within 3 cm of the line it was
drafted for (0.99 m). The bikini's only one is 25.6 % at the briefs' front by the left leg
opening; the cups cover the bust 6.5 cm over its points, and the briefs' waist rests at 0.96 m,
4.6 cm under its line and above the hip's widest girth.

`tests/garment_spec_underwear.rs` builds boxer briefs (flat, contoured, full), briefs (classic,
high with a pouch, low), the bralette, the bikini and both bench specs on the 1.75 m mannequin
and on the mannequin reshaped to 161 cm: each compiles, its sewing audit is valid with every seam
exactly as long on both sides and none eased, and it starts clear of the avatar, and of the
avatar given a 2.5 cm groin bulge. It checks the pieces and seams against bruce, uma and bee, that
a full pouch has more cloth than a contoured one and a contoured one more than a flat front, and
that a higher leg cut has a shorter side seam.

**A falsifiable pouch.** The same test file gives a copy of the mannequin a smooth 2.6 cm dome
over the front of the groin (a raised cosine 8 cm across and up, centred 6 cm over the crotch,
front-facing vertices only, `avatar_maker` untouched), builds boxer briefs with `pouch: flat` and
`pouch: contoured` for that body and drapes both on the CPU until they rest (at most 4 simulated
seconds). Both close every seam to 6 mm or less with no cloth inside the body; the largest
membrane strain (the larger fibre stretch) is measured over the dome where it stands at least
5 mm proud of the body. With `pouch: flat` it is 7.1 % (mean 2.8 %), at rest after 1.25 s, widest
seam gap 2.9 mm; with `pouch: contoured` 2.5 % (mean 0.4 %), at rest after 2.5 s, 2.8 mm; both
pass the check. The test asserts that the contoured pouch's peak is at least a point lower: were
the pouch only a style line, the two would strain alike. The dome's rim reaches the crotch, where
one triangle at the corner of the pouch, gusset and side-front seams strained 18 % while the dome
above it strained under 1 %; the measure leaves that seam corner out.

Not yet measured: the GPU bench, the petite avatar on the bench, leg bands (the legs are cut
straight and left unfinished), a real elastic's stiffness (the band is the interfaced
waistband's ten times the knit), and how the strain compares with a real Lycra garment's.

## End to end: the red gown

The red gown's photo (an AI-made reference: cowl neck, spaghetti straps, a ruched waist, a high
slit over the left leg, floor length, red satin) was attached to "Haz este vestido" in a
development window whose Assistant talked to a scripted stand-in for the Messages API. The script
is what a model does with this tool: one `garment_spec` call with the spec read off the photo
(floor length, cowl, spaghetti straps, ruched bodice, a 70 cm slit over the left leg, back zip,
satin, its red), one `simulate` because the check said the cloth was still moving, one
`screenshot`, and a closing message.

| | Before (real model, draft and sculpt) | garment_spec (scripted stand-in) |
|---|---|---|
| Requests | 129 | 4 |
| Input tokens | 4.58 M (10 % cached) | about 42 k, estimated (characters / 4, images w·h / 750) |
| Output tokens | about 72 k | a few hundred |
| Model time | 18 min | none (scripted); the window's own time was about 65 s |
| Cowl, ruching, slit, fit | missing | built: a cowl falling in one fold, gathers at the sides, the slit, a fitted bodice |

The stand-in's tokens are estimates from the requests FashionCraft sent, not a provider's bill.
The development build simulates several times slower than a release build, so after its two 30 s
waits the cloth was still settling (13 cm/s on average); headless in release the same gown comes
to rest after 15.8 simulated seconds. The window's check, which also measures pressure on the
body, still listed tight spots at the bust and the waist (4–8 kPa) and the skirt's waist stretched
12–15 % by the floor-length skirt: the corrections a model would make next.

### With a real model

The same photo and request ("Make this dress for her.", then "Keep going — do what you think is
best.") on Claude Code, in the photo-to-dress demo with the library's first avatar (161 cm):
43 tool calls against 129, 8.4 min of model time against 18, 1.05 M input tokens against 4.58 M
(33 % cached against 10 %), about $6.4 against $34.6. The model's first call was garment_spec
with a spec close to the photo (floor length, cowl, spaghetti straps, ruched bodice, a 70 cm
slit on the left, satin, red). That run found three faults, fixed since: the slit's field was
misnamed once (`side`); a cowl's depth also lowered the back past this body's waist; and the
spaghetti straps, sewn from too far out, closed beside the arms so the dress slid down (the model
switched to wide straps). Still wrong at its end: the cowl stands up the neck instead of falling
in folds, the waist seam sits under the bust, and in the window the cloth never quite settled.
A request in words alone (a midi A-line dress, V neck, short sleeves) was one garment_spec call
and 27 calls in all, $3.0; the model then raised the armholes 4 cm and eased the waist darts on
that shorter body.

A second run, after those faults and the waist were fixed (and with the editor's friction in the
window, which the demo's first project lacked), took 43 tool calls again but 7.0 min of model
time, 0.95 M input tokens (48 % cached) and about $4.6. Its first spec failed once more on the
slit's field (`side`, with `seam: front`), which is now read or explained. The waist seam sat at
the measured waist and the straps stayed on the shoulders after every build, and the cowl fell
in a fold instead of standing up; but the top edge of every strappy bodice sat low over the
avatar's bust and the side seams stood out under the arms, so after six rebuilds and a dozen
point moves the model left the cowl out. Both came from the strappy block (the side seam started
at a sleeveless armhole's depth, under the bust), fixed since, and the check now finds both.

## Sources and provenance

Clean room: no commercial garment software, nor its files, formats or manuals, was used. The open projects
below were read for ideas; no code or data was copied from any of them.

| Project | Licence | What was taken |
|---|---|---|
| [GarmentCode](https://github.com/maria-korosteleva/GarmentCode) (ETH Zürich) | MIT | Ideas only: describing a garment as a few design parameters over parametric components (neckline types, skirt types, slits by height, tiers). Its own parameter names and values were not copied. Its dataset (GarmentCodeData) states no licence: not used. |
| [ChatGarment](https://github.com/biansy000/ChatGarment) | Apache-2.0 (code); weights and data state none | Ideas only: a vision-language model fills a structured garment description that a program then builds and simulates. |
| [FreeSewing](https://github.com/freesewing/freesewing) | MIT | For the dresses: nothing; its blocks (Bella for darts, Diana for a draped neck) were read about but their drafting code was not read. For underwear (`underwear.rs`): the part structure and proportions of `bruce` (boxer briefs: pouch, insets, gusset), `uma` and `umbra` (briefs with a gusset; umbra's bulge) and `bee` (a bikini top's cups), read in their MIT source and re-expressed; no code, SVG or pattern file copied. |
| Mandy Barrington, *Stays and Corsets: Historical Patterns Translated for the Modern Body* (Focal Press, 2016) and *Stays and Corsets Volume 2* (Routledge, 2019) | All rights reserved (books, not code) | For the corset: the drafting *method* (gores measured against girths taken in, laid out as wedges from the centre back to the centre front, edges equalised by transferred measurements, the back laced and the front closed by a busk) and the 1860 block's proportions, read as shares of the girth; re-expressed in original code. No text, table, figure or photograph reproduced. |
| Pamela Powell, *Lingerie Design: A Complete Course* (Laurence King, 2016) | All rights reserved (a book, not code) | For the bra (`lingerie.rs`): the drafting *method* (the band and cup sized from the underbust and the bust, the wire chosen by them, the lower cup drawn from the wire's circle and spread by the breast's width increase, the band built round the circle with a bridge, the quarter bust and quarter underbust to the side seam and the centre back, the back's top curving down to the hooks), re-expressed in original code from the avatar's measurements; its size and wire tables are not reproduced, the wire's diameter is the trade's rule of thumb. No text, table, figure or photograph reproduced. |
| Winifred Aldrich, *Metric Pattern Cutting for Women's Wear* (6th ed.), ch. 15; Rustin, *How to Draft a Pattern* (2014); Nancy Zieman, *Pattern Fitting with Confidence*; *The Vogue Sewing Book of Fitting, Adjustments, and Alterations* (Butterick, 1972); *The Perfect Fit: the Classic Guide to Altering Patterns* (Singer Sewing Reference Library); *The Tailoring Book* (DK) | All rights reserved (books, not code) | For the fitting alterations (`garment_spec::fitting`): the *operations* each book describes for a figure's departure from the standard (where to slash, what moves, what is kept) and the limits they give, re-expressed as geometric operations on the drafted outlines sized from the avatar. Their figures, worksheets and tables are not reproduced. |
| Winifred Aldrich, *Metric Pattern Cutting for Menswear* (5th ed., Wiley, 2011); Sven Jungclaus, *Modern Men's Tailoring* (2019); Clarence Poulin, *Tailoring Suits, the Professional Way* (1953) | All rights reserved (books, not code) | For the menswear blocks (`outerwear::waistcoat_fronts`, more to come): the drafting *method* of each block read together across the three (the waistcoat: a sleeveless, collarless body shaped at the waist, the opening half the front length from the nape, the fronts lapped an inch and buttoned 2 in apart, pointed at the hem, welt pockets at the chest and waist), re-expressed in original code from the avatar's measurements. Their size charts, formulas by chest scale and figures are not reproduced. |
| Dawn Cloake, *Cutting and Draping Party and Eveningwear* (Batsford, 1998; Pavilion, 2016) | All rights reserved (a book, not code) | For the evening gown (`womenswear::gown`): the construction *principle* of her full skirt on a bodice (a strapless panel-line bodice run on to a lowered, shaped waistline, the skirt panels traced off and spread) and her flare rule for a princess hem; the geometry is drafted here from the avatar's measurements, and none of her text, tables or diagrams is copied. |

The drafting itself (blocks with ease, darts from the bust–waist difference, slash and spread for
a cowl, ease-gathered seams for ruching) is textbook pattern making.

## SDF shell arrangement, implicit seam ramp, and comfort checks

Compiled garments and `add_detail` overlays use pure-CPU SDF shell placement (`src/garment/sdf_arrange.rs`)
followed by unified 9-zone contact-pressure checks in `check_garment` (`src/agent_check.rs`,
`src/body_comfort.rs`):

- **Collider-aware `Lay::Up` neck frustum:** lays stand and rib collars along an elliptical
  frustum clear of the avatar neck/trapezius and bodice neckline (`chain_top`) in both flat and
  draped states.
- **Bounded `Lay::Over` host projection:** projects added panels (`patch_pocket`, overlays) onto
  remeshed host triangles using `(u, v)` coordinates with bounded smooth affine extrapolation and
  smoothed outward host normals, removing out-of-range teleport fallbacks.
- **3D-only OGC separation (`separate_for_ogc`):** when a 2D edit or placement creates an initial
  collision, separates only the 3D starting positions of the edited piece and its directly sewn
  child bands/cuffs, never altering 2D material rest geometry.
- **Implicit seam stiffness ramp (superseded):** `open_seam_mask` skipped pre-layered tailored
  lapel coats (`lapel-*-roll`), excluded vertex tacks (`tack:*`) and rolled fold seams (`*-roll`),
  and ramped only non-excluded open seams wider than 5 cm across three stages
  (`0.25 -> 0.60 -> 1.00`). Measured on the suit jacket (28 December 2026, `docs/sewing.md`) the
  stages left the start's snap untouched, and the quiet sewing of `src/sewing.rs` replaced the
  ramp wherever a garment is put on: the same exclusions, the open seams rising from a
  hundred-thousandth of their stiffness over 0.3 s with gravity, and no speed kept meanwhile. `VbdSolver::set_garment` synchronizes the stitch stiffnesses as before, without
  post-Newton position projections.
- **9-zone `BodyComfort` in `check_garment`:** `evaluate_static` runs inside `check_garment` when
  an avatar and simulated state are present, returning per-zone metrics in `report["comfort"]` and
  flagging hotspots over `1.05×` their zone threshold (`SHOW_RATIO`) in `problems`.
