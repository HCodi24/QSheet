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
struct ExportDoorsDto {
    output: String,
    count: usize,
    doors: Vec<DoorItemDto>,
    skipped: Vec<String>,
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
    let drawing = dwg::read(&pb)?;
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
struct PaintedWallDto {
    width: u32,
    opening: bool,
    quads: Vec<[[f32; 2]; 4]>,
}

#[derive(Serialize)]
struct PaintedDto {
    walls: Vec<PaintedWallDto>,
    other: usize,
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
    state: State<'_, AppState>,
) -> Result<PaintedDto, String> {
    let symbols: Vec<toTuong::Symbol> = symbols.into_iter().map(Into::into).collect();
    with_drawing(&state, &path, |drawing| {
        let painted = toTuong::paint(drawing, &polygon, &symbols);
        PaintedDto {
            walls: painted.walls.into_iter().map(|w| PaintedWallDto { width: w.width, opening: w.opening, quads: w.quads }).collect(),
            other: painted.other,
        }
    })
}

/// Saves a copy of the drawing with the colouring on new layers.
#[tauri::command(async)]
fn dwg_paint_export(
    path: String,
    output: String,
    polygon: Vec<[f32; 2]>,
    symbols: Vec<PaintSymbolDto>,
    colours: [[u8; 3]; 2],
    state: State<'_, AppState>,
) -> Result<usize, String> {
    let symbols: Vec<toTuong::Symbol> = symbols.into_iter().map(Into::into).collect();
    let walls = with_drawing(&state, &path, |drawing| toTuong::paint(drawing, &polygon, &symbols).walls)?;
    toTuong::export::write(path.as_ref(), output.as_ref(), &walls, colours)?;
    Ok(walls.len())
}

/// Runs `use_it` on the drawing at `path`, reading it again if another tab's drawing is held.
fn with_drawing<T>(
    state: &AppState,
    path: &str,
    use_it: impl FnOnce(&dwg::Drawing) -> T,
) -> Result<T, String> {
    let mut held = state.drawing.lock().map_err(|e| e.to_string())?;
    let drawing = match held.take() {
        Some((open, drawing)) if open == path => drawing,
        _ => dwg::read(std::path::Path::new(path))?,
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
    let doors = found
        .doors
        .into_iter()
        .map(|d| DoorItemDto {
            code: d.code,
            width: d.width,
            height: d.height,
            kind: format!("{:?}", d.kind),
        })
        .collect::<Vec<_>>();
    Ok(ExportDoorsDto {
        output,
        count: doors.len(),
        doors,
        skipped: found.skipped,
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
        })
        .invoke_handler(tauri::generate_handler![
            open_pdf_info,
            render_pdf_page,
            read_dwg_file,
            dwg_view,
            dwg_all,
            dwg_region,
            dwg_pick,
            dwg_paint,
            dwg_paint_export,
            scan_beam_codes,
            list_beam_columns,
            check_schedule_columns,
            export_beam_excel,
            export_doors_excel,
            measure_walls,
        ])
        .run(tauri::generate_context!())
        .expect("error while running QSheet application");
}
