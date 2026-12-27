//! Yêu cầu và kết quả trao giữa dịch vụ D-Bus và tiến trình hộp thoại (JSON qua stdin/stdout).

use serde::{Deserialize, Serialize};
use w11ui::filedialog::{Choice, FileDialog, Filter, Mode, Pattern};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Open,
    Save,
    SaveFiles,
}

/// Bộ lọc như portal: (tên, [(0 = glob | 1 = MIME, mẫu)]).
pub type PortalFilter = (String, Vec<(u32, String)>);
/// Choice như portal: (id, nhãn, [(id, nhãn)], mặc định).
pub type PortalChoice = (String, String, Vec<(String, String)>, String);

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Request {
    pub kind: Kind,
    pub title: String,
    pub app_id: String,
    /// `wayland:HANDLE`, `x11:XID` hoặc rỗng
    pub parent: String,
    pub accept_label: Option<String>,
    pub multiple: bool,
    pub directory: bool,
    pub filters: Vec<PortalFilter>,
    /// Chỉ số trong `filters` (đã quy đổi từ `current_filter` của portal)
    pub current_filter: Option<usize>,
    pub current_name: Option<String>,
    pub current_folder: Option<String>,
    pub current_file: Option<String>,
    /// SaveFiles: tên các tệp sẽ lưu
    pub files: Vec<String>,
    pub choices: Vec<PortalChoice>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Response {
    /// 0 = đã chọn, 1 = huỷ, 2 = lỗi (như mã trả lời của portal)
    pub response: u32,
    pub paths: Vec<String>,
    pub filter: Option<usize>,
    pub choices: Vec<(String, String)>,
}

/// Bỏ dấu gạch dưới mnemonic của GTK ("_Open" -> "Open", "__" -> "_") và "&" của Qt.
pub fn strip_mnemonic(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '_' || c == '&' {
            if it.peek() == Some(&c) {
                out.push(c);
                it.next();
            }
            continue;
        }
        out.push(c);
    }
    out
}

impl Request {
    /// Dựng hộp thoại của w11ui theo yêu cầu.
    pub fn dialog(&self) -> FileDialog {
        let mode = match self.kind {
            Kind::Open if self.directory => Mode::Folder,
            Kind::Open => Mode::Open,
            Kind::Save => Mode::Save,
            Kind::SaveFiles => Mode::Folder,
        };
        let mut d = FileDialog::new(mode).multiple(self.multiple && mode == Mode::Open);
        if !self.title.trim().is_empty() {
            d = d.title(strip_mnemonic(&self.title));
        }
        if let Some(l) = self.accept_label.as_deref().filter(|l| !l.trim().is_empty()) {
            d = d.accept_label(strip_mnemonic(l));
        }
        let filters: Vec<Filter> = self
            .filters
            .iter()
            .map(|(name, pats)| {
                Filter::new(
                    name.clone(),
                    pats.iter().map(|(k, p)| if *k == 1 { Pattern::Mime(p.clone()) } else { Pattern::Glob(p.clone()) }).collect(),
                )
            })
            .collect();
        if !filters.is_empty() {
            d = d.filters(filters).filter(self.current_filter.unwrap_or(0));
        }
        if !self.choices.is_empty() {
            d = d.choices(
                self.choices
                    .iter()
                    .map(|(id, label, options, def)| Choice {
                        id: id.clone(),
                        label: strip_mnemonic(label),
                        options: options.iter().map(|(i, l)| (i.clone(), strip_mnemonic(l))).collect(),
                        value: if def.is_empty() && options.is_empty() { "false".into() } else if def.is_empty() { options.first().map(|o| o.0.clone()).unwrap_or_default() } else { def.clone() },
                    })
                    .collect(),
            );
        }
        if let Some(dir) = self.current_folder.as_deref().filter(|f| !f.is_empty()) {
            d = d.directory(dir);
        }
        let name = self.current_name.as_deref().filter(|n| !n.is_empty());
        match self.current_file.as_deref().filter(|f| !f.is_empty()) {
            // lưu lại một tệp đã có: đường dẫn đầy đủ = mở đúng thư mục của nó
            Some(f) => {
                let p = std::path::Path::new(f);
                let full = match (name, p.parent()) {
                    (Some(n), Some(dir)) => dir.join(n),
                    _ => p.to_path_buf(),
                };
                d = d.file_name(full.to_string_lossy());
            }
            None => {
                if let Some(n) = name {
                    d = d.file_name(n);
                }
            }
        }
        if self.kind == Kind::SaveFiles {
            d = d.save_files(self.files.clone());
        }
        let key = if self.app_id.is_empty() { "portal" } else { self.app_id.as_str() };
        d.remember(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mnemonics() {
        assert_eq!(strip_mnemonic("_Open"), "Open");
        assert_eq!(strip_mnemonic("Save__as"), "Save_as");
        assert_eq!(strip_mnemonic("&Save"), "Save");
    }
}
