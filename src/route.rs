//! Start-up links: which module to open and which folder/message, following the
//! route table and deep-link query names described in MECHANICS.md.

use crate::data::Folder;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Module {
    Mail,
    Calendar,
    People,
}

#[derive(Default, Debug)]
pub struct StartLink {
    pub module: Option<Module>,
    pub folder: Option<Folder>,
    pub item_id: Option<u64>,
    pub focused_filter: Option<bool>,
}

/// Name of the module a path belongs to; paths outside the table are "Other".
pub fn module_name(path: &str) -> &'static str {
    const TABLE: [(&str, &str); 5] = [
        ("/mail/", "Mail"),
        ("/calendar/", "Calendar"),
        ("/hosted/semanticoverview/", "Copilot"),
        ("/support/inappdiagnostics", "Support"),
        ("about:blank", "Blank"),
    ];
    let lower = path.to_ascii_lowercase();
    TABLE
        .iter()
        .find(|(p, _)| lower.contains(p))
        .map(|(_, n)| *n)
        .unwrap_or("Other")
}

/// Parses a link such as `/mail/?folderId=inbox&itemId=3&focusedViewFilter=1`.
pub fn parse(link: &str) -> StartLink {
    let mut out = StartLink::default();
    out.module = match module_name(link) {
        "Mail" => Some(Module::Mail),
        "Calendar" => Some(Module::Calendar),
        _ => None,
    };
    let query = link.split_once('?').map(|(_, q)| q).unwrap_or("");
    for pair in query.split('&') {
        let Some((k, v)) = pair.split_once('=') else { continue };
        match k {
            "moduleName" => {
                out.module = match v.to_ascii_lowercase().as_str() {
                    "mail" => Some(Module::Mail),
                    "calendar" => Some(Module::Calendar),
                    "people" => Some(Module::People),
                    _ => out.module,
                }
            }
            "folderId" => out.folder = Folder::from_id(v),
            "itemId" => out.item_id = v.parse().ok(),
            "focusedViewFilter" => out.focused_filter = Some(v != "0" && v != "other"),
            _ => {}
        }
    }
    out
}
