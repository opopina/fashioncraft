# PatternMagic master databases — what's in them (grading / sizing / vocabulary)

The CREACOMPO master data ships as Access (Jet 4) `.mdb` files. Despite being described as
"password-protected", the Jet files are readable directly with `mdbtools` (`mdb-tables`,
`mdb-export`) — the data pages are not encrypted — so no password recovery was needed. This note
documents **what the databases contain and how the grading/measurement system is structured**, as a
clean-room reference for FashionCraft's own grading and measurement features.

> **Provenance.** These are a third-party vendor's master data (a Japanese pattern-making house).
> The full table exports are kept **out of this repository** (in the local analysis area
> `_assets/mdb_csv/`); this note records the structure and a small, mostly-universal illustrative
> sample. Whether any of the vocabulary/data itself should be incorporated into the public fork is
> the owner's call.

## The databases

| DB | Contents |
|---|---|
| `*GRMasterBackup`, `LocalMasterBackupDB_gr` | **Grading suite** — the valuable one |
| `GRSizePitchImageBackup` | size-pitch-image rows (1772) — per-size grade increments |
| `CreaCompoIIPmMaster`, `LocalMasterDB_org`, `DBLessMaster` | pattern master — piece names, symbols, cloth types, brand/item/season |
| `SettingMaster` | application settings |
| `CreaIIDesignBackup` | a design backup store (one table) |

## The grading / measurement model

Three linked pieces define a complete, data-driven grading system:

1. **A grade-point / measurement dictionary** (`GR_SIZE_ITEM`) — ~167 two-letter codes, each with a
   caption. These are the points of measure a pattern is graded on. Representative (universal) subset:
   `BT` bust, `WT` waist, `HP` hip, `BL` back length, `BV` back width, `BW` back shoulder width,
   `NC` neck, `BP` apex (bust-point) spacing, `BN` back armhole depth, `CA` collar width,
   `BK` button spacing, plus a full dart vocabulary (`DB` bust-dart opening, `DR`/`DS` front/back dart
   length, `DV`/`DW` front/back waist-dart opening, …) and construction points (`AX/AY` front-armhole
   X/Y, `BX/BY` back-armhole X/Y, `EX/EY` back side-panel split). The full set is captioned in
   Japanese; the piece-name table (below) is in English.

2. **Garment-type → panel → grade-points mapping** (`GR_SIZE_ITEM_GROUP`, 61 groups) — per garment
   type (`FR_CODE`), a set of panels each listing the grade-point codes it uses. E.g. a women's
   jacket's back bodice links `BT,WT,BW,QT,NC,BN,BL,HP,BV,NH,NV,CL,…`. This is how the system knows
   which measurements drive which panel's grading.

3. **Grade-rule sets per garment family** (`GR_RULE_INFO` + `GR_SP_RULE_ITEM`, 266 rule items;
   `GR_SIZE_PITCH`, 39 pitch tables). Garment families are keyed by `FR_CODE`: `D0` jacket,
   `R0` raglan, `S0` skirt, `T0` pants, etc. Each rule set binds a size-pitch table (the per-size
   dX/dY increments) to a family. `GR_CONVERT_INFO` handles H↔V and unit conversions.

### What this gives FashionCraft (clean-room)

The *approach* is directly reusable and matches the convergent roadmap (grading was a top
user-demand + top Seamly2D clean-room target): a grading system as **(points of measure) ×
(per-panel point sets) × (per-size pitch tables)**, rather than hand-edited per-size geometry. It
also supplies a ready **points-of-measure taxonomy** and **per-garment-type panel/grade-point
mappings** to validate FashionCraft's own grading model and its `.pd2`/DXF interop (mapping a
PatternMagic grade point to a FashionCraft one).

## Other vocabulary

- `PARTS_NAME` (261, **English**): a piece-name taxonomy — "Waist Belt", "Waist Facing", "Drape
  Cloth", "String", … — useful for labeling imported pieces and for a piece-type vocabulary.
- `SYMBOL_STRING` (227): annotation/symbol strings. `CLOTH_TYPE` (3): fabric categories.

## Reproduce

```
brew install mdbtools
mdb-tables -1 <db>.mdb                 # list tables
mdb-export <db>.mdb GR_SIZE_ITEM       # dump a table to CSV
```
