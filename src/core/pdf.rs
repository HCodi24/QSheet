//! Page rendering with the PDF engine built into Windows, on a background thread.

use eframe::egui::{ColorImage, Context};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use windows::core::HSTRING;
use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Storage::StorageFile;
use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};

/// Longest side of the quick render shown first, then of the sharp one for zooming (texture limit 8192).
/// shortcut: fixed resolutions, render only the visible region if deeper zoom must stay sharp.
const PREVIEW_SIDE: f32 = 3000.0;
pub const SHARP_SIDE: f32 = 6000.0;

pub struct Page {
    pub image: ColorImage,
    pub page_count: u32,
    /// False for the preview, true for the sharp render that follows it.
    pub sharp: bool,
}

pub type Request = (PathBuf, u32);
pub type Reply = (Request, Result<Page, String>);

/// Starts the render thread. It ends when the returned sender is dropped.
pub fn spawn(ctx: Context) -> (Sender<Request>, Receiver<Reply>) {
    let (request_tx, request_rx) = channel::<Request>();
    let (reply_tx, reply_rx) = channel();
    std::thread::spawn(move || {
        let mut renderer = Renderer::default();
        let mut pending = None;
        while let Some(mut request) = pending.take().or_else(|| request_rx.recv().ok()) {
            // Only the newest request matters when the user flips pages quickly.
            while let Ok(newer) = request_rx.try_recv() {
                request = newer;
            }
            for long_side in [PREVIEW_SIDE, SHARP_SIDE] {
                let result = renderer.render(&request.0, request.1, long_side);
                let failed = result.is_err();
                if reply_tx.send((request.clone(), result)).is_err() {
                    return;
                }
                ctx.request_repaint();
                // Skip the slow sharp render once the user has moved on.
                pending = request_rx.try_recv().ok();
                if failed || pending.is_some() {
                    break;
                }
            }
        }
    });
    (request_tx, reply_rx)
}

fn open_document(path: &Path) -> windows::core::Result<PdfDocument> {
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.join()?;
    PdfDocument::LoadFromFileAsync(&file)?.join()
}

fn render_png(
    document: &PdfDocument,
    index: u32,
    long_side: f32,
) -> windows::core::Result<Vec<u8>> {
    let page = document.GetPage(index)?;
    let size = page.Size()?;
    let scale = long_side / size.Width.max(size.Height);
    let options = PdfPageRenderOptions::new()?;
    options.SetDestinationWidth((size.Width * scale) as u32)?;
    options.SetDestinationHeight((size.Height * scale) as u32)?;

    let stream = InMemoryRandomAccessStream::new()?;
    page.RenderWithOptionsToStreamAsync(&stream, &options)?.join()?;
    let length = stream.Size()? as u32;
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    reader.LoadAsync(length)?.join()?;
    let mut png = vec![0; length as usize];
    reader.ReadBytes(&mut png)?;
    Ok(png)
}

pub struct Renderer {
    open: Option<(PathBuf, PdfDocument)>,
    /// Windows multiplies the requested size by the display scaling; learned from the first page.
    display_scale: f32,
}

impl Default for Renderer {
    fn default() -> Self {
        Self {
            open: None,
            display_scale: 1.0,
        }
    }
}

impl Renderer {
    pub fn render(&mut self, path: &Path, index: u32, long_side: f32) -> Result<Page, String> {
        let png = self.png(path, index, long_side)?;
        let icon = eframe::icon_data::from_png_bytes(&png).map_err(|e| e.to_string())?;
        let size = [icon.width as usize, icon.height as usize];
        let (_, document) = self.open.as_ref().expect("just rendered");
        Ok(Page {
            image: ColorImage::from_rgba_unmultiplied(size, &icon.rgba),
            sharp: long_side > PREVIEW_SIDE,
            page_count: document.PageCount().map_err(|e| e.to_string())?,
        })
    }

    /// Opens the PDF (if not already open) and returns its total page count.
    pub fn page_count(&mut self, path: &Path) -> Result<u32, String> {
        let text = |e: windows::core::Error| e.to_string();
        if self.open.as_ref().is_none_or(|(p, _)| p != path) {
            self.open = None;
            self.open = Some((path.to_owned(), open_document(path).map_err(text)?));
        }
        let (_, document) = self.open.as_ref().expect("just opened");
        document.PageCount().map_err(text)
    }

    /// The page as PNG data, for sizes too large to turn into an on-screen image.
    pub fn png(&mut self, path: &Path, index: u32, long_side: f32) -> Result<Vec<u8>, String> {
        let text = |e: windows::core::Error| e.to_string();
        if self.open.as_ref().is_none_or(|(p, _)| p != path) {
            self.open = None;
            self.open = Some((path.to_owned(), open_document(path).map_err(text)?));
        }
        let (_, document) = self.open.as_ref().expect("just opened");
        let render = |display_scale: f32| {
            render_png(document, index, long_side / display_scale).map_err(text)
        };
        let mut png = render(self.display_scale)?;
        let ratio = longest_side(&png)? as f32 / long_side;
        if (ratio - 1.0).abs() > 0.01 {
            self.display_scale *= ratio;
            png = render(self.display_scale)?;
        }
        Ok(png)
    }
}

/// Read from the PNG header, without decoding the picture.
fn longest_side(png: &[u8]) -> Result<u32, String> {
    let side = |at: usize| png.get(at..at + 4)?.try_into().ok().map(u32::from_be_bytes);
    match (side(16), side(20)) {
        (Some(width), Some(height)) => Ok(width.max(height)),
        _ => Err("ảnh trang bị lỗi".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-page 200x100 pt PDF.
    fn tiny_pdf() -> Vec<u8> {
        let objects = [
            "<</Type/Catalog/Pages 2 0 R>>",
            "<</Type/Pages/Kids[3 0 R]/Count 1>>",
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 100]>>",
        ];
        let mut pdf = String::from("%PDF-1.4\n");
        let mut offsets = Vec::new();
        for (i, body) in objects.iter().enumerate() {
            offsets.push(pdf.len());
            pdf += &format!("{} 0 obj{body}endobj\n", i + 1);
        }
        let xref = pdf.len();
        pdf += "xref\n0 4\n0000000000 65535 f \n";
        for offset in offsets {
            pdf += &format!("{offset:010} 00000 n \n");
        }
        pdf += &format!("trailer<</Size 4/Root 1 0 R>>\nstartxref\n{xref}\n%%EOF");
        pdf.into_bytes()
    }

    #[test]
    fn renders_a_page_and_reports_bad_files() {
        let dir = std::env::temp_dir();
        let good = dir.join("tool_excel_render_test.pdf");
        let bad = dir.join("tool_excel_render_bad.pdf");
        std::fs::write(&good, tiny_pdf()).unwrap();
        std::fs::write(&bad, "not a pdf").unwrap();

        let mut renderer = Renderer::default();
        let page = renderer.render(&good, 0, SHARP_SIDE).unwrap();
        assert!(page.sharp);
        assert_eq!(page.page_count, 1);
        // Rounding may lose a pixel or two after the display-scale correction.
        assert!(page.image.size[0].abs_diff(6000) <= 6, "{:?}", page.image.size);
        assert!(page.image.size[1].abs_diff(3000) <= 6, "{:?}", page.image.size);
        assert!(renderer.render(&good, 5, PREVIEW_SIDE).is_err());
        assert!(renderer.render(&bad, 0, PREVIEW_SIDE).is_err());
    }

    /// Manual timing check: set TEST_PDF to a real file and run with `--ignored`.
    #[test]
    #[ignore]
    fn renders_real_file() {
        let path = PathBuf::from(std::env::var("TEST_PDF").unwrap());
        let mut renderer = Renderer::default();
        for (index, side) in [0, 11, 113]
            .into_iter()
            .flat_map(|i| [(i, PREVIEW_SIDE), (i, SHARP_SIDE)])
        {
            let start = std::time::Instant::now();
            let page = renderer.render(&path, index, side).unwrap();
            println!(
                "page {} of {}: {:?} in {:?}",
                index + 1,
                page.page_count,
                page.image.size,
                start.elapsed()
            );
        }
    }
}
