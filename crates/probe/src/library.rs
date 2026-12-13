//! Clip library data layer (Step 7): scan the clips folder, probe durations,
//! rename/delete clips by file name. This is the backend the future UI drives;
//! the folder itself stays the source of truth (no index database yet).
//!
//! Durations come from the MP4 `mvhd` box (`moov > mvhd`), read by seeking
//! box-to-box so a 45 MB clip costs a few small reads, not a full scan.

use std::error::Error;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// The recorder's default clips folder: `~/Videos/Redal` (mirrors `app.rs`).
pub fn default_folder() -> PathBuf {
    let home = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join("Videos").join("Redal")
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipInfo {
    pub path: PathBuf,
    pub name: String,
    pub bytes: u64,
    /// Seconds since the Unix epoch, when the filesystem reports one.
    pub modified_unix: Option<u64>,
    /// From `mvhd`: duration / timescale. `None` if the box is missing/broken.
    pub duration_s: Option<f64>,
}

/// Every `.mp4` directly in `folder`, newest first. Non-recursive: the
/// recorder writes a flat folder (`save.rs`), and nested trees are a UI-era
/// question, not a data-layer one.
pub fn scan(folder: &Path) -> Result<Vec<ClipInfo>> {
    let mut clips = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_mp4 = path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("mp4"));
        if !is_mp4 {
            continue;
        }
        let meta = entry.metadata()?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        clips.push(ClipInfo {
            duration_s: duration_s(&path).ok().flatten(),
            modified_unix: meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
                .map(|d| d.as_secs()),
            bytes: meta.len(),
            path,
            name,
        });
    }
    clips.sort_by(|a, b| {
        b.modified_unix
            .cmp(&a.modified_unix)
            .then_with(|| b.name.cmp(&a.name))
    });
    Ok(clips)
}

/// Clip duration from `moov > mvhd`, or `None` when the file has no readable
/// movie header. Seeks over `mdat` instead of reading it.
pub fn duration_s(path: &Path) -> Result<Option<f64>> {
    let mut file = File::open(path)?;
    let len = file.metadata()?.len();
    find_mvhd(&mut file, 0, len)
}

/// Returns `(total_size, kind, header_len)`; header is 16 bytes for largesize boxes.
fn read_box_header(file: &mut File, offset: u64) -> Result<Option<(u64, [u8; 4], u64)>> {
    file.seek(SeekFrom::Start(offset))?;
    let mut head = [0u8; 8];
    if file.read_exact(&mut head).is_err() {
        return Ok(None);
    }
    let mut size = u64::from(u32::from_be_bytes(head[0..4].try_into().unwrap()));
    let mut header_len = 8u64;
    if size == 1 {
        let mut big = [0u8; 8];
        file.read_exact(&mut big)?;
        size = u64::from_be_bytes(big);
        header_len = 16;
    } else if size == 0 {
        size = u64::MAX; // extends to EOF
    }
    if size < header_len {
        return Ok(None);
    }
    Ok(Some((size, head[4..8].try_into().unwrap(), header_len)))
}

fn find_mvhd(file: &mut File, mut offset: u64, end: u64) -> Result<Option<f64>> {
    while offset + 8 <= end {
        let Some((size, kind, header_len)) = read_box_header(file, offset)? else {
            return Ok(None);
        };
        let box_end = offset.saturating_add(size).min(end);
        if box_end <= offset {
            return Ok(None); // zero-progress guard (an empty size-8 box still advances)
        }
        if &kind == b"moov" {
            return find_mvhd(file, offset + header_len, box_end);
        }
        if &kind == b"mvhd" {
            return parse_mvhd(file, offset + header_len, box_end);
        }
        offset = box_end;
    }
    Ok(None)
}

fn parse_mvhd(file: &mut File, start: u64, end: u64) -> Result<Option<f64>> {
    file.seek(SeekFrom::Start(start))?;
    let mut body = vec![0u8; (end - start).min(32) as usize];
    let read = file.read(&mut body)?;
    body.truncate(read);
    if body.len() < 4 {
        return Ok(None);
    }
    let version = body[0];
    let u32_at = |at: usize| -> Option<u32> {
        body.get(at..at + 4)
            .map(|b| u32::from_be_bytes(b.try_into().unwrap()))
    };
    let u64_at = |at: usize| -> Option<u64> {
        body.get(at..at + 8)
            .map(|b| u64::from_be_bytes(b.try_into().unwrap()))
    };
    // version/flags(4) then creation+modified: v1 = 8+8 bytes, v0 = 4+4.
    let (timescale, duration) = if version == 1 {
        (u32_at(20), u64_at(24))
    } else {
        (u32_at(12), u32_at(16).map(u64::from))
    };
    match (timescale, duration) {
        (Some(ts), Some(dur)) if ts > 0 => Ok(Some(dur as f64 / f64::from(ts))),
        _ => Ok(None),
    }
}

/// Resolve `name` inside `folder`, refusing anything with path separators or
/// parent components (library operations are by bare file name, by design).
fn member(folder: &Path, name: &str) -> Result<PathBuf> {
    if name.is_empty()
        || name.contains(['/', '\\'])
        || name == "."
        || name == ".."
        || Path::new(name).components().count() != 1
    {
        return Err(format!("not a clip file name: {name:?}").into());
    }
    Ok(folder.join(name))
}

/// Rename `old_name` to `new_name` (`.mp4` appended when missing) inside
/// `folder`. Refuses to overwrite.
pub fn rename(folder: &Path, old_name: &str, new_name: &str) -> Result<PathBuf> {
    let new_name = if new_name.to_ascii_lowercase().ends_with(".mp4") {
        new_name.to_string()
    } else {
        format!("{new_name}.mp4")
    };
    let from = member(folder, old_name)?;
    let to = member(folder, &new_name)?;
    if !from.exists() {
        return Err(format!("no such clip: {old_name}").into());
    }
    if to.exists() {
        return Err(format!("target already exists: {}", to.display()).into());
    }
    std::fs::rename(&from, &to)?;
    Ok(to)
}

/// Delete `name` inside `folder`. The caller (CLI/UI) owns the confirm step;
/// this function only refuses traversal and missing files.
pub fn delete(folder: &Path, name: &str) -> Result<PathBuf> {
    let path = member(folder, name)?;
    if !path.exists() {
        return Err(format!("no such clip: {name}").into());
    }
    std::fs::remove_file(&path)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("redal-library-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Minimal MP4: ftyp + mdat(padding) + moov(mvhd v0, timescale 1000, duration 30000).
    fn fake_mp4(path: &Path) {
        let mut mvhd = Vec::new();
        mvhd.extend_from_slice(&[0, 0, 0, 0]); // version/flags
        mvhd.extend_from_slice(&[0; 8]); // creation/modified (v0)
        mvhd.extend_from_slice(&1000u32.to_be_bytes()); // timescale
        mvhd.extend_from_slice(&30000u32.to_be_bytes()); // duration -> 30.0 s
        let mvhd_box = box_of(b"mvhd", &mvhd);
        let moov = box_of(b"moov", &mvhd_box);
        let mut bytes = box_of(b"ftyp", b"isom");
        bytes.extend(box_of(b"mdat", &[0u8; 4096]));
        bytes.extend(moov);
        File::create(path).unwrap().write_all(&bytes).unwrap();
    }

    fn box_of(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&((payload.len() + 8) as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn duration_comes_from_mvhd_past_mdat() {
        let dir = temp_dir("duration");
        let path = dir.join("clip.mp4");
        fake_mp4(&path);
        assert_eq!(duration_s(&path).unwrap(), Some(30.0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn duration_found_after_mdat_and_empty_free_box() {
        // muxide layout for long clips: ftyp, free (empty), mdat, moov at EOF.
        // Regression: an empty size-8 box must advance the walker, not end it.
        let dir = temp_dir("tailmoov");
        let path = dir.join("long.mp4");
        let mut mvhd = Vec::new();
        mvhd.extend_from_slice(&[0, 0, 0, 0]);
        mvhd.extend_from_slice(&[0; 8]);
        mvhd.extend_from_slice(&1000u32.to_be_bytes());
        mvhd.extend_from_slice(&45000u32.to_be_bytes()); // 45.0 s
        let moov = box_of(b"moov", &box_of(b"mvhd", &mvhd));
        let mut bytes = box_of(b"ftyp", b"isom");
        bytes.extend(box_of(b"free", &[]));
        bytes.extend(box_of(b"mdat", &[0u8; 8192]));
        bytes.extend(moov);
        File::create(&path).unwrap().write_all(&bytes).unwrap();
        assert_eq!(duration_s(&path).unwrap(), Some(45.0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scan_lists_only_mp4_newest_first() {
        let dir = temp_dir("scan");
        fake_mp4(&dir.join("a.mp4"));
        fake_mp4(&dir.join("b.MP4"));
        File::create(dir.join("note.txt")).unwrap();
        File::create(dir.join("half.tmp")).unwrap();
        let clips = scan(&dir).unwrap();
        assert_eq!(clips.len(), 2);
        assert!(clips.iter().all(|c| c.duration_s == Some(30.0)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rename_and_delete_reject_traversal() {
        let dir = temp_dir("rename");
        fake_mp4(&dir.join("a.mp4"));
        assert!(rename(&dir, "../a.mp4", "x").is_err());
        assert!(rename(&dir, "a.mp4", "..\\evil").is_err());
        assert!(delete(&dir, "..\\a.mp4").is_err());
        let to = rename(&dir, "a.mp4", "renamed").unwrap();
        assert!(to.ends_with("renamed.mp4") && to.exists());
        assert!(rename(&dir, "renamed.mp4", "renamed.mp4").is_err()); // no overwrite
        delete(&dir, "renamed.mp4").unwrap();
        assert!(!dir.join("renamed.mp4").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
