//! Text recognition with the OCR engine built into Windows (offline).

use windows::core::HSTRING;
use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;

/// A grey picture, 0 black and 255 white.
pub struct Grey {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

/// One recognised word and the middle of its box.
pub struct Word {
    pub x: f32,
    pub y: f32,
    pub text: String,
}

pub struct Ocr(OcrEngine);

impl Ocr {
    pub fn new() -> Result<Self, String> {
        // The tables hold only digits and Latin codes, so English reads them best.
        let english = Language::CreateLanguage(&HSTRING::from("en-US"))
            .and_then(|language| OcrEngine::TryCreateFromLanguage(&language));
        english
            .or_else(|_| OcrEngine::TryCreateFromUserProfileLanguages())
            .map(Self)
            .map_err(|_| {
                "máy chưa có bộ nhận dạng chữ của Windows: vào Settings > Time & language > \
                 Language, thêm English (United States) rồi thử lại"
                    .into()
            })
    }

    /// The words of `picture`, which must not be larger than 10000 pixels on a side.
    pub fn words(&self, picture: &Grey) -> Result<Vec<Word>, String> {
        self.recognise(picture).map_err(|e| format!("OCR: {e}"))
    }

    fn recognise(&self, picture: &Grey) -> windows::core::Result<Vec<Word>> {
        let writer = DataWriter::new()?;
        writer.WriteBytes(&picture.pixels)?;
        let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
            &writer.DetachBuffer()?,
            BitmapPixelFormat::Gray8,
            picture.width as i32,
            picture.height as i32,
        )?;
        let mut words = Vec::new();
        for line in self.0.RecognizeAsync(&bitmap)?.join()?.Lines()? {
            for word in line.Words()? {
                let area = word.BoundingRect()?;
                words.push(Word {
                    x: area.X + area.Width / 2.0,
                    y: area.Y + area.Height / 2.0,
                    text: word.Text()?.to_string_lossy(),
                });
            }
        }
        Ok(words)
    }
}
