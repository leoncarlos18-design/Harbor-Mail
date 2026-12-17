//! Connected mail accounts (Microsoft and Gmail): receiving over IMAP, sending over SMTP,
//! and Microsoft's sign-in code. Everything runs on background threads and reports back
//! through a channel, so the window never waits on the network.
//! Passwords and sign-in tokens live in Windows Credential Manager, never in the mailbox file.

use crate::data::{Account, Attachment, AuthKind};
use chrono::{Local, NaiveDateTime, TimeZone};
use mail_parser::MimeHeaders;
use std::sync::mpsc::{channel, Receiver, Sender};

const KEYRING_SERVICE: &str = "MailDesk";
const MS_SCOPE: &str = "offline_access https://outlook.office.com/IMAP.AccessAsUser.All https://outlook.office.com/SMTP.Send";
const MS_DEVICE_URL: &str = "https://login.microsoftonline.com/common/oauth2/v2.0/devicecode";
const MS_TOKEN_URL: &str = "https://login.microsoftonline.com/common/oauth2/v2.0/token";
/// How many of the newest messages a sync reads from each folder.
pub const SYNC_COUNT: u32 = 50;

pub fn save_secret(email: &str, secret: &str) -> Result<(), String> {
    keyring::Entry::new(KEYRING_SERVICE, email)
        .and_then(|e| e.set_password(secret))
        .map_err(|e| e.to_string())
}

pub fn load_secret(email: &str) -> Result<String, String> {
    keyring::Entry::new(KEYRING_SERVICE, email)
        .and_then(|e| e.get_password())
        .map_err(|_| "no saved password or sign-in; open Settings › Accounts and sign in again".to_string())
}

pub fn forget_secret(email: &str) {
    if let Ok(e) = keyring::Entry::new(KEYRING_SERVICE, email) {
        let _ = e.delete_credential();
    }
}

/// A message read from a server.
pub struct Fetched {
    pub sent_folder: bool,
    pub remote_id: String,
    pub from_name: String,
    pub from_addr: String,
    pub to: String,
    pub cc: String,
    pub subject: String,
    pub body: String,
    pub received: NaiveDateTime,
    pub seen: bool,
    pub attachments: Vec<Attachment>,
}

pub struct Outgoing {
    pub local_id: u64,
    pub from_name: String,
    pub to: String,
    pub cc: String,
    pub bcc: String,
    pub subject: String,
    pub body: String,
    pub attachments: Vec<Attachment>,
}

pub enum Reply {
    Synced { email: String, result: Result<Vec<Fetched>, String> },
    Sent { email: String, local_id: u64, result: Result<(), String> },
    DeviceCode { email: String, user_code: String, url: String },
    SignedIn { email: String, result: Result<(), String> },
}

pub struct Net {
    tx: Sender<Reply>,
    rx: Receiver<Reply>,
    pub busy: usize,
}

impl Default for Net {
    fn default() -> Self {
        let (tx, rx) = channel();
        Net { tx, rx, busy: 0 }
    }
}

impl Net {
    pub fn poll(&mut self) -> Vec<Reply> {
        let mut out = Vec::new();
        while let Ok(r) = self.rx.try_recv() {
            if !matches!(r, Reply::DeviceCode { .. }) {
                self.busy = self.busy.saturating_sub(1);
            }
            out.push(r);
        }
        out
    }

    pub fn sync(&mut self, acct: Account) {
        self.busy += 1;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = sync_account(&acct);
            let _ = tx.send(Reply::Synced { email: acct.email.clone(), result });
        });
    }

    pub fn send(&mut self, acct: Account, mail: Outgoing) {
        self.busy += 1;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let local_id = mail.local_id;
            let result = send_mail(&acct, &mail);
            let _ = tx.send(Reply::Sent { email: acct.email.clone(), local_id, result });
        });
    }

    /// Starts Microsoft's sign-in with a code; the person types the code at the shown address.
    pub fn microsoft_sign_in(&mut self, email: String, client_id: String) {
        self.busy += 1;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = device_flow(&email, &client_id, &tx);
            let _ = tx.send(Reply::SignedIn { email, result });
        });
    }
}

// ---------- Microsoft sign-in ----------

fn form_post(url: &str, form: &[(&str, &str)]) -> Result<serde_json::Value, String> {
    match ureq::post(url).send_form(form) {
        Ok(r) => r.into_json().map_err(|e| e.to_string()),
        Err(ureq::Error::Status(_, r)) => r.into_json().map_err(|e| e.to_string()),
        Err(e) => Err(e.to_string()),
    }
}

fn device_flow(email: &str, client_id: &str, tx: &Sender<Reply>) -> Result<(), String> {
    if client_id.trim().is_empty() {
        return Err("add the app ID from your Microsoft app registration first".into());
    }
    let start = form_post(MS_DEVICE_URL, &[("client_id", client_id.trim()), ("scope", MS_SCOPE)])?;
    if let Some(err) = start.get("error_description").and_then(|v| v.as_str()) {
        return Err(err.lines().next().unwrap_or(err).to_string());
    }
    let device_code = start["device_code"].as_str().ok_or("no sign-in code came back")?.to_string();
    let user_code = start["user_code"].as_str().unwrap_or("").to_string();
    let url = start["verification_uri"].as_str().unwrap_or("https://microsoft.com/devicelogin").to_string();
    let mut interval = start["interval"].as_u64().unwrap_or(5);
    let expires = start["expires_in"].as_u64().unwrap_or(900);
    let _ = tx.send(Reply::DeviceCode { email: email.to_string(), user_code, url });

    let began = std::time::Instant::now();
    while began.elapsed().as_secs() < expires {
        std::thread::sleep(std::time::Duration::from_secs(interval));
        let r = form_post(
            MS_TOKEN_URL,
            &[
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("client_id", client_id.trim()),
                ("device_code", &device_code),
            ],
        )?;
        if let Some(refresh) = r.get("refresh_token").and_then(|v| v.as_str()) {
            return save_secret(email, refresh);
        }
        match r.get("error").and_then(|v| v.as_str()) {
            Some("authorization_pending") => {}
            Some("slow_down") => interval += 5,
            Some(_) => {
                let d = r["error_description"].as_str().unwrap_or("sign-in failed");
                return Err(d.lines().next().unwrap_or(d).to_string());
            }
            None => return Err("unexpected answer from Microsoft".into()),
        }
    }
    Err("the sign-in code expired; try again".into())
}

/// A fresh Microsoft access token from the saved refresh token.
fn microsoft_access_token(acct: &Account) -> Result<String, String> {
    let refresh = load_secret(&acct.email)?;
    let r = form_post(
        MS_TOKEN_URL,
        &[
            ("grant_type", "refresh_token"),
            ("client_id", acct.client_id.trim()),
            ("refresh_token", &refresh),
            ("scope", MS_SCOPE),
        ],
    )?;
    if let Some(new_refresh) = r.get("refresh_token").and_then(|v| v.as_str()) {
        let _ = save_secret(&acct.email, new_refresh);
    }
    r.get("access_token")
        .and_then(|v| v.as_str())
        .map(String::from)
        .ok_or_else(|| r["error_description"].as_str().unwrap_or("sign-in expired; sign in again").lines().next().unwrap_or("").to_string())
}

/// The password, or for a Microsoft sign-in a fresh access token.
fn credential(acct: &Account) -> Result<String, String> {
    match acct.auth {
        AuthKind::Password => load_secret(&acct.email),
        AuthKind::OAuth => microsoft_access_token(acct),
    }
}

// ---------- receiving ----------

struct XOAuth2 {
    user: String,
    token: String,
}

impl imap::Authenticator for XOAuth2 {
    type Response = String;
    fn process(&self, _: &[u8]) -> Self::Response {
        format!("user={}\x01auth=Bearer {}\x01\x01", self.user, self.token)
    }
}

fn plain_error(e: impl std::fmt::Display) -> String {
    let s = e.to_string();
    if s.contains("AUTHENTICATE") || s.contains("LOGIN") || s.to_lowercase().contains("auth") {
        format!("the server didn't accept the sign-in ({s})")
    } else {
        s
    }
}

fn sync_account(acct: &Account) -> Result<Vec<Fetched>, String> {
    let secret = credential(acct)?;
    let tls = native_tls::TlsConnector::builder().build().map_err(plain_error)?;
    let client = imap::connect((acct.imap_host.as_str(), acct.imap_port), acct.imap_host.as_str(), &tls)
        .map_err(|e| format!("couldn't reach {} ({e})", acct.imap_host))?;
    let mut session = match acct.auth {
        AuthKind::Password => client.login(&acct.email, &secret).map_err(|e| plain_error(e.0))?,
        AuthKind::OAuth => client
            .authenticate("XOAUTH2", &XOAuth2 { user: acct.email.clone(), token: secret })
            .map_err(|e| plain_error(e.0))?,
    };

    let mut folders = vec![("INBOX".to_string(), false)];
    if let Ok(names) = session.list(None, Some("*")) {
        let sent = names.iter().find(|n| {
            n.attributes().iter().any(|a| matches!(a, imap::types::NameAttribute::Custom(c) if c.eq_ignore_ascii_case("\\Sent")))
        });
        let sent = sent.or_else(|| names.iter().find(|n| {
            let l = n.name().to_lowercase();
            l == "sent" || l == "sent items" || l.ends_with("/sent mail")
        }));
        if let Some(n) = sent {
            folders.push((n.name().to_string(), true));
        }
    }

    let mut out = Vec::new();
    for (name, is_sent) in folders {
        let mailbox = match session.examine(&name) {
            Ok(m) => m,
            Err(_) => continue,
        };
        if mailbox.exists == 0 {
            continue;
        }
        let first = mailbox.exists.saturating_sub(SYNC_COUNT - 1).max(1);
        let fetches = session
            .fetch(format!("{first}:{}", mailbox.exists), "(FLAGS BODY.PEEK[])")
            .map_err(plain_error)?;
        for f in fetches.iter() {
            let Some(raw) = f.body() else { continue };
            let seen = f.flags().iter().any(|fl| matches!(fl, imap::types::Flag::Seen));
            if let Some(m) = parse(raw, is_sent, seen) {
                out.push(m);
            }
        }
    }
    let _ = session.logout();
    Ok(out)
}

fn addr_list(a: Option<&mail_parser::Address>) -> String {
    let Some(a) = a else { return String::new() };
    let mut v = Vec::new();
    match a {
        mail_parser::Address::List(list) => {
            for x in list {
                if let Some(e) = x.address() {
                    v.push(e.to_string());
                }
            }
        }
        mail_parser::Address::Group(groups) => {
            for g in groups {
                for x in &g.addresses {
                    if let Some(e) = x.address() {
                        v.push(e.to_string());
                    }
                }
            }
        }
    }
    v.join("; ")
}

fn strip_html(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">")
}

fn parse(raw: &[u8], sent_folder: bool, seen: bool) -> Option<Fetched> {
    let msg = mail_parser::MessageParser::default().parse(raw)?;
    let from = msg.from().and_then(|a| a.first());
    let from_addr = from.and_then(|a| a.address()).unwrap_or("").to_string();
    let from_name = from.and_then(|a| a.name()).map(String::from).unwrap_or_else(|| from_addr.clone());
    let received = msg
        .date()
        .and_then(|d| Local.timestamp_opt(d.to_timestamp(), 0).single())
        .map(|d| d.naive_local())
        .unwrap_or_else(|| Local::now().naive_local());
    let body = msg
        .body_text(0)
        .map(|b| b.to_string())
        .or_else(|| msg.body_html(0).map(|h| strip_html(&h)))
        .unwrap_or_default();
    let attachments = msg
        .attachments()
        .map(|a| Attachment {
            name: a.attachment_name().unwrap_or("attachment").to_string(),
            size: a.len() as u64,
            path: String::new(),
        })
        .collect();
    Some(Fetched {
        sent_folder,
        remote_id: msg.message_id().map(String::from).unwrap_or_else(|| format!("{}-{}", received, msg.subject().unwrap_or(""))),
        from_name,
        from_addr,
        to: addr_list(msg.to()),
        cc: addr_list(msg.cc()),
        subject: msg.subject().unwrap_or("").to_string(),
        body: body.trim().to_string(),
        received,
        seen,
        attachments,
    })
}

// ---------- sending ----------

fn mailboxes(list: &str) -> Vec<lettre::message::Mailbox> {
    list.split([',', ';'])
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .filter_map(|a| a.parse().ok())
        .collect()
}

fn send_mail(acct: &Account, mail: &Outgoing) -> Result<(), String> {
    use lettre::message::{header::ContentType, Attachment as Part, MultiPart, SinglePart};
    use lettre::transport::smtp::authentication::{Credentials, Mechanism};
    use lettre::Transport;

    let from: lettre::message::Mailbox = format!("{} <{}>", mail.from_name, acct.email)
        .parse()
        .or_else(|_| acct.email.parse())
        .map_err(|e| format!("your address doesn't look right ({e})"))?;
    let mut b = lettre::Message::builder().from(from).subject(mail.subject.clone());
    for m in mailboxes(&mail.to) {
        b = b.to(m);
    }
    for m in mailboxes(&mail.cc) {
        b = b.cc(m);
    }
    for m in mailboxes(&mail.bcc) {
        b = b.bcc(m);
    }
    let text = SinglePart::plain(mail.body.clone());
    let email = if mail.attachments.iter().any(|a| !a.path.is_empty()) {
        let mut parts = MultiPart::mixed().singlepart(text);
        for a in mail.attachments.iter().filter(|a| !a.path.is_empty()) {
            let bytes = std::fs::read(&a.path).map_err(|e| format!("couldn't read {} ({e})", a.name))?;
            parts = parts.singlepart(Part::new(a.name.clone()).body(bytes, ContentType::parse("application/octet-stream").unwrap()));
        }
        b.multipart(parts)
    } else {
        b.singlepart(text)
    }
    .map_err(|e| format!("couldn't build the message ({e})"))?;

    let secret = credential(acct)?;
    let (mech, creds) = match acct.auth {
        AuthKind::Password => (vec![Mechanism::Plain, Mechanism::Login], Credentials::new(acct.email.clone(), secret)),
        AuthKind::OAuth => (vec![Mechanism::Xoauth2], Credentials::new(acct.email.clone(), secret)),
    };
    let builder = if acct.smtp_port == 465 {
        lettre::SmtpTransport::relay(&acct.smtp_host)
    } else {
        lettre::SmtpTransport::starttls_relay(&acct.smtp_host)
    }
    .map_err(|e| e.to_string())?;
    let mailer = builder.port(acct.smtp_port).credentials(creds).authentication(mech).build();
    mailer.send(&email).map(|_| ()).map_err(plain_error)
}
