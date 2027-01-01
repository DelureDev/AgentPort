//! In-memory validation only. Never put encoded bytes into a run or its usage projection.
use super::*;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::io::Cursor;

const COMPRESSED: usize = 2 * 1024 * 1024;
const DECODED: usize = 64 * 1024 * 1024;

fn bad() -> Error {
    Error::new("invalid_image")
}
fn large() -> Error {
    Error::new("image_too_large")
}

fn dimensions(w: u32, h: u32) -> Result<()> {
    if w == 0 || h == 0 {
        return Err(bad());
    }
    if w > 8192 || h > 8192 || w * h > 16_777_216 {
        return Err(large());
    }
    Ok(())
}

pub(super) fn validate(data: &str, mime: &str) -> Result<(u32, u32, usize)> {
    if data.len() > COMPRESSED.div_ceil(3) * 4 {
        return Err(large());
    }
    let bytes = STANDARD.decode(data).map_err(|_| bad())?;
    if bytes.len() > COMPRESSED {
        return Err(large());
    }
    let cursor = Cursor::new(bytes.as_slice());
    let (w, h) = match mime {
        "image/png" => {
            let mut decoder = png::Decoder::new(cursor);
            decoder.set_limits(png::Limits { bytes: DECODED });
            decoder.set_ignore_text_chunk(true);
            decoder.set_ignore_iccp_chunk(true);
            let mut reader = decoder.read_info().map_err(|_| bad())?;
            let info = reader.info();
            let (w, h) = (info.width, info.height);
            dimensions(w, h)?;
            if info.animation_control.is_some() {
                return Err(bad());
            }
            let size = reader
                .output_buffer_size()
                .filter(|n| *n <= DECODED)
                .ok_or_else(large)?;
            reader.next_frame(&mut vec![0; size]).map_err(|_| bad())?;
            reader.finish().map_err(|_| bad())?;
            (w, h)
        }
        "image/jpeg" if bytes.starts_with(&[0xff, 0xd8]) && bytes.ends_with(&[0xff, 0xd9]) => {
            let mut decoder = jpeg_decoder::Decoder::new(cursor);
            decoder.set_max_decoding_buffer_size(DECODED);
            decoder.read_info().map_err(|_| bad())?;
            let info = decoder.info().ok_or_else(bad)?;
            let (w, h) = (u32::from(info.width), u32::from(info.height));
            dimensions(w, h)?;
            decoder.decode().map_err(|_| bad())?;
            (w, h)
        }
        _ => return Err(bad()),
    };
    Ok((w, h, bytes.len()))
}

// Pinned to the documented model families, not a prefix guess for future models.
// Use the exact integer multiplier after sizing to avoid rounding an extra token.
pub(super) fn estimate(model: &str, detail: &str, width: u32, height: u32) -> Option<u64> {
    let (mut w, mut h) = (width, height);
    let fit = |w: u32, h: u32, limit: u32| {
        let scale = (limit as f64 / w.max(h) as f64).min(1.0);
        (
            (w as f64 * scale).round().max(1.0) as u32,
            (h as f64 * scale).round().max(1.0) as u32,
        )
    };
    let tiles = match model {
        "gpt-4o" | "gpt-4.1" => Some((85, 170)),
        "gpt-4o-mini" => Some((2833, 5667)),
        "gpt-5.1" => Some((70, 140)),
        _ => None,
    };
    if let Some((base, unit)) = tiles {
        if detail == "low" {
            return Some(base);
        }
        (w, h) = fit(w, h, 2048);
        let short = w.min(h);
        if short > 768 {
            w = w * 768 / short;
            h = h * 768 / short
        }
        return Some(base + unit * u64::from(w.div_ceil(512) * h.div_ceil(512)));
    }
    let (side, budget) = match model {
        "gpt-6-astra" | "gpt-5.6-sol" | "gpt-5.6-terra" | "gpt-5.6-luna" => match detail {
            "low" => (512, 30_000),
            "high" => (if model == "gpt-6-astra" { 65535 } else { 2048 }, 2500),
            _ => (65535, 30_000),
        },
        "gpt-5.5" => match detail {
            "low" => (512, 30_000),
            "high" => (2048, 2500),
            _ => (6000, 10000),
        },
        "gpt-5.4" | "gpt-5.4-mini" | "gpt-5.4-nano" => {
            (2048, if detail == "low" { 6144 } else { 2500 })
        }
        "gpt-5.2" | "gpt-4.1-mini" => (2048, 6144),
        _ => return None,
    };
    (w, h) = fit(w, h, side);
    let mut count = w.div_ceil(32) * h.div_ceil(32);
    if count > budget {
        let scale = (1024.0 * budget as f64 / (w as f64 * h as f64)).sqrt();
        let ratio = |n: u32| (n as f64 * scale / 32.0).floor() * 32.0 / n as f64;
        let adjusted = ratio(w).min(ratio(h));
        count = ((w as f64 * adjusted) as u32).div_ceil(32)
            * ((h as f64 * adjusted) as u32).div_ceil(32);
    }
    (count > 0 && count <= budget)
        .then(|| (u64::from(count) * if model == "gpt-4.1-mini" { 162 } else { 120 }).div_ceil(100))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sizing_is_model_and_detail_specific() {
        assert_eq!(estimate("gpt-6-astra", "high", 1024, 1024), Some(1229));
        assert_eq!(estimate("gpt-6-astra", "high", 2048, 2048), Some(3000));
        assert_eq!(estimate("gpt-6-astra", "high", 4096, 512), Some(2458));
        assert_eq!(estimate("gpt-4o", "low", 4096, 512), Some(85));
        assert_eq!(estimate("gpt-4o", "high", 1024, 1024), Some(765));
        assert_eq!(estimate("future", "auto", 1024, 1024), None);
        assert!(dimensions(8192, 8192).is_err());
    }
}
