//! Structural traversal of a `.pd2` payload: walks the record stream the way the original
//! `ReadFromBuffer` does, to extract each piece's boundary geometry.
//!
//! The byte-level format is decoded by `lib.rs`/`geom.rs`; this module follows the *structure*
//! (headers, the reflection blocks, the child-graphic dispatch) documented in
//! `docs/patternmagic/piece-schema.md`. Every read consumes exactly one self-delimiting record, so
//! a wrong branch surfaces as an `Unexpected`/`Malformed` error rather than silent corruption.

use crate::geom::{GCur, Point};
use crate::piece::{parse_arc_block, parse_curve_ctrlpts, parse_line_block, Segment};
use crate::{Pd2Error, Pd2File, Reader, Value};

type R<T> = Result<T, Pd2Error>;

// Reflection version-group counts (number of byte[] records a type's DBArchiveByte block reads),
// derived from the [DBArchiveByte(Ver=)] attributes across each concrete type's inheritance chain.
const REFL_PMPARTS: usize = 1; // PMParts(3) + AbstractParts(9), all Ver 1.00
const REFL_POLYGON: usize = 1; // Polygon(2) @ 1.00
const REFL_SEGPATH: usize = 0; // SegmentPath/AbstractPath/AbstractGraphic: no attributed fields
const REFL_MARK: usize = 0; // Mark/AbstractGraphic: none
const REFL_GRAPHIC_ATTR: usize = 1; // PartsAttribute(2)+GraphicAttribute(1)+CADDBItem @ 1.00

/// A decoded pattern piece: its identity plus its boundary as ordered segments.
#[derive(Debug, Clone)]
pub struct Piece {
    pub serial: u64,
    pub kind: u32,
    pub boundary: Vec<Segment>,
    pub notches: Vec<Point>,
}

/// Walks a payload's record stream.
pub struct Walker<'a> {
    r: Reader<'a>,
    canvas_type: u8,
    #[allow(dead_code)]
    major: u16,
    in_segpath: bool,
    pub verbose: bool,
    pub trace: Vec<String>,
}

impl<'a> Walker<'a> {
    pub fn new(file: &'a Pd2File) -> Self {
        // file version "8.00" -> data version major = 8 + 3 = 11.
        let major = file
            .version
            .split('.')
            .next()
            .and_then(|s| s.parse::<u16>().ok())
            .map(|v| v + 3)
            .unwrap_or(4);
        Walker {
            r: file.records(),
            canvas_type: 1, // PMCanvas sets CanvasType = 1 (PatternMaking)
            major,
            in_segpath: false,
            verbose: false,
            trace: Vec::new(),
        }
    }

    /// Current byte offset in the payload.
    pub fn pos(&self) -> usize {
        self.r.pos()
    }

    /// Bytes left unread in the payload (0 == reached exact end of file).
    pub fn remaining(&self) -> usize {
        self.r.remaining()
    }

    fn log(&mut self, msg: impl Into<String>) {
        let m = msg.into();
        if self.verbose {
            eprintln!("@{:>7} {}", self.r.pos(), m);
        }
        self.trace.push(format!("@{} {}", self.r.pos(), m));
    }

    /// Extract every piece in the document.
    pub fn pieces(&mut self) -> R<Vec<Piece>> {
        // --- top-of-file tables ---
        let layer_count = self.r.read_int()?;
        let _parts_in_layer0 = self.r.read_int()?;
        let _graffiti = self.r.read_int()?;
        let _design_table = self.r.read_block()?;
        let _canvas_table = self.r.read_block()?;
        self.log(format!("tables read; layers={layer_count}"));

        // --- canvas (large sub-structure; see read_canvas) ---
        self.read_canvas()?;

        // DesignImageData guard
        if self.r.read_bool()? {
            self.r.read_block()?;
        }
        // DesignSizeInfo
        self.read_design_size_info()?;
        // parts labels
        self.read_parts_labels()?;

        // --- layers → pieces ---
        let mut pieces = Vec::new();
        let n_layers = self.r.read_int()?;
        self.log(format!("layer loop: {n_layers} layers"));
        for li in 0..n_layers {
            let _layer_header = self.r.read_block()?; // LayerName, InnerSizeNo
            self.read_layer()?; // Layer.ReadSelf (base + displayPriority guids)
            let pm_count = self.r.read_int()?;
            self.log(format!("layer {li}: {pm_count} PMParts"));
            for _ in 0..pm_count {
                let piece = self.read_pmparts()?;
                pieces.push(piece);
                // trailing per-part images
                let img_count = self.r.read_int()?;
                for _ in 0..img_count {
                    self.read_image()?;
                }
            }
            let pb_count = self.r.read_int()?;
            for _ in 0..pb_count {
                self.read_pmparts()?; // PBParts share the AbstractParts shape for our purposes
                let img_count = self.r.read_int()?;
                for _ in 0..img_count {
                    self.read_image()?;
                }
            }
            let layer_img = self.r.read_int()?;
            for _ in 0..layer_img {
                self.read_image()?;
            }
        }
        // Trailing document sections (read to reach EOF, validating the whole walk):
        // graffiti layers (each a plain Layer.ReadSelf) and XM2D simulation results.
        let graffiti = self.r.read_int()?;
        self.log(format!("graffiti layers: {graffiti}"));
        for _ in 0..graffiti {
            self.read_graffiti_layer()?;
        }
        let sim = self.r.read_u16_val()?;
        self.log(format!("xm2d sim results: {sim}"));
        for _ in 0..sim {
            self.read_xm2d_sim_result()?;
        }
        Ok(pieces)
    }

    fn read_graffiti_layer(&mut self) -> R<()> {
        // The graffiti loop reads each as a plain Layer.ReadSelf: AbstractGraphic header +
        // displayPriority count + guids (no SizeLayer trace/graphics tail).
        self.graphic_header(1, 7)?;
        let n = self.r.read_int()?;
        for _ in 0..n {
            self.r.read_guid()?;
        }
        Ok(())
    }
    fn read_xm2d_sim_result(&mut self) -> R<()> {
        // XM2DSimulationResult.ReadSelf: AbstractXM2DData base (one block) + uint bodyVersion +
        // imageFile + simResult (both LongBinary blobs).
        self.r.read_block()?; // AbstractXM2DData base block
        self.r.read_u32_val()?; // bodyVersion key
        self.r.skip()?; // imageFile (LongBinary)
        self.r.skip()?; // simResult (LongBinary)
        Ok(())
    }

    // ---- canvas ----
    fn read_canvas(&mut self) -> R<()> {
        // PMCanvas is a graphic: AbstractGraphic header, reflection = 4 (AbstractCanvas has 4
        // version groups). PMCanvas graphic type reads a BoundRect (not in the opt-out set).
        self.graphic_header(4, 200)?;
        self.log("canvas: graphic header done");

        let chart_count = self.r.read_int()?;
        self.log(format!("charts={chart_count}"));
        for _ in 0..chart_count {
            self.read_chart()?;
        }
        if self.r.read_int()? == 1 {
            self.log("SAManage present");
            self.read_sa_manage()?;
        }
        if self.r.read_int()? == 1 {
            self.log("GRManage present");
            self.read_gr_manage()?;
        }
        let ll = self.r.read_int()?;
        self.log(format!("labelLayouts={ll}"));
        for _ in 0..ll {
            self.read_parts_info_item_layout()?;
        }
        self.read_save_information()?;
        self.log("saveInfo done");
        // canvasRecoverInformation
        self.read_recover_info()?;
        // unitInformation: DBA, 1 group.
        self.r.read_block()?;
        self.log("recover+unit done");
        // xm2DDataManager (always read for PMCanvas).
        self.read_xm2d()?;
        self.log("xm2d done");
        // textures (Major >= 5).
        if self.major >= 5 {
            let tex = self.r.read_int()?;
            for _ in 0..tex {
                self.read_texture_image()?;
            }
        }
        // PMCanvas guards.
        if self.r.read_bool()? {
            self.read_planning_manage()?;
        }
        if self.r.read_bool()? {
            self.r.read()?; // plotRect: MFRect record
        }
        if self.r.read_bool()? {
            self.read_parts_box_manager()?;
        }
        Ok(())
    }

    fn read_chart(&mut self) -> R<()> {
        Err(Pd2Error::Malformed("Chart.ReadSelf schema pending"))
    }
    fn read_parts_info_item_layout(&mut self) -> R<()> {
        self.r.read_block()?; // DBA 1 group: guid, id:int, layoutType:enum u8, layoutName:string
        let n = self.r.read_int()?;
        for _ in 0..n {
            self.read_parts_info_item_row()?;
        }
        Ok(())
    }
    fn read_parts_info_item_row(&mut self) -> R<()> {
        let num = self.r.read_int()?;
        for _ in 0..num {
            self.read_parts_info_item()?;
        }
        Ok(())
    }
    fn read_parts_info_item(&mut self) -> R<()> {
        // reflection 1 group: partsInfoItemType:i64, font:MLFont. The type decides a text record.
        let block = self.r.read_block()?;
        let t = i64::from_le_bytes(block.get(0..8).unwrap_or(&[0; 8]).try_into().unwrap());
        if matches!(t, 1 | 32768 | 65536) {
            self.r.skip()?; // text:string
        }
        Ok(())
    }
    fn read_save_information(&mut self) -> R<()> {
        // CADSaveInformation.ReadSelf: DBA (4 groups) + 5 CADDBItem (brand/item/season/
        // patternMaker/designer) + ushort collectSaveInformation count + loop.
        for _ in 0..4 {
            self.r.read_block()?;
        }
        for _ in 0..5 {
            self.read_db_item()?;
        }
        let num = self.r.read_u16_val()?;
        for _ in 0..num {
            self.read_collect_design_information()?;
        }
        Ok(())
    }
    fn read_db_item(&mut self) -> R<()> {
        self.r.read_block()?; // CADDBItem: DBA, 1 group
        Ok(())
    }
    fn read_collect_design_information(&mut self) -> R<()> {
        Err(Pd2Error::Malformed("CADCollectDesignInformation schema pending"))
    }
    fn read_recover_info(&mut self) -> R<()> {
        self.r.read_block()?; // DBA 1 group: version:uint
        let n = self.r.read_int()?;
        for _ in 0..n {
            self.r.skip()?; // assemblyName:string
            self.r.skip()?; // typeName:string
            self.r.read_block()?; // data:byte[]
        }
        Ok(())
    }
    fn read_xm2d(&mut self) -> R<()> {
        // XM2DDataManager: 0 DBA records.
        let gc = self.r.read_u32_val()?;
        self.log(format!("xm2d graphics={gc}"));
        for _ in 0..gc {
            self.r.read_block()?; // XM2DGraphicData = 1 block
        }
        self.xm2d_body_manager()?;
        let bc = self.r.read_u32_val()?;
        self.log(format!("xm2d partsBoxBodies={bc}"));
        for _ in 0..bc {
            self.r.read_guid()?;
            self.xm2d_body_manager()?;
        }
        self.xm2d_parts_group_manager()?;
        self.xm2d_stitch_manager()?;
        self.xm2d_fold_manager()?;
        self.xm2d_sim_manager()?;
        self.xm2d_measure_manager()?;
        if self.major >= 5 {
            self.xm2d_texture_manager()?;
        }
        Ok(())
    }

    fn xm2d_body_manager(&mut self) -> R<()> {
        self.r.read_block()?; // DBA group 1.00
        self.r.read_block()?; // DBA group 2.00
        let _n = self.r.read_int()?; // bodyParams count
        self.r.read_block()?; // sizeBodyDict block
        if self.major >= 7 {
            self.r.read_guid()?; // bodyGuid (>= 4.0)
            self.r.read_int()?; // (>= 6.0) count
            self.r.read_int()?; // (>= 6.0) count
            self.r.read_int()?; // (>= 7.0) count
        }
        Ok(())
    }
    fn xm2d_parts_group_manager(&mut self) -> R<()> {
        self.r.read_block()?; // DBA 1 group
        let n = self.r.read_int()?; // XM2DPartsGroup count
        for _ in 0..n {
            return Err(Pd2Error::Malformed("XM2DPartsGroup schema pending"));
        }
        if self.major >= 8 {
            let f = self.r.read_int()?; // XM2DFabricParameter count
            for _ in 0..f {
                self.r.read_block()?; // base header block
                self.r.read_block()?; // fabricName + param dict
            }
        }
        Ok(())
    }
    fn xm2d_stitch_manager(&mut self) -> R<()> {
        self.r.read_block()?; // DBA 1 group
        let _n = self.r.read_int()?; // XM2DStitchGroup count
        if self.major >= 7 {
            let _e = self.r.read_int()?; // XM2DElasticGroup count
        }
        Ok(())
    }
    fn xm2d_fold_manager(&mut self) -> R<()> {
        self.r.read_block()?; // DBA 1 group
        let _a = self.r.read_int()?;
        let _b = self.r.read_int()?;
        if self.major >= 7 {
            let _c = self.r.read_int()?;
        }
        Ok(())
    }
    fn xm2d_sim_manager(&mut self) -> R<()> {
        self.r.read_block()?; // DBA 1 group
        self.r.read_u16_val()?; // fixInfo count
        self.r.read_u16_val()?; // fixObject count
        if self.major >= 7 {
            self.r.read_u16_val()?; // simBodyObject count
            self.r.read_u16_val()?; // simFixInfo count
        }
        Ok(())
    }
    fn xm2d_measure_manager(&mut self) -> R<()> {
        if self.major >= 4 {
            self.r.read_block()?; // base block header
            self.r.read_u16_val()?; // measure count
        }
        Ok(())
    }
    fn xm2d_texture_manager(&mut self) -> R<()> {
        self.r.read_block()?; // base block header
        let _n = self.r.read_u32_val()?; // texture count
        self.read_xm2d_texture()?; // buttonTexture (always)
        Ok(())
    }
    fn read_xm2d_texture(&mut self) -> R<()> {
        self.r.read_block()?; // base DBA 1 group
        self.r.read_block()?; // texture data block
        Ok(())
    }
    fn read_texture_image(&mut self) -> R<()> {
        self.graphic_header(0, 27)?; // 0 DBA fields
        self.r.read_block()?; // [graphicSerial][imageName]
        self.r.read_block()?; // MLBitmap bytes
        Ok(())
    }
    fn read_planning_manage(&mut self) -> R<()> {
        self.r.read_block()?; // DBA 1 group: corporationID:int, corporationName:string
        let block = self.r.read_block()?; // seven int counts n1..n7
        let mut g = GCur::new(&block);
        let counts: Vec<i32> = (0..7).map(|_| read_i32(&mut g).unwrap_or(0)).collect();
        self.log(format!("PlanningManage counts={counts:?}"));
        for _ in 0..counts[0] {
            self.read_parts_flags()?;
        }
        for _ in 0..counts[1] {
            self.read_item_manage()?;
        }
        for _ in 0..counts[2] {
            return Err(Pd2Error::Malformed("FLDataReg schema pending"));
        }
        for _ in 0..counts[3] {
            return Err(Pd2Error::Malformed("GRIntersect schema pending"));
        }
        for _ in 0..counts[4] {
            return Err(Pd2Error::Malformed("PasteData schema pending"));
        }
        for _ in 0..counts[5] {
            return Err(Pd2Error::Malformed("ReplicaData schema pending"));
        }
        for _ in 0..counts[6] {
            return Err(Pd2Error::Malformed("PlanningManage n7 schema pending"));
        }
        Ok(())
    }
    fn read_parts_flags(&mut self) -> R<()> {
        self.r.read_block()?; // DBA
        let n = self.r.read_int()?;
        for _ in 0..n {
            self.r.read_block()?; // BuiFlags DBA
            self.r.read_u64()?; // grIndex (CADPartsGraphicSerial)
        }
        Ok(())
    }
    fn read_item_manage(&mut self) -> R<()> {
        // ItemManage has no DBA fields — the header is just the counts block.
        let block = self.r.read_block()?; // [num:i32][flag:bool][num2:i32][num3:i32][num4:i32]
        let mut g = GCur::new(&block);
        let num = read_i32(&mut g).unwrap_or(0);
        let flag = g.u8().unwrap_or(0) != 0;
        let num2 = read_i32(&mut g).unwrap_or(0);
        let num3 = read_i32(&mut g).unwrap_or(0);
        let num4 = read_i32(&mut g).unwrap_or(0);
        self.log(format!("ItemManage: {num} GPointItem, flag={flag} se={num2}/{num3} fl={num4}"));
        for _ in 0..num {
            self.read_gpoint_item()?;
        }
        if flag {
            self.read_grading_info()?;
        }
        for _ in 0..(num2 + num3) {
            self.read_size_effect()?;
        }
        for _ in 0..num4 {
            self.r.skip()?; // string key
            self.read_fldata()?;
        }
        Ok(())
    }
    fn read_grading_info(&mut self) -> R<()> {
        self.r.read_block()?; // DBA 1 group
        if self.r.read_bool()? {
            self.read_item_info()?;
        }
        Ok(())
    }
    fn read_item_info(&mut self) -> R<()> {
        // ItemInfo.ReadSelf (recovered IL): DBA (1 group: itemName, itemCode @ 1.00) + tagged u16
        // count + loop(SpecialRule), where each SpecialRule is one DBA block (ruleItem, ruleCode).
        self.r.read_block()?; // DBA
        let c = self.r.read_u16_val()?;
        for _ in 0..c {
            self.r.read_block()?; // SpecialRule = 1 DBA block
        }
        Ok(())
    }
    fn read_size_effect(&mut self) -> R<()> {
        self.r.read_block()?; // DBA 1 group
        self.r.read_block()?; // [ushort num + num x (ushort key, double value)]
        Ok(())
    }
    fn read_fldata(&mut self) -> R<()> {
        // FLData.ReadSelf = AbstractFLData.ReadSelf (base) then the FLData-specific tail
        // (confirmed against the recovered IL, FLData.cs / AbstractFLData.cs).
        //
        // base (AbstractFLData): DBA (5 fields @ 1.00, one group) + tagged i32 count
        //   + loop(tagged u16 size key + FLMeasuredData[1 DBA block]).
        self.r.read_block()?; // DBA: flNumber, measureType, flComment, execFlag, isReCalcFlag
        let n = self.r.read_int()?;
        for _ in 0..n {
            self.r.read_u16_val()?; // size key
            self.r.read_block()?; // FLMeasuredData = 1 DBA block
        }
        // FLData tail: one tagged byte[] record whose bytes are two raw u16 counts
        // ([num = FLPartsMeasureGp][num2 = FLMasterCode], via StartPutBytes/PutBytes), then
        // the two loops — the num2/FLMasterCode loop was missing before the IL recovery.
        let block = self.r.read_block()?;
        let mut g = GCur::new(&block);
        let num = g.u16().unwrap_or(0); // FLPartsMeasureGp count
        let num2 = g.u16().unwrap_or(0); // FLMasterCode count
        for _ in 0..num {
            self.r.read_u32_val()?; // partsSerial key (tagged uint)
            self.read_flparts_measure_gp()?;
        }
        for _ in 0..num2 {
            self.r.read_block()?; // FLMasterCode = 1 DBA block (partsSerial, masterBuiCode @ 1.00)
        }
        Ok(())
    }
    fn read_flparts_measure_gp(&mut self) -> R<()> {
        // FLPartsMeasureGp.ReadSelf (recovered IL): DBA (1 group: dispPartFlag @ 1.00)
        // + tagged u16 count + loop(FLMeasure2Gp).
        self.r.read_block()?; // DBA
        let n = self.r.read_u16_val()?;
        for _ in 0..n {
            self.read_flmeasure2_gp()?;
        }
        Ok(())
    }
    fn read_flmeasure2_gp(&mut self) -> R<()> {
        // FLMeasure2Gp.ReadSelf (recovered IL): two tagged i16 buiCode entries, a tagged u16
        // count, then loop(tagged u16 size key + FLMeasuredData[1 DBA block]).
        self.r.skip()?; // buiCode[0] (tagged i16)
        self.r.skip()?; // buiCode[1] (tagged i16)
        let n = self.r.read_u16_val()?;
        for _ in 0..n {
            self.r.read_u16_val()?; // size key
            self.r.read_block()?; // FLMeasuredData = 1 DBA block
        }
        Ok(())
    }
    fn read_gpoint_item(&mut self) -> R<()> {
        // GPointItem.ReadSelf (recovered IL, confirms the earlier byte-pattern guess): a DBA header
        // block (7 fields @ 1.00: buiCode, newBuiCode, formulaX/Y, lockReCalcX/Y, isReplica), then
        // two [tagged u16 count][count × (tagged u16 size key, tagged f64 shift)] dictionaries (X,Y).
        self.r.read_block()?; // DBA header
        for _ in 0..2 {
            let c = self.r.read_u16_val()?;
            for _ in 0..c {
                self.r.read_u16_val()?; // size key
                self.r.skip()?; // shift value (double)
            }
        }
        Ok(())
    }
    fn read_parts_box_manager(&mut self) -> R<()> {
        let n = self.r.read_int()?;
        for _ in 0..n {
            return Err(Pd2Error::Malformed("PBPartsGroup schema pending"));
        }
        Ok(())
    }

    fn read_design_size_info(&mut self) -> R<()> {
        let count = self.r.read_int()?;
        for _ in 0..count {
            self.r.read_block()?; // CADDesignSize: DBA, 1 group
        }
        Ok(())
    }

    fn read_parts_labels(&mut self) -> R<()> {
        let count = self.r.read_int()?;
        for _ in 0..count {
            let label_type = self.r.read()?.as_i32().unwrap_or(0);
            if label_type == 2 {
                self.read_parts_label(false)?; // PBPartsLabel
            } else {
                self.read_parts_label(true)?; // PMPartsLabel
                let cloth = self.r.read_int()?;
                for _ in 0..cloth {
                    self.r.read_block()?; // CADClothInformation
                }
            }
        }
        Ok(())
    }

    fn read_parts_label(&mut self, _pm: bool) -> R<()> {
        // AbstractPartsLabel.ReadSelf: DBA(1) + partsNameDBItem guard + saManage guard + version gate.
        self.r.read_block()?; // DBArchiveByte, 1 group
        if self.r.read_bool()? {
            self.read_graphic_attribute()?; // PartsAttribute.ReadSelf
        }
        if self.r.read_bool()? {
            self.read_sa_manage()?;
        }
        if self.major >= 9 {
            self.r.read_int()?; // printOrder
        }
        // PMPartsLabel adds partsShift/grManage guards (PBPartsLabel does not); both read via guard.
        if _pm {
            if self.r.read_bool()? {
                self.read_parts_shift()?;
            }
            if self.r.read_bool()? {
                self.read_gr_manage()?;
            }
            // version >= 2.0 && IsEntryIntoJournaler cloth block is skipped at read-time (set false).
        }
        Ok(())
    }

    fn read_layer(&mut self) -> R<()> {
        // SizeLayer.ReadSelf = Layer.ReadSelf (AbstractGraphic header + displayPriority guids)
        // then a traceLayer count + TraceLayers, then ReadAllGraphicObject (per-size graphics).
        // The concrete SizeLayer carries Layer(4)+SizeLayer(4) DBA fields, all @1.00 -> one group.
        self.graphic_header(1, 5)?;
        let dp = self.r.read_int()?; // displayPriorityPartsList count
        for _ in 0..dp {
            self.r.read_guid()?;
        }
        let tl = self.r.read_int()?; // traceLayer count
        self.log(format!("SizeLayer: displayPriority={dp} traceLayers={tl}"));
        for _ in 0..tl {
            self.read_trace_layer()?;
        }
        // ReadAllGraphicObject: per-size trace graphics. Their boundaries are discarded here — the
        // extractable piece boundaries live in the PMParts read by the document (layer) loop.
        self.read_all_graphic_object()?;
        Ok(())
    }
    fn read_trace_layer(&mut self) -> R<()> {
        // TraceLayer.ReadSelf (GraphicType 121): AbstractGraphic header (no own DBA fields) +
        // CADTraceLayerInformation (one DBA block, 5 fields @ 1.00).
        self.graphic_header(0, 121)?;
        self.r.read_block()?; // traceLayerInfo
        Ok(())
    }

    fn read_image(&mut self) -> R<()> {
        // Image.ReadSelf: AbstractGraphic base (reflection 1) for a type-27 graphic.
        self.graphic_header(1, 27)?;
        Ok(())
    }

    // ---- a piece ----
    fn read_pmparts(&mut self) -> R<Piece> {
        self.log("PMParts");
        // AbstractGraphic header (type 100), reflection 1.
        self.graphic_header(REFL_PMPARTS, 100)?;
        // AbstractParts: updateDesignInfo guard → CADUpdateDesignInformation (DBA 2 groups).
        if self.r.read_bool()? {
            self.r.read_block()?;
            self.r.read_block()?;
        }
        let (boundary, notches) = self.read_all_graphic_object()?;
        Ok(Piece { serial: 0, kind: 100, boundary, notches })
    }

    fn read_all_graphic_object(&mut self) -> R<(Vec<Segment>, Vec<Point>)> {
        let count = self.r.read_int()?;
        let mut boundary = Vec::new();
        let mut notches = Vec::new();
        self.log(format!("ReadAllGraphicObject: {count} children"));
        for _ in 0..count {
            let peek = self.r.read_block()?; // [u32 type][u64 serial]
            let gtype = u32::from_le_bytes(peek.get(0..4).unwrap_or(&[0; 4]).try_into().unwrap());
            match gtype {
                4 => self.read_segment_path(&mut boundary, &mut notches)?,
                5 => self.read_polygon(&mut boundary, &mut notches)?,
                9 => self.read_mark()?,
                10 => notches.push(self.read_notch()?),
                11 => self.read_gpsa_node()?,
                17 => self.read_pattern_point()?,
                37 => self.read_parts_info()?,
                other => {
                    return Err(Pd2Error::Malformed(leak(format!(
                        "unmapped child graphic type {other}"
                    ))))
                }
            }
        }
        Ok((boundary, notches))
    }

    fn read_parts_info(&mut self) -> R<()> {
        // PartsInfo (GraphicType 37): AbstractGraphic header + a counts block
        // [int textRowCount][u16 gpCount][gpCount × bool], then TextRows, then present GPSANodes.
        self.graphic_header(3, 37)?;
        let block = self.r.read_block()?;
        let mut g = GCur::new(&block);
        let text_row_count = read_i32(&mut g).unwrap_or(0);
        let gp_count = g.u16().unwrap_or(0);
        let mut gp_present = Vec::new();
        for _ in 0..gp_count {
            gp_present.push(g.u8().unwrap_or(0) != 0);
        }
        for _ in 0..text_row_count {
            self.read_text_row()?;
        }
        for present in gp_present {
            if present {
                self.read_gpsa_node()?;
            }
        }
        Ok(())
    }
    fn read_text_row(&mut self) -> R<()> {
        // TextRow.ReadSelf: one DBA block + an int count + that many Text graphics (type 28,
        // header-only).
        self.r.read_block()?; // DBA
        let n = self.r.read_int()?;
        for _ in 0..n {
            self.graphic_header(3, 28)?; // Text.ReadSelf = base header only
        }
        Ok(())
    }
    fn read_pattern_point(&mut self) -> R<()> {
        // PatternPoint (GraphicType 17) is a Mark subtype; its base reads the mark machinery.
        self.read_mark_base(17)?;
        Ok(())
    }

    fn read_polygon(&mut self, out: &mut Vec<Segment>, notches: &mut Vec<Point>) -> R<()> {
        self.graphic_header(REFL_POLYGON, 5)?;
        if !self.in_segpath {
            self.read_path_notches(notches)?;
        }
        let block = self.r.read_block()?;
        let mut g = GCur::new(&block);
        let seg_path_count = read_i32(&mut g).unwrap_or(0);
        let seg_node_count = read_i32(&mut g).unwrap_or(0);
        self.log(format!("Polygon: {seg_path_count} segpaths, {seg_node_count} nodes"));
        for _ in 0..seg_path_count {
            self.read_segment_path(out, notches)?;
        }
        for _ in 0..seg_node_count {
            self.read_segment_path_node()?;
        }
        Ok(())
    }

    fn read_segment_path(&mut self, out: &mut Vec<Segment>, notches: &mut Vec<Point>) -> R<()> {
        self.graphic_header(REFL_SEGPATH, 4)?;
        if !self.in_segpath {
            self.read_path_notches(notches)?;
        }
        // SegmentPath counts block.
        let block = self.r.read_block()?;
        let mut g = GCur::new(&block);
        let _path_count = g.u16().unwrap_or(0);
        let join_count = g.u16().unwrap_or(0);
        for _ in 0..join_count {
            g.u8();
        }
        let gp_count = g.u16().unwrap_or(0);
        let mut gp_present = Vec::new();
        if gp_count > 0 {
            for _ in 0..gp_count {
                gp_present.push(g.u8().unwrap_or(0) != 0);
            }
        }
        // One segment of the given kind.
        let was_member = self.in_segpath;
        self.in_segpath = true;
        let _ = _path_count;
        let kind = self.r.read()?.as_i32().unwrap_or(0);
        match kind {
            1 => {
                self.r.read_guid()?; // Line.ReadSelf guid-only header (member)
                let b = self.r.read_block()?;
                if let Some(seg) = parse_line_block(&b) {
                    out.push(seg);
                }
            }
            2 => {
                let b = self.r.read_block()?; // ctrlPts block: [u16 count][MFPoint[] array4]
                let num4 = u16::from_le_bytes(b.get(0..2).unwrap_or(&[0; 2]).try_into().unwrap())
                    as usize;
                // Number of cubic segments = Curve.ReadSelf calls (C#: k = 0,3,.. while k+3<=num4).
                // Derive it from the point count, independent of whether every control point parses
                // (an infinity-sentinel coord must not drop the guid reads and desync the stream).
                let curve_count = if num4 >= 3 { (num4 - 3) / 3 + 1 } else { 0 };
                for _ in 0..curve_count {
                    // Curve : Line overrides ConvertFromBinary to a no-op, so each segment reads
                    // only its guid-only member header; the control points come from the block.
                    self.r.read_guid()?;
                }
                if let Some(mut curves) = parse_curve_ctrlpts(&b) {
                    out.append(&mut curves);
                }
            }
            3 => {
                self.r.read_guid()?; // Arc.ReadSelf guid-only header
                let b = self.r.read_block()?;
                if let Some(seg) = parse_arc_block(&b) {
                    out.push(seg);
                }
            }
            other => return Err(Pd2Error::Malformed(leak(format!("segment kind {other}")))),
        }
        self.in_segpath = was_member;
        // grade-point / SA nodes
        for present in gp_present {
            if present {
                self.read_gpsa_node()?;
            }
        }
        Ok(())
    }

    fn read_path_notches(&mut self, notches: &mut Vec<Point>) -> R<()> {
        // AbstractPath (non-member): [reverseCount u16][notchCount u16][hasAttr bool] + notches + attr.
        let block = self.r.read_block()?;
        let notch_count = u16::from_le_bytes(block.get(2..4).unwrap_or(&[0; 2]).try_into().unwrap());
        let has_attr = *block.get(4).unwrap_or(&0) != 0;
        for _ in 0..notch_count {
            notches.push(self.read_notch()?);
        }
        if has_attr {
            self.read_graphic_attribute()?;
        }
        Ok(())
    }

    fn read_segment_path_node(&mut self) -> R<()> {
        // SegmentPathNode : PathNode : Mark (GraphicType 13) → Mark base + a joinType record.
        self.read_mark_base(13)?;
        self.r.skip()?; // joinType (CommonJoinType)
        Ok(())
    }

    /// `Mark.ReadSelf` base, shared by Mark/Notch/GPSANode: the AbstractGraphic header, a
    /// `[MFPoint center][bool hasAttr][bool hasGp]` block, then — for Mark types {9,17} only — a
    /// markParameter block, an optional GraphicAttribute, and an optional (recursive) GPSANode.
    fn read_mark_base(&mut self, gtype: u32) -> R<Point> {
        self.graphic_header(REFL_MARK, gtype)?;
        let mb = self.r.read_block()?;
        let mut mg = GCur::new(&mb);
        let center = mg.point().unwrap_or(Point { x: 0., y: 0. });
        let has_attr = mg.u8().unwrap_or(0) != 0;
        let has_gp = mg.u8().unwrap_or(0) != 0;
        if matches!(gtype, 9 | 17) {
            self.r.read_block()?; // markParameter (CADMarkParameter)
        }
        if has_attr {
            self.read_graphic_attribute()?;
        }
        if has_gp {
            self.read_gpsa_node()?;
        }
        Ok(center)
    }

    fn read_mark(&mut self) -> R<()> {
        self.read_mark_base(9)?;
        Ok(())
    }

    fn read_notch(&mut self) -> R<Point> {
        // Notch : Mark (GraphicType 10) → Mark base + CADNotchParameter + a geometry block.
        let center = self.read_mark_base(10)?;
        self.r.read_block()?; // cadNotchParameter
        self.r.read_block()?; // Notch geometry block
        Ok(center)
    }

    fn read_gpsa_node(&mut self) -> R<()> {
        // GPSANode : Mark (GraphicType 11) → Mark base + one data byte[] block.
        self.read_mark_base(11)?;
        self.r.read_block()?; // GPSANode data block
        Ok(())
    }

    fn read_graphic_attribute(&mut self) -> R<()> {
        // GraphicAttribute : PartsAttribute : CADDBItem → DBArchiveByte reflection.
        for _ in 0..REFL_GRAPHIC_ATTR {
            self.r.read_block()?;
        }
        Ok(())
    }

    // ---- AbstractGraphic header ----
    fn graphic_header(&mut self, reflection_groups: usize, gtype: u32) -> R<()> {
        self.read_graphic_id()?;
        if self.in_segpath {
            return Ok(());
        }
        // BoundRect unless the graphic type opts out.
        if !matches!(gtype, 1 | 9 | 11 | 12 | 17) {
            self.r.read_block()?;
        }
        if self.r.read_bool()? {
            self.read_apparel()?;
        }
        self.r.skip()?; // graphicVarietyFlags
        // Reflection blocks (DBArchiveByte.ReadArrayBytes): zero or more byte-blocks, one per
        // serialised version group. The count varies by concrete type and a group whose block was
        // not serialised contributes nothing (the version-gated read rewinds — see
        // DBBinaryAccess.ReadBinaryMemory(DBVersion)). In `AbstractGraphic.ReadSelf` the reflection
        // is always immediately followed by the dispInformation guard, which is a bool — so consume
        // byte-blocks until that bool, which is exact regardless of the group count.
        let _ = reflection_groups;
        while self.r.peek_is_bytes() {
            self.r.read_block()?;
        }
        // Inverted guard: a FALSE here means dispInformation is present.
        if !self.r.read_bool()? {
            self.r.read_block()?;
        }
        Ok(())
    }

    /// Polymorphic apparel-attribute read (`AbstractGraphic.ReadSelf` else-branch): a flags
    /// `apparelType` record selects the concrete subclass, each of whose `ReadSelf` reads the base
    /// `ApparelAttribute` block first, then subtype extras.
    fn read_apparel(&mut self) -> R<()> {
        let atype = match self.r.read()? {
            Value::ULong(v) => v,
            Value::UInt(v) => v as u64,
            Value::Int(v) => v as u64,
            Value::Long(v) => v as u64,
            Value::UShort(v) => v as u64,
            Value::Short(v) => v as u64,
            other => return Err(Pd2Error::Unexpected("apparel type", crate::kind_name(&other))),
        };
        self.r.read_block()?; // ApparelAttribute base block (type + flags)
        match atype {
            1 | 2 | 4 | 8 | 16 | 32 => {
                self.r.read_block()?; // ApparelPolygon: + isEdited block
            }
            256 => {
                self.r.read_block()?; // InnerLine: + isCutLine/isCamCutterLine block
            }
            128 => {
                // GrainLine: + grainLineParameter + grain block
                self.read_line_parameter()?;
                self.r.read_block()?;
            }
            512 => {
                // SymmetryLine: + symmetry block + symmetryLineParameter
                self.r.read_block()?;
                self.read_line_parameter()?;
            }
            562_949_953_421_312 => {
                // ArrowLine: + arrowLineParameter + arrow block
                self.read_line_parameter()?;
                self.r.read_block()?;
            }
            _ => {} // base ApparelAttribute: just the base block
        }
        Ok(())
    }
    fn read_line_parameter(&mut self) -> R<()> {
        // Grain/Symmetry/ArrowLineParameter.ReadSelf: a single DBArchiveByte block (soft).
        if self.r.peek_is_bytes() {
            self.r.read_block()?;
        }
        Ok(())
    }

    fn read_graphic_id(&mut self) -> R<()> {
        if self.in_segpath {
            self.r.read_guid()?;
            return Ok(());
        }
        let block = self.r.read_block()?;
        let is_entry = match self.canvas_type {
            1 => *block.get(20).unwrap_or(&0) != 0, // [guid 16][u32 4][bool]
            _ => *block.get(16).unwrap_or(&0) != 0, // canvas_type 3: [guid 16][bool]
        };
        self.r.read_u64()?; // CADPartsGraphicSerial.serial
        if is_entry {
            if self.canvas_type == 1 {
                self.r.read_guid()?; // layerSerial
            }
            self.r.read_guid()?; // partsSerial
        }
        Ok(())
    }

    // ---- seam-allowance / grading managers ----
    fn read_sa_manage(&mut self) -> R<()> {
        self.r.read_block()?; // DBA 1 group: saManageSerialNumber:Guid, isSaNotch:bool
        let n = self.r.read_int()?;
        self.log(format!("SAManage: {n} SAInfo"));
        for _ in 0..n {
            self.read_sa_info()?;
        }
        Ok(())
    }
    fn read_sa_info(&mut self) -> R<()> {
        self.r.read_block()?; // DBA group 1.00
        self.r.read_block()?; // DBA group 4.00
        self.read_sa_index()?; // saIndex = CADPartsGraphicSerial (1 ulong)
        let code = self.r.read_u16_val()?; // CADMilanSACode : ushort
        self.read_sa_mode_parameter(code)?;
        Ok(())
    }
    fn read_sa_index(&mut self) -> R<()> {
        self.r.read_u64()?; // CADPartsGraphicSerial.serialNumber
        Ok(())
    }
    /// Polymorphic CADSAModeParameter.ReadSelf: base (DBA 2 groups + count + SAControllPoint pairs)
    /// then per-subtype extras dispatched on the saCode.
    fn read_sa_mode_parameter(&mut self, code: u16) -> R<()> {
        self.r.read_block()?; // DBA group 1.00
        self.r.read_block()?; // DBA group 2.10
        let n = self.r.read_int()?;
        for _ in 0..n {
            self.r.skip()?; // SAControllPoint param[0] (double)
            self.r.skip()?; // param[1] (double)
        }
        match code {
            // Extended/RightAngle/TurnBack/FoldInThree/RightAngleHeightAttached: + cornerCutParam
            2 | 3 | 4 | 5 | 23 => self.read_corner_cut_param()?,
            // Twoway: + twowayParam[2] + distanceLineChord[2]
            7 => {
                for _ in 0..4 {
                    self.r.skip()?;
                }
            }
            // Gradient / Gradient2: + saIndex + cornerCutParam + subSaCode(byte) + recursive child
            11 | 12 | 13 => {
                self.read_sa_index()?;
                self.read_corner_cut_param()?;
                let sub = self.r.read_byte()? as u16;
                if sub != 0 {
                    self.read_sa_mode_parameter(sub)?;
                }
            }
            // Fit* / HemFit: inherited cornerCutParam + fitParam
            14 | 15 | 16 | 17 | 18 | 19 | 20 | 21 => {
                self.read_corner_cut_param()?;
                self.read_fit_param()?;
            }
            // Dart/Mitering/UnevenNormal/Uneven/base: base only
            _ => {}
        }
        Ok(())
    }
    fn read_corner_cut_param(&mut self) -> R<()> {
        self.r.read_block()?; // CADSACornerCutParam: DBA 1 group
        Ok(())
    }
    fn read_fit_param(&mut self) -> R<()> {
        self.r.read_block()?; // CADSAFitParam: DBA 1 group
        let sub = self.r.read_byte()? as u16; // saCode
        if sub != 0 {
            self.read_sa_mode_parameter(sub)?;
        }
        Ok(())
    }

    fn read_gr_manage(&mut self) -> R<()> {
        self.r.read_block()?; // DBA 1 group: grManageSerialNumber:Guid
        let n = self.r.read_int()?;
        self.log(format!("GRManage: {n} GRInfo"));
        for _ in 0..n {
            self.read_gr_info()?;
        }
        Ok(())
    }
    fn read_gr_info(&mut self) -> R<()> {
        self.r.read_block()?; // DBA 1 group
        let block = self.r.read_block()?; // [serialNumber:u64][minorCount:i32][hasSwitch:bool]
        let mut g = GCur::new(&block);
        let _serial = (g.u16(), g.u16(), g.u16(), g.u16());
        let minor_count = read_i32(&mut g).unwrap_or(0);
        let has_switch = g.u8().unwrap_or(0) != 0;
        for _ in 0..minor_count {
            self.read_minor_info()?;
        }
        if has_switch {
            self.read_switch_data()?;
        }
        Ok(())
    }
    fn read_minor_info(&mut self) -> R<()> {
        // MinorInfo.ReadSelf: DBA (2 fields @ 1.00, one group) + SerialNoSide.
        self.r.read_block()?;
        self.read_serial_no_side()?;
        Ok(())
    }
    fn read_serial_no_side(&mut self) -> R<()> {
        // SerialNoSide.ReadSelf: DBA (1 group) + CADPartsGraphicSerial (one tagged u64).
        self.r.read_block()?;
        self.r.read_u64()?; // sizeSerialNo.serialNumber
        Ok(())
    }
    fn read_serial_no_side_lists(&mut self) -> R<()> {
        // SerialNoSideLists.ReadSelf: DBA (1 group) + tagged i32 count + loop(SerialNoSide).
        self.r.read_block()?;
        let n = self.r.read_int()?;
        for _ in 0..n {
            self.read_serial_no_side()?;
        }
        Ok(())
    }
    fn read_switch_data(&mut self) -> R<()> {
        // SwitchData.ReadSelf: DBA (1 group) + grIndex (CADPartsGraphicSerial, one tagged u64)
        // + tagged bool guard -> SerialNoSideLists.
        self.r.read_block()?;
        self.r.read_u64()?; // grIndex.serialNumber
        if self.r.read_bool()? {
            self.read_serial_no_side_lists()?;
        }
        Ok(())
    }

    fn read_parts_shift(&mut self) -> R<()> {
        // PartsShift.ReadSelf (no DBA fields): tagged i32 count + loop(GPointItem), then a tagged
        // i32 count + loop(tagged i32 gpKindCounter).
        let num = self.r.read_int()?;
        for _ in 0..num {
            self.read_gpoint_item()?;
        }
        let num2 = self.r.read_int()?;
        for _ in 0..num2 {
            self.r.read_int()?; // gpKindCounterArray[j]
        }
        Ok(())
    }
}

fn read_i32(g: &mut GCur) -> Option<i32> {
    let a = g.u16()? as i32;
    let b = g.u16()? as i32;
    Some(a | (b << 16))
}

/// Leak a dynamic message into a &'static str for the error type (diagnostics only).
fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

#[allow(dead_code)]
fn _value_kind(v: &Value) -> &'static str {
    crate::kind_name(v)
}
