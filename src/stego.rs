use std::fs::{File, OpenOptions};
use std::io::{BufReader, BufWriter, Write};
use std::path::Path;

use crate::Result;

pub struct Image {
    width: u32,
    height: u32,
    color: png::ColorType,
    data: Vec<u8>,
}

impl Image {
    pub fn load(path: &Path) -> Result<Self> {
        let err = |e: String| format!("{}: {e}", path.display());
        let file = File::open(path).map_err(|e| err(e.to_string()))?;
        let mut reader = png::Decoder::new(BufReader::new(file))
            .read_info()
            .map_err(|e| err(e.to_string()))?;
        let mut data = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut data).map_err(|e| err(e.to_string()))?;
        let rgb = matches!(info.color_type, png::ColorType::Rgb | png::ColorType::Rgba);
        if !rgb || info.bit_depth != png::BitDepth::Eight {
            return Err(err("usa um PNG RGB ou RGBA de 8 bits".into()));
        }
        data.truncate(info.buffer_size());
        Ok(Image { width: info.width, height: info.height, color: info.color_type, data })
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let err = |e: String| format!("{}: {e}", path.display());
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| err(e.to_string()))?;
        let result = (|| -> Result<()> {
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
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(path);
        }
        result
    }

    fn channels(&self) -> impl Iterator<Item = usize> + '_ {
        let step = if self.color == png::ColorType::Rgba { 4 } else { 3 };
        (0..self.data.len()).filter(move |i| i % step < 3)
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