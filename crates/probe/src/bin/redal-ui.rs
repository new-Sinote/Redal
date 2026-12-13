//! Redal library UI (Step 7): a separate on-demand process over the clips
//! folder. The recorder service is untouched by this process exiting — the
//! "IPC" is the folder itself plus the recorder's named save event.
//!
//! Run: `redal-ui [--folder PATH]` (default `~/Videos/Redal`, or
//! `$REDAL_CLIPS_FOLDER`).

use std::path::PathBuf;
use std::process::Command;

use eframe::egui;
use probe::library::{self, ClipInfo};

/// `SYNCHRONIZE` access right (mirrors the local const in `app.rs`).
const SYNCHRONIZE: u32 = 0x0010_0000;

const LOCAL_MUTEX: &str = "Local\\RedalRecorder";
const LOCAL_SAVE: &str = "Local\\RedalSave";
const LOCAL_SAVE_DONE: &str = "Local\\RedalSaveDone";
const LOCAL_SAVE_FAILED: &str = "Local\\RedalSaveFailed";

struct LibraryUi {
    folder: PathBuf,
    clips: Vec<ClipInfo>,
    selected: Option<String>,
    rename_text: String,
    delete_armed: bool,
    status: String,
    recorder_running: bool,
    trim_start: String,
    trim_end: String,
    thumbs: std::collections::HashMap<PathBuf, Option<egui::TextureHandle>>,
}

impl LibraryUi {
    fn new(folder: PathBuf) -> Self {
        let mut ui = Self {
            folder,
            clips: Vec::new(),
            selected: None,
            rename_text: String::new(),
            delete_armed: false,
            status: String::new(),
            recorder_running: false,
            trim_start: String::new(),
            trim_end: String::new(),
            thumbs: std::collections::HashMap::new(),
        };
        ui.refresh();
        ui
    }

    fn refresh(&mut self) {
        self.recorder_running = recorder_running();
        match library::scan(&self.folder) {
            Ok(clips) => {
                self.clips = clips;
                // Keep the selection if the clip still exists; else select nothing.
                if let Some(name) = &self.selected {
                    if !self.clips.iter().any(|c| &c.name == name) {
                        self.selected = None;
                        self.rename_text.clear();
                        self.delete_armed = false;
                    }
                }
            }
            Err(error) => {
                self.clips.clear();
                self.status = format!("cannot read {}: {error}", self.folder.display());
            }
        }
    }

    fn select(&mut self, name: &str) {
        self.selected = Some(name.to_string());
        self.rename_text = name.strip_suffix(".mp4").unwrap_or(name).to_string();
        self.delete_armed = false;
        self.trim_start.clear();
        self.trim_end.clear();
        if let Some(clip) = self.clips.iter().find(|c| c.name == name) {
            if let Some(d) = clip.duration_s {
                self.trim_start = "0".into();
                self.trim_end = format!("{d:.1}");
            }
        }
    }

    /// Lossless keyframe trim of the selected clip to `{stem}-{start}-{end}s.mp4`.
    fn trim_selected(&mut self) {
        let Some(name) = self.selected.clone() else {
            return;
        };
        let (start_s, end_s) = match (
            self.trim_start.trim().parse::<f64>(),
            self.trim_end.trim().parse::<f64>(),
        ) {
            (Ok(s), Ok(e)) => (s, e),
            _ => {
                self.status = "trim needs numeric start/end seconds".into();
                return;
            }
        };
        let stem = name.strip_suffix(".mp4").unwrap_or(&name).to_string();
        let mut output = self.folder.join(format!("{stem}-{start_s}-{end_s}s.mp4"));
        let mut n = 1;
        while output.exists() {
            output = self
                .folder
                .join(format!("{stem}-{start_s}-{end_s}s-{n}.mp4"));
            n += 1;
        }
        match probe::trim::trim(&self.folder.join(&name), &output, start_s, end_s) {
            Ok(info) => {
                let mib = info.output_bytes as f64 / (1024.0 * 1024.0);
                self.status = format!(
                    "trimmed {:.1}..{:.1}s -> {} ({mib:.1} MiB{})",
                    info.start_s,
                    info.end_s,
                    output.display(),
                    if info.output_bytes <= 10_000_000 {
                        " — under the 10 MB export target"
                    } else {
                        " — over the 10 MB export target; shorten the trim"
                    }
                );
                self.refresh();
                if let Some(new_name) = output.file_name().map(|n| n.to_string_lossy().into_owned())
                {
                    self.select(&new_name);
                }
            }
            Err(error) => self.status = format!("trim failed: {error}"),
        }
    }

    /// Re-encode export sized to the 10 MB target (Step 7 Discord export).
    fn export_selected(&mut self) {
        let Some(name) = self.selected.clone() else {
            return;
        };
        let (start_s, end_s) = match (
            self.trim_start.trim().parse::<f64>(),
            self.trim_end.trim().parse::<f64>(),
        ) {
            (Ok(s), Ok(e)) => (s, e),
            _ => {
                self.status = "export needs numeric start/end seconds".into();
                return;
            }
        };
        let stem = name.strip_suffix(".mp4").unwrap_or(&name).to_string();
        let mut output = self
            .folder
            .join(format!("{stem}-{start_s}-{end_s}s-export.mp4"));
        let mut n = 1;
        while output.exists() {
            output = self
                .folder
                .join(format!("{stem}-{start_s}-{end_s}s-export-{n}.mp4"));
            n += 1;
        }
        match probe::trim::export_under(
            &self.folder.join(&name),
            &output,
            start_s,
            end_s,
            10_000_000,
        ) {
            Ok(info) => {
                self.status = format!(
                    "exported {:.1}s at {:.2} Mbit/s -> {} ({:.1} MiB{})",
                    info.duration_s,
                    info.video_bitrate as f64 / 1_000_000.0,
                    output.display(),
                    info.output_bytes as f64 / (1024.0 * 1024.0),
                    if info.over_target {
                        " [OVER 10 MB target]"
                    } else {
                        ""
                    }
                );
                self.refresh();
                if let Some(new_name) = output.file_name().map(|n| n.to_string_lossy().into_owned())
                {
                    self.select(&new_name);
                }
            }
            Err(error) => self.status = format!("export failed: {error}"),
        }
    }

    fn thumbnail(&mut self, ctx: &egui::Context, clip: &ClipInfo) -> Option<egui::TextureHandle> {
        if let Some(cached) = self.thumbs.get(&clip.path) {
            return cached.clone();
        }
        let loaded = probe::thumb::first_frame(&clip.path, 320)
            .ok()
            .flatten()
            .map(|thumb| {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [thumb.width as usize, thumb.height as usize],
                    &thumb.rgba,
                );
                ctx.load_texture(
                    format!("thumb-{}", clip.name),
                    image,
                    egui::TextureOptions::LINEAR,
                )
            });
        self.thumbs.insert(clip.path.clone(), loaded.clone());
        loaded
    }

    fn rename_selected(&mut self) {
        let Some(old) = self.selected.clone() else {
            return;
        };
        let new = self.rename_text.trim().to_string();
        if new.is_empty() {
            self.status = "new name is empty".into();
            return;
        }
        match library::rename(&self.folder, &old, &new) {
            Ok(to) => {
                self.status = format!("renamed to {}", to.display());
                self.selected = to.file_name().map(|n| n.to_string_lossy().into_owned());
                self.refresh();
            }
            Err(error) => self.status = format!("rename failed: {error}"),
        }
    }

    /// First click arms, second click deletes. Any selection change disarms.
    fn delete_selected(&mut self) {
        let Some(name) = self.selected.clone() else {
            return;
        };
        if !self.delete_armed {
            self.delete_armed = true;
            return;
        }
        match library::delete(&self.folder, &name) {
            Ok(_) => {
                self.status = format!("deleted {name}");
                self.selected = None;
                self.rename_text.clear();
                self.delete_armed = false;
                self.refresh();
            }
            Err(error) => {
                self.delete_armed = false;
                self.status = format!("delete failed: {error}");
            }
        }
    }

    fn save_clip(&mut self) {
        match signal_save() {
            Ok(()) => self.status = "save requested — press Refresh in a moment".into(),
            Err(error) => self.status = error,
        }
    }
}

impl eframe::App for LibraryUi {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Redal Library");
                if ui.button("Refresh").clicked() {
                    self.refresh();
                }
                if ui
                    .add_enabled(self.recorder_running, egui::Button::new("Save clip"))
                    .clicked()
                {
                    self.save_clip();
                }
                if ui.button("Open folder").clicked() {
                    let _ = Command::new("explorer").arg(&self.folder).spawn();
                }
                let (dot, text) = if self.recorder_running {
                    (egui::Color32::from_rgb(96, 168, 96), "recorder running")
                } else {
                    (egui::Color32::from_gray(120), "recorder not running")
                };
                ui.colored_label(dot, "●");
                ui.label(text);
            });
            ui.label(format!("folder: {}", self.folder.display()));
        });

        egui::TopBottomPanel::bottom("detail").show(ctx, |ui| {
            match &self.selected.clone() {
                Some(name) => {
                    ui.label(format!("selected: {name}"));
                    if let Some(clip) = self.clips.iter().find(|c| &c.name == name).cloned() {
                        if let Some(tex) = self.thumbnail(ctx, &clip) {
                            let size = egui::vec2(tex.size()[0] as f32, tex.size()[1] as f32);
                            ui.image(egui::load::SizedTexture::new(tex.id(), size));
                        } else {
                            ui.label("(no thumbnail)");
                        }
                    }
                    ui.horizontal(|ui| {
                        ui.label("trim");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.trim_start).desired_width(56.0),
                        );
                        ui.label("to");
                        ui.add(egui::TextEdit::singleline(&mut self.trim_end).desired_width(56.0));
                        ui.label("s");
                        if ui.button("Trim").clicked() {
                            self.trim_selected();
                        }
                        if ui.button("Export <=10MB").clicked() {
                            self.export_selected();
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.text_edit_singleline(&mut self.rename_text);
                        if ui.button("Rename").clicked() {
                            self.rename_selected();
                        }
                        let delete_label = if self.delete_armed {
                            "Confirm delete"
                        } else {
                            "Delete"
                        };
                        if ui.button(delete_label).clicked() {
                            self.delete_selected();
                        }
                    });
                }
                None => {
                    ui.label("select a clip");
                }
            }
            if !self.status.is_empty() {
                ui.label(&self.status);
            }
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            if self.clips.is_empty() {
                ui.label("no clips here yet — record one with Ctrl+Alt+C");
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                let clips = self.clips.clone();
                egui::Grid::new("clips")
                    .num_columns(3)
                    .spacing([16.0, 4.0])
                    .show(ui, |ui| {
                        for clip in &clips {
                            let dur = clip
                                .duration_s
                                .map_or_else(|| "?".to_string(), |d| format!("{d:.1}s"));
                            let selected = self.selected.as_deref() == Some(clip.name.as_str());
                            if ui.selectable_label(selected, &clip.name).clicked() {
                                self.select(&clip.name);
                            }
                            ui.label(dur);
                            ui.label(format!("{:.1} MiB", clip.bytes as f64 / (1024.0 * 1024.0)));
                            ui.end_row();
                        }
                    });
            });
        });
    }
}

/// Is a recorder holding the single-instance mutex in this session?
fn recorder_running() -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_ACCESS_RIGHTS};
    use windows_core::HSTRING;

    // SAFETY: fixed name string, handles closed immediately; failure just means "not running".
    unsafe {
        match OpenMutexW(
            SYNCHRONIZATION_ACCESS_RIGHTS(SYNCHRONIZE),
            false,
            &HSTRING::from(LOCAL_MUTEX),
        ) {
            Ok(handle) => {
                let _ = CloseHandle(handle);
                true
            }
            Err(_) => false,
        }
    }
}

/// Mirror of `probe save`'s signal, fire-and-forget (the UI refresh shows the result).
fn signal_save() -> Result<(), String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{EVENT_MODIFY_STATE, OpenEventW, ResetEvent, SetEvent};
    use windows_core::HSTRING;

    // SAFETY: same names/order as app::request_save_externally — clear stale
    // done/failed before signalling, close every handle we opened.
    unsafe {
        let rights = SYNCHRONIZE | EVENT_MODIFY_STATE.0;
        let open = |name: &str| {
            OpenEventW(
                windows::Win32::System::Threading::SYNCHRONIZATION_ACCESS_RIGHTS(rights),
                false,
                &HSTRING::from(name),
            )
        };
        let request = open(LOCAL_SAVE).map_err(|_| "no recorder is running".to_string())?;
        let done =
            open(LOCAL_SAVE_DONE).map_err(|_| "recorder save channel missing".to_string())?;
        let failed =
            open(LOCAL_SAVE_FAILED).map_err(|_| "recorder save channel missing".to_string())?;
        let _ = ResetEvent(done);
        let _ = ResetEvent(failed);
        let result = SetEvent(request).map_err(|e| format!("save signal failed: {e}"));
        let _ = CloseHandle(request);
        let _ = CloseHandle(done);
        let _ = CloseHandle(failed);
        result
    }
}

/// eframe is built without bundled fonts (license allow-list); use the
/// system's Segoe UI when present, else egui's empty font set renders nothing.
/// Quiet, even spacing on a 4px rhythm (unslop pass: no one-off gaps).
fn apply_spacing(ctx: &egui::Context) {
    let mut style = egui::Style::default();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 4.0);
    style.spacing.window_margin = egui::Margin::same(16);
    ctx.set_style(style);
}

fn load_system_font(ctx: &egui::Context) {
    let path = "C:\\Windows\\Fonts\\segoeui.ttf";
    let Ok(bytes) = std::fs::read(path) else {
        return;
    };
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "segoe".into(),
        std::sync::Arc::new(egui::FontData::from_owned(bytes)),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "segoe".into());
    fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .insert(0, "segoe".into());
    ctx.set_fonts(fonts);
}

fn main() -> eframe::Result {
    let mut args = std::env::args().skip(1);
    let mut folder = std::env::var_os("REDAL_CLIPS_FOLDER")
        .map(PathBuf::from)
        .unwrap_or_else(library::default_folder);
    while let Some(arg) = args.next() {
        if arg == "--folder" {
            if let Some(value) = args.next() {
                folder = PathBuf::from(value);
            }
        }
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([760.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Redal Library",
        options,
        Box::new(move |cc| {
            load_system_font(&cc.egui_ctx);
            apply_spacing(&cc.egui_ctx);
            Ok(Box::new(LibraryUi::new(folder)))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("redal-ui-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn refresh_select_rename_delete_flow() {
        let dir = temp_dir("flow");
        File::create(dir.join("one.mp4"))
            .unwrap()
            .write_all(b"x")
            .unwrap();
        File::create(dir.join("two.mp4"))
            .unwrap()
            .write_all(b"yy")
            .unwrap();

        let mut ui = LibraryUi::new(dir.clone());
        assert_eq!(ui.clips.len(), 2);

        ui.select("one.mp4");
        assert_eq!(ui.rename_text, "one");
        ui.rename_text = "renamed".into();
        ui.rename_selected();
        assert!(dir.join("renamed.mp4").exists(), "status: {}", ui.status);
        assert_eq!(ui.selected.as_deref(), Some("renamed.mp4"));

        ui.delete_selected(); // arms only
        assert!(dir.join("renamed.mp4").exists());
        ui.delete_selected(); // confirms
        assert!(!dir.join("renamed.mp4").exists());
        assert!(ui.selected.is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
