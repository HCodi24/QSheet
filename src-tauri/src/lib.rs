use base64::Engine;
use pdf_extract::Document;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::State;
use tool_excel::core::{dwg, pdf, thongKeDam, thongKeTuong, toTuong};

struct AppState {
    pdf_renderer: Mutex<pdf::Renderer>,
    /// The open DWG, by path: far too large to hand to the window whole.
    drawing: Mutex<Option<(String, dwg::Drawing)>>,
    /// Where to look for referenced drawings that are not beside the open one.
    xref_folders: Mutex<Vec<PathBuf>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PdfInfoDto {
    path: String,
    name: String,
    page_count: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PdfPageDto {
    index: u32,
    page_count: u32,
    data_url: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BeamCodeDto {
    name: String,
    spots: Vec<[f32; 2]>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ColumnMetaDto {
    index: usize,
    name: String,
    available: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ScheduleCheckDto {
    pages: Vec<u32>,
    has_beam: bool,
    columns: Vec<ColumnMetaDto>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExportBeamDto {
    output: String,
    suggested_name: String,
    rows: usize,
    suspect: usize,
    from_pictures: usize,
    missing: Vec<String>,
    reprinted: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DoorItemDto {
    code: String,
    width: u32,
    height: u32,
    kind: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReadDoorsDto {
    count: usize,
    doors: Vec<DoorItemDto>,
    skipped: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExportDoorsDto {
    output: String,
    count: usize,
    doors: Vec<DoorItemDto>,
    skipped: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MasonryProgressDto {
    path: String,
    name: String,
    doors: Option<ReadDoorsDto>,
    lintels: Vec<LintelRowDto>,
    pilasters: Vec<LintelRowDto>,
    completed_steps: Vec<u8>,
    next_step: u8,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WallEntryDto {
    thickness: u32,
    metres: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WallMeasureDto {
    page: u32,
    notes: Vec<String>,
    brick: Vec<WallEntryDto>,
    block: Vec<WallEntryDto>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DwgSegmentDto {
    from: [f32; 2],
    to: [f32; 2],
    layer: u16,
    gap: f32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DwgLabelDto {
    at: [f32; 2],
    height: f32,
    rotation: f32,
    text: String,
    layer: u16,
}

/// Wall colouring already saved in the file.
#[derive(Serialize)]
struct SavedPaintDto {
    layer: u16,
    colour: String,
    quads: Vec<[[f32; 2]; 4]>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DwgPayloadDto {
    path: String,
    name: String,
    bounds: [f32; 4],
    layers: Vec<String>,
    total_segments: usize,
    segments: Vec<DwgSegmentDto>,
    labels: Vec<DwgLabelDto>,
    painted: Vec<SavedPaintDto>,
    skipped: usize,
    truncated: bool,
    missing: Vec<String>,
    xrefs: Vec<XrefDto>,
    /// "#rrggbb" per layer, or null where the file gives none.
    layer_colours: Vec<Option<String>>,
}

#[derive(Serialize)]
struct XrefDto {
    name: String,
    state: &'static str,
    count: usize,
}

#[derive(Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct WallCodeGroupDto {
    code: String,
    symbols: Vec<PaintSymbolDto>,
}

fn default_floor_count() -> u32 {
    1
}

#[derive(Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct LintelRowDto {
    #[serde(default)]
    floor: String,
    #[serde(default)]
    kh: String,
    kt: String,
    kl1t: f64,
    #[serde(default)]
    count: u64,
    #[serde(default = "default_floor_count")]
    floor_count: u32,
    #[serde(default)]
    floor_height_m: Option<f64>,
    #[serde(default)]
    beam_slab_m: Option<f64>,
}

fn lintel_row_to_dto(r: thongKeTuong::lintels::LintelRow) -> LintelRowDto {
    LintelRowDto {
        floor: r.floor,
        kh: r.kh,
        kt: r.kt,
        kl1t: (r.length_m * 100.0).round() / 100.0,
        count: r.count,
        floor_count: r.floor_count.max(1),
        floor_height_m: r.floor_height_m,
        beam_slab_m: r.beam_slab_m,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FloorHeightEntryDto {
    floor: String,
    elevation_m: f64,
    height_m: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FloorHeightsScanDto {
    floors: Vec<FloorHeightEntryDto>,
    used_ocr: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LintelScanDto {
    rows: Vec<LintelRowDto>,
    pilaster_rows: Vec<LintelRowDto>,
    incomplete: Vec<String>,
    warnings: Vec<String>,
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

#[tauri::command]
fn open_pdf_info(state: State<'_, AppState>, path: String) -> Result<PdfInfoDto, String> {
    let pb = PathBuf::from(&path);
    let mut renderer = state.pdf_renderer.lock().map_err(|e| e.to_string())?;
    let page_count = renderer.page_count(&pb)?;
    Ok(PdfInfoDto {
        name: file_name(&pb),
        path,
        page_count,
    })
}

#[tauri::command]
fn render_pdf_page(
    state: State<'_, AppState>,
    path: String,
    index: u32,
    long_side: Option<f32>,
) -> Result<PdfPageDto, String> {
    let pb = PathBuf::from(&path);
    let side = long_side.unwrap_or(2400.0).clamp(800.0, 6000.0);
    let mut renderer = state.pdf_renderer.lock().map_err(|e| e.to_string())?;
    let page_count = renderer.page_count(&pb)?;
    let png = renderer.png(&pb, index, side)?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
    Ok(PdfPageDto {
        index,
        page_count,
        data_url: format!("data:image/png;base64,{b64}"),
    })
}

#[tauri::command(async)]
fn read_dwg_file(
    path: String,
    max_segments: Option<usize>,
    state: State<'_, AppState>,
) -> Result<DwgPayloadDto, String> {
    let pb = PathBuf::from(&path);
    let folders = state.xref_folders.lock().map_err(|e| e.to_string())?.clone();
    let drawing = dwg::read_with(&pb, &folders)?;
    let total_segments = drawing.segments.len();
    let cap = max_segments.unwrap_or(120_000).min(total_segments);
    let segments = drawing.segments[..cap].iter().map(segment_dto).collect();
    let labels = drawing
        .labels
        .iter()
        .take(8_000)
        .map(|l| DwgLabelDto {
            at: l.at,
            height: l.height,
            rotation: l.rotation,
            text: l.text.clone(),
            layer: l.layer,
        })
        .collect();
    let painted = drawing
        .paint
        .iter()
        .map(|&(layer, [r, g, b])| SavedPaintDto {
            layer,
            colour: format!("#{r:02x}{g:02x}{b:02x}"),
            quads: drawing.fills.iter().filter(|f| f.layer == layer).map(|f| f.corners).collect(),
        })
        .collect();
    let payload = DwgPayloadDto {
        painted,
        name: file_name(&pb),
        path: path.clone(),
        bounds: drawing.bounds,
        layers: drawing.layers.clone(),
        total_segments,
        segments,
        labels,
        skipped: drawing.skipped,
        truncated: drawing.truncated || cap < total_segments,
        missing: drawing.missing.clone(),
        layer_colours: drawing
            .layer_colours
            .iter()
            .map(|c| c.map(|[r, g, b]| format!("#{r:02x}{g:02x}{b:02x}")))
            .collect(),
        xrefs: drawing
            .xrefs
            .iter()
            .map(|x| XrefDto { name: x.name.clone(), state: x.state, count: x.count })
            .collect(),
    };
    *state.drawing.lock().map_err(|e| e.to_string())? = Some((path, drawing));
    Ok(payload)
}

fn segment_dto(s: &dwg::Segment) -> DwgSegmentDto {
    DwgSegmentDto {
        from: s.from,
        to: s.to,
        layer: s.layer,
        gap: s.gap,
    }
}

/// The lines of the open drawing inside `window`, down to those one `pixel` long.
#[tauri::command(async)]
fn dwg_view(
    path: String,
    window: [f32; 4],
    pixel: f32,
    state: State<'_, AppState>,
) -> Result<Vec<DwgSegmentDto>, String> {
    with_drawing(&state, &path, |drawing| {
        dwg::visible(&drawing.segments, window, pixel, 120_000)
            .map(segment_dto)
            .collect()
    })
}

/// Every line of a drawing, packed as `dwg::pack` lays them out.
#[tauri::command(async)]
fn dwg_all(path: String, state: State<'_, AppState>) -> Result<tauri::ipc::Response, String> {
    with_drawing(&state, &path, |drawing| {
        tauri::ipc::Response::new(dwg::pack(&drawing.segments))
    })
}

/// The solid fills of a drawing (columns, shaded areas), packed as `dwg::pack_fills` lays them out.
#[tauri::command(async)]
fn dwg_fills(path: String, state: State<'_, AppState>) -> Result<tauri::ipc::Response, String> {
    with_drawing(&state, &path, |drawing| tauri::ipc::Response::new(dwg::pack_fills(drawing)))
}

/// Every line of a drawing that reaches into `polygon`, packed like `dwg_all`.
#[tauri::command(async)]
fn dwg_region(
    path: String,
    polygon: Vec<[f32; 2]>,
    state: State<'_, AppState>,
) -> Result<tauri::ipc::Response, String> {
    with_drawing(&state, &path, |drawing| {
        tauri::ipc::Response::new(dwg::pack(dwg::within(&drawing.segments, &polygon)))
    })
}

/// Scans the lintel and pilaster tables and floor-plan wall matches inside `polygon`.
#[tauri::command(async)]
fn dwg_scan_lintels(
    path: String,
    polygon: Vec<[f32; 2]>,
    wall_groups: Option<Vec<WallCodeGroupDto>>,
    state: State<'_, AppState>,
) -> Result<LintelScanDto, String> {
    let groups: Vec<toTuong::WallCodeGroup> = wall_groups
        .unwrap_or_default()
        .into_iter()
        .map(|g| toTuong::WallCodeGroup {
            code: g.code,
            symbols: g.symbols.into_iter().map(Into::into).collect(),
        })
        .collect();
    with_drawing(&state, &path, |drawing| {
        let found = thongKeTuong::lintels::scan_with_walls(drawing, &polygon, &groups);
        LintelScanDto {
            rows: found.rows.into_iter().map(lintel_row_to_dto).collect(),
            pilaster_rows: found.pilaster_rows.into_iter().map(lintel_row_to_dto).collect(),
            incomplete: found.incomplete,
            warnings: found.warnings,
        }
    })
}

/// Writes the lintel rows ("Lanh tô") and/or pilaster rows ("Bổ trụ") into `workbook`.
#[tauri::command(async)]
fn export_lintel_sheet(
    workbook: String,
    rows: Vec<LintelRowDto>,
    pilaster_rows: Option<Vec<LintelRowDto>>,
) -> Result<String, String> {
    if workbook.trim().is_empty() {
        return Err("workbook path is empty".into());
    }
    let pilaster_dtos = pilaster_rows.unwrap_or_default();
    if rows.is_empty() && pilaster_dtos.is_empty() {
        return Err("no lintel or pilaster rows to export".into());
    }
    let from_dto = |r: LintelRowDto| thongKeTuong::lintels::LintelRow {
        floor: r.floor,
        kh: r.kh,
        kt: r.kt,
        length_m: r.kl1t,
        count: r.count,
        floor_count: r.floor_count.max(1),
        floor_height_m: r.floor_height_m,
        beam_slab_m: r.beam_slab_m,
    };
    let lintel_rows: Vec<thongKeTuong::lintels::LintelRow> = rows.into_iter().map(from_dto).collect();
    let pilasters: Vec<thongKeTuong::lintels::LintelRow> =
        pilaster_dtos.into_iter().map(from_dto).collect();
    thongKeTuong::lintel_sheet::write_lintel_and_pilaster_sheets(
        std::path::Path::new(&workbook),
        &lintel_rows,
        &pilasters,
    )?;
    Ok(workbook)
}

#[derive(Serialize, serde::Deserialize)]
struct PaintSymbolDto {
    layer: String,
    pattern: String,
}

impl From<PaintSymbolDto> for toTuong::Symbol {
    fn from(s: PaintSymbolDto) -> Self {
        Self { layer: s.layer, pattern: s.pattern }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PaintedWallDto {
    width: u32,
    opening: bool,
    quads: Vec<[[f32; 2]; 4]>,
    /// Left out for a width-only paint and for an opening with no height; `null` when no label
    /// settled a wall's height.
    #[serde(skip_serializing_if = "Option::is_none")]
    height_mm: Option<Option<u32>>,
}

#[derive(Serialize)]
struct PaintedDto {
    walls: Vec<PaintedWallDto>,
    other: usize,
}

/// The painted walls as the window reads them: `heightMm` only when heights were asked for. A wall
/// sends `null` when no label settled it; an opening sends its inherited height, or leaves the
/// field out to keep the width colour.
fn painted_dto(painted: toTuong::Painted, by_height: bool) -> PaintedDto {
    PaintedDto {
        walls: painted
            .walls
            .into_iter()
            .map(|w| PaintedWallDto {
                width: w.width,
                opening: w.opening,
                quads: w.quads,
                height_mm: if !by_height {
                    None
                } else if w.opening {
                    w.height_mm.map(Some)
                } else {
                    Some(w.height_mm)
                },
            })
            .collect(),
        other: painted.other,
    }
}

/// The symbol of the hatch at `point` (drawing coordinates), if there is one.
#[tauri::command(async)]
fn dwg_pick(
    path: String,
    point: [f32; 2],
    state: State<'_, AppState>,
) -> Result<Option<PaintSymbolDto>, String> {
    with_drawing(&state, &path, |drawing| {
        toTuong::pick(drawing, point).map(|s| PaintSymbolDto { layer: s.layer, pattern: s.pattern })
    })
}

#[tauri::command(async)]
fn dwg_paint(
    path: String,
    polygon: Vec<[f32; 2]>,
    symbols: Vec<PaintSymbolDto>,
    by_height: Option<bool>,
    state: State<'_, AppState>,
) -> Result<PaintedDto, String> {
    let symbols: Vec<toTuong::Symbol> = symbols.into_iter().map(Into::into).collect();
    let by_height = by_height.unwrap_or(false);
    with_drawing(&state, &path, |drawing| {
        let painted = if by_height {
            toTuong::paint_by_height(drawing, &polygon, &symbols)
        } else {
            toTuong::paint(drawing, &polygon, &symbols)
        };
        painted_dto(painted, by_height)
    })
}

/// Whether two paths point at the same existing file.
fn is_same_file(a: &str, b: &str) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Refuses to copy a drawing over itself, which would leave no copy at all.
fn check_copy_target(path: &str, output: &str) -> Result<(), String> {
    if is_same_file(path, output) {
        return Err("Không thể lưu đè lên chính file gốc. Hãy chọn một tên khác.".into());
    }
    Ok(())
}

/// Tells the reader where referenced drawings are, for the drawings opened from now on.
#[tauri::command]
fn set_xref_folders(folders: Vec<String>, state: State<'_, AppState>) -> Result<(), String> {
    *state.xref_folders.lock().map_err(|e| e.to_string())? = folders.into_iter().map(PathBuf::from).collect();
    Ok(())
}

/// "Save as" for a file with nothing of ours to write into it: a plain copy.
#[tauri::command(async)]
fn copy_drawing(path: String, output: String, state: State<'_, AppState>) -> Result<(), String> {
    check_copy_target(&path, &output)?;
    // Copied beside the target first, so a failure leaves an existing file whole.
    let draft = format!("{output}.tmp");
    std::fs::copy(&path, &draft)
        .and_then(|_| std::fs::rename(&draft, &output))
        .map_err(|e| {
            let _ = std::fs::remove_file(&draft);
            e.to_string()
        })?;
    // The target may be the drawing held for another tab: read it afresh next time.
    *state.drawing.lock().map_err(|e| e.to_string())? = None;
    Ok(())
}

/// Saves the paint in place unless Save As supplies a separate output path.
#[tauri::command(async)]
fn dwg_paint_export(
    path: String,
    output: Option<String>,
    layers: Vec<PaintLayerDto>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    if let Some(output) = &output {
        check_copy_target(&path, output)?;
    }
    let layers: Vec<_> = layers.into_iter().map(|layer| toTuong::export::PaintLayer {
        name: layer.layer,
        colour: layer.colour,
        polygons: layer.polygons,
    }).collect();
    toTuong::export::write(path.as_ref(), output.as_deref().unwrap_or(&path).as_ref(), &layers)?;
    // The file may be the one held: read it afresh next time.
    *state.drawing.lock().map_err(|e| e.to_string())? = None;
    Ok(())
}

#[derive(serde::Deserialize)]
struct PaintLayerDto {
    layer: String,
    colour: [u8; 3],
    polygons: Vec<Vec<[f64; 2]>>,
}

/// Runs `use_it` on the drawing at `path`, reading it again if another tab's drawing is held.
fn with_drawing<T>(
    state: &AppState,
    path: &str,
    use_it: impl FnOnce(&dwg::Drawing) -> T,
) -> Result<T, String> {
    let folders = state.xref_folders.lock().map_err(|e| e.to_string())?.clone();
    let mut held = state.drawing.lock().map_err(|e| e.to_string())?;
    let drawing = match held.take() {
        Some((open, drawing)) if open == path => drawing,
        _ => dwg::read_with(std::path::Path::new(path), &folders)?,
    };
    let result = use_it(&drawing);
    *held = Some((path.to_string(), drawing));
    Ok(result)
}

#[tauri::command]
fn scan_beam_codes(
    path: String,
    index: u32,
    polygon: Option<Vec<[f32; 2]>>,
) -> Result<Vec<BeamCodeDto>, String> {
    let pb = PathBuf::from(&path);
    let mut codes = thongKeDam::scan::codes_on_page(&pb, index)?;
    if let Some(poly) = polygon {
        if poly.len() >= 3 {
            let spots: Vec<(f32, f32)> = poly.into_iter().map(|[x, y]| (x, y)).collect();
            codes = thongKeDam::scan::within(codes, &spots);
        }
    }
    Ok(codes
        .into_iter()
        .map(|c| BeamCodeDto {
            name: c.name,
            spots: c.spots.into_iter().map(|(x, y)| [x, y]).collect(),
        })
        .collect())
}

#[tauri::command]
fn list_beam_columns() -> Vec<ColumnMetaDto> {
    thongKeDam::columns::COLUMNS
        .iter()
        .enumerate()
        .map(|(index, (name, _))| ColumnMetaDto {
            index,
            name: (*name).to_string(),
            available: true,
        })
        .collect()
}

#[tauri::command]
fn check_schedule_columns(
    path: String,
    first: u32,
    last: u32,
) -> Result<ScheduleCheckDto, String> {
    let pb = PathBuf::from(&path);
    let found = thongKeDam::columns::check(&pb, first, last, |_| {})?;
    let columns = thongKeDam::columns::COLUMNS
        .iter()
        .enumerate()
        .map(|(index, (name, _))| ColumnMetaDto {
            index,
            name: (*name).to_string(),
            available: found.columns[index],
        })
        .collect();
    Ok(ScheduleCheckDto {
        pages: found.pages,
        has_beam: found.beam,
        columns,
    })
}

#[tauri::command]
fn export_beam_excel(
    path: String,
    pages: Vec<u32>,
    codes: Vec<String>,
    ticked: Vec<bool>,
    output: String,
) -> Result<ExportBeamDto, String> {
    let pb = PathBuf::from(&path);
    let mut flags = [true; thongKeDam::columns::COLUMNS.len()];
    for (slot, val) in flags.iter_mut().zip(ticked.into_iter()) {
        *slot = val;
    }
    let collected = thongKeDam::export::collect(&pb, &pages, &codes, flags, |_| {})?;
    let suggested_name = collected.file_name();
    let out_path = PathBuf::from(&output);
    let summary = collected.save(&out_path)?;
    Ok(ExportBeamDto {
        output,
        suggested_name,
        rows: summary.rows,
        suspect: summary.suspect,
        from_pictures: summary.from_pictures,
        missing: summary.missing,
        reprinted: summary.reprinted,
    })
}

fn door_item_dto(d: thongKeTuong::doors::Door) -> DoorItemDto {
    DoorItemDto {
        code: d.code,
        width: d.width,
        height: d.height,
        kind: format!("{:?}", d.kind),
    }
}

#[tauri::command(async)]
fn read_floor_heights_pdf(
    path: String,
    first: u32,
    last: u32,
    state: State<'_, AppState>,
) -> Result<FloorHeightsScanDto, String> {
    let pb = PathBuf::from(&path);
    let pages: Vec<u32> = (first.min(last)..=first.max(last)).collect();
    let found = thongKeTuong::floor_heights::read_pdf(&pb, &pages, |page| {
        let mut renderer = state.pdf_renderer.lock().map_err(|e| e.to_string())?;
        renderer.png(&pb, page.saturating_sub(1), pdf::SHARP_SIDE)
    })?;
    Ok(FloorHeightsScanDto {
        floors: found
            .floors
            .into_iter()
            .map(|f| FloorHeightEntryDto {
                floor: f.floor,
                elevation_m: f.elevation_m,
                height_m: f.height_m,
            })
            .collect(),
        used_ocr: found.used_ocr,
    })
}

#[tauri::command(async)]
fn read_doors_pdf(path: String, first: u32, last: u32) -> Result<ReadDoorsDto, String> {
    let pb = PathBuf::from(&path);
    let pages: Vec<u32> = (first..=last).collect();
    let found = thongKeTuong::doors::read(&pb, &pages)?;
    let doors: Vec<DoorItemDto> = found.doors.into_iter().map(door_item_dto).collect();
    Ok(ReadDoorsDto {
        count: doors.len(),
        doors,
        skipped: found.skipped,
    })
}

#[tauri::command]
fn export_doors_excel(
    path: String,
    first: u32,
    last: u32,
    output: String,
) -> Result<ExportDoorsDto, String> {
    let pb = PathBuf::from(&path);
    let pages: Vec<u32> = (first..=last).collect();
    let found = thongKeTuong::doors::read(&pb, &pages)?;
    let out_path = PathBuf::from(&output);
    thongKeTuong::doors::write(&found.doors, &out_path)
        .map_err(|e| format!("không ghi được file Excel cửa: {e}"))?;
    let doors: Vec<DoorItemDto> = found.doors.into_iter().map(door_item_dto).collect();
    Ok(ExportDoorsDto {
        output,
        count: doors.len(),
        doors,
        skipped: found.skipped,
    })
}

#[tauri::command(async)]
fn read_masonry_progress(path: String) -> Result<MasonryProgressDto, String> {
    let pb = PathBuf::from(&path);
    let name = pb
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.clone());
    let doors = thongKeTuong::doors::read_excel(&pb)?;
    let doors = doors.map(|found| {
        let items: Vec<DoorItemDto> = found.into_iter().map(door_item_dto).collect();
        ReadDoorsDto {
            count: items.len(),
            doors: items,
            skipped: vec![],
        }
    });
    let saved_step2 = thongKeTuong::lintel_sheet::read_lintel_and_pilaster_sheets(&pb)?;
    let lintels: Vec<LintelRowDto> = saved_step2
        .lintels
        .into_iter()
        .map(lintel_row_to_dto)
        .collect();
    let pilasters: Vec<LintelRowDto> = saved_step2
        .pilasters
        .into_iter()
        .map(lintel_row_to_dto)
        .collect();

    let mut completed_steps: Vec<u8> = Vec::new();
    if doors.as_ref().is_some_and(|d| d.count > 0) {
        completed_steps.push(1);
    }
    if !lintels.is_empty() || !pilasters.is_empty() {
        completed_steps.push(2);
    }
    if doors.is_none() && lintels.is_empty() && pilasters.is_empty() {
        return Err("File Excel này không có sheet dữ liệu của quy trình Khối lượng tường xây (thiếu sheet \"data\", \"Lanh tô\" hoặc \"Bổ trụ\")".into());
    }
    let next_step = if completed_steps.contains(&1) || completed_steps.contains(&2) {
        2
    } else {
        1
    };
    Ok(MasonryProgressDto {
        path,
        name,
        doors,
        lintels,
        pilasters,
        completed_steps,
        next_step,
    })
}

#[tauri::command]
fn measure_walls(
    path: String,
    page: u32,
    polygon: Option<Vec<[f32; 2]>>,
) -> Result<WallMeasureDto, String> {
    let pb = PathBuf::from(&path);
    let notes = thongKeTuong::notes::read(&pb, page).unwrap_or_default();
    let document = Document::load(&pb).map_err(|e| e.to_string())?;
    let strokes = thongKeTuong::walls::strokes(&document, page)?;
    let area: Vec<(f32, f32)> = polygon
        .unwrap_or_default()
        .into_iter()
        .map(|[x, y]| (x, y))
        .collect();
    let walls = strokes.measure(&area);
    Ok(WallMeasureDto {
        page,
        notes,
        brick: walls
            .brick
            .into_iter()
            .map(|(thickness, metres)| WallEntryDto { thickness, metres })
            .collect(),
        block: walls
            .block
            .into_iter()
            .map(|(thickness, metres)| WallEntryDto { thickness, metres })
            .collect(),
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState {
            pdf_renderer: Mutex::new(pdf::Renderer::default()),
            drawing: Mutex::new(None),
            xref_folders: Mutex::new(Vec::new()),
        })
        .invoke_handler(tauri::generate_handler![
            open_pdf_info,
            render_pdf_page,
            read_dwg_file,
            dwg_view,
            dwg_all,
            dwg_fills,
            dwg_region,
            dwg_scan_lintels,
            dwg_pick,
            dwg_paint,
            dwg_paint_export,
            copy_drawing,
            set_xref_folders,
            scan_beam_codes,
            list_beam_columns,
            check_schedule_columns,
            export_beam_excel,
            read_doors_pdf,
            read_floor_heights_pdf,
            export_doors_excel,
            export_lintel_sheet,
            read_masonry_progress,
            measure_walls,
        ])
        .run(tauri::generate_context!())
        .expect("error while running QSheet application");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("qsheet-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn copy_target_refuses_the_source_itself() {
        let dir = temp_dir("copy-same");
        let source = dir.join("ban-ve.dwg");
        std::fs::write(&source, b"x").unwrap();
        let source = source.to_string_lossy().into_owned();
        let err = check_copy_target(&source, &source).unwrap_err();
        assert!(err.contains("file gốc"), "unexpected error: {err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn copy_target_accepts_another_file() {
        let dir = temp_dir("copy-other");
        let source = dir.join("ban-ve.dwg");
        let output = dir.join("ban-ve_ban-sao.dwg");
        std::fs::write(&source, b"x").unwrap();
        let source = source.to_string_lossy().into_owned();
        let output = output.to_string_lossy().into_owned();
        assert!(check_copy_target(&source, &output).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn wall(width: u32, opening: bool, height_mm: Option<u32>) -> toTuong::Wall {
        toTuong::Wall { width, opening, quads: Vec::new(), height_mm }
    }

    #[test]
    fn height_mm_is_written_only_when_heights_are_asked_for() {
        let painted = toTuong::Painted {
            walls: vec![
                wall(200, false, Some(650)),
                wall(200, false, None),
                wall(200, true, Some(650)),
                wall(200, true, None),
            ],
            other: 0,
        };
        let json = serde_json::to_value(painted_dto(painted, true)).unwrap();
        let walls = json["walls"].as_array().unwrap();
        assert_eq!(walls[0]["heightMm"], serde_json::json!(650));
        assert!(walls[1].as_object().unwrap().contains_key("heightMm"));
        assert!(walls[1]["heightMm"].is_null());
        assert_eq!(walls[2]["opening"], serde_json::json!(true));
        assert_eq!(walls[2]["heightMm"], serde_json::json!(650));
        assert_eq!(walls[3]["opening"], serde_json::json!(true));
        assert!(!walls[3].as_object().unwrap().contains_key("heightMm"));
    }

    #[test]
    fn a_width_only_paint_leaves_height_mm_out() {
        let painted = toTuong::Painted {
            walls: vec![wall(200, false, Some(650)), wall(200, true, Some(650)), wall(200, true, None)],
            other: 2,
        };
        let json = serde_json::to_value(painted_dto(painted, false)).unwrap();
        let walls = json["walls"].as_array().unwrap();
        assert!(walls.iter().all(|w| !w.as_object().unwrap().contains_key("heightMm")));
        assert_eq!(json["other"], serde_json::json!(2));
    }
}
