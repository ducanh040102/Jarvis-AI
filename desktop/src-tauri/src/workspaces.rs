use crate::{
    chat::{self, Outcome},
    read_json,
    sessions::Sessions,
    write_json, Settings, TOOLS,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

pub const DEFAULT_ID: u32 = 1;
pub const MAX_TEXT: usize = 24_000;

#[derive(Clone, Serialize, Deserialize)]
pub struct Skill {
    pub name: String,
    pub content: String,
    pub enabled: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub model: String,
    pub tools: Vec<String>,
    pub apps: BTreeMap<String, String>,
    pub rules: String,
    pub folders: Vec<PathBuf>,
    pub skills: Vec<Skill>,
}

impl Config {
    fn from_beta(settings: &Settings) -> Self {
        Self {
            model: settings.model.clone(),
            tools: settings.tools.clone(),
            apps: settings.apps.clone(),
            ..Self::default()
        }
    }

    pub fn apply(&self, settings: &mut Settings) {
        settings.model.clone_from(&self.model);
        settings.tools.clone_from(&self.tools);
        settings.apps.clone_from(&self.apps);
    }

    pub fn instructions(&self) -> String {
        let mut prompt = chat::PERSONA.to_owned();
        if !self.rules.trim().is_empty() {
            prompt.push_str("\n\nQuy tắc workspace:\n");
            prompt.push_str(&self.rules);
        }
        for skill in self.skills.iter().filter(|skill| skill.enabled) {
            prompt.push_str("\n\nHướng dẫn skill: ");
            prompt.push_str(&skill.name);
            prompt.push('\n');
            prompt.push_str(&skill.content);
        }
        prompt
    }

    pub fn validate(&mut self) -> Outcome<()> {
        self.model = self.model.trim().to_owned();
        if self.model.len() > 512
            || self.rules.len() > MAX_TEXT
            || self
                .tools
                .iter()
                .any(|name| !TOOLS.contains(&name.as_str()))
            || self.apps.iter().any(|(name, path)| {
                name.trim().is_empty() || name.len() > 80 || !crate::executable(path)
            })
        {
            return Err("Model, rules hoặc danh sách công cụ không hợp lệ.".into());
        }
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Workspace {
    pub id: u32,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    config: Option<Config>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Index {
    version: u8,
    active: u32,
    next_id: u32,
    entries: Vec<Workspace>,
}

pub struct Workspaces {
    index: Index,
    root: PathBuf,
    sessions: BTreeMap<u32, Sessions>,
}

impl Workspaces {
    pub fn load(root: &Path) -> Outcome<Self> {
        let root = root.join("workspaces");
        let index = read_json::<Index>(&root.join("index.json"))?.unwrap_or(Index {
            version: 1,
            active: DEFAULT_ID,
            next_id: DEFAULT_ID + 1,
            entries: vec![Workspace {
                id: DEFAULT_ID,
                name: "Mặc định".into(),
                config: None,
            }],
        });
        if index.version != 1 || index.entries.iter().any(|entry| entry.id >= index.next_id) {
            return Err("Danh mục workspace không hợp lệ.".into());
        }
        let mut data = Self {
            index,
            root,
            sessions: BTreeMap::new(),
        };
        data.ensure_loaded(data.active())?;
        Ok(data)
    }

    pub fn active(&self) -> u32 {
        self.index.active
    }

    pub fn entries(&self) -> &[Workspace] {
        &self.index.entries
    }

    fn workspace(&self, id: u32) -> Outcome<&Workspace> {
        self.entries()
            .iter()
            .find(|entry| entry.id == id)
            .ok_or_else(|| "Không tìm thấy workspace.".into())
    }

    pub fn config(&self, id: u32, settings: &Settings) -> Outcome<Config> {
        Ok(self
            .workspace(id)?
            .config
            .clone()
            .unwrap_or_else(|| Config::from_beta(settings)))
    }

    pub fn update_config(
        &mut self,
        id: u32,
        settings: &Settings,
        edit: impl FnOnce(&mut Config) -> Outcome<()>,
    ) -> Outcome<Config> {
        let mut config = self.config(id, settings)?;
        edit(&mut config)?;
        let mut index = self.index.clone();
        index
            .entries
            .iter_mut()
            .find(|entry| entry.id == id)
            .unwrap()
            .config = Some(config.clone());
        self.persist(index)?;
        Ok(config)
    }

    fn persist(&mut self, index: Index) -> Outcome<()> {
        write_json(&self.root.join("index.json"), &index)?;
        self.index = index;
        Ok(())
    }

    fn session_path(&self, id: u32) -> PathBuf {
        let folder = if id == DEFAULT_ID {
            "default".into()
        } else {
            id.to_string()
        };
        self.root.join(folder).join("sessions.json")
    }

    pub fn ensure_loaded(&mut self, id: u32) -> Outcome<()> {
        self.workspace(id)?;
        if !self.sessions.contains_key(&id) {
            let sessions = Sessions::load(&self.session_path(id))?;
            self.sessions.insert(id, sessions);
        }
        Ok(())
    }

    pub fn sessions(&mut self, id: u32) -> Outcome<&mut Sessions> {
        self.ensure_loaded(id)?;
        Ok(self.sessions.get_mut(&id).unwrap())
    }

    pub fn update_sessions(
        &mut self,
        id: u32,
        edit: impl FnOnce(&mut Sessions) -> Outcome<()>,
    ) -> Outcome<()> {
        let path = self.session_path(id);
        self.sessions(id)?.update(&path, edit)
    }

    pub fn switch(&mut self, id: u32) -> Outcome<()> {
        self.ensure_loaded(id)?;
        if id != self.active() {
            let mut index = self.index.clone();
            index.active = id;
            self.persist(index)?;
        }
        Ok(())
    }

    pub fn create(&mut self, name: String, model: String) -> Outcome<()> {
        let name = name.trim();
        if name.is_empty()
            || name.chars().count() > 80
            || name.chars().any(char::is_control)
            || self
                .entries()
                .iter()
                .any(|entry| entry.name.eq_ignore_ascii_case(name))
        {
            return Err("Tên workspace cần từ 1 đến 80 ký tự và chưa được sử dụng.".into());
        }
        let id = self.index.next_id;
        let mut index = self.index.clone();
        index.next_id = id.checked_add(1).ok_or("Đã hết mã workspace.")?;
        index.entries.push(Workspace {
            id,
            name: name.into(),
            config: Some(Config {
                model,
                ..Config::default()
            }),
        });
        let sessions = Sessions::load(&self.session_path(id))?;
        index.active = id;
        self.persist(index)?;
        self.sessions.insert(id, sessions);
        Ok(())
    }
}

pub fn read_text(file: fs::File) -> Outcome<String> {
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("Chỉ hỗ trợ tệp văn bản thông thường.".into());
    }
    let mut bytes = Vec::new();
    file.take((MAX_TEXT + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > MAX_TEXT || bytes.contains(&0) {
        return Err("Tệp văn bản phải nhỏ hơn 24.000 byte.".into());
    }
    String::from_utf8(bytes).map_err(|_| "Tệp cần dùng mã hóa UTF-8.".into())
}

pub fn read_document(config: &Config, path: &Path) -> Outcome<String> {
    let allowed = |path: &Path| config.folders.iter().any(|folder| path.starts_with(folder));
    let path = path.canonicalize().map_err(|_| "Không mở được tài liệu.")?;
    if !allowed(&path) {
        return Err("Tài liệu nằm ngoài thư mục được cấp quyền cho workspace.".into());
    }
    let file = fs::File::open(path).map_err(|_| "Không mở được tài liệu.")?;
    use std::os::windows::{ffi::OsStringExt, io::AsRawHandle};
    use windows::Win32::{
        Foundation::HANDLE,
        Storage::FileSystem::{GetFinalPathNameByHandleW, VOLUME_NAME_DOS},
    };
    let mut buf = vec![0; 32_768];
    let count = unsafe {
        GetFinalPathNameByHandleW(HANDLE(file.as_raw_handle()), &mut buf, VOLUME_NAME_DOS)
    } as usize;
    if count == 0
        || count >= buf.len()
        || !allowed(Path::new(&std::ffi::OsString::from_wide(&buf[..count])))
    {
        return Err("Không xác minh được quyền đọc tài liệu.".into());
    }
    read_text(file)
}
