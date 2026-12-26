# French curves

A **French curve** is the plastic/wood drafting implement a patternmaker lays against a few points
to trace a smooth edge — an armhole, a neckline, a hip. This feature brings the full **Wichmann
drafting set** to the 2D board: pick a curve from a palette, drop it on the board, move / rotate /
scale / flip it into place like the real tool, then trace a section of one of its edges to draft a
smooth boundary or internal curve. A one-click **"Fit to French curve"** action snaps an existing
curve to the closest template edge.

![The French curves panel and a curve in action: all 28 Wichmann templates as thumbnails on the right, one dropped onto a panel on the 2D board with a section highlighted (green) between its two endpoints, and committed French-curve design lines on the piece — one of them draped on the avatar in 3D](screenshots/french-curves.png)

## The library (`assets/french_curves/`)

The templates are the 24+ curves on the public-domain plate *"Kurvenlineale von Gebrüder Wichmann,
Berlin"* (Fig. 6), `wichmann-plate.png`. `extract_wichmann.py` (PIL/numpy/scipy) thresholds the
plate, labels each shape, Moore-traces its **outer silhouette and its cutout edges** (the enclosed
slots the shape wraps around — also traceable), simplifies (Douglas–Peucker) and normalizes each
contour into a unit local frame, writing `wichmann.json`. That JSON is embedded in the binary
(`include_str!`) and loaded once into the palette. Re-run the script to regenerate the data if the
plate or tracing parameters change.

### Canonical cubic arcs (the segmentation heuristic)

A raster-traced polyline is noisy, and fighting that noise at trace time is the wrong layer. Instead
each contour is decomposed into the canonical cubic Bézier arcs the real implement is built from
(`segment_into_cubics`). Starting at the contour's sharpest vertex, the window grows one step at a
time; a single best-fit cubic tracks one arc with a low, steady *geometric* error (the raster-noise
floor) until the window crosses a **trade-off joint** into the next arc, at which point the error
climbs sharply. The longest window still within the floor becomes an arc, and the next starts at the
cut. This finds every joint — including a smooth (G1) **curvature swap** that turns no sharp angle
and a per-vertex corner detector would miss — purely from where the fit diverges.

This runs **once, offline**: `generate_cubics_json` bakes the result into `wichmann-cubics.json`
(embedded with `include_str!`), and the runtime load parses those arcs directly and does no
segmentation. Regenerate the asset when the plate tracing or the segmentation changes:
`FASHIONCRAFT_GEN_CUBICS=1 cargo test regenerate_wichmann_cubics_asset`. The arcs *define* the curve;
`contours` is just their flattening for drawing and the single-cubic fit. Tracing a section
(`trace_arcs`/`trace_spline`) de Casteljau-slices these fair arcs, so the drawn and committed curve
follows the stencil edge faithfully, smooth within each arc and sharp only at a genuine corner.

Each physical French curve has curvature that varies smoothly along its edges — that is what makes a
traced section fair. `src/garment/french_curve.rs` also carries a `clothoid()` generator (an Euler
spiral, curvature linear in arc length) as the mathematical ideal of that property, used in tests.

## Model (`src/garment/french_curve.rs`)

Pure, mesh-independent, material metres — it touches no document or draped state.

- `FrenchCurve { name, contours: Vec<Vec<DVec2>> }` — a template as closed boundary polylines in a
  normalized local frame: `contours[0]` is the outer silhouette, `contours[1..]` are the cutouts.
  Every contour is a traceable edge.
- `Placement { origin, angle, scale, flip }` — the implement's board transform (rigid + uniform
  scale, with an optional flip for the mirror-image curve). `apply()` maps local → board;
  `placed_contours()` gives all contours on the board for drawing.
- `FrenchCurve::section(contour, s0, s1)` — extract the arc-length window `[s0, s1]` of a contour as
  one cubic Bézier.
- `FrenchCurve::trace(placement, contour, s0, s1)` — that section placed on the board: a cubic in
  board metres, ready to become an edge's `[p0, c1, c2, p3]`.
- `fit_to_library(target)` — **snap a curve to its closest French-curve equivalent** (Singh's
  editing/correspondence, automated): for every template contour it scans section windows, pins a
  similarity transform by mapping the section's two endpoints onto the target's two endpoints
  (trying the flipped template and reversed target), refines the window by coordinate descent, and
  keeps the lowest Hausdorff distance. Returns `FitMatch { template, contour, placement, section,
  cubic, error, reversed }` whose replacement `cubic` shares the target's endpoints; the caller
  decides whether `error` is small enough to apply.

## Provenance

The curve shapes are traced from a historical public-domain plate (Gebr. Wichmann catalogue, early
20th century). The tracing, fitting and matching code is original (clean-room), grounded in K.
Singh, *Interactive Curve Design using Digital French Curves* (1999) and ThatsMaths, *French Curves
and Bézier Splines* (2014). No third-party code is reused.

## Status / roadmap

- [x] **Library extraction** — the full Wichmann set (outer silhouettes + cutouts) → `wichmann.json`.
- [x] **Core geometry** — contours, placement, section extraction, tracing, tests.
- [x] **Fit-to-curve matching** — `fit_to_library` snaps a selected curve to the nearest template
      edge; tested on recovered and noisy arcs.
- [x] **Fit command** — `Command::FitFrenchCurve { panel, edge }` snaps a curved boundary edge to
      the closest template section, keeping its endpoints (one undo step, validated in
      `authoring::apply`, archived-seam policy `KeptRevalidatedOnRestore`). It matches:
      - **sub-sections as well as whole arcs** — the scan covers short→long windows and the
        similarity transform supplies the scale, so a short edge snaps to a short, scaled section;
      - **mirrored templates** — the scan tries the flipped stencil and the reversed target;
      - **the sewn partner** — if the edge is one side of a simple seam and the partner edge
        currently has the same curve (within 2 mm; a straight partner counts as the straight
        cubic), the fitted shape is carried to it so the seam stays length-matched. The copy keeps
        the side of its chord the partner already bulges to (chosen by best fit against the
        partner's current curve, reversed per the seam's `reverse_b`; when both sides fit, as for
        a straight partner, it bulges the same way relative to its piece's interior as the fitted
        edge). A partner drawn with its own curve — a sleeve cap against an armhole, a deeper edge
        sewn with ease — is left alone: only the selected edge is fitted.
- [x] **Board tool** — a dockable/floating **French curves palette** (`atelier/french_curve_ui.rs`,
      a new `PanelId::FrenchCurves`) showing the 28 curves as thumbnails. Picking one arms the
      `Tool::FrenchCurve`: the curve is drawn on the 2D board (outer + cutouts), dragged to move,
      sized/turned/flipped from the panel; clicking two points on it sets a section (highlighted
      green, endpoints marked), and **Trace** commits that section as an internal design line
      (`Command::InternalLine`). The panel defaults to a floating tray but docks like any panel.
- [ ] **Trace onto a boundary edge** — a follow-up: commit a traced section as a boundary edge's
      curve (not only an internal line), with endpoint snapping.
