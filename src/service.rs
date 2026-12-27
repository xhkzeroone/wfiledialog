//! Dịch vụ D-Bus `org.freedesktop.impl.portal.FileChooser` cho xdg-desktop-portal.
//!
//! Mỗi yêu cầu chạy một tiến trình con `wfiledialog --dialog` (một vòng lặp sự kiện winit cho
//! mỗi cửa sổ là đơn giản và chắc nhất), đưa yêu cầu qua stdin và đọc kết quả ở stdout.
//! Đối tượng `org.freedesktop.impl.portal.Request` ở đường dẫn `handle` cho phép portal huỷ
//! hộp thoại (`Close`). Không có yêu cầu nào trong một lúc thì dịch vụ tự thoát; D-Bus sẽ
//! khởi động lại nó khi cần.

use std::collections::HashMap;
use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_lite::io::AsyncWriteExt;
use zbus::object_server::ObjectServer;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

use crate::request::{Kind, PortalChoice, PortalFilter, Request, Response};

pub const BUS_NAME: &str = "org.freedesktop.impl.portal.desktop.wfiledialog";
const OBJECT_PATH: &str = "/org/freedesktop/portal/desktop";
const IDLE_EXIT: Duration = Duration::from_secs(300);

struct State {
    active: AtomicUsize,
    last: Mutex<Instant>,
}

struct FileChooser {
    state: Arc<State>,
}

struct PortalRequest {
    pid: Arc<AtomicI32>,
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Request")]
impl PortalRequest {
    async fn close(&self) {
        let pid = self.pid.load(Ordering::SeqCst);
        eprintln!("wfiledialog: request closed by the app (dialog pid {pid})");
        if pid > 0 {
            // SAFETY: gửi tín hiệu tới tiến trình con của chính ta.
            unsafe { libc::kill(pid, libc::SIGTERM) };
        }
    }
}

type Options = HashMap<String, OwnedValue>;
type Results = HashMap<String, OwnedValue>;

#[zbus::interface(name = "org.freedesktop.impl.portal.FileChooser")]
impl FileChooser {
    async fn open_file(
        &self,
        #[zbus(object_server)] server: &ObjectServer,
        handle: OwnedObjectPath,
        app_id: String,
        parent_window: String,
        title: String,
        options: Options,
    ) -> (u32, Results) {
        self.run(server, handle, Kind::Open, app_id, parent_window, title, options).await
    }

    async fn save_file(
        &self,
        #[zbus(object_server)] server: &ObjectServer,
        handle: OwnedObjectPath,
        app_id: String,
        parent_window: String,
        title: String,
        options: Options,
    ) -> (u32, Results) {
        self.run(server, handle, Kind::Save, app_id, parent_window, title, options).await
    }

    async fn save_files(
        &self,
        #[zbus(object_server)] server: &ObjectServer,
        handle: OwnedObjectPath,
        app_id: String,
        parent_window: String,
        title: String,
        options: Options,
    ) -> (u32, Results) {
        self.run(server, handle, Kind::SaveFiles, app_id, parent_window, title, options).await
    }

    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        4
    }
}

impl FileChooser {
    #[allow(clippy::too_many_arguments)]
    async fn run(&self, server: &ObjectServer, handle: OwnedObjectPath, kind: Kind, app_id: String, parent: String, title: String, options: Options) -> (u32, Results) {
        self.state.active.fetch_add(1, Ordering::SeqCst);
        let req = parse_request(kind, app_id, parent, title, &options);
        eprintln!("wfiledialog: {kind:?} for {:?} (parent {:?})", req.app_id, req.parent);
        let pid = Arc::new(AtomicI32::new(0));
        let registered = server.at(&handle, PortalRequest { pid: pid.clone() }).await.unwrap_or(false);
        if std::env::var_os("WFILEDIALOG_DEBUG").is_some() {
            eprintln!("wfiledialog: options {options:?}");
        }
        let resp = run_dialog(&req, &pid).await;
        if registered {
            let _ = server.remove::<PortalRequest, _>(&handle).await;
        }
        *self.state.last.lock().unwrap() = Instant::now();
        self.state.active.fetch_sub(1, Ordering::SeqCst);
        match resp {
            Ok(r) => {
                eprintln!("wfiledialog: response {} ({} paths)", r.response, r.paths.len());
                (r.response, results(&req, &r))
            }
            Err(e) => {
                eprintln!("wfiledialog: {e}");
                (2, HashMap::new())
            }
        }
    }
}

async fn run_dialog(req: &Request, pid: &AtomicI32) -> Result<Response, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut child = async_process::Command::new(exe)
        .arg("--dialog")
        .stdin(async_process::Stdio::piped())
        .stdout(async_process::Stdio::piped())
        .stderr(async_process::Stdio::inherit())
        .spawn()
        .map_err(|e| format!("cannot start the dialog: {e}"))?;
    pid.store(child.id() as i32, Ordering::SeqCst);
    let json = serde_json::to_vec(req).map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(&json).await.map_err(|e| e.to_string())?;
        stdin.close().await.map_err(|e| e.to_string())?;
    }
    let out = child.output().await.map_err(|e| e.to_string())?;
    pid.store(0, Ordering::SeqCst);
    let text = String::from_utf8_lossy(&out.stdout);
    match text.lines().rev().find(|l| l.starts_with('{')) {
        Some(l) => serde_json::from_str(l).map_err(|e| format!("bad dialog output: {e}")),
        // bị huỷ bằng Close (SIGTERM) hoặc cửa sổ chết: coi như người dùng huỷ
        None if out.status.success() || out.status.code().is_none() => Ok(Response { response: 1, ..Default::default() }),
        None => Err(format!("dialog exited with {}", out.status)),
    }
}

fn results(req: &Request, r: &Response) -> Results {
    let mut m = HashMap::new();
    if r.response != 0 {
        return m;
    }
    let uris: Vec<String> = r.paths.iter().map(|p| w11ui::xdg::file_uri(std::path::Path::new(p))).collect();
    put(&mut m, "uris", Value::from(uris));
    if !r.choices.is_empty() {
        put(&mut m, "choices", Value::from(r.choices.clone()));
    }
    if let Some(f) = r.filter.and_then(|i| req.filters.get(i)) {
        put(&mut m, "current_filter", Value::from(f.clone()));
    }
    m
}

fn put(m: &mut Results, k: &str, v: Value<'_>) {
    if let Ok(o) = OwnedValue::try_from(v) {
        m.insert(k.to_string(), o);
    }
}

// ---------------------------------------------------------------------------------------------
// Đọc các tuỳ chọn a{sv} của portal (đi từng nút Value để không phụ thuộc kiểu chính xác)

fn unwrap<'a>(v: &'a Value<'a>) -> &'a Value<'a> {
    match v {
        Value::Value(inner) => unwrap(inner),
        v => v,
    }
}

fn as_str(v: &Value) -> Option<String> {
    match unwrap(v) {
        Value::Str(s) => Some(s.to_string()),
        Value::ObjectPath(p) => Some(p.to_string()),
        _ => None,
    }
}

fn as_bool(v: &Value) -> Option<bool> {
    match unwrap(v) {
        Value::Bool(b) => Some(*b),
        _ => None,
    }
}

fn as_u32(v: &Value) -> Option<u32> {
    match unwrap(v) {
        Value::U32(n) => Some(*n),
        Value::I32(n) => u32::try_from(*n).ok(),
        _ => None,
    }
}

/// `ay` kết thúc bằng NUL -> chuỗi.
fn as_bytes_str(v: &Value) -> Option<String> {
    match unwrap(v) {
        Value::Array(a) => {
            let mut b: Vec<u8> = a.iter().filter_map(|x| if let Value::U8(c) = unwrap(x) { Some(*c) } else { None }).collect();
            while b.last() == Some(&0) {
                b.pop();
            }
            Some(String::from_utf8_lossy(&b).into_owned())
        }
        Value::Str(s) => Some(s.to_string()),
        _ => None,
    }
}

fn as_list<'a>(v: &'a Value<'a>) -> Vec<&'a Value<'a>> {
    match unwrap(v) {
        Value::Array(a) => a.iter().collect(),
        _ => vec![],
    }
}

fn fields<'a>(v: &'a Value<'a>) -> Vec<&'a Value<'a>> {
    match unwrap(v) {
        Value::Structure(s) => s.fields().iter().collect(),
        _ => vec![],
    }
}

fn as_filter(v: &Value) -> Option<PortalFilter> {
    let f = fields(v);
    let name = as_str(f.first()?)?;
    let pats = as_list(f.get(1)?)
        .into_iter()
        .filter_map(|p| {
            let pf = fields(p);
            Some((as_u32(pf.first()?)?, as_str(pf.get(1)?)?))
        })
        .collect();
    Some((name, pats))
}

fn as_choice(v: &Value) -> Option<PortalChoice> {
    let f = fields(v);
    let opts = as_list(f.get(2)?)
        .into_iter()
        .filter_map(|o| {
            let of = fields(o);
            Some((as_str(of.first()?)?, as_str(of.get(1)?)?))
        })
        .collect();
    Some((as_str(f.first()?)?, as_str(f.get(1)?)?, opts, as_str(f.get(3)?).unwrap_or_default()))
}

pub(crate) fn parse_request(kind: Kind, app_id: String, parent: String, title: String, o: &Options) -> Request {
    let get = |k: &str| o.get(k).map(|v| &**v);
    let mut filters: Vec<PortalFilter> = get("filters").map(|v| as_list(v).into_iter().filter_map(as_filter).collect()).unwrap_or_default();
    let cur = get("current_filter").and_then(as_filter);
    let current_filter = match cur {
        Some(c) if filters.is_empty() => {
            // chỉ có current_filter: dùng nó làm bộ lọc duy nhất
            filters.push(c);
            Some(0)
        }
        Some(c) => filters.iter().position(|f| *f == c).or_else(|| filters.iter().position(|f| f.0 == c.0)),
        None => None,
    };
    Request {
        kind,
        title,
        app_id,
        parent,
        accept_label: get("accept_label").and_then(as_str),
        multiple: get("multiple").and_then(as_bool).unwrap_or(false),
        directory: get("directory").and_then(as_bool).unwrap_or(false),
        filters,
        current_filter,
        current_name: get("current_name").and_then(as_str),
        current_folder: get("current_folder").and_then(as_bytes_str),
        current_file: get("current_file").and_then(as_bytes_str),
        files: get("files")
            .map(|v| {
                as_list(v)
                    .into_iter()
                    .filter_map(as_bytes_str)
                    .map(|f| std::path::Path::new(&f).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(f))
                    .collect()
            })
            .unwrap_or_default(),
        choices: get("choices").map(|v| as_list(v).into_iter().filter_map(as_choice).collect()).unwrap_or_default(),
    }
}

/// Chạy dịch vụ (D-Bus activation hoặc chạy tay). Trả lỗi nếu tên đã có người giữ.
pub fn run() -> Result<(), String> {
    async_io::block_on(async {
        let state = Arc::new(State { active: AtomicUsize::new(0), last: Mutex::new(Instant::now()) });
        let conn = zbus::connection::Builder::session()
            .map_err(|e| e.to_string())?
            .serve_at(OBJECT_PATH, FileChooser { state: state.clone() })
            .map_err(|e| e.to_string())?
            .name(BUS_NAME)
            .map_err(|e| e.to_string())?
            .build()
            .await
            .map_err(|e| format!("cannot own {BUS_NAME}: {e}"))?;
        eprintln!("wfiledialog: serving {BUS_NAME}");
        loop {
            async_io::Timer::after(Duration::from_secs(5)).await;
            // bus đã đóng (phiên kết thúc): thoát
            let ping = conn.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus.Peer"), "Ping", &()).await;
            if ping.is_err() {
                eprintln!("wfiledialog: session bus gone, exiting");
                return Ok(());
            }
            let idle = state.last.lock().unwrap().elapsed();
            if state.active.load(Ordering::SeqCst) == 0 && idle > IDLE_EXIT {
                eprintln!("wfiledialog: idle, exiting");
                return Ok(());
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse() {
        let mut o: Options = HashMap::new();
        let fl = Value::from(vec![(String::from("Text"), vec![(0u32, String::from("*.txt"))]), (String::from("Images"), vec![(1u32, String::from("image/*"))])]);
        o.insert("filters".into(), OwnedValue::try_from(fl).unwrap());
        o.insert("current_filter".into(), OwnedValue::try_from(Value::from((String::from("Images"), vec![(1u32, String::from("image/*"))]))).unwrap());
        o.insert("multiple".into(), OwnedValue::from(true));
        o.insert("current_folder".into(), OwnedValue::try_from(Value::from(b"/tmp\0".to_vec())).unwrap());
        o.insert("accept_label".into(), OwnedValue::try_from(Value::from("_Upload")).unwrap());
        let r = parse_request(Kind::Open, "firefox".into(), "wayland:x".into(), "T".into(), &o);
        assert_eq!(r.filters.len(), 2);
        assert_eq!(r.filters[1].1, vec![(1, "image/*".to_string())]);
        assert_eq!(r.current_filter, Some(1));
        assert!(r.multiple);
        assert_eq!(r.current_folder.as_deref(), Some("/tmp"));
        assert_eq!(r.accept_label.as_deref(), Some("_Upload"));

        let resp = Response { response: 0, paths: vec!["/tmp/a b.txt".into()], filter: Some(1), choices: vec![("enc".into(), "utf8".into())] };
        let m = results(&r, &resp);
        let uris: Vec<String> = m["uris"].try_clone().unwrap().try_into().unwrap();
        assert_eq!(uris, vec!["file:///tmp/a%20b.txt"]);
        assert!(m.contains_key("current_filter") && m.contains_key("choices"));
    }
}
