//! Tiến trình hộp thoại: một cửa sổ tự vẽ khung như các app (thanh tiêu đề chữ + nút cửa sổ, viền 1 px,
//! kéo cạnh để đổi cỡ), nội dung là `w11ui::filedialog`.
//! Kết quả in ra stdout (một dòng JSON) rồi thoát ngay.
//!
//! `WFILEDIALOG_TEST` (để thử tự động, vd. trong KWin lồng): các bước cách nhau bởi `;`
//! (hoặc `@TỆP`: đọc các bước từ tệp, mỗi dòng một bước)
//! `wait=MS`, `cd=ĐƯỜNG_DẪN`, `name=TÊN`, `select=TÊN`, `filter=SỐ`, `accept`, `cancel`,
//! `yes`, `no`, `shot=TỆP.png` (ảnh cửa sổ của chính nó), `shotq=TỆP.png` (ảnh hộp hỏi), `print` (trạng thái ra stderr).

use std::io::Write;
use std::time::Duration;

use w11ui::filedialog::{FileDialog, Outcome};

use crate::request::{Request, Response};

struct App {
    dlg: FileDialog,
    parent: String,
    parent_link: Option<w11ui::foreign::Parent>,
    tried: bool,
    ti: Option<w11ui::textinput::TextInput>,
    steps: Vec<String>,
    next_at: f64,
    shooting: std::sync::Arc<std::sync::Mutex<bool>>,
}

fn size_file() -> std::path::PathBuf {
    w11ui::xdg::config_home().join("wfiledialog/size")
}

fn saved_size() -> [f32; 2] {
    std::fs::read_to_string(size_file())
        .ok()
        .and_then(|t| {
            let (w, h) = t.trim().split_once('x')?;
            Some([w.parse::<f32>().ok()?.clamp(560.0, 3000.0), h.parse::<f32>().ok()?.clamp(380.0, 2000.0)])
        })
        .unwrap_or([960.0, 620.0])
}

fn save_size(ctx: &egui::Context) {
    if let Some(r) = ctx.input(|i| i.viewport().inner_rect) {
        let p = size_file();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(p, format!("{}x{}\n", r.width().round(), r.height().round()));
    }
}

fn emit(ctx: Option<&egui::Context>, r: &Response) -> ! {
    if let Some(c) = ctx {
        save_size(c);
    }
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{}", serde_json::to_string(r).unwrap_or_default());
    let _ = out.flush();
    // thoát ngay: cửa sổ biến mất cùng tiến trình, không chờ dọn dẹp winit
    std::process::exit(0)
}

fn outcome_response(o: Outcome) -> Response {
    match o {
        Outcome::Accepted(s) => Response {
            response: 0,
            paths: s.paths.iter().map(|p| p.to_string_lossy().into_owned()).collect(),
            filter: s.filter,
            choices: s.choices,
        },
        Outcome::Cancelled => Response { response: 1, ..Default::default() },
    }
}

impl App {
    fn run_steps(&mut self, ctx: &egui::Context) {
        if self.steps.is_empty() {
            return;
        }
        if *self.shooting.lock().unwrap() {
            ctx.request_repaint_after(Duration::from_millis(50));
            return;
        }
        let now = ctx.input(|i| i.time);
        if now < self.next_at {
            ctx.request_repaint_after(Duration::from_millis(30));
            return;
        }
        let step = self.steps.remove(0);
        let (k, v) = step.split_once('=').unwrap_or((step.as_str(), ""));
        eprintln!("wfiledialog test: {step}");
        match k.trim() {
            "wait" => self.next_at = now + v.parse::<f64>().unwrap_or(500.0) / 1000.0,
            "cd" => self.dlg.navigate(v),
            "name" => self.dlg.set_file_name(v),
            "select" => {
                if !self.dlg.select_name(v) {
                    eprintln!("wfiledialog test: no item {v:?}");
                }
            }
            "filter" => self.dlg.set_filter(v.parse().unwrap_or(0)),
            "accept" => self.dlg.accept(),
            "cancel" => self.dlg.cancel(),
            "yes" | "no" => {
                if !self.dlg.answer(k == "yes") {
                    eprintln!("wfiledialog test: no question open");
                }
            }
            "shot" | "shotq" => {
                let vid = if k == "shotq" { self.dlg.popup_viewport() } else { Some(egui::ViewportId::ROOT) };
                match vid {
                    Some(vid) => {
                        *self.shooting.lock().unwrap() = true;
                        let (flag, path) = (self.shooting.clone(), v.to_string());
                        ctx.send_viewport_cmd_to(
                            vid,
                            egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                                let [w, h] = img.resolution();
                                let px: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
                                match image::RgbaImage::from_raw(w as u32, h as u32, px).map(|b| b.save(&path)) {
                                    Some(Ok(())) => eprintln!("wfiledialog test: saved {path}"),
                                    _ => eprintln!("wfiledialog test: cannot save {path}"),
                                }
                                *flag.lock().unwrap() = false;
                            })),
                        );
                    }
                    None => eprintln!("wfiledialog test: no question window"),
                }
            }
            "pin" | "unpin" => self.dlg.set_pinned(v, k == "pin"),
            "view" => {
                if !self.dlg.set_view(v) {
                    eprintln!("wfiledialog test: unknown view {v:?}");
                }
            }
            "print" => eprintln!(
                "wfiledialog test: dir={:?} name={:?} question={:?} pins={:?}",
                self.dlg.current_dir(),
                self.dlg.file_name_text(),
                self.dlg.pending_question(),
                self.dlg.pinned_folders()
            ),
            other => eprintln!("wfiledialog test: unknown step {other:?}"),
        }
        ctx.request_repaint();
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        if let Some(ti) = &mut self.ti {
            ti.inject(raw);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        w11ui::sysconf::poll(&ctx);
        if !self.tried {
            self.tried = true;
            if self.parent.starts_with("wayland:") {
                match w11ui::foreign::set_parent(frame, &self.parent) {
                    Ok(p) => self.parent_link = Some(p),
                    Err(e) => eprintln!("wfiledialog: parent window: {e}"),
                }
            }
            self.ti = w11ui::textinput::TextInput::new(frame, &ctx).ok();
        }
        self.run_steps(&ctx);
        if ctx.input(|i| i.viewport().close_requested()) {
            emit(Some(&ctx), &Response { response: 1, ..Default::default() });
        }
        let title = self.dlg.window_title();
        w11ui::chrome::simple_title_bar(ui, "wfd_title", &title);
        egui::CentralPanel::no_frame().show(ui, |ui| {
            if let Some(o) = self.dlg.ui(ui) {
                emit(Some(ui.ctx()), &outcome_response(o));
            }
        });
        w11ui::chrome::window_frame(ui);
        if let Some(ti) = &mut self.ti {
            ti.update(&ctx, w11ui::textinput::take_field(&ctx), false);
        }
    }
}

/// Hiện hộp thoại cho `req`, in kết quả ra stdout và thoát.
pub fn run(req: Request) -> ! {
    w11ui::i18n::set(&w11ui::i18n::detect(&["en", "vi"]));
    let dlg = req.dialog();
    let title = dlg.window_title();
    let size = saved_size();
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(&title)
            .with_app_id("wfiledialog")
            .with_inner_size(size)
            .with_min_inner_size([560.0, 380.0])
            // own frame like the apps (title instead of tabs), 1 px border, edges resize
            .with_decorations(false),
        ..Default::default()
    };
    let script = std::env::var("WFILEDIALOG_TEST").unwrap_or_default();
    // "@tệp": đọc kịch bản từ tệp (mỗi lần mở hộp thoại đọc lại)
    let script = match script.strip_prefix('@') {
        Some(f) => std::fs::read_to_string(f).unwrap_or_default().replace('\n', ";"),
        None => script,
    };
    let steps: Vec<String> = script.split(';').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    let parent = req.parent.clone();
    let r = eframe::run_native(
        "wfiledialog",
        opts,
        Box::new(move |cc| {
            w11ui::style::install(&cc.egui_ctx, &w11ui::style::Options::default());
            Ok(Box::new(App { dlg, parent, parent_link: None, tried: false, ti: None, steps, next_at: 0.6, shooting: Default::default() }))
        }),
    );
    if let Err(e) = r {
        eprintln!("wfiledialog: {e}");
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "{}", serde_json::to_string(&Response { response: 2, ..Default::default() }).unwrap_or_default());
        std::process::exit(2);
    }
    emit(None, &Response { response: 1, ..Default::default() })
}
