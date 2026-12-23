# Dock, rail and side-by-side preview sessions

Presentation only: nothing here enters a garment file, and `model`, `energy`, `garment`,
`contact` and `solver` are untouched. Shipped on `main` (and still isolated when run as a
side-by-side UX preview bundle).

## The dock (`src/atelier/dock.rs`)

The right-hand column is a dock: a drawer of stacked panels and, at the window's right edge, a
36 px icon rail (`RAIL_WIDTH`). Panels (`PanelId`): Object browser, Property editor, Body comfort,
Assistant, Avatar (Pose | Measurements tabs), Library, History. Each lives in one place
(`DockMode`):

- `Pinned`: in the drawer, in `DockLayout::order`. The object browser keeps its own height; the
  others share the rest, the active panel twice as much.
- `Floating { pos, collapsed }`: its own window, kept at least 8 px inside the window; `—`
  folds it to a small pill and `🗖` opens it again. Dragging it onto the dock's edge shows a
  24 px fuchsia drop zone; releasing there pins it.
- `RailFlyout`: only in the rail, opening as a flyout beside it.

`⇥` folds the drawer to the rail (`rail_only`); pinned panels then open as flyouts. With
`auto_collapse` (on by default) the drawer folds itself when, with the 3D view at its 240 px
minimum, the 2D view would get less than `MIN_2D` (520 px); demos and smoke runs keep it open.
The rail marks the active panel, counts the comfort hotspots on the Body comfort icon and shows
a green dot when the Assistant has a model and a key.

`DockLayout` is saved inside `WorkspaceLayout` (preferences and workspace profiles) with
`#[serde(default)]`: files written before it load with everything pinned. `sanitize` drops
unknown panel ids, lists every panel once, pins a non-finite position and clamps the floating
opacity to 0.6–1.0.

Opening a panel from a menu, a shortcut or the toolbar (the Assistant, Avatar pose, Library,
History, X-ray comfort) brings it forward in the dock; Window › Object browser focuses the
docked browser instead of opening a second copy.

## Other presentation changes

- 2D ↔ 3D hover: `hover.rs` double-buffers the hovered boundary, so a hover in 2D (drawn after
  3D) lights the edge and the edges sewn to it in 3D on the next frame.
- A comfort hotspot on a seam selects the seam and its first side, not only the piece.
- `Tab` while drawing with the Pen, an internal line or the Rectangle tool opens a numeric pill
  (`board_hud.rs`): length and angle, or width and height; `Tab` locks and advances, `Enter`
  places the point or makes the rectangle as one edit, `Esc` cancels and keeps the tool. The
  pill stays where it opened so its fields can be clicked; typing replaces an untouched value.
- The toolbar's simulate button and the status bar follow `rest::SimUiState`: Empty (muted, with
  its reason), Stale (pattern changed while paused), Simulating (settling estimate from the RMS
  speed, not a convergence proof), Settled (green) and Paused.
- An empty board shows a welcome card with four starts and the Pen and Rectangle tools; the 3D
  view shows the avatar's measurements until the first piece exists.

## The UX preview session (`src/bin/fashioncraft.rs`)

`FASHIONCRAFT_DATA_DIR` sets the data folder outright (`<dir>/session`). Otherwise, when
`FASHIONCRAFT_UX_PREVIEW` is set or the program's path contains "UX Preview" (as in
`FashionCraft UX Preview.app`), the session goes to its own folder —
`~/Library/Application Support/FashionCraft-UX-Preview`, `%APPDATA%\FashionCraft-UX-Preview` or
`$XDG_DATA_HOME/fashioncraft-ux-preview` (`~/.local/share/...`) — and the installed app's
`preferences.json` is copied there once when the preview has none. Recovery files are never
shared and the installed app's preferences are only read.

## Limitations

- Floating windows are egui windows inside the main window, not separate OS windows.
- Panels opened as flyouts draw over the views; the views keep their size.
- The numeric pill's Pen and internal-line points are draft points: the document changes when
  the contour is closed, as with clicked points.
