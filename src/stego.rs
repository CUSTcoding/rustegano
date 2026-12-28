//! LSB sequencial nos canais RGB de uma imagem rasterizada em RGBA. Sem identificador em claro.
use std::fs::OpenOptions;
use std::io::{BufWriter, Write};
use std::path::Path;

use image::ImageReader;
use crate::Result;

pub struct Image {
    width: u32,
    height: u32,
    color: png::ColorType,
    data: Vec<u8>,
}

impl Image {
    fn svg(path: &Path, err: impl Fn(String) -> String) -> Result<Self> {
        let svg = std::fs::read(path).map_err(|e| err(e.to_string()))?;
        let mut options = resvg::usvg::Options::default();
        options.resources_dir = path.parent().map(|p| p.to_path_buf());
        let tree = resvg::usvg::Tree::from_data(&svg, &options)
            .map_err(|e| err(format!("SVG inválido: {e}")))?;

        let size = tree.size();
        let scale = (512.0f32 / size.width().max(size.height())).min(1.0);
        let width = ((size.width() * scale).ceil() as u32).max(64);
        let height = ((size.height() * scale).ceil() as u32).max(64);
        let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)
            .ok_or_else(|| err("não foi possível criar o raster SVG".into()))?;
        let sx = width as f32 / size.width();
        let sy = height as f32 / size.height();
        resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(sx, sy), &mut pixmap.as_mut());

        Ok(Image {
            width,
            height,
            color: png::ColorType::Rgba,
            data: pixmap.data().to_vec(),
        })
    }

    pub fn load(path: &Path) -> Result<Self> {
        let err = |e: String| format!("{}: {e}", path.display());
        let extension = path.extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();

        if matches!(extension.as_str(), "svg") {
            return Self::svg(path, err);
        }

        if !matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "webp") {
            return Err(err("formato não suportado; use PNG, JPG, JPEG, WebP ou SVG".into()));
        }

        let dynamic = ImageReader::open(path)
            .map_err(|e| err(e.to_string()))?
            .with_guessed_format()
            .map_err(|e| err(e.to_string()))?
            .decode()
            .map_err(|e| err(format!("imagem inválida: {e}")))?;
        let rgba = dynamic.to_rgba8();
        Ok(Image {
            width: rgba.width(),
            height: rgba.height(),
            color: png::ColorType::Rgba,
            data: rgba.into_raw(),
        })
    }

    /// Nunca sobrescreve um ficheiro existente. A saída é sempre PNG.
    pub fn save(&self, path: &Path) -> Result<()> {
        let err = |e: String| format!("{}: {e}", path.display());
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| err(e.to_string()))?;
        let mut out = BufWriter::new(file);
        {
            let mut enc = png::Encoder::new(&mut out, self.width, self.height);
            enc.set_color(self.color);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().map_err(|e| err(e.to_string()))?;
            w.write_image_data(&self.data).map_err(|e| err(e.to_string()))?;
            w.finish().map_err(|e| err(e.to_string()))?;
        }
        out.flush().map_err(|e| err(e.to_string()))
    }

    fn channels(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.data.len()).filter(move |i| i % 4 < 3)
    }

    fn check(&self, len: usize) -> Result<()> {
        if self.channels().count() < len * 8 {
            return Err("imagem demasiado pequena".into());
        }
        Ok(())
    }

    pub fn embed(&mut self, payload: &[u8]) -> Result<()> {
        self.check(payload.len())?;
        let idx: Vec<usize> = self.channels().take(payload.len() * 8).collect();
        for (bit, i) in idx.into_iter().enumerate() {
            let v = (payload[bit / 8] >> (7 - bit % 8)) & 1;
            self.data[i] = (self.data[i] & !1) | v;
        }
        Ok(())
    }

    pub fn extract(&self, len: usize) -> Result<Vec<u8>> {
        self.check(len)?;
        let mut out = vec![0u8; len];
        for (bit, i) in self.channels().take(len * 8).enumerate() {
            out[bit / 8] |= (self.data[i] & 1) << (7 - bit % 8);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aceita_formatos_raster_e_svg() {
        let dir = std::env::temp_dir().join(format!("rustegano-formats-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();

        let rgba = image::RgbaImage::from_pixel(128, 128, image::Rgba([100, 120, 140, 255]));
        let dynamic = image::DynamicImage::ImageRgba8(rgba);

        let jpeg = dir.join("imagem.jpg");
        dynamic.save_with_format(&jpeg, image::ImageFormat::Jpeg).unwrap();
        assert!(Image::load(&jpeg).is_ok());

        let webp = dir.join("imagem.webp");
        dynamic.save_with_format(&webp, image::ImageFormat::WebP).unwrap();
        assert!(Image::load(&webp).is_ok());

        let png = dir.join("imagem.png");
        dynamic.save_with_format(&png, image::ImageFormat::Png).unwrap();
        assert!(Image::load(&png).is_ok());

        let svg = dir.join("imagem.svg");
        std::fs::write(&svg, "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"128\" height=\"128\"><rect width=\"128\" height=\"128\" fill=\"#647878\"/></svg>").unwrap();
        assert!(Image::load(&svg).is_ok());

        std::fs::remove_dir_all(dir).unwrap();
    }
}
