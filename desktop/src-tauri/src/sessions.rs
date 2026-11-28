use crate::{chat::Outcome, write_json};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{fs, path::Path};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Destination {
    pub endpoint: String,
    pub local_only: bool,
}

#[derive(Clone, Serialize, Deserialize)]
struct Session {
    id: u32,
    title: String,
    destination: Option<Destination>,
    messages: Vec<Value>,
}

#[derive(Serialize)]
pub struct SessionView<'a> {
    active: u32,
    sessions: Vec<SessionSummary<'a>>,
    messages: &'a [Value],
}

#[derive(Serialize)]
struct SessionSummary<'a> {
    id: u32,
    title: &'a str,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Sessions {
    version: u8,
    next_id: u32,
    active: u32,
    sessions: Vec<Session>,
    #[serde(skip)]
    pub running: Option<u32>,
}

impl Sessions {
    pub fn load(path: &Path) -> Outcome<Self> {
        match fs::read(path) {
            Ok(bytes) => {
                let data: Self = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                if data.version != 1
                    || !data
                        .sessions
                        .iter()
                        .any(|session| session.id == data.active)
                    || data
                        .sessions
                        .iter()
                        .any(|session| session.id >= data.next_id)
                {
                    return Err("Tệp phiên chat không hợp lệ hoặc dùng phiên bản khác.".into());
                }
                Ok(data)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let mut data = Self {
                    version: 1,
                    next_id: 1,
                    active: 0,
                    sessions: vec![],
                    running: None,
                };
                data.create()?;
                fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
                write_json(path, &data)?;
                Ok(data)
            }
            Err(error) => Err(error.to_string()),
        }
    }

    pub fn update(
        &mut self,
        path: &Path,
        edit: impl FnOnce(&mut Self) -> Outcome<()>,
    ) -> Outcome<()> {
        // ponytail: Store the default workspace atomically in one file. Split by session if histories grow large.
        let mut updated = self.clone();
        edit(&mut updated)?;
        write_json(path, &updated)?;
        *self = updated;
        Ok(())
    }

    pub fn view(&self) -> SessionView<'_> {
        SessionView {
            active: self.active,
            sessions: self
                .sessions
                .iter()
                .rev()
                .map(|s| SessionSummary {
                    id: s.id,
                    title: &s.title,
                })
                .collect(),
            messages: &self.session(self.active).unwrap().messages,
        }
    }

    pub fn create(&mut self) -> Outcome<()> {
        let id = self.next_id;
        self.next_id = id.checked_add(1).ok_or("Đã hết mã phiên chat.")?;
        self.sessions.push(Session {
            id,
            title: format!("Cuộc trò chuyện {id}"),
            destination: None,
            messages: vec![],
        });
        self.active = id;
        Ok(())
    }

    pub fn open(&mut self, id: u32) -> Outcome<()> {
        self.session(id)?;
        self.active = id;
        Ok(())
    }

    pub fn active_info(&self) -> (u32, String) {
        let title = self
            .sessions
            .iter()
            .find(|s| s.id == self.active)
            .map(|s| s.title.clone())
            .unwrap_or_default();
        (self.active, title)
    }

    pub fn rename(&mut self, id: u32, title: String) -> Outcome<()> {
        self.session(id)?;
        let title = title.trim();
        if title.is_empty() || title.chars().count() > 80 {
            return Err("Tên phiên cần từ 1 đến 80 ký tự.".into());
        }
        self.sessions.iter_mut().find(|s| s.id == id).unwrap().title = title.into();
        Ok(())
    }

    pub fn delete(&mut self, id: u32) -> Outcome<()> {
        self.session(id)?;
        if self.running == Some(id) {
            return Err("Đợi lượt chat của phiên này kết thúc.".into());
        }
        self.sessions.retain(|session| session.id != id);
        if self.active == id {
            match self.sessions.last() {
                Some(session) => self.active = session.id,
                None => self.create()?,
            }
        }
        Ok(())
    }

    fn session(&self, id: u32) -> Outcome<&Session> {
        self.sessions
            .iter()
            .find(|s| s.id == id)
            .ok_or_else(|| "Không tìm thấy phiên chat.".into())
    }

    pub fn history(&self, id: u32, destination: &Destination) -> Outcome<Vec<Value>> {
        let session = self.session(id)?;
        if session
            .destination
            .as_ref()
            .is_some_and(|saved| saved != destination)
        {
            return Err("Kết nối của phiên đã thay đổi. Hãy tạo phiên mới để chat.".into());
        }
        Ok(session.messages.clone())
    }

    pub fn record(
        &mut self,
        id: u32,
        destination: &Destination,
        messages: &[Value],
    ) -> Outcome<()> {
        let session = self
            .sessions
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or("Không tìm thấy phiên chat.")?;
        session.destination = Some(destination.clone());
        session.messages.extend_from_slice(messages);
        if session.title == format!("Cuộc trò chuyện {}", session.id) {
            if let Some(auto) = derive_session_title(&session.messages) {
                session.title = auto;
            }
        }
        Ok(())
    }
}

fn derive_session_title(messages: &[Value]) -> Option<String> {
    for msg in messages {
        if msg["role"].as_str() != Some("user") {
            continue;
        }
        let raw = if let Some(s) = msg["content"].as_str() {
            s.to_owned()
        } else if let Some(parts) = msg["content"].as_array() {
            parts
                .iter()
                .filter_map(|p| p["text"].as_str())
                .collect::<Vec<_>>()
                .join(" ")
        } else {
            continue;
        };
        let cleaned = raw
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if cleaned.is_empty() {
            continue;
        }
        let chars: Vec<char> = cleaned.chars().collect();
        let title = if chars.len() > 44 {
            format!("{}…", chars[..43].iter().collect::<String>().trim_end())
        } else {
            cleaned
        };
        return Some(title);
    }
    None
}
