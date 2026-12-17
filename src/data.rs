//! Mailbox model: folders, messages, calendar events, contacts, settings and the saved store.

use chrono::{Duration, Local, NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Hash)]
pub enum Folder {
    Inbox,
    Drafts,
    Sent,
    Deleted,
    Junk,
    Archive,
}

impl Folder {
    pub const ALL: [Folder; 6] = [
        Folder::Inbox,
        Folder::Drafts,
        Folder::Sent,
        Folder::Deleted,
        Folder::Junk,
        Folder::Archive,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Folder::Inbox => "Inbox",
            Folder::Drafts => "Drafts",
            Folder::Sent => "Sent Items",
            Folder::Deleted => "Deleted Items",
            Folder::Junk => "Junk Email",
            Folder::Archive => "Archive",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Folder::Inbox => "📥",
            Folder::Drafts => "✏",
            Folder::Sent => "📤",
            Folder::Deleted => "🗑",
            Folder::Junk => "⚠",
            Folder::Archive => "🗄",
        }
    }

    /// Folder ids used by deep links (`folderId=`).
    pub fn from_id(id: &str) -> Option<Folder> {
        match id.to_ascii_lowercase().as_str() {
            "inbox" => Some(Folder::Inbox),
            "drafts" => Some(Folder::Drafts),
            "sentitems" | "sent" => Some(Folder::Sent),
            "deleteditems" | "deleted" => Some(Folder::Deleted),
            "junkemail" | "junk" => Some(Folder::Junk),
            "archive" => Some(Folder::Archive),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Attachment {
    pub name: String,
    pub size: u64,
    pub path: String,
}

pub fn size_text(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{} KB", bytes / 1024)
    } else {
        format!("{bytes} B")
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Message {
    pub id: u64,
    pub folder: Folder,
    pub focused: bool,
    pub from_name: String,
    pub from_addr: String,
    pub to: String,
    pub cc: String,
    #[serde(default)]
    pub bcc: String,
    pub subject: String,
    pub body: String,
    pub received: NaiveDateTime,
    pub read: bool,
    pub flagged: bool,
    pub pinned: bool,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    /// Address of the connected account this came from; empty for mail kept only here.
    #[serde(default)]
    pub account: String,
    /// The server's id for it (Message-ID), so a sync doesn't add it twice.
    #[serde(default)]
    pub remote_id: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Provider {
    Microsoft,
    Gmail,
    Other,
}

impl Provider {
    pub fn label(self) -> &'static str {
        match self {
            Provider::Microsoft => "Microsoft (Outlook.com, Hotmail, Live, Microsoft 365)",
            Provider::Gmail => "Gmail",
            Provider::Other => "Other (IMAP)",
        }
    }
    pub fn kind(self) -> &'static str {
        match self {
            Provider::Microsoft => "OFFICE365",
            Provider::Gmail => "GOOGLE",
            Provider::Other => "IMAP",
        }
    }
    /// IMAP host/port and SMTP host/port for the provider.
    pub fn servers(self) -> (&'static str, u16, &'static str, u16) {
        match self {
            Provider::Microsoft => ("outlook.office365.com", 993, "smtp-mail.outlook.com", 587),
            Provider::Gmail => ("imap.gmail.com", 993, "smtp.gmail.com", 465),
            Provider::Other => ("", 993, "", 465),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum AuthKind {
    /// Password or app password kept in Windows Credential Manager.
    Password,
    /// Microsoft sign-in code; the refresh token is kept in Windows Credential Manager.
    OAuth,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Account {
    pub email: String,
    pub name: String,
    pub provider: Provider,
    pub auth: AuthKind,
    pub imap_host: String,
    pub imap_port: u16,
    pub smtp_host: String,
    pub smtp_port: u16,
    #[serde(default)]
    pub client_id: String,
    #[serde(default)]
    pub last_sync: Option<NaiveDateTime>,
    #[serde(default)]
    pub status: String,
}

impl Message {
    pub fn preview(&self) -> String {
        let one_line: String = self
            .body
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        one_line.chars().take(90).collect()
    }

    /// Subject without any number of leading RE:/FW:/FWD: markers, lower-cased.
    pub fn topic(&self) -> String {
        let mut s = self.subject.trim().to_lowercase();
        loop {
            let before = s.clone();
            for p in ["re:", "fw:", "fwd:"] {
                if let Some(r) = s.strip_prefix(p) {
                    s = r.trim_start().to_string();
                }
            }
            if s == before {
                return s;
            }
        }
    }

    pub fn size(&self) -> u64 {
        (self.subject.len() + self.body.len() + self.to.len() + self.cc.len() + 400) as u64
            + self.attachments.iter().map(|a| a.size).sum::<u64>()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    pub id: u64,
    pub title: String,
    pub date: NaiveDate,
    pub start: String,
    pub end: String,
    pub location: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Contact {
    pub id: u64,
    pub first: String,
    pub last: String,
    pub email: String,
    pub phone: String,
    pub company: String,
    pub notes: String,
    #[serde(default)]
    pub favorite: bool,
}

impl Contact {
    pub fn display(&self, last_first: bool) -> String {
        let (f, l) = (self.first.trim(), self.last.trim());
        match (f.is_empty(), l.is_empty()) {
            (true, true) => self.email.clone(),
            (false, true) => f.to_string(),
            (true, false) => l.to_string(),
            _ if last_first => format!("{l}, {f}"),
            _ => format!("{f} {l}"),
        }
    }
}

/// Account kinds the original knows (its `MailboxTypeHint` list).
pub const ACCOUNT_KINDS: [&str; 9] = [
    "OFFICE365",
    "OUTLOOKDOTCOM",
    "GOOGLE",
    "YAHOO",
    "ICLOUD",
    "IMAP",
    "POP3",
    "PSTFILE",
    "OTHER",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ThemeMode {
    Light,
    Dark,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Density {
    Compact,
    Cozy,
    Spacious,
}

impl Density {
    pub fn label(self) -> &'static str {
        match self {
            Density::Compact => "Compact",
            Density::Cozy => "Cozy",
            Density::Spacious => "Spacious",
        }
    }
    /// Height of one message row with the preview line shown.
    pub fn row_height(self) -> f32 {
        match self {
            Density::Compact => 62.0,
            Density::Cozy => 76.0,
            Density::Spacious => 88.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum TextSize {
    Small,
    Medium,
    Large,
}

impl TextSize {
    pub fn zoom(self) -> f32 {
        match self {
            TextSize::Small => 0.9,
            TextSize::Medium => 1.0,
            TextSize::Large => 1.1,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Grouping {
    Conversation,
    Branches,
    None,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum PanePosition {
    Right,
    Bottom,
    Hidden,
}

impl PanePosition {
    pub fn label(self) -> &'static str {
        match self {
            PanePosition::Right => "Show on the right",
            PanePosition::Bottom => "Show on the bottom",
            PanePosition::Hidden => "Hide reading pane",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum SortBy {
    Date,
    From,
    Subject,
}

impl SortBy {
    pub fn label(self) -> &'static str {
        match self {
            SortBy::Date => "Date",
            SortBy::From => "From",
            SortBy::Subject => "Subject",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum MarkRead {
    OnSelect,
    AfterDelay,
    Never,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum DateFormat {
    MonthFirst,
    DayFirst,
    YearFirst,
}

impl DateFormat {
    pub fn pattern(self) -> &'static str {
        match self {
            DateFormat::MonthFirst => "%-m/%-d/%Y",
            DateFormat::DayFirst => "%d/%m/%Y",
            DateFormat::YearFirst => "%Y-%m-%d",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum RuleField {
    From,
    Subject,
    Body,
}

impl RuleField {
    pub const ALL: [RuleField; 3] = [RuleField::From, RuleField::Subject, RuleField::Body];
    pub fn label(self) -> &'static str {
        match self {
            RuleField::From => "Sender contains",
            RuleField::Subject => "Subject contains",
            RuleField::Body => "Body contains",
        }
    }
    pub fn matches(self, m: &Message, needle: &str) -> bool {
        let n = needle.trim().to_lowercase();
        if n.is_empty() {
            return false;
        }
        match self {
            RuleField::From => {
                m.from_addr.to_lowercase().contains(&n) || m.from_name.to_lowercase().contains(&n)
            }
            RuleField::Subject => m.subject.to_lowercase().contains(&n),
            RuleField::Body => m.body.to_lowercase().contains(&n),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum RuleAction {
    MoveTo(Folder),
    MarkRead,
    Flag,
    ToOther,
    Pin,
}

impl RuleAction {
    pub fn label(self) -> String {
        match self {
            RuleAction::MoveTo(f) => format!("Move to {}", f.label()),
            RuleAction::MarkRead => "Mark as read".into(),
            RuleAction::Flag => "Flag it".into(),
            RuleAction::ToOther => "Move to Other".into(),
            RuleAction::Pin => "Pin it".into(),
        }
    }
    pub fn all() -> Vec<RuleAction> {
        let mut v: Vec<RuleAction> = Folder::ALL
            .iter()
            .filter(|f| **f != Folder::Drafts)
            .map(|f| RuleAction::MoveTo(*f))
            .collect();
        v.extend([RuleAction::MarkRead, RuleAction::Flag, RuleAction::ToOther, RuleAction::Pin]);
        v
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rule {
    pub name: String,
    pub field: RuleField,
    pub contains: String,
    pub action: RuleAction,
    pub enabled: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CondFormat {
    pub name: String,
    pub field: RuleField,
    pub contains: String,
    pub color: [u8; 3],
    pub enabled: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum SweepMode {
    DeleteAll,
    KeepLatest,
    OlderThan10Days,
}

impl SweepMode {
    pub const ALL: [SweepMode; 3] = [SweepMode::DeleteAll, SweepMode::KeepLatest, SweepMode::OlderThan10Days];
    pub fn label(self) -> &'static str {
        match self {
            SweepMode::DeleteAll => "Delete all messages",
            SweepMode::KeepLatest => "Keep only the latest message",
            SweepMode::OlderThan10Days => "Delete messages older than 10 days",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SweepRule {
    pub sender: String,
    pub mode: SweepMode,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct QuickStep {
    pub name: String,
    pub move_to: Option<Folder>,
    pub mark_read: bool,
    pub flag: bool,
    pub pin: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snippet {
    pub name: String,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SearchFolder {
    pub name: String,
    pub query: String,
    pub unread_only: bool,
    pub flagged_only: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Category {
    pub name: String,
    pub color: [u8; 3],
}

/// Ribbon actions that can be hidden on the Customize actions page.
pub const ACTIONS: [&str; 12] = [
    "Delete", "Archive", "Report", "Move to", "Sweep", "Reply", "Reply all", "Forward",
    "Read / Unread", "Flag", "Pin", "Categorize",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    // Appearance and language
    pub theme: ThemeMode,
    pub text_size: TextSize,
    pub date_format: DateFormat,
    pub clock_24h: bool,
    pub start_module: String,
    pub notify_desktop: bool,
    pub notify_sound: bool,
    // Message list
    pub density: Density,
    pub focused_inbox: bool,
    pub show_preview: bool,
    pub show_avatars: bool,
    pub sort: SortBy,
    pub grouping: Grouping,
    pub pane_whole_conversation: bool,
    pub show_deleted_in_conversation: bool,
    // Reading pane
    pub reading_pane: PanePosition,
    pub mark_read: MarkRead,
    pub mark_read_delay: u32,
    // Folder pane
    pub show_unread_counts: bool,
    pub show_favorites: bool,
    pub favorites: Vec<Folder>,
    // Compose
    pub auto_signature: bool,
    pub signature: String,
    pub always_show_bcc: bool,
    pub undo_send_secs: u32,
    pub templates: Vec<Snippet>,
    pub quick_parts: Vec<Snippet>,
    pub smart_suggestions: bool,
    pub attach_as_copy: bool,
    // Organizing
    pub rules: Vec<Rule>,
    pub cond_formats: Vec<CondFormat>,
    pub sweeps: Vec<SweepRule>,
    pub junk_filter: bool,
    pub blocked: Vec<String>,
    pub safe: Vec<String>,
    pub quick_steps: Vec<QuickStep>,
    pub search_folders: Vec<SearchFolder>,
    pub hidden_actions: Vec<String>,
    pub categories: Vec<Category>,
    // Handling
    pub empty_deleted_on_exit: bool,
    pub confirm_permanent_delete: bool,
    pub mark_read_on_delete: bool,
    pub auto_reply: bool,
    pub auto_reply_text: String,
    pub forwarding: bool,
    pub forward_to: String,
    pub forward_keep_copy: bool,
    pub ldap_server: String,
    pub sync_minutes: u32,
    // Calendar
    pub week_starts_monday: bool,
    pub show_week_numbers: bool,
    pub default_event_minutes: u32,
    // People
    pub people_last_first: bool,
    pub people_sort_last: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: ThemeMode::Light,
            text_size: TextSize::Medium,
            date_format: DateFormat::MonthFirst,
            clock_24h: false,
            start_module: "Mail".into(),
            notify_desktop: true,
            notify_sound: false,
            density: Density::Cozy,
            focused_inbox: true,
            show_preview: true,
            show_avatars: true,
            sort: SortBy::Date,
            grouping: Grouping::Conversation,
            pane_whole_conversation: true,
            show_deleted_in_conversation: false,
            reading_pane: PanePosition::Right,
            mark_read: MarkRead::OnSelect,
            mark_read_delay: 5,
            show_unread_counts: true,
            show_favorites: true,
            favorites: vec![Folder::Inbox, Folder::Sent, Folder::Drafts],
            auto_signature: false,
            signature: "Best regards,\nYou".into(),
            always_show_bcc: false,
            undo_send_secs: 5,
            templates: vec![
                Snippet { name: "Thanks".into(), text: "Thanks for your message. I'll get back to you shortly.".into() },
                Snippet { name: "Out of office".into(), text: "I'm out of the office this week and will reply when I'm back.".into() },
            ],
            quick_parts: vec![Snippet { name: "Address".into(), text: "123 Sample Street, Springfield".into() }],
            smart_suggestions: true,
            attach_as_copy: true,
            rules: vec![Rule {
                name: "Deals to Other".into(),
                field: RuleField::From,
                contains: "deals@".into(),
                action: RuleAction::ToOther,
                enabled: true,
            }],
            cond_formats: vec![CondFormat {
                name: "From Dana".into(),
                field: RuleField::From,
                contains: "dana".into(),
                color: [0xC2, 0x39, 0xB3],
                enabled: false,
            }],
            sweeps: Vec::new(),
            junk_filter: true,
            blocked: vec!["win@example.net".into()],
            safe: Vec::new(),
            quick_steps: vec![
                QuickStep { name: "Done".into(), move_to: Some(Folder::Archive), mark_read: true, flag: false, pin: false },
                QuickStep { name: "Follow up".into(), move_to: None, mark_read: false, flag: true, pin: true },
            ],
            search_folders: vec![SearchFolder {
                name: "Unread mail".into(),
                query: String::new(),
                unread_only: true,
                flagged_only: false,
            }],
            hidden_actions: Vec::new(),
            categories: vec![
                Category { name: "Red category".into(), color: [0xD1, 0x34, 0x38] },
                Category { name: "Blue category".into(), color: [0x00, 0x78, 0xD4] },
                Category { name: "Green category".into(), color: [0x10, 0x7C, 0x10] },
                Category { name: "Yellow category".into(), color: [0xC1, 0x9C, 0x00] },
            ],
            empty_deleted_on_exit: false,
            confirm_permanent_delete: true,
            mark_read_on_delete: false,
            auto_reply: false,
            auto_reply_text: "Thanks for your email. I'm away and will reply when I'm back.".into(),
            forwarding: false,
            forward_to: String::new(),
            forward_keep_copy: true,
            ldap_server: String::new(),
            sync_minutes: 15,
            week_starts_monday: false,
            show_week_numbers: false,
            default_event_minutes: 30,
            people_last_first: false,
            people_sort_last: false,
        }
    }
}

impl Settings {
    pub fn time(&self, t: chrono::NaiveTime) -> String {
        if self.clock_24h {
            t.format("%H:%M").to_string()
        } else {
            t.format("%-I:%M %p").to_string()
        }
    }

    /// Shows a stored "HH:MM" time in the chosen clock.
    pub fn hhmm(&self, s: &str) -> String {
        chrono::NaiveTime::parse_from_str(s, "%H:%M")
            .map(|t| self.time(t))
            .unwrap_or_else(|_| s.to_string())
    }

    pub fn date(&self, d: NaiveDate) -> String {
        d.format(self.date_format.pattern()).to_string()
    }

    pub fn action_shown(&self, name: &str) -> bool {
        !self.hidden_actions.iter().any(|h| h == name)
    }

    pub fn category_color(&self, name: &str) -> [u8; 3] {
        self.categories
            .iter()
            .find(|c| c.name == name)
            .map(|c| c.color)
            .unwrap_or([0x8A, 0x8A, 0x8A])
    }

    fn sender_listed(list: &[String], m: &Message) -> bool {
        let addr = m.from_addr.to_lowercase();
        list.iter().any(|b| {
            let b = b.trim().to_lowercase();
            !b.is_empty() && (addr == b || (b.starts_with('@') && addr.ends_with(&b)) || addr.ends_with(&format!("@{b}")))
        })
    }

    pub fn is_blocked(&self, m: &Message) -> bool {
        self.junk_filter && Self::sender_listed(&self.blocked, m) && !Self::sender_listed(&self.safe, m)
    }

    pub fn is_safe(&self, m: &Message) -> bool {
        Self::sender_listed(&self.safe, m)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Store {
    pub account_name: String,
    pub account_addr: String,
    pub account_kind: String,
    pub next_id: u64,
    pub messages: Vec<Message>,
    pub events: Vec<Event>,
    #[serde(default)]
    pub settings: Settings,
    #[serde(default)]
    pub contacts: Vec<Contact>,
    #[serde(default)]
    pub accounts: Vec<Account>,
}

impl Store {
    pub fn path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("MailDesk").join("mailbox.json")
    }

    pub fn default_export_path() -> PathBuf {
        let base = std::env::var_os("USERPROFILE")
            .map(|p| PathBuf::from(p).join("Documents"))
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("MailDesk-export.json")
    }

    pub fn load_or_sample() -> Store {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_else(Store::sample)
    }

    pub fn save(&self) {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }

    pub fn export_to(&self, path: &std::path::Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| e.to_string())
    }

    pub fn import_from(path: &std::path::Path) -> Result<Store, String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| format!("not a mailbox file ({e})"))
    }

    pub fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    pub fn unread(&self, folder: Folder) -> usize {
        self.messages
            .iter()
            .filter(|m| m.folder == folder && !m.read)
            .count()
    }

    pub fn get(&self, id: u64) -> Option<&Message> {
        self.messages.iter().find(|m| m.id == id)
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Message> {
        self.messages.iter_mut().find(|m| m.id == id)
    }

    pub fn outgoing(&mut self, folder: Folder) -> Message {
        Message {
            id: self.new_id(),
            folder,
            focused: true,
            from_name: self.account_name.clone(),
            from_addr: self.account_addr.clone(),
            to: String::new(),
            cc: String::new(),
            bcc: String::new(),
            subject: String::new(),
            body: String::new(),
            received: Local::now().naive_local(),
            read: true,
            flagged: false,
            pinned: false,
            categories: Vec::new(),
            attachments: Vec::new(),
            account: String::new(),
            remote_id: String::new(),
        }
    }

    /// Runs the junk filter and the enabled rules on one message. Returns rule names that fired.
    pub fn apply_rules(&mut self, id: u64) -> Vec<String> {
        let settings = self.settings.clone();
        let mut fired = Vec::new();
        let Some(m) = self.get_mut(id) else { return fired };
        if m.folder != Folder::Inbox {
            return fired;
        }
        if settings.is_blocked(m) {
            m.folder = Folder::Junk;
            fired.push("Blocked sender".into());
            return fired;
        }
        for r in settings.rules.iter().filter(|r| r.enabled) {
            if !r.field.matches(m, &r.contains) {
                continue;
            }
            match r.action {
                RuleAction::MoveTo(f) => m.folder = f,
                RuleAction::MarkRead => m.read = true,
                RuleAction::Flag => m.flagged = true,
                RuleAction::ToOther => m.focused = false,
                RuleAction::Pin => m.pinned = true,
            }
            fired.push(r.name.clone());
        }
        fired
    }

    /// Applies the saved sweep rules; returns how many messages were swept.
    pub fn run_sweeps(&mut self) -> usize {
        let sweeps = self.settings.sweeps.clone();
        let now = Local::now().naive_local();
        let mut n = 0;
        for s in sweeps {
            let sender = s.sender.to_lowercase();
            let mut ids: Vec<(u64, NaiveDateTime)> = self
                .messages
                .iter()
                .filter(|m| m.folder == Folder::Inbox && m.from_addr.to_lowercase() == sender)
                .map(|m| (m.id, m.received))
                .collect();
            ids.sort_by(|a, b| b.1.cmp(&a.1));
            let doomed: Vec<u64> = match s.mode {
                SweepMode::DeleteAll => ids.iter().map(|x| x.0).collect(),
                SweepMode::KeepLatest => ids.iter().skip(1).map(|x| x.0).collect(),
                SweepMode::OlderThan10Days => ids
                    .iter()
                    .filter(|x| (now - x.1).num_days() > 10)
                    .map(|x| x.0)
                    .collect(),
            };
            for id in doomed {
                if let Some(m) = self.get_mut(id) {
                    m.folder = Folder::Deleted;
                    n += 1;
                }
            }
        }
        n
    }

    pub fn contact_for(&self, addr: &str) -> Option<&Contact> {
        let a = addr.trim().to_lowercase();
        self.contacts.iter().find(|c| c.email.to_lowercase() == a)
    }

    /// Sample mailbox so the app has something to show on first start.
    pub fn sample() -> Store {
        let now = Local::now().naive_local();
        let today = now.date();
        let at = |days: i64, h: u32, m: u32| {
            (today - Duration::days(days)).and_hms_opt(h, m, 0).unwrap()
        };
        let me = "you@example.com";
        let mut id = 0u64;
        let mut msg = |folder: Folder,
                       focused: bool,
                       from_name: &str,
                       from_addr: &str,
                       subject: &str,
                       body: &str,
                       received: NaiveDateTime,
                       read: bool| {
            id += 1;
            Message {
                id,
                folder,
                focused,
                from_name: from_name.into(),
                from_addr: from_addr.into(),
                to: me.into(),
                cc: String::new(),
                bcc: String::new(),
                subject: subject.into(),
                body: body.into(),
                received,
                read,
                flagged: false,
                pinned: false,
                categories: Vec::new(),
                attachments: Vec::new(),
                account: String::new(),
                remote_id: String::new(),
            }
        };
        let mut messages = vec![
            msg(Folder::Inbox, true, "Dana Whitfield", "dana@example.com", "Project kickoff on Thursday",
                "Hi,\n\nThanks for joining the kickoff. I've attached the agenda draft below; let me know if anything is missing.\n\n1. Goals for the quarter\n2. Team roles\n3. Timeline and milestones\n\nSee you Thursday at 10.\n\nDana",
                at(0, 9, 42), false),
            msg(Folder::Inbox, true, "Sam Okafor", "sam@example.com", "Re: Budget numbers",
                "The updated numbers look good to me. One question about the travel line: is that per person or for the whole team?\n\nSam",
                at(0, 8, 15), false),
            msg(Folder::Inbox, true, "Priya Raman", "priya@example.com", "Lunch next week?",
                "Hey! It's been a while. Are you free for lunch sometime next week? Tuesday or Wednesday works best for me.\n\nPriya",
                at(1, 16, 3), true),
            msg(Folder::Inbox, true, "Marco Bellini", "marco@example.com", "Design review notes",
                "Here are my notes from today's review.\n\n- The navigation feels clear.\n- Colors on the settings page need more contrast.\n- Let's test the new list layout with a few people.\n\nMarco",
                at(1, 11, 27), true),
            msg(Folder::Inbox, true, "Helen Cho", "helen@example.com", "Contract signed",
                "Good news: the contract came back signed this morning. I'll file it and send copies to everyone.\n\nHelen",
                at(3, 14, 50), true),
            msg(Folder::Inbox, true, "Team Calendar", "calendar@example.com", "Reminder: quarterly planning",
                "This is a reminder that quarterly planning starts on Monday at 9:00. Please bring your team's priorities.",
                at(6, 7, 0), true),
            msg(Folder::Inbox, false, "Weekly Digest", "digest@example.com", "Your weekly summary",
                "Here's what happened this week: 12 new posts, 3 events near you and 5 updates from people you follow.",
                at(0, 6, 30), false),
            msg(Folder::Inbox, false, "Shop Updates", "news@example.com", "Winter sale starts now",
                "Save up to 40% on selected items this week only. Browse the full catalogue online.",
                at(2, 12, 0), true),
            msg(Folder::Inbox, false, "Travel Deals", "deals@example.com", "Fares for spring trips",
                "New fares are out for spring. Book early to get the best seats.",
                at(9, 10, 0), true),
            msg(Folder::Sent, true, "You", me, "Re: Project kickoff on Thursday",
                "Thanks Dana, the agenda looks great. I'll prepare the timeline section.",
                at(0, 10, 5), true),
            msg(Folder::Drafts, true, "You", me, "Notes for Monday",
                "Points to raise:\n- hiring plan\n- office move",
                at(1, 18, 20), true),
            msg(Folder::Junk, true, "Prize Center", "win@example.net", "You may have won!",
                "Click here to claim your prize.", at(4, 3, 12), false),
            msg(Folder::Archive, true, "Alex Moreno", "alex@example.com", "Old trip photos",
                "Found these from last summer. Good times!", at(40, 19, 0), true),
            msg(Folder::Inbox, true, "Sam Okafor", "sam@example.com", "Budget numbers",
                "Hi,\n\nHere are the first budget numbers for next quarter. Could you check the travel line?\n\nSam",
                at(2, 9, 10), true),
            msg(Folder::Sent, true, "You", me, "Re: Budget numbers",
                "Thanks Sam. I updated the travel line and the totals, please have another look.",
                at(1, 15, 40), true),
        ];
        messages[1].flagged = true;
        messages[9].to = "dana@example.com".into();
        messages[10].to = "team@example.com".into();
        messages[14].to = "sam@example.com".into();
        messages[0].categories = vec!["Blue category".into()];
        messages[0].attachments = vec![Attachment { name: "Agenda draft.docx".into(), size: 48_213, path: String::new() }];
        let next = id + 100;

        let ev = |id: u64, d: i64, title: &str, start: &str, end: &str, loc: &str| Event {
            id: 1000 + id,
            title: title.into(),
            date: today + Duration::days(d),
            start: start.into(),
            end: end.into(),
            location: loc.into(),
        };
        let events = vec![
            ev(1, 0, "Team stand-up", "09:30", "09:45", "Online"),
            ev(2, 0, "Lunch with Priya", "12:30", "13:30", "Corner café"),
            ev(3, 2, "Project kickoff", "10:00", "11:00", "Room 4"),
            ev(4, 5, "Quarterly planning", "09:00", "12:00", "Main hall"),
            ev(5, -3, "Dentist", "15:00", "15:45", ""),
            ev(6, 9, "Design review", "14:00", "15:00", "Room 2"),
        ];

        let person = |id: u64, first: &str, last: &str, email: &str, phone: &str, company: &str| Contact {
            id: 3000 + id,
            first: first.into(),
            last: last.into(),
            email: email.into(),
            phone: phone.into(),
            company: company.into(),
            notes: String::new(),
            favorite: false,
        };
        let mut contacts = vec![
            person(1, "Dana", "Whitfield", "dana@example.com", "555-0101", "Northwind"),
            person(2, "Sam", "Okafor", "sam@example.com", "555-0102", "Northwind"),
            person(3, "Priya", "Raman", "priya@example.com", "555-0103", ""),
            person(4, "Marco", "Bellini", "marco@example.com", "", "Studio Nine"),
            person(5, "Helen", "Cho", "helen@example.com", "555-0105", "Legal"),
            person(6, "Alex", "Moreno", "alex@example.com", "", ""),
        ];
        contacts[0].favorite = true;

        Store {
            account_name: "You".into(),
            account_addr: me.into(),
            account_kind: "OUTLOOKDOTCOM".into(),
            next_id: next.max(5000),
            messages,
            events,
            settings: Settings::default(),
            contacts,
            accounts: Vec::new(),
        }
    }
}

/// How a message's time is shown in the list.
pub fn list_time(t: NaiveDateTime, now: NaiveDateTime, s: &Settings) -> String {
    let days = (now.date() - t.date()).num_days();
    if days == 0 {
        s.time(t.time())
    } else if (1..7).contains(&days) {
        format!("{} {}", t.format("%a"), s.time(t.time()))
    } else {
        s.date(t.date())
    }
}

/// Group heading for the message list.
pub fn group_label(t: NaiveDateTime, now: NaiveDateTime) -> &'static str {
    let days = (now.date() - t.date()).num_days();
    match days {
        i64::MIN..=0 => "Today",
        1 => "Yesterday",
        2..=6 => "This week",
        7..=13 => "Last week",
        _ => "Older",
    }
}
