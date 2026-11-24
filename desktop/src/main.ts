import { Channel, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "./style.css";

interface Settings {
  version: number; base_url: string; model: string; background: boolean;
  fallback: boolean; local_only: boolean; backend: string;
  tools: string[]; apps: Record<string, string>;
}
interface Snapshot { settings: Settings; has_key: boolean; local_ready: boolean; autostart: boolean }
interface ChatEvent { type: "text" | "provider" | "tool"; value: string }
interface ChatMessage { role: string; content: string | null }
interface SessionView { active: number; sessions: { id: number; title: string }[]; messages: ChatMessage[] }
type SessionEdit = { type: "create" } | { type: "open" | "delete"; id: number } | { type: "rename"; id: number; title: string };
interface Turn { workspace: number; session: number; history: ChatMessage[]; prompt: string; text: string; status: string }
interface WorkspaceConfig { model: string; tools: string[]; apps: Record<string, string>; rules: string; folders: string[]; skills: { name: string; content: string; enabled: boolean }[] }
interface WorkspaceView { active: number; entries: { id: number; name: string }[]; config: WorkspaceConfig; chat: SessionView }

const el = <T extends HTMLElement = HTMLElement>(id: string) => {
  const node = document.getElementById(id);
  if (!node) throw new Error(id);
  return node as T;
};
const input = (id: string) => el<HTMLInputElement>(id);
const tools: Record<string, string> = {
  get_hardware_status: "Đọc CPU, RAM và ổ đĩa",
  set_volume: "Chỉnh âm lượng",
  launch_or_focus_app: "Mở hoặc chuyển ứng dụng",
  open_url: "Mở URL trong trình duyệt",
};
const messages = el("messages");
const prompt = el<HTMLTextAreaElement>("prompt");
const welcome = el("welcome");
const sessionDialog = el<HTMLDialogElement>("session-dialog");
const sessionMenu = el("session-menu");
const workspaceMenu = el("workspace-menu");
let snapshot: Snapshot;
let apps: Record<string, string> = Object.create(null);
let view: SessionView;
let turn: Turn | undefined;
let navigation: Promise<void> | undefined;
let settingsBusy = false;
let workspace: WorkspaceView;
let attachment: string | undefined;
let workspaceRefresh = false;

const themeKey = "jarvis.theme";
const themeOptions = el("themes").querySelectorAll<HTMLInputElement>('input[name="theme"]');
let savedTheme: string | null = null;
try { savedTheme = localStorage.getItem(themeKey); } catch { /* The default theme still loads. */ }

themeOptions.forEach((option) => {
  if (option.value === savedTheme) {
    option.checked = true;
    document.documentElement.dataset.theme = option.value;
  }
  option.onchange = () => {
    if (!option.checked) return;
    document.documentElement.dataset.theme = option.value;
    const status = el("theme-status");
    try {
      localStorage.setItem(themeKey, option.value);
      status.textContent = "";
    } catch {
      status.textContent = "Không lưu được chủ đề cho lần mở sau.";
    }
  };
});

function tab(settings: boolean) {
  el("chat").hidden = settings;
  el("settings").hidden = !settings;
  if (settings) el("show-settings").setAttribute("aria-current", "page");
  else el("show-settings").removeAttribute("aria-current");
  if (settings) input("base-url").focus();
  else prompt.focus({ preventScroll: true });
}

function renderApps() {
  el("apps").replaceChildren(...Object.entries(apps).map(([name, path]) => {
    const item = document.createElement("li");
    const detail = document.createElement("span");
    detail.textContent = name;
    detail.title = path;
    const remove = document.createElement("button");
    remove.type = "button";
    remove.className = "secondary";
    remove.textContent = "Bỏ";
    remove.setAttribute("aria-label", `Bỏ ${name}`);
    remove.disabled = settingsBusy;
    remove.onclick = () => { delete apps[name]; renderApps(); };
    item.append(detail, remove);
    return item;
  }));
}

function showState(data: Snapshot, fill: boolean) {
  snapshot = data;
  const settings = data.settings;
  if (fill) {
    input("base-url").value = settings.base_url;
    input("api-key").value = "";
    input("background").checked = settings.background;
    input("fallback").checked = settings.fallback;
    input("local-only").checked = settings.local_only;
    input("autostart").checked = data.autostart;
    el("backend").querySelectorAll<HTMLInputElement>("input").forEach((option) => {
      option.checked = option.value === settings.backend;
    });
  }
  el("key-status").textContent = data.has_key ? "Khóa đã được lưu bằng Windows DPAPI." : "Chưa lưu API key.";
  el("local-status").textContent = data.local_ready ? "Gói Qwen đã cài." : "Gói tùy chọn · khoảng 2,8 GB";
  el("mode").textContent = settings.local_only ? "Qwen cục bộ" : data.has_key && workspace?.config.model ? workspace.config.model : "Chưa kết nối";
}

function busy() {
  el<HTMLButtonElement>("send").disabled = !!turn || !!navigation || settingsBusy || !view || !snapshot;
  const sessionBusy = !!navigation || settingsBusy || !view;
  for (const id of ["workspace", "create-workspace", "attach"]) el<HTMLButtonElement>(id).disabled = sessionBusy;
  el("workspace-items").querySelectorAll("button").forEach((button) => { button.disabled = sessionBusy; });
  el<HTMLButtonElement>("attach").disabled ||= !workspace?.config.folders.length;
  for (const id of ["new", "session-actions"]) el<HTMLButtonElement>(id).disabled = sessionBusy;
  el("session-list").querySelectorAll("button").forEach((button) => { button.disabled = sessionBusy; });
  el<HTMLButtonElement>("delete-session").disabled = sessionBusy || (!!turn && turn.workspace === workspace?.active && turn.session === view?.active);
  document.querySelectorAll<HTMLInputElement | HTMLButtonElement | HTMLSelectElement | HTMLTextAreaElement>(
    "#profile :is(input, button), #workspace-profile :is(input, button, textarea), #workspace-resources :is(input, button)")
    .forEach((control) => { control.disabled = !!turn || !!navigation || settingsBusy || !snapshot; });
  if (workspaceRefresh && !navigation && !settingsBusy && workspace) {
    workspaceRefresh = false;
    changeWorkspace();
  }
}

function setAttachment(path?: string) {
  attachment = path;
  const button = el("clear-attachment");
  button.hidden = !path;
  button.textContent = path ? `Bỏ tệp ${path.split(/[\\/]/).pop()}` : "";
  button.title = path ?? "";
}

function renderResources() {
  const settings = workspace.config;
  el("folders").replaceChildren(...settings.folders.map((path) => {
    const item = document.createElement("li");
    const name = document.createElement("span");
    name.textContent = path.replace(/^\\\\\?\\/, "");
    item.append(name, resourceButton("Thu hồi", { type: "revoke_folder", path }));
    return item;
  }));
  el("skills").replaceChildren(...settings.skills.map((skill) => {
    const item = document.createElement("li");
    const details = document.createElement("details");
    const summary = document.createElement("summary");
    summary.textContent = skill.name;
    const content = document.createElement("pre");
    content.textContent = skill.content;
    details.append(summary, content);
    const toggle = document.createElement("input");
    toggle.type = "checkbox";
    toggle.checked = skill.enabled;
    toggle.onchange = () => {
      const enabled = toggle.checked;
      toggle.checked = skill.enabled;
      editResource({ type: "set_skill", name: skill.name, enabled });
    };
    const label = document.createElement("label");
    label.className = "check";
    label.append(toggle, "Bật skill");
    item.append(details, label, resourceButton("Gỡ skill", { type: "remove_skill", name: skill.name }));
    return item;
  }));
}

function resourceButton(label: string, edit: Record<string, unknown>) {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "secondary";
  button.textContent = label;
  button.onclick = () => editResource(edit);
  return button;
}

function showWorkspace(data: WorkspaceView) {
  if (workspace?.active !== data.active) {
    prompt.value = "";
    setAttachment();
    input("app-name").value = "";
    el("workspace-status").textContent = "";
    sessionDialog.close();
    sessionMenu.hidePopover();
  }
  workspace = data;
  const currentName = data.entries.find(({ id }) => id === data.active)!.name;
  el("workspace-name-current").textContent = currentName;
  el("workspace").title = currentName;
  el("workspace-legend").textContent = currentName;
  el("workspace-items").replaceChildren(...data.entries.map(({ id, name }) => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "nav-row";
    const label = document.createElement("span");
    label.className = "row-title";
    label.textContent = name;
    button.title = name;
    button.append(label);
    if (id === data.active) {
      button.setAttribute("aria-current", "true");
      const check = document.createElement("span");
      check.className = "icon trailing";
      check.setAttribute("aria-hidden", "true");
      check.textContent = "\uE73E";
      button.append(check);
    }
    button.onclick = () => {
      workspaceMenu.hidePopover();
      if (id !== workspace.active) changeWorkspace("select_workspace", { id });
    };
    return button;
  }));
  input("model").value = data.config.model;
  el<HTMLTextAreaElement>("rules").value = data.config.rules;
  for (const name of Object.keys(tools)) input(name).checked = data.config.tools.includes(name);
  apps = Object.assign(Object.create(null), data.config.apps);
  renderApps();
  renderResources();
  if (snapshot) showState(snapshot, false);
  showSession(data.chat);
}

function changeWorkspace(command?: "create_workspace" | "select_workspace", args?: Record<string, unknown>) {
  if (navigation || settingsBusy || !workspace) return;
  el("session-status").textContent = "";
  navigation = (async () => {
    if (command) await invoke(command, args);
    showWorkspace(await invoke<WorkspaceView>("get_workspace"));
    tab(false);
  })().catch((error) => {
    el("session-status").textContent = String(error);
  }).finally(() => { navigation = undefined; busy(); });
  busy();
}

function showSession(data: SessionView) {
  if (view && view.active !== data.active) { prompt.value = ""; setAttachment(); }
  view = data;
  el("chat-title").textContent = data.sessions.find(({id}) => id === data.active)!.title.normalize("NFC");
  el("session-list").replaceChildren(...data.sessions.map(({id, title}) => {
    const item = document.createElement("li");
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = title.normalize("NFC");
    button.title = button.textContent;
    if (id === data.active) button.setAttribute("aria-current", "true");
    button.onclick = () => {
      if (id === view.active) tab(false);
      else editSession({ type: "open", id });
    };
    item.append(button);
    return item;
  }));
  const pending = turn?.workspace === workspace.active && turn.session === data.active ? turn : undefined;
  messages.replaceChildren(welcome);
  for (const entry of pending?.history ?? data.messages) {
    if (!entry.content) continue;
    if (entry.role === "user") message("Bạn", entry.content, false);
    if (entry.role === "assistant") message("Jarvis", entry.content, true);
  }
  if (pending) {
    message("Bạn", pending.prompt, false);
    message("Jarvis", pending.text, true).id = "streaming-response";
  }
  el("chat-status").textContent = pending?.status ?? "";
}

function editSession(edit: SessionEdit) {
  if (!view || navigation || settingsBusy) return;
  const status = el("session-status");
  status.textContent = "";
  navigation = invoke<SessionView>("edit_session", { workspaceId: workspace.active, edit }).then((updated) => {
    showSession(updated);
    if (edit.type === "create" || edit.type === "open") tab(false);
  }).catch((error) => {
    status.textContent = String(error);
  }).finally(() => {
    navigation = undefined;
    busy();
  });
  busy();
}

async function action(work: () => Promise<string>, statusId = "settings-status") {
  if (settingsBusy || turn || navigation || !snapshot) return;
  settingsBusy = true;
  busy();
  const status = el(statusId);
  status.textContent = "Đang xử lý…";
  try { status.textContent = await work(); }
  catch (error) { status.textContent = String(error); }
  finally { settingsBusy = false; busy(); }
}

function editResource(edit: Record<string, unknown>) {
  void action(async () => {
    const config = await invoke<WorkspaceConfig | null>("edit_workspace_resource", { workspaceId: workspace.active, edit });
    if (!config) return "";
    workspace.config = config;
    if (edit.type === "revoke_folder") setAttachment();
    renderResources();
    return "Đã cập nhật workspace.";
  }, "workspace-status");
}

async function save(deleteKey: boolean) {
  const old = snapshot.settings;
  const settings = deleteKey ? old : {
    ...old,
    base_url: input("base-url").value,
    background: input("background").checked,
    fallback: input("fallback").checked,
    local_only: input("local-only").checked,
    backend: el<HTMLInputElement>("backend").querySelector<HTMLInputElement>("input:checked")!.value,
  };
  const auto = input("autostart").checked;
  const saved = await invoke<Snapshot>("save_settings", { settings, apiKey: deleteKey ? "" : input("api-key").value, deleteKey });
  showState(saved, true);
  if (view.messages.length && (deleteKey || old.base_url !== saved.settings.base_url || old.local_only !== saved.settings.local_only)) {
    showSession(await invoke("edit_session", { workspaceId: workspace.active, edit: { type: "create" } }));
  }
  if (!deleteKey && auto !== saved.autostart) {
    await invoke("set_autostart", { enabled: auto });
    showState(await invoke("get_settings"), true);
  }
  return deleteKey ? "Đã xóa API key." : "Đã lưu cài đặt.";
}

function message(label: string, content: string, assistant: boolean) {
  welcome.remove();
  const block = document.createElement("article");
  block.className = assistant ? "assistant" : "user";
  const name = document.createElement("strong");
  name.textContent = label;
  const body = document.createElement("p");
  body.textContent = content.normalize("NFC");
  block.append(name, body);
  messages.append(block);
  messages.scrollTop = messages.scrollHeight;
  return body;
}

async function send(event: Event) {
  event.preventDefault();
  const text = prompt.value.trim();
  if (!text || turn || navigation || settingsBusy || !snapshot || !view) return;
  if (!snapshot.settings.local_only && (!snapshot.has_key || !workspace.config.model)) {
    tab(true);
    el("settings-status").textContent = "Lưu kết nối cloud hoặc bật chế độ chỉ local.";
    return;
  }
  const current = { workspace: workspace.active, session: view.active, history: view.messages, prompt: text, text: "", status: "Đang chờ phản hồi…" };
  const documentPath = attachment;
  const showingTurn = () => workspace.active === current.workspace && view.active === current.session;
  setAttachment();
  turn = current;
  busy();
  prompt.value = "";
  showSession(view);
  const events = new Channel<ChatEvent>();
  const status = el("chat-status");
  let provider = "";
  let result = "";
  events.onmessage = (event) => {
    if (turn !== current) return;
    if (event.type === "text") {
      current.text += event.value;
      if (showingTurn()) {
        el("streaming-response").append(event.value);
        messages.scrollTop = messages.scrollHeight;
      }
    } else if (event.type === "provider") {
      provider = event.value;
      current.status = provider;
    } else {
      current.status = tools[event.value] ?? "Kiểm tra quyền công cụ";
    }
    if (showingTurn()) status.textContent = current.status;
  };
  try {
    await invoke("send_message", { workspaceId: current.workspace, sessionId: current.session, prompt: text, attachment: documentPath, events });
    result = provider;
  } catch (error) {
    result = String(error);
  } finally {
    await navigation;
    turn = undefined;
    if (showingTurn()) {
      navigation = invoke<SessionView>("get_sessions", { workspaceId: current.workspace }).then((updated) => {
        showSession(updated);
        status.textContent = result;
      }).catch((error) => { status.textContent = String(error); }).finally(() => {
        navigation = undefined;
        busy();
      });
    }
    busy();
  }
}

async function install(importFile: boolean) {
  const imported = importFile ? await invoke<string | null>("pick_file", { model: true }) : null;
  if (importFile && !imported) return "";
  const progress = new Channel<string>();
  progress.onmessage = (text) => { el("settings-status").textContent = text; };
  try { await invoke("install_local", { imported, progress }); }
  finally { showState(await invoke("get_settings"), false); }
  return "Gói Qwen đã sẵn sàng.";
}

for (const [name, title] of Object.entries(tools)) {
  const label = document.createElement("label");
  label.className = "check";
  const box = document.createElement("input");
  box.type = "checkbox";
  box.id = name;
  label.append(box, title);
  el("tools").append(label);
}
el("show-chat").onclick = () => tab(false);
el("show-settings").onclick = () => tab(true);
el("new").onclick = () => editSession({ type: "create" });
const workspaceDialog = el<HTMLDialogElement>("workspace-dialog");
for (const menu of [workspaceMenu, sessionMenu]) {
  const choices = () => Array.from(menu.querySelectorAll<HTMLButtonElement>("button:enabled"));
  menu.addEventListener("toggle", () => {
    if (menu.matches(":popover-open")) (menu.querySelector<HTMLButtonElement>("[aria-current]") ?? choices()[0])?.focus();
  });
  menu.addEventListener("keydown", (event) => {
    const buttons = choices();
    const index = buttons.indexOf(document.activeElement as HTMLButtonElement);
    const next = { ArrowDown: (index + 1) % buttons.length, ArrowUp: (index - 1 + buttons.length) % buttons.length, Home: 0, End: buttons.length - 1 }[event.key];
    if (next === undefined) return;
    event.preventDefault();
    buttons[next]?.focus();
  });
}
el("create-workspace").onclick = () => {
  workspaceMenu.hidePopover();
  input("workspace-name").value = "";
  workspaceDialog.showModal();
};
el("cancel-workspace").onclick = () => workspaceDialog.close();
el<HTMLFormElement>("workspace-dialog-form").onsubmit = (event) => {
  event.preventDefault();
  workspaceDialog.close();
  changeWorkspace("create_workspace", { name: input("workspace-name").value.normalize("NFC") });
};
el<HTMLFormElement>("workspace-profile").onsubmit = (event) => {
  event.preventDefault();
  void action(async () => {
    workspace.config = await invoke<WorkspaceConfig>("save_workspace", {
      workspaceId: workspace.active,
      model: input("model").value,
      rules: el<HTMLTextAreaElement>("rules").value,
      tools: Object.keys(tools).filter((name) => input(name).checked),
      apps,
    });
    input("model").value = workspace.config.model;
    showState(snapshot, false);
    return "Đã lưu cấu hình workspace.";
  }, "workspace-status");
};
el("grant-folder").onclick = () => editResource({ type: "grant_folder" });
el("import-skill").onclick = () => editResource({ type: "import_skill" });
el("clear-attachment").onclick = () => setAttachment();
el("attach").onclick = async () => {
  if (navigation || settingsBusy) return;
  const workspaceId = workspace.active;
  const sessionId = view.active;
  try {
    const path = await invoke<string | null>("pick_document", { workspaceId });
    if (path && workspace.active === workspaceId && view.active === sessionId) setAttachment(path);
  } catch (error) {
    if (workspace.active === workspaceId && view.active === sessionId) el("chat-status").textContent = String(error);
  }
};

function confirmSessionEdit(rename: boolean) {
  sessionMenu.hidePopover();
  const title = input("session-title");
  title.value = el("chat-title").textContent ?? "";
  title.required = rename;
  el("rename-field").hidden = !rename;
  el("delete-warning").hidden = rename;
  el("session-dialog-title").textContent = rename ? "Đổi tên cuộc trò chuyện" : "Xóa cuộc trò chuyện?";
  const confirm = el("confirm-session-edit");
  confirm.textContent = rename ? "Lưu tên" : "Xóa";
  confirm.classList.toggle("danger-fill", !rename);
  sessionDialog.showModal();
  if (rename) title.select();
  else el("cancel-session-edit").focus();
}

el("rename-session").onclick = () => confirmSessionEdit(true);
el("delete-session").onclick = () => confirmSessionEdit(false);
el("cancel-session-edit").onclick = () => sessionDialog.close();
el<HTMLFormElement>("session-dialog-form").onsubmit = (event) => {
  event.preventDefault();
  const title = input("session-title");
  const edit: SessionEdit = title.required
    ? { type: "rename", id: view.active, title: title.value.normalize("NFC") }
    : { type: "delete", id: view.active };
  sessionDialog.close();
  editSession(edit);
};
el("example").onclick = () => { prompt.value = "Kiểm tra mức sử dụng CPU và RAM hiện tại."; prompt.focus(); };
el("composer").addEventListener("submit", send);
prompt.onkeydown = (event) => {
  if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
    event.preventDefault();
    el<HTMLFormElement>("composer").requestSubmit();
  }
};
el("profile").onsubmit = (event) => { event.preventDefault(); void action(() => save(false)); };
el("delete-key").onclick = () => void action(() => save(true));
el("test-cloud").onclick = () => void action(() => invoke("test_connection", { workspaceId: workspace.active, useLocal: false }));
el("test-local").onclick = () => void action(() => invoke("test_connection", { workspaceId: workspace.active, useLocal: true }));
el("install").onclick = () => void action(() => install(false));
el("import").onclick = () => void action(() => install(true));
el("remove").onclick = () => {
  if (window.confirm("Gỡ model Qwen và runtime khỏi máy?")) void action(async () => {
    await invoke("remove_local");
    showState(await invoke("get_settings"), false);
    return "Đã gỡ gói Qwen.";
  });
};
el("audit").onclick = () => void action(async () => { await invoke("export_audit"); return ""; });
el("pick-app").onclick = () => void action(async () => {
  const name = input("app-name").value.trim();
  if (!name) return "Nhập tên ứng dụng trước.";
  const path = await invoke<string | null>("pick_file", { model: false });
  if (!path) return "";
  apps[name] = path;
  input("app-name").value = "";
  renderApps();
  return "Bấm Lưu cấu hình workspace để áp dụng.";
}, "workspace-status");
busy();
try {
  await listen<string | null>("workspace-changed", ({ payload }) => {
    if (payload) el("session-status").textContent = payload;
    else {
      workspaceRefresh = true;
      busy();
    }
  });
  const [initial, initialWorkspace] = await Promise.all([invoke<Snapshot>("get_settings"), invoke<WorkspaceView>("get_workspace")]);
  showState(initial, true);
  showWorkspace(initialWorkspace);
  tab(false);
} catch (error) {
  el("chat-status").textContent = String(error);
} finally { busy(); }
