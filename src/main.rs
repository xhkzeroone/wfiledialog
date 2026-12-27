//! wfiledialog: hộp thoại chọn tệp kiểu Windows 11 cho Linux, làm backend FileChooser của
//! xdg-desktop-portal (thay hộp thoại của KDE cho Firefox, Chromium, app GTK/Qt dùng portal).

mod dialog;
mod request;
mod service;

use request::{Kind, Request};

const USAGE: &str = "\
Usage:
  wfiledialog [--service]        run the portal backend (started by D-Bus)
  wfiledialog --dialog           show one dialog for a JSON request on stdin
  wfiledialog --open [OPTIONS]   show a dialog and print the chosen paths
  wfiledialog --save [NAME] [OPTIONS]
  wfiledialog --folder [OPTIONS]
Options: --multiple, --dir DIR, --title TITLE, --filter 'NAME:*.a,*.b' (repeatable)";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let first = args.first().map(String::as_str).unwrap_or("--service");
    match first {
        "--service" => {
            if let Err(e) = service::run() {
                eprintln!("wfiledialog: {e}");
                std::process::exit(1);
            }
        }
        "--dialog" => {
            let mut s = String::new();
            let _ = std::io::Read::read_to_string(&mut std::io::stdin(), &mut s);
            match serde_json::from_str::<Request>(&s) {
                Ok(req) => dialog::run(req),
                Err(e) => {
                    eprintln!("wfiledialog: bad request: {e}");
                    std::process::exit(2);
                }
            }
        }
        "--open" | "--save" | "--folder" => {
            let mut req = Request { kind: if first == "--save" { Kind::Save } else { Kind::Open }, directory: first == "--folder", ..Default::default() };
            let mut it = args.iter().skip(1).peekable();
            while let Some(a) = it.next() {
                match a.as_str() {
                    "--multiple" => req.multiple = true,
                    "--dir" => req.current_folder = it.next().cloned(),
                    "--title" => req.title = it.next().cloned().unwrap_or_default(),
                    "--filter" => {
                        if let Some((name, pats)) = it.next().and_then(|f| f.split_once(':')) {
                            let pats = pats.split(',').map(|p| if p.contains('/') && !p.contains('*') || p.ends_with("/*") { (1, p.to_string()) } else { (0, p.to_string()) }).collect();
                            req.filters.push((name.to_string(), pats));
                        }
                    }
                    n if req.kind == Kind::Save && !n.starts_with("--") => req.current_name = Some(n.to_string()),
                    other => {
                        eprintln!("wfiledialog: unknown option {other}\n{USAGE}");
                        std::process::exit(2);
                    }
                }
            }
            req.app_id = "wfiledialog-cli".into();
            // chạy hộp thoại trong tiến trình con để in đường dẫn (không phải JSON) ra stdout
            let exe = std::env::current_exe().expect("current exe");
            let mut child = std::process::Command::new(exe)
                .arg("--dialog")
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .spawn()
                .expect("spawn dialog");
            {
                use std::io::Write;
                let mut stdin = child.stdin.take().unwrap();
                let _ = stdin.write_all(serde_json::to_string(&req).unwrap().as_bytes());
            }
            let out = child.wait_with_output().expect("dialog");
            let text = String::from_utf8_lossy(&out.stdout);
            let resp: request::Response = text.lines().rev().find_map(|l| serde_json::from_str(l).ok()).unwrap_or_default();
            if resp.response != 0 {
                std::process::exit(1);
            }
            for p in resp.paths {
                println!("{p}");
            }
        }
        "--help" | "-h" => println!("{USAGE}"),
        "--version" => println!("wfiledialog {}", env!("CARGO_PKG_VERSION")),
        other => {
            eprintln!("wfiledialog: unknown option {other}\n{USAGE}");
            std::process::exit(2);
        }
    }
}
