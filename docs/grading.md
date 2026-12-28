# Grading: sizes, grade rules and points of measure

A garment is drawn once, in its **base size**. Grading adds the other sizes: each grade point
of each piece grows by a rule, the rest of the piece follows, and every size can be shown,
simulated, measured and exported. This is the base of the manufacturing work that comes after
the drape (markers, plotting, tech packs): a workshop cuts every size from the same pattern.

- **Window:** 2D Pattern › Grading › Sizes and grade rules… (command `grading.table`).
- **Size on show:** the size buttons in the 2D bar under the board, or 2D Pattern › Grading ›
  Next size / Previous size (`grading.next_size`, `grading.previous_size`).
- **Review:** *All sizes* in the 2D bar, or 2D Pattern › Grading › Review all sizes on the
  board (`grading.review`).
- **Grade point on / off** for the selected point (`grading.toggle_grade_point`).
- **Points of measure:** 2D Pattern › Grading › Points of measure (POM)…
  (`grading.points_of_measure`).
- **Exchange:** File › Export › DXF-AAMA / ASTM patterns… writes the `.rul` rule table beside
  the `.dxf`; File › Import › DXF-AAMA / ASTM patterns… reads a `.rul` found beside the file.
- **CLI:** `cloth-template dxf-export` writes the `.rul` too; `cloth-template dxf-inspect`
  reports it; `cloth-template grade-size garment.json out.json --size L` writes one size as an
  ungraded template; `cloth-template pom garment.json [--csv]` prints the measurement table.
- **Agents (MCP):** the `size_chart` tool reads the sizes and the measurement table; the
  commands above run through `command_run`.

The code is `src/garment/grading/` (`mod.rs` the model and its edits, `apply.rs` a size's
geometry, `pom.rs` the measurements, `rul.rs` the rule table, `dxf.rs` the bridge to the DXF
pieces) and `src/atelier/grading_ui.rs` (the windows, the 2D bar and the review).

## The model

The document's panels **are** the base size. `GarmentTemplate::grading` (absent in ungraded
files, which load and save exactly as before) holds:

- **Size groups.** Each has sizes from smallest to largest, a base size and the size on show.
  Sizes have stable ids (`s1`, `s2`…), so renaming one keeps its rules. A size can be hidden
  (kept, but left out of the selector, the review and the export); the base size and the size
  on show cannot be. A panel follows the first group unless it is assigned to another. Removing a
  size affects only panels in that group and spells out stepped rules before removing an
  interior size so every remaining size across all groups keeps its exact geometry.
- **Grade rules, per panel.** A contour point is named by the boundary that starts at it, the
  same stable name seams, notches and allowances use. A rule gives the point's growth from the
  base size in each size, as X/Y in the panel's material frame (millimetres in the interface,
  X across and Y down the board, the frame of the point's own coordinates in the inspector), or
  an **equal step** between consecutive sizes. Editing one size of a stepped rule writes the
  step out size by size first, so the other sizes keep their growth.
- **Grade points and proportional points.** Every contour point is a grade point unless it is
  made proportional. A proportional point moves between the grade points before and after it,
  in proportion to the base contour's length between them. A panel without any grade point
  does not grow.
- **Curve rules.** A curved boundary's control points follow its ends (at one and two thirds),
  so the curve keeps its shape as its ends move. A curve rule adds a growth to both control
  points, scaled by 4/3, so the curve's middle moves by exactly the growth given.
- **Notches** keep their share of their boundary (proportional), or their base distance from
  the boundary's start (*fixed from the start*) or from its end (*fixed distance from the
  end*: the direction reversed). Each may add an extra distance per size, away from the end it
  keeps. A notch is found by its boundary and its place there in the base size: moving a notch
  in the base size drops its rule (it becomes proportional again). A notch pushed off its
  boundary makes that size unusable, and the window says so.
- **Inside the piece.** Holes, internal lines, graphics, trims, pins, tacks and steam follow
  the outline by mean value coordinates of its movement (Hormann and Floater, *Mean value
  coordinates for arbitrary planar polygons*, ACM TOG 25(4), 2006), which reproduce the
  outline's movement on the outline and any affine movement exactly inside. Internal-line anchors
  within `10 µm` of an outer corner, curved outer edge, or hole rim pin directly to the graded
  corner, normalized arclength position along the graded flattened boundary, or graded hole
  segment so zero-gap endpoints stay at `0.0 m` on curved outlines; non-zero internal-line curve
  tangents transform consistently via boundary derivative frames on boundary anchors and the
  local grading-field Jacobian in the interior (straight interior lines keep `DVec2::ZERO` and
  remain bit-identical).
- **Graphics** follow their piece and may add an offset and a size (percent of the base,
  proportions locked) per size.
- **Seams** refer to boundary names, so they follow every size. A seam sewn at equal length
  that grows unevenly in another size eases there instead of failing (the window's *Seams in
  each size* lists every difference over 0.5 mm).
- **Points of measure** (POM): a straight distance between two contour points of a piece, or
  a length along one or more boundaries (of one piece or several, the gaps between pieces not
  counted). Each has a name and a tolerance, and is read in every size of the group of its
  first piece, with its difference from the base.

Two sizes of a pattern are never stored as geometry: a size is computed from the base and the
rules when it is needed (`grading::apply`). Rule edits are ordinary undoable edits.

## Bodies and ease

Each size of a group can carry the **body** it is graded for: height, bust, waist and hip
girths, arm length and inside leg, metres (`SizeGroup::bodies`, by size id; absent in files
that have none, which load and save exactly as before). In the grading window, under **Bodies
and ease**, each size's body is typed in millimetres, started from a medium figure or from
the base size's body plus a step, taken for the base size from the mannequin (**Base body
from the mannequin** measures the open avatar as the avatar shape window does), or filled for
every size from the base by a **Step per size** of height, bust, waist and hip (the arm takes
31 % of the height step and the inside leg 50 %, the shares tall and short figures differ by
in the standard height tables). A size inserted between two sizes takes the body halfway
between theirs; a removed size takes its body with it. Bodies are draft data: they do not
enter the mesh, the physics or the exports.

The **ease table** below the bodies measures the pattern along the mannequin's bust, waist
and hip lines, the ones the board draws across it lined up with the silhouette, so it needs an
avatar with its joints. Each piece is read at the height its 3D placement hangs it on the
body (`ease::placements_on_body`: a piece whose placement keeps its grain within about 18° of
the body's vertical is measured as if laid on the board at that height, wherever it actually
lies); a piece turned over or laid flat in 3D is read where it lies beside the silhouette on
the board. The rule engine and the refit read the pieces the same way. For each size and level it
shows garment − body = ease, millimetres, and in brackets the change from the base size's
ease; a change over 5 mm is coloured as a warning: the grade and the body do not grow alike
at that level. The garment's girth at a level is the sum of the pieces' widths along the line,
each the span at the piece's middle (a cut-on sleeve the line also runs through is left out,
as the tape leaves it out), counted as many times as the piece is cut (`CutInfo::right +
left`) and twice when it is cut on the fold. A piece whose cut-on sleeves the bust line runs
through above the underarm is read at the first line below it where the sleeves part from
the body, just under the underarm, as a kimono block is measured (`ease::underarm_line`,
also used by the rule engine); the bundled T-shirt is such a piece on the mannequin. In a graded size the piece is measured along the same line of the pattern: the
crossing points found in the base are mapped through the size's grading field, so the level
follows the grade wherever it moved the line. Pieces the line does not cross in the base are
listed under the table. Dart intake inside the outline is not taken away, so the waist of a
darted bodice reads wider than it is sewn; the ease's change from the base is unaffected.
The code is `src/garment/grading/body.rs` and `ease.rs`; the board placement each piece is
measured at is the document's layout (`authoring::board_placements`).

### Size charts and the size of a draft

`src/garment/grading/chart.rs` ships a few **size charts**: a named run of sizes, each with
the body it stands for. They are FashionCraft's own runs, a medium figure stepped by the
intervals the public sizing standard uses (EN 13402-3 designates bust, hip and height, with
4 cm between adjacent bust or chest sizes; the trade also grades in 5 cm, the old 2 in, and
6 cm for loose flat cutting), in one height class, with the usual ready-to-wear letters as
labels, which vary by retailer, as each chart's note says. No published manufacturer's or
author's table is reproduced; the drafter edits the bodies once the sizes are made.

**Which size is this draft?** In the grading window (also before any sizes exist), pick a
chart and the kind of garment. With an avatar and the pieces beside its silhouette, the
pattern is measured along the bust, waist and hip lines (every piece, or the group's), the
kind's **typical wearing ease** is taken away per level (a fitted bodice about 7 cm at the
bust, a shirt 12, a jacket 10, a coat 15; skirts and trousers 5 at the hip and 2 at the
waist: the middle of the ranges fitting manuals give for wovens, shown beside the answer),
unmeasured levels come from the chart's medium figure, and the body that results is matched
to the chart's **nearest size on the kind's key** (bust for bodices, shirts, jackets and
coats; hip for skirts and trousers; the smaller size of two equally near), with the chart's
girths less the draft's as residuals. When the base size already has a body and the pieces
were drafted for it, the size is read from that body instead. Without sizes, **Create the
chart's sizes with … as the base** makes the group with every chart size and its body, the
pieces staying as drawn in the base; with a group, **Base body: the chart's …** gives the
base that size's body and **Bodies from this chart** fills every size whose name the chart
has (any case), listing the others. A looser draft reads as a larger size: the ease
assumption is the method's limit, and the answer always shows it.

### Grading from the bodies

Under **Grade from the bodies** in the grading window, the rule engine
(`src/garment/grading/distribute.rs`) writes a point rule for every outline point of the
group's pieces from the growth of each size's body over the base's, in one undoable edit
(**Grade automatically**). What comes out is an ordinary grading: the grade table shows the
rules, any point can be edited or made proportional, and the ease table under it checks the
ease at every level. The engine never reads a drape.

**Across the body.** The garment's girth at a body level grows by exactly the body's increment
there, so the ease stays what the drafter cut. Each piece of a family (tops; skirts; trousers)
carries a **share** of that growth, counted over every copy of the piece, and its drawn width
grows by the share divided by how many times it is cut (twice on the fold). Within the piece
the growth is spread linearly from an **anchor** line, the fold or a centre seam or else the
middle of the piece: a point moves across by its distance from the anchor as a fraction of the
piece's width at its level, so the side seam takes the whole width's growth, a mid-armhole
point half (the "eighth" of the grading manuals), a neck point its small part, and no point
moves more than the outline does at its level (a flared hem grows like the hip). Between the
bust, waist and hip lines the increment interpolates; above the top level and below the bottom
one it holds, and a corner out there at the end of a straight edge that runs through the
nearest level (an underarm above the bust line, a hem corner below the hip line) is graded as
that crossing, so the outline grows at the level exactly what the level asks. This reproduces
the per-point tables of the manuals within rounding: Aldrich's form bodice gives the back side
seam two fifths and the front three fifths of the half-pattern's growth, the flat blocks give
every side seam the quarter, and the shoulder and neck points fall out of their distance from
the centre.

**Along the body.** Lengths scale with the body's height about an anchor level (the bust line
of a top, the hip line of a skirt or trousers), plus the small girth-linked depths the manuals
add within one height class: the armscye depth grows by a tenth of the bust increment, spread
from the bust line to the piece's top, and the waist-to-hip depth by six hundredths of the hip
increment, continued below the hip. Sleeves follow the body's arm from the crown down and grow
in width with the bust (about a third of the increment at the top arm, a tenth at the wrist);
trouser legs follow the inside leg below the hip line. The coefficients are constants in the
module, named for what they are.

**Frames and distributions.** Each piece has a **frame**: its kind (bodice back or front,
side body, sleeve, skirt or trouser back or front, or other, which is left alone), its anchor,
and an optional share of its own. Frames are guessed from the piece's name and its fold edge
(marked `*` until confirmed) and saved with the grading once picked (`Grading::frames`, absent
in files that have none). A **distribution** gives the shares by kind: *even* (front and back
alike, as flat cutting grades), *form bodice* (2/5 back, 3/5 front, as the darted form blocks
grade), *tailored jacket* (back 0.25, side body 0.35, forepart 0.40). Shares are normalised
among the pieces of a family that are in the group, so a garment with only a front and a back
splits the growth between them whatever the preset says of side bodies. Pieces the levels do
not cross on the board, and sizes without a body, are listed and left as they are. The engine
reads the board's vertical as the body's: pieces are laid upright beside the silhouette.

### Fit to a body

**Fit to a body**, under the chart block (with or without sizes), refits the drawn pattern from
the body it was drafted for (the base size's body, or the body the chart block read the draft
as) to a **target body** typed in millimetres, measured from the mannequin, or taken from a
chart size. **Refit the pattern** (`distribute::refit`) writes the engine's one-size grade
between the two bodies and bakes it into the pieces through `apply::template_in_size`: every
piece is redrawn in the new size and keeps its name, curves, notches, holes, internal lines
and seams; any grading the garment has keeps its rules, its base body becoming the target.
One history step, so undo takes the whole refit back. The refit is a deterministic step, not
a loop: it never reads a drape, and the ease table shows the same ease before and after by
construction. Pieces the engine leaves alone (kind "other", no level crossing) are listed as
left as drawn.

## The size on show

The board always edits the base size: dragging a point changes the pattern, and every size
follows. The size on show is what **compiles** and **prints at 1:1**: `GarmentTemplate::compile`
and 1:1 PDF/SVG printing grade the template into the sizes on show first, so the 3D view, the
simulation, the 3D exports, the 1:1 pattern print (with each piece labelled by its size) and
every edit's validation see that size. Picking a size is a view, not an edit: it does not enter
the undo history, and undo keeps the size on show (`apply::keep_shown_sizes`). A rule change in
a size that is not on show is draft data: it does not stop or reset the simulation.

Material coordinates start at zero, so a size that grows past the base's left or top edge is
moved over in the compiled garment, and its placement moved back by the same amount: the cloth
stays where it was in 3D. Captured 3D shapes (frozen, solidified or deactivated pieces) belong
to the base size's mesh and are left out of the other sizes.

## The interface

- **Grading window.** With no sizes, it asks for the sizes (smallest first) and the base. Then:
  the size group (rename, new group, remove), the sizes (rename, shown, in 3D, insert after,
  remove; add a larger or a smaller size), the pieces in the group, and the **grade table** of
  the selected piece: one row per contour point (P1…Pn as the board labels them) and per
  curve, one X and one Y column per shown size. A grade checkbox makes a point a grade point or
  a proportional one (whose growth shows read-only). A field takes sums such as `10+2` or
  `(4+2)/2`; Enter or leaving the field applies it, Esc discards it. *＝* makes the row grow by
  an equal step (the growth of the size above the base). Arrows move the selected point in the
  size on show by a chosen step. Notches and graphics of the piece have their own tables.
- **2D bar.** The shown sizes as buttons (a list when there are more than eight), coloured from
  blue (small) to orange (large), and *All sizes*.
- **Review.** With *All sizes*, every shown size is drawn over the base (the base thick, in the
  application's colour), with grade lines joining each point through its sizes. Otherwise the
  size on show is drawn dashed over the base when it is not the base. With the grading window
  open, the selected piece shows its grade points as squares and its proportional points as
  rings.
- **Points of measure window.** The table (value in each size, the difference from the base in
  brackets, the tolerance), names and tolerances editable, *Save the table as CSV…*. New
  measurements come from the selection: a distance between two points of the selected piece,
  or the length of the selected boundary, or of boundaries collected one by one.

Interface text is in English with Spanish translations (`grading_ui::spanish`, consulted first
by `i18n`).

## Exchange: DXF-AAMA / ASTM with a `.RUL` rule table

### What is written

The DXF holds the pieces in the base size, as before, with:

- `Sample Size:` the base size's name and `Grade Rule Table:` the table's name (the file's
  stem or garment name in capitals, capped at 40 characters) in the Style System Text, and
  `Size:` the base size in each piece.
- A grade rule number, a TEXT `# n`, on every point that carries a rule, placed at the point
  on the point's own layer:
  - layer 14 for every grade point of the sew line (or layer 1 when there is no separate sew
    line), and layer 1 for the corresponding corners of the cut line;
  - every other point of a written line whose growth differs by more than 0.005 mm from what a
    reader gives a point without a rule (the proportional blend of the tagged points before
    and after it along the line, or no growth on a line with none): layer 14 for sew lines and
    cutout sew lines, layer 1 for the cut line, layer 11 for cutouts, and layer 8 for internal
    lines. That covers proportional points next to curve rules, curve points, cutouts and
    internal lines (which follow the outline);
  - layer 4 for every notch with a notch rule, at the notch.
- A grade reference line on layer 5: horizontal, through the middle of the piece, along +X.
  Rules are given along it.

The `.rul` beside the DXF:

```
ASTM/D13 Proposal 1 Version: D 6673-04     (ASTM files only)
AUTHOR: FashionCraft;FashionCraft;0.2.0
CREATION DATE: 23-11-2026
CREATION TIME: 10:00
UNITS: METRIC
GRADE RULE TABLE: TSHIRT
NUMBER OF SIZES: 4
SIZE LIST: S M L XL
SAMPLE SIZE: M
RULE: DELTA 1
-10.00, -15.00 0.00, 0.00 10.00, 15.00 20.00, 30.00
...
END
```

Growths are measured from the sample size (whose growth is `0, 0`), one `x, y` pair per size
in size-list order, four pairs to a line; millimetres with 2 decimals (metric) or inches with 4
(english), +Y up as in the DXF. Equal growths share one rule.

### What is read

- The header keys in any case and spacing; values split by commas, spaces, tabs or line
  breaks; `RULE: DELTA <integer>` (only DELTA rules); `END` or the end of the file.
- A rule whose sample growth is not zero is measured from the sample instead (noted).
- `NUMBER OF SIZES` that disagrees with the size list is noted; the list is used.
- A `# n` (or `#n`, or `# n, m`: the first number, including negative integers such as `# -1`)
  on layers 1–5, 8, 11, 13, 14 or 80–83 is a grade rule number, stored with its layer and never
  kept as a cutting note or written to layer 15; on layer 4 or 80–83 it grades a notch.
- A layer-1 grade-rule point that lies on the sew line (within 0.05 mm) counts as an outline
  grade point just like layer 14 — including when a piece carries a coincident layer-14 sew
  line with zero seam allowance. If both layer 14 and layer 1 place a rule at the same sew
  position, layer 14 wins (silently when both rules agree, and with a piece note when they
  differ).
- A `GRADE RULE TABLE` name longer than 40 characters is trimmed to 40 characters with a note
  on import so it always fits FashionCraft's size-group name limit.
- The first line on layer 5 is the grade reference line: rules are turned from its direction
  into the drawing's. Without one, rules follow the drawing's X axis.

On import with an active `.rul` table, an interior outline grade-rule point across any
non-notch, non-internal, non-cutout outline layer (layer 14 sew, legacy layer 5, point layers
2/3/13, and layer 1 whenever it sits on the sew line within 0.05 mm, or off-sew cut-line
rules projected onto the nearest sew vertex when no non-layer-1 outline rules exist) is
treated as a mandatory split point during boundary fitting only when its rule actually moves
in at least one size, so moving graded points become exact boundary corners and receive their
exact rule (within 0.05 mm) instead of being approximated inside a single curve rule. Without
a `.rul` table, or when an interior outline rule has zero growth in all sizes, curves are not
split there (the number of ignored interior grade-rule points is noted on the piece) and
`attach` skips stationary non-turn curve points so they neither pin curve-fit splits to zero
nor distort curve rules. Corners without a rule become proportional points (unless the outline
has none, then nothing grows). When only an offset cut line carries numbers (points farther
than 0.05 mm from the sew line), each cut-line point projects onto the nearest sew vertex
only if its distance stays within the mitered local seam allowance plus a 2 mm tolerance
(`dxf_aama::template::cut_projection_limit`), so stray or distant points are ignored instead
of snapping onto an unrelated vertex. For curved boundaries, `attach` reconstructs the CAD
arc-length-interpolated growth field along the raw sew outline (linear by arc length between
neighbouring tagged raw vertices) and fits each curved boundary's `Target::Curve` rule by
Gauss-Newton on geometric distance so piecewise cubics with non-uniform Bézier
parameterization (`u(t) != t`) follow the CAD graded curve instead of drifting along
parameter `t`. When a single symmetric curve bump still leaves a residual above 0.15 mm on a
CAD curve (for example, an unsplit moving interior grade point when `prepare` was called
without a rule table, or an asymmetric cubic's antisymmetric parameterization residual),
`attach` refines the unsewn curved edge by exact de Casteljau subdivision while preserving
base geometry, seam allowances and notch keepouts.
Numbers on notches become a notch rule (fixed from the start, with the distance the growth
gives in each size). Numbers on cutouts and internal lines are not needed: those follow the
outline. The sizes come from the table; an existing group with the same sizes and base is
reused, else a group is added.

### Choices where the public description is silent or ambiguous

- **Layer of the rule numbers.** The public description says both that the number sits "on the
  layer of the point element" and that it is found "on layer 5 or layer 4 for notches".
  FashionCraft writes each `# n` on the layer of the point it grades (14 for sew and cutout
  sew lines, 1 for the cut line or outline without allowance, 11 for cutouts, 8 for internal
  lines, 4 for notches) while keeping the horizontal grade reference line on layer 5, and
  reads any of 1–5, 8, 11, 13, 14 and 80–83 so legacy layer-5 exports still import cleanly.
  Verified with a private interoperability test by opening a FashionCraft export in a
  commercial pattern CAD; no vendor files or code were copied.
- **Interpolation of points without a rule.** Described as proportional to the neighbouring
  grade points, without saying how. FashionCraft assumes linear by length along the line, and
  writes a rule for every point where that would be off by more than 0.005 mm, so a reader that
  interpolates otherwise still lands within the table's precision on corners.
- **The cut line.** Not said whether a reader grades the cut line from the sew line's rules or
  from its own. FashionCraft numbers both.
- **Grade reference line.** Optional in the description; FashionCraft writes a horizontal one so
  a reader that turns pieces keeps the rules' axis.
- **Version line.** Written only for ASTM, as in the DXF.
- **Size names** in the size list are separated by spaces, so spaces in a name become `_` and
  other characters 7-bit ASCII.
- **Hidden sizes** are left out of the table.
- **One group per file:** pieces of two size groups are refused; export one group at a time.

### Round trip

`tests/grading.rs` writes a graded T-shirt (front and back, S M L XL, base M, seam allowances,
a curved side with a curve rule in XL, a proportional neck point, slit and V notches, one fixed
from the end) as DXF-ASTM with its `.rul`, reads both back into a garment and compares every
size. Measured on 2026-11-23:

- every corner within **0.009 mm** in every size;
- outlines within **0.14 mm** in the base size (the importer's curve refit, as without
  grading) and **0.34 mm** in XL, whose side bows 3 mm by its curve rule: the refitted curve is
  parameterised differently, and one middle growth cannot follow that exactly;
- notches within **0.20 mm**.

`tests/fixtures/grading/handmade.rul` is a table written by hand from the description, apart
from the writer.

## Sources

- S. Bakker, *ePattern ASTM Standard*, DH Patterns and Fit, 2011–12, the "Grading" section:
  grade reference lines, grade points and their `# <ID>` texts, the rule table's syntax and an
  example table, graded nests.
  <https://dorthehansen.com/wp-content/uploads/2014/10/ePattern-ASTM-Standard.pdf>
- Public pattern-CAD export format documentation (specific source kept privately by the owner):
  the base size in the DXF, the other sizes as a rule table in a separate `.RUL` file.
- K. Hormann, M. S. Floater, *Mean value coordinates for arbitrary planar polygons*, ACM
  Transactions on Graphics 25(4), 2006.

ASTM D6673 itself is a paid standard and was not consulted. No other application's files or
code were read.

## Limits

- Other sizes are edited through the grade table and the arrows; dragging on the board edits
  the base size.
- One avatar for every size; the 3D view simulates the size on show, one at a time.
- In a size other than the base, things placed by clicking the 3D cloth (pins, tacks, graphics
  on the 3D garment) are recorded at the clicked material point as if it were the base size.
- Graded nests (one block per size) are neither read nor written; alternate grade reference
  lines are not read.
- A notch's rule follows its place in the base size: moving the notch drops the rule.
- Curve rules move both control points alike; a curve that changes shape unevenly between sizes
  needs a corner (a point) in between.
- Graphic grading rules are keyed by graphic placement id rather than panel id, so
  `Grading::remove_size` only removes a size id from graphic rules directly when no other group
  still uses that id; calling `Grading::sanitize(&template)` (as the UI does) prunes stale
  graphic entries per panel group.
- 1:1 printing outputs one size per group at a time (the active size or explicit override), not
  a nested multi-size sheet.
- The rule engine grades outline points only: dart legs and apexes move with the outline by the
  interpolation, not by a dart rule of their own; collars, cuffs and bands ("other") are left
  for the drafter; a curved edge running through a level is read by its ends, so a long curved
  side seam may hold the ease a millimetre or two off until a grade point is added at the level;
  the trouser rise is approximated by the hip line, and a side-heavy trouser grade is reached
  by anchoring the piece at its fork edge rather than by a ratio.

## Tests

`tests/grading.rs`: steps and per-size rules, proportional points, curve rules, notch modes,
seams, graphics and the inside following each size, the size on show compiling, sizes added,
inserted, renamed and hidden, points of measure in every size, persistence (old files load
unchanged), undo keeping the size on show, sums in fields, the rule table written and read
(also by hand), DXF with `.rul` out and back, and two groups refused in one export.
`tests/distribute.rs` also checks that pieces are read at the height their 3D placement hangs
them (the bundled T-shirt's shoulder line 25 cm below the head's top; a piece laid flat or
turned over falls back to the board).
`tests/body_ease.rs`: bodies saved only when present and read back, refused out of range or
for an unknown size; filled from the base by steps, interpolated for an inserted size and
dropped with a removed one; the ease table on the graded T-shirt (the base's girth equals an
independent chord count, a size graded 10 mm a side on both pieces grows 40 mm along the
same line, a body growing 50 mm there drifts −10 mm, a size without a body has no ease);
pieces counted by their cutting and the fold, and a line that misses them reported.
`tests/size_chart.rs`: the shipped charts are valid runs; a body matches the nearest size on
its key and the smaller of two equally near; a measured garment implies the body it was
drafted for by the kind's ease; an ungraded T-shirt is measured, sized and graded from the
chart with the matched size as the base and every size's body; a group's bodies come from a
chart by size name, the unmatched listed.
`tests/distribute.rs`: the T-shirt graded from bodies 40 mm apart grows 10 mm a side on both
pieces, the cuff and hem corners no more than the side, the neck by its small distance, the
neck up by the armscye depth and the hem down by the waist-to-hip depth, twice that plus the
height's share for a taller size; written in, the ease holds at every level in every size,
also on the bundled T-shirt whose underarm corners lie above the bust line; a fold piece grows
from the fold, a mid-armhole corner takes an eighth, the form distribution gives 8 and 12 mm
of 20 to back and front and a piece's own share is normalised with the others'; a piece turned
on the board keeps its across rules; skirts follow the hip line, trousers the inside leg,
sleeves the arm; guesses from names and fold edges; pieces set to other or missed by every
level and sizes without a body are reported, a base without a body refused; frames save only
when set and are dropped with their piece; a refit redraws the pieces 20 mm wider at the
chest for a body 40 mm fuller, keeps names, seams and the grading (base body updated), grows
the girth along every level by the body's increment, is undone by refitting back, is refused
without outlines or with a body out of range, and leaves no grading behind where there was
none.
`src/garment/grading/tests.rs`: the interpolation reproduces affine movements inside a concave
outline and keeps the outline's own, and the notch modes. `src/atelier/dxf_aama_ui.rs`: a
graded export writes its `.rul`, and the import review finds it beside the DXF (any case of
`.rul`), brings the pieces in graded, or ungraded when its box is unticked.

In the window, `FASHIONCRAFT_DEMO=grading fashioncraft` drives the real interface in Spanish
on the T-shirt FashionCraft opens with: it opens the grading window from the menu, creates
S M L XL with base M, picks the hem's corner and types `10+2` into L's X field (12 mm), turns
it into an equal step, shows XL from the 2D bar (the simulated cloth is wider) and drapes it,
lays every size over the base, undoes and redoes the rules (XL stays on show), opens the
points of measure (chest 20 mm a size) and exports the DXF-ASTM with its `.rul`. On
2026-11-23 it ran its 65 steps with none failing.
