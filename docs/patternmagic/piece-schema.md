# `.pd2` piece deserialization schema (for the deferred structural extractor)

The geometry *decoding* (primitives, MFPoint fixed-point, Line/Curve/Arc block parsers) is done and
validated in `crates/pd2`. Attributing geometry to specific pieces needs a full traversal of
PatternMagic's `ReadFromBuffer`, which is a **reflection-based serializer**. This document captures
the complete field order so that work can resume without re-deriving it. All read steps are one of:
**RB** = `ReadBinary()` (one tagged record); **PB** = a raw field from a `StartPutBytes` byte-block
(already consumed as one RB byte[] record); **DBA** = `DBArchiveByte.ReadArrayBytes` reflection.

> **DBA mechanism.** Walk the concrete type's inheritance chain most-derived → base; keep
> `[DBArchiveByte(Ver="X.YY")]` fields (`Ver=""`→"1.00"), skip `[NonSerialized]`; group by version
> ascending. **Per version group: read one tagged byte[] record, then its fields raw, derived-first,
> declared order.** So the number of byte[] records a DBA read consumes = the type's distinct version
> count. Resolving those per-type version-group counts (and enum underlying widths for packed enum
> fields) is the main remaining task for the extractor.

## Top-level order (`DesignCrea2FileFormatter.ReadFromBuffer`)

1. `layerCount:int RB`, `partsInLayer0:int RB`, `graffitiCount:int RB`
2. design-table byte[] (RB): DocumentName, ProductName, CanvasComment, (reserved), 6×(DBItem symbol+caption), OriginalDataBaseKey, scalars, MakeDate, UpdateDate …
3. canvas-table byte[] (RB): PartsCount(u32 PB), SizeCount(u16 PB), DesignMasterSize(u16 PB)
4. `PMCanvas.ReadSelf` — see below (large; the main skip-to-pieces obstacle)
5. DesignImageData guard bool RB; if true, image byte[] RB
6. `CADDesignSizeInformation.ReadSelf`: count:int RB, then count×`CADDesignSize.ReadSelf` (DBA, 1 group: designSizeSerial:Guid, pmCanvasSerial:Guid, pmLayerSerial:Guid, innerSizeNo:u16, displaySizeName1:str, displaySizeName2:str, isWillGrade:bool, isGraded:bool, partsCount:int)
7. parts-label loop: `labelCount:int RB`; per label: `(CADPartsLabelType)RB` (byte enum: 0 PM, 1 MR, 2 PB); `==2` → `PBPartsLabel.ReadSelf`, else `PMPartsLabel.ReadSelf` then `clothCount:int RB` + count×`CADClothInformation.ReadSelf` (byte[] RB → ClothName:str, ClothSymbol:str, OriginalCount:int, FlipCount:int, all PB)
8. layer loop: `layerCount:int RB`; per layer: byte[] RB (LayerName:str PB, InnerSizeNo:u16 PB), `Layer.ReadSelf` (graphic base + displayPriorityCount:int RB + guids), `pmPartsCount:int RB` + count×(`PMParts.ReadSelf` + imageCount:int RB + images), `pbPartsCount:int RB` + PBParts + images, layerImageCount:int RB + images
9. graffitiLayerCount:int RB + layers; simCount:u16 RB + sim results

### PMCanvas.ReadSelf → AbstractCanvas.ReadSelf
`AbstractCanvas.ReadSelf`: base=`AbstractGraphic.ReadSelf`; chartCount:int RB + per-chart (Major<5 HitotoChart else Chart).ReadSelf; partsSAManage present:int RB (==1→SAManage.ReadSelf); partsGRManage present:int RB (==1→GRManage.ReadSelf); labelLayoutCount:int RB + PartsInfoItemLayout.ReadSelf each; CADPMSaveInformation.ReadSelf; canvasRecoverInformation.ReadSelf; unitInformation.ReadSelf; xm2DDataManager.ReadSelf (if field non-null); memoCount>0 → measureMemo byte[] RB each; Major≥5 → textureCount:int RB + TextureImage.ReadSelf each.
Then `PMCanvas`: planningManage guard bool RB (→PlanningManage.ReadSelf); plotRect guard bool RB (→plotRect:MFRect RB); partsBoxManager guard bool RB (→PartsBoxManager.ReadSelf).
*(These sub-objects — SAManage, GRManage, CADPMSaveInformation, canvasRecover/unit info, XM2DDataManager, Chart, PlanningManage, PartsBoxManager — still need their own ReadSelf schemas mapped.)*

## Per-graphic schema (AbstractGraphic → piece → boundary)

- **AbstractGraphic.ReadSelf**: graphicID (`GraphicIDAll.ReadSelf`); **if IsMemberOfSegPath → return** (members read only the id guid); BoundRect:MFRect byte[] RB *unless* GraphicType∈{1,9,11,12,17}; hasApparel bool RB (→ apparelType RB + `ApparelAttribute.ReadSelf`); graphicVarietyFlags RB; **reflection block (DBA)**; bool RB — **if FALSE** read `CADDispInformation` byte[] (graphicColor int [Major<11→default], plotPenNo:short, lineWidth:double, lineType:byte).
- **GraphicIDAll.ReadSelf** (CanvasType 1): byte[] RB block [guid:16][traceLayerNumber:u32][IsEntryIntoJournaler:bool]; `CADPartsGraphicSerial.ReadSelf` (serial:ulong RB); if IsEntryIntoJournaler → layerSerial:Guid RB, partsSerial:Guid RB. (Member → just serial Guid RB.)
- **AbstractParts.ReadSelf**: base; updateDesignInfo guard bool RB (→ CADUpdateDesignInformation.ReadSelf, DBA 2 groups: [1.00] originalCanvasName/ProductName/DataBaseKey:str, originalPartsGuid/PartsLabelGuid:Guid, pmDataRevision:u32; [2.00] originalInnerSize:u16); `ReadAllGraphicObject`.
- **PMParts reflection fields (1 group, Ver 1.00)**: outputCoordinate:MFPoint, outputAngle:double, grManageGuid:Guid, pmPartsType:enum, partsLabelGuid:Guid, fillType:enum, hatchStyle:enum, fillColor:MLColor(4-byte ARGB), saManageGuid:Guid, expansionScaleX:double, expansionScaleY:double, currentAngle:double.
- **ReadAllGraphicObject**: count:int RB; per child: peek byte[] RB [type:u32][serial:u64]; `switch(type)`: 4→SegmentPath, 5→Polygon, 6→MultipleSegmentPath, 9→Mark, 10→Notch(in paths), 17→PatternPoint, 27→Image, 31→Measure, 37→PartsInfo, 39/40→Group/StampGroup, 45→ButtonButtonHole, 46→Loop, 48→ButtonGroup, 49→ArrowGroup (+32→Chart in SizeLayer).
- **SegmentPath.ReadSelf** (type 4): AbstractPath base; byte[] block [pathCount:u16][joinCount:u16 + joinCount×byte joinType][gpCount:u16 + if>0 gpCount×bool]; set IsMemberOfSegPath=true; segment kind = (CADGraphicType)RB → 1 Line (`Line.ReadSelf`), 2 Curve (byte[] [u16 ctrlCount][ctrlCount× tagged MFPoint]; curves built stride-3), 3 Arc (`Arc.ReadSelf`); IsMemberOfSegPath=false; gp nodes via `GPSANode.ReadSelf`.
- **AbstractPath.ReadSelf**: base; **if !IsMemberOfSegPath**: byte[] [reverseCount:u16][notchCount:u16][hasAttr:bool] + notchCount×`Notch.ReadSelf` + (hasAttr→`GraphicAttribute.ReadSelf`).
- **Polygon.ReadSelf** (type 5): AbstractPath base; byte[] [segPathCount:int][segNodeCount:int]; segPathCount×SegmentPath.ReadSelf + segNodeCount×`SegmentPathNode.ReadSelf`.
- **Line** (type 1): id-only header (member) + byte[] [MFPoint start][MFPoint end]. **Curve** (type 2): id-only header; ConvertFromBinary is a no-op — geometry comes from the parent SegmentPath ctrlpts. **Arc** (type 3): header + byte[] [MFPoint center][radius:f64][startAngle:f64 deg][sweepAngle:f64 deg][clockwise:bool].
- **Notch.ReadSelf** (type 10): Mark base + CADNotchParameter + byte[] [notchMakingKind:byte][baseSide:byte][distanceFromBaseSide:f64][boundaryPoint:MFPoint][boundaryVector:MFVector][isExistingBoundaryPoint:byte][2×MFPoint edgePoints][if ApparelAttributeType==2048: saIndex:ulong + cornerNotchSide:int][decoCount:int + decoCount×MFPoint].
- **Mark.ReadSelf**: AbstractGraphic base (GraphicType 9 → no BoundRect); byte[] [centerPoint:MFPoint][hasAttr:bool][hasGp:bool]; if type∈{9,17} markParameter.ReadSelf; hasAttr→GraphicAttribute; hasGp→GPSANode.
- Not deserialized: `PatternLine.ReadSelf`, `Corner.ReadSelf` (both throw not-implemented).

Sources: decompiled C# under `extraction/` (`Graphic/`, `CADInformation/`, `DesignFormatLibrary/`, `MFLibs/`). Clean-room spec; no code copied.

## Status of the structural extractor (crates/pd2/src/walk.rs)

The walker follows `ReadFromBuffer` record-by-record (the self-delimiting stream makes every drift
an explicit error). It traverses, verified against real samples: the top tables; the PMCanvas
graphic header; charts/SAManage(+SAInfo/SAMode)/GRManage; label layouts (PartsInfoItem); save /
recover / unit information; the whole XM2DDataManager (graphics, body/partsGroup incl.
XM2DFabricParameter, stitch/fold/sim/measure/texture — for empty 3D data); and into PlanningManage
(PartsFlags/BuiFlags, ItemManage/GPointItem/GradingInfo/ItemInfo/SizeEffect). The piece decode
itself (AbstractGraphic header → ReadAllGraphicObject → Polygon/SegmentPath → Line/Curve/Arc) is
complete and unit-tested.

**Wall 1 — hollow methods — RESOLVED (2026-12-25).** The dnSpy-failed `ReadSelf` bodies
(`GPointItem`, `ItemInfo`, `FLPartsMeasureGp`, `FLMeasure2Gp`, plus the geometry/serialization
siblings) were re-decompiled on the Windows box with **ILSpy single-type mode + raw `ildasm` IL**
(the hollow-ness was a *decompiler crash*, not encryption — the IL was present all along; see
`reextract-hollow-methods.md`). They live in `PatternMagicII-RE/_decompile_fixes/`. The grading
chain is now wired exactly from that IL:
- `FLPartsMeasureGp` = DBA block + u16 count + loop(`FLMeasure2Gp`);
  `FLMeasure2Gp` = 2×i16 `buiCode` + u16 count + loop(u16 key + `FLMeasuredData`[1 block]).
- `FLData` tail fixed: the byte[] record holds **two** u16 counts (`FLPartsMeasureGp`, `FLMasterCode`);
  the `FLMasterCode` loop had been missing.
- `GPointItem` / `ItemInfo` empirical guesses **confirmed** against the IL.
- `PartsShift`, and the `GRManage→GRInfo→MinorInfo`/`SwitchData`/`SerialNoSide(Lists)` chain, wired
  from their (non-hollow) `ReadSelf`.

With this, the `ACS-Blouse` walk clears the **entire** canvas — grading-planning, GRManage,
parts-labels — and now reaches the **first part graphic at ~@45,649** (was blocked at ~@15,356).

**Wall 2 — the part/layer graphic structure — RESOLVED (2026-12-25).** The native walker now reads
`ACS-Blouse` end to end and extracts all five pieces with their boundary geometry, consuming the
payload byte-exactly the way `ReadFromBuffer` does (it stops at the simulation-result table via
`CloseBinaryArray`, leaving the same small fixed tail). The key corrections, all driven from the C#:

- **Layer structure.** A layer is a `SizeLayer`: `Layer.ReadSelf` (AbstractGraphic header +
  displayPriority guids) + a traceLayer count + `TraceLayer`s (`CADTraceLayerInformation` block) +
  `ReadAllGraphicObject` (per-size trace graphics). The pattern pieces are the `PMParts` the
  document loop reads *after* the SizeLayer.
- **Reflection as "while bytes".** `AbstractGraphic.ReadSelf` is `[reflection byte-blocks][dispInfo
  guard bool]`; the number of reflection blocks varies by concrete type and version-gated groups
  rewind. `graphic_header` now consumes byte-blocks until the dispInfo guard bool — exact for every
  type (Mark=0, GPSANode=1, PMParts=1, …) without per-type counts.
- **Polymorphic apparel.** The apparel-attribute read dispatches on a flags `apparelType`
  (`ApparelPolygon`/`GrainLine`/`InnerLine`/`SymmetryLine`/`ArrowLine`/base), each reading a
  different number of blocks.
- **Mark family.** `Mark`/`Notch`/`GPSANode`/`SegmentPathNode`/`PatternPoint` share a `read_mark_base`
  (center/flags block, markParameter only for types 9/17, optional GraphicAttribute + recursive
  GPSANode) and differ only by GraphicType (10/11/13/17) and their trailing blocks.
- **Curve control points.** The ctrlPts block carries **two** u16 prefixes (`num4`, then the
  `MFPoint[]` element count) before the points — reading only one silently corrupted every curve.
  `Value::as_i32` also had to accept `UInt` (the segment-kind enum is a uint).

Verified: `pd2pieces PMGR__ACS-Blouse(GR).pd2` → 5 pieces (35/24/11/16/28 boundary segments, with
notches), consistent bounding boxes, 6 trailing bytes (matching the original reader). Regression
test: `native_walker_extracts_blouse_pieces` in `crates/pd2/tests/samples.rs`.

**Remaining (other samples, version-specific subtrees).** `CAD.PMModel` (v8) stops in the XM2D
body manager — it is a 3D model needing the `XM2DBodyParameter` ×3 sub-schema; `ACS-Model` (v1)
stops in the v1 label-layout path. Both are bounded follow-ups; the shared piece/graphic machinery
above is done. For routine geometry import the plaintext **DXF-AAMA** path also remains available.
