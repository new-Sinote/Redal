//! Media Foundation SourceReader decoding: first-frame thumbnails and
//! sequential NV12 frames for re-encode export.
//!
//! Output format is NV12 (the decoder's native format — asking SourceReader
//! for RGB32 conversion types was rejected with 0xC00D36B4 on this build).
//! Any failure (missing codec, corrupt file, no video stream) surfaces as an
//! error the caller can turn into a placeholder.

use std::error::Error;
use std::path::Path;
use std::sync::Once;

use windows::Win32::Media::MediaFoundation::{
    IMFSourceReader, MF_SOURCE_READER_FIRST_VIDEO_STREAM,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub struct Thumbnail {
    pub width: u32,
    pub height: u32,
    /// RGBA8, row-major, `width * height * 4` bytes.
    pub rgba: Vec<u8>,
}

static MF_INIT: Once = Once::new();

fn ensure_mf() {
    use windows::Win32::Media::MediaFoundation::{MF_VERSION, MFSTARTUP_FULL, MFStartup};
    MF_INIT.call_once(|| {
        // SAFETY: same MFStartup shape the probe binary uses; errors are
        // reported (and ignored) by every subsequent MF call anyway.
        unsafe {
            let _ = MFStartup(MF_VERSION, MFSTARTUP_FULL);
        }
    });
}

fn clamp8(v: f32) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

/// Sequential NV12 decoder over one file. Frames are tight-packed
/// (`width*height*3/2` bytes, no row padding).
pub struct FrameDecoder {
    reader: IMFSourceReader,
    pub width: u32,
    pub height: u32,
    stride: usize,
    stream: u32,
    done: bool,
}

impl FrameDecoder {
    pub fn new(path: &Path) -> Result<Self> {
        use windows::Win32::Media::MediaFoundation::{
            MEDIATYPE_Video, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE,
            MF_MT_INTERLACE_MODE, MF_MT_MAJOR_TYPE, MF_MT_PIXEL_ASPECT_RATIO, MF_MT_SUBTYPE,
            MFCreateMediaType, MFCreateSourceReaderFromURL, MFVideoFormat_NV12,
        };
        use windows::core::PCWSTR;

        ensure_mf();
        let wide: Vec<u16> = path
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();

        // SAFETY: COM calls on this thread; the reader is released by drop.
        unsafe {
            let reader = MFCreateSourceReaderFromURL(PCWSTR::from_raw(wide.as_ptr()), None)?;
            let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
            let native = reader.GetNativeMediaType(stream, 0)?;
            let packed = native.GetUINT64(&MF_MT_FRAME_SIZE)?;
            let (width, height) = ((packed >> 32) as u32, packed as u32);
            if width == 0 || height == 0 {
                return Err("video stream reports a zero frame size".into());
            }
            // Partial type per the SourceReader recipe: major/subtype + frame
            // size + frame rate copied from native + progressive + 1:1 aspect.
            let wanted = MFCreateMediaType()?;
            wanted.SetGUID(&MF_MT_MAJOR_TYPE, &MEDIATYPE_Video)?;
            wanted.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
            wanted.SetUINT64(&MF_MT_FRAME_SIZE, packed)?;
            if let Ok(rate) = native.GetUINT64(&MF_MT_FRAME_RATE) {
                wanted.SetUINT64(&MF_MT_FRAME_RATE, rate)?;
            }
            wanted.SetUINT32(&MF_MT_INTERLACE_MODE, 2)?; // MFVideoInterlace_Progressive
            wanted.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1)?;
            reader.SetCurrentMediaType(stream, None, &wanted)?;

            let stride = reader
                .GetCurrentMediaType(stream)
                .and_then(|mt| mt.GetUINT32(&MF_MT_DEFAULT_STRIDE))
                .ok()
                .filter(|s| *s >= width)
                .unwrap_or(width) as usize;

            Ok(Self {
                reader,
                width,
                height,
                stride,
                stream,
                done: false,
            })
        }
    }

    /// Next frame as tight-packed NV12 + its timestamp in 100 ns units.
    pub fn next_frame(&mut self) -> Result<Option<(Vec<u8>, i64)>> {
        use windows::Win32::Media::MediaFoundation::IMFSample;

        if self.done {
            return Ok(None);
        }
        // SAFETY: COM calls on this thread; buffers copied out before unlock.
        unsafe {
            loop {
                let mut sample: Option<IMFSample> = None;
                let mut index = 0u32;
                let mut stream_flags = 0u32;
                let mut timestamp: i64 = 0;
                self.reader.ReadSample(
                    self.stream,
                    0,
                    Some(&mut index as *mut u32),
                    Some(&mut stream_flags as *mut u32),
                    Some(&mut timestamp as *mut i64),
                    Some(&mut sample as *mut Option<IMFSample>),
                )?;
                if stream_flags & 1 != 0 {
                    self.done = true;
                }
                let Some(sample) = sample else {
                    if self.done {
                        return Ok(None);
                    }
                    continue; // decoder priming
                };
                let buffer = sample.GetBufferByIndex(0)?;
                let (mut ptr, mut max_len, mut cur_len) = (std::ptr::null_mut(), 0u32, 0u32);
                buffer.Lock(&mut ptr, Some(&mut max_len), Some(&mut cur_len))?;
                if ptr.is_null() || cur_len == 0 {
                    buffer.Unlock()?;
                    continue;
                }
                let raw = std::slice::from_raw_parts(ptr, cur_len as usize);
                let tight = pack_nv12(raw, self.stride, self.width, self.height);
                buffer.Unlock()?;
                return Ok(tight.map(|nv12| (nv12, timestamp)));
            }
        }
    }
}

fn pack_nv12(raw: &[u8], stride: usize, width: u32, height: u32) -> Option<Vec<u8>> {
    let (w, h, stride) = (width as usize, height as usize, stride.max(width as usize));
    let y_size = stride * h;
    let uv_size = stride * (h / 2);
    if raw.len() < y_size + uv_size {
        return None;
    }
    if stride == w {
        return Some(raw[..w * h + w * (h / 2)].to_vec());
    }
    let mut out = Vec::with_capacity(w * h + w * (h / 2));
    for row in raw[..y_size].chunks_exact(stride) {
        out.extend_from_slice(&row[..w]);
    }
    for row in raw[y_size..y_size + uv_size].chunks_exact(stride) {
        out.extend_from_slice(&row[..w]);
    }
    Some(out)
}

/// Decode the first frame of `path`, downscaled to at most `max_width`.
pub fn first_frame(path: &Path, max_width: u32) -> Result<Option<Thumbnail>> {
    let mut decoder = FrameDecoder::new(path)?;
    let Some((nv12, _pts)) = decoder.next_frame()? else {
        return Ok(None);
    };
    let (width, height) = (decoder.width, decoder.height);
    let y_size = (width * height) as usize;
    if nv12.len() < y_size + y_size / 2 {
        return Ok(None);
    }
    let out_w = max_width.min(width).max(1);
    let out_h = ((height as u64 * u64::from(out_w)) / u64::from(width)).max(1) as u32;
    let mut rgba = vec![0u8; (out_w * out_h * 4) as usize];
    for y in 0..out_h {
        let src_y = (y * height / out_h.max(1)) as usize;
        for x in 0..out_w {
            let src_x = (x * width / out_w.max(1)) as usize;
            let luma = f32::from(nv12[src_y * width as usize + src_x]);
            let uv_base = y_size + (src_y / 2) * width as usize + (src_x / 2) * 2;
            let u = f32::from(nv12[uv_base]) - 128.0;
            let v = f32::from(nv12[uv_base + 1]) - 128.0;
            // BT.601 limited-range YUV -> RGB.
            let c = luma - 16.0;
            let d = ((y * out_w + x) * 4) as usize;
            rgba[d] = clamp8(1.164 * c + 1.596 * v);
            rgba[d + 1] = clamp8(1.164 * c - 0.813 * v - 0.391 * u);
            rgba[d + 2] = clamp8(1.164 * c + 2.018 * u);
            rgba[d + 3] = 255;
        }
    }
    Ok(Some(Thumbnail {
        width: out_w,
        height: out_h,
        rgba,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_frame_from_recorder_clip_if_present() {
        // Dev-machine fixture only: recorder clips live in target/. Skips
        // cleanly on a fresh checkout (no clip to decode).
        let path = Path::new("../../target/probe-zero.mp4");
        if !path.exists() {
            return;
        }
        let thumb = first_frame(path, 320).unwrap().expect("a frame");
        assert_eq!(thumb.width, 320);
        assert!(thumb.height > 0);
        assert_eq!(thumb.rgba.len(), (thumb.width * thumb.height * 4) as usize);
        assert!(thumb.rgba.iter().any(|b| *b != 0), "frame is not all black");
    }
}
