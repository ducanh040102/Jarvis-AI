import { Channel, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "./style.css";

interface VoiceSettings {
  ptt_mode: string; language: string; mic: string; speaker: string;
  voice_vi: string; voice_en: string; speed: number; speak_replies: string;
  ducking: boolean; wake_word: boolean; headphone_mode: boolean;
  stt_backend: string; idle_timeout_secs: number;
  open_hotkey: string; ptt_hotkey: string; stop_hotkey: string;
}
interface AudioDevices {
  mics: string[]; speakers: string[]; vi_voices: string[]; en_voices: string[];
}
interface MemoryItem {
  id: number; fact: string; category: string; auto_learned: boolean;
  workspace_id?: number | null; created_at: number;
}
interface UsageSummary {
  last_turn_tokens: number; session_tokens: number; workspace_tokens: number;
  total_tokens: number; estimated_cost_usd?: number | null;
  model_totals: { model: string; tokens: number }[];
}
interface McpServerView {
  id: string; name: string; transport: string;
  command: string; args: string[]; cwd: string; url: string;
  env_keys: string[]; header_keys: string[];
  tool_count?: number | null; tools: string[]; last_error?: string | null;
}
interface ToolStepPayload {
  step_id: string; step_index: number; name: string; summary: string;
  status: "running" | "done" | "error"; duration_ms?: number | null;
}
interface Settings {
  version: number; base_url: string; model: string; background: boolean;
  fallback: boolean; local_only: boolean; backend: string;
  tools: string[]; apps: Record<string, string>; voice: VoiceSettings;
  persona_preset: string; user_title: string; persona_note: string; auto_memory: boolean;
  game_recorder: string; input_price_per_m: number; output_price_per_m: number;
}
interface Snapshot {
  settings: Settings; has_key: boolean; local_ready: boolean; voice_ready: boolean;
  autostart: boolean; hotkey_warning?: string | null; devices: AudioDevices;
  memories: MemoryItem[]; usage: UsageSummary; mcp_servers: McpServerView[];
}
type ChatEvent =
  | { type: "text" | "provider" | "tool"; value: string }
  | { type: "tool_step"; value: ToolStepPayload };
interface ChatMessage { role: string; content: string | null; _jarvis_steps?: ToolStepPayload[] }
interface SessionView { active: number; sessions: { id: number; title: string }[]; messages: ChatMessage[] }
type SessionEdit = { type: "create" } | { type: "open" | "delete"; id: number } | { type: "rename"; id: number; title: string };
interface Turn { workspace: number; session: number; history: ChatMessage[]; prompt: string; text: string; status: string; steps: ToolStepPayload[] }
interface WorkspaceConfig {
  model: string; reasoning_effort: string; persona_preset: string; tools: string[]; apps: Record<string, string>; rules: string;
  folders: string[]; skills: { name: string; content: string; enabled: boolean }[];
  speak_replies: string; low_vram: boolean; allow_clipboard: boolean; allow_vision: boolean;
  mcp_servers: string[];
}
interface WorkspaceView { active: number; entries: { id: number; name: string }[]; config: WorkspaceConfig; chat: SessionView }
interface OverlayState { phase: string; detail: string }
interface BackgroundTurnEvent {
  phase: "started" | "text" | "status" | "tool" | "tool_step" | "finished";
  workspace: number; session: number; prompt?: string; value?: string; step?: ToolStepPayload;
}

const el = <T extends HTMLElement = HTMLElement>(id: string) => {
  const node = document.getElementById(id);
  if (!node) throw new Error(id);
  return node as T;
};
const input = (id: string) => el<HTMLInputElement>(id);
const select = (id: string) => el<HTMLSelectElement>(id);

const themeKey = "jarvis.theme";
let savedTheme: string | null = null;
try { savedTheme = localStorage.getItem(themeKey); } catch { /* Default theme */ }
if (savedTheme) document.documentElement.dataset.theme = savedTheme;

if (new URLSearchParams(window.location.search).has("overlay")) {
  document.body.classList.add("overlay-mode");
  el("app-shell").hidden = true;
  const bar = el("overlay-bar");
  const dot = el("overlay-dot");
  const detail = el("overlay-detail");
  bar.hidden = false;
  await listen<OverlayState>("overlay-state", ({ payload }) => {
    dot.dataset.phase = payload.phase;
    detail.textContent = payload.detail || "Jarvis";
  });
} else {
  await bootMainApp();
}

async function bootMainApp() {
  const personas = [
    {
      value: "jarvis_ironman",
      shortLabel: "Tính cách: Quý ông J.A.R.V.I.S",
      label: "Quý ông J.A.R.V.I.S (Điềm tĩnh, Tinh tế & Hóm hỉnh nhẹ)",
      desc: "Phong thái quản gia công nghệ của Tony Stark: lịch lãm, sắc sảo, đôi lúc hóm hỉnh tinh tế và biết quan tâm khéo léo.",
    },
    {
      value: "companion",
      shortLabel: "Tính cách: Người bạn đồng hành",
      label: "Người bạn đồng hành (Ấm áp, Gần gũi & Biết lắng nghe)",
      desc: "Trò chuyện mềm mại, chân thành như người bạn thân hiểu chuyện; biết đồng cảm, chia sẻ và hỏi thăm tự nhiên.",
    },
    {
      value: "gamer_bro",
      shortLabel: "Tính cách: Chiến hữu Giải trí",
      label: "Chiến hữu Giải trí (Sôi nổi, Vui tính & Bắt nhịp nhanh)",
      desc: "Trẻ trung, giàu năng lượng tích cực, tung hứng vui vẻ tự nhiên như chiến hữu ngồi cạnh lúc chơi game hay nghe nhạc.",
    },
    {
      value: "mentor",
      shortLabel: "Tính cách: Cố vấn Sắc bén",
      label: "Cố vấn Sắc bén (Sâu sắc, Thẳng thắn & Gợi mở)",
      desc: "Như một đồng nghiệp cấp cao giàu kinh nghiệm: phân tích gãy gọn, chủ động đề xuất hướng hay hơn và gợi mở tư duy.",
    },
    {
      value: "concise",
      shortLabel: "Tính cách: Trợ lý Tối giản",
      label: "Trợ lý Tối giản (Nhanh gọn & Tập trung cao độ)",
      desc: "Đi thẳng vào trọng tâm cho lúc cần tập trung làm việc sâu, vẫn lịch sự tự nhiên nhưng không rườm rà.",
    },
    {
      value: "custom",
      shortLabel: "Tính cách: Tự định nghĩa",
      label: "Tự định nghĩa riêng (Theo ô Ghi chú phong cách bên dưới)",
      desc: "Định hình hoàn toàn cá tính trò chuyện của Jarvis theo mô tả riêng của bạn ở ô Ghi chú phong cách.",
    },
  ];
  const categoryLabels: Record<string, string> = {
    profile: "Hồ sơ",
    preference: "Sở thích",
    work: "Công việc",
    habit: "Thói quen",
    context: "Ngữ cảnh",
  };
  const tools: Record<string, string> = {
    get_hardware_status: "Đọc CPU, RAM, GPU/VRAM và tất cả ổ đĩa",
    diagnose_windows: "Chẩn đoán Windows chỉ đọc (top tiến trình & Event Log lỗi)",
    set_volume: "Chỉnh âm lượng tuyệt đối, tăng/giảm tương đối hoặc tắt tiếng",
    launch_or_focus_app: "Mở hoặc chuyển cửa sổ ứng dụng trong danh sách",
    open_url: "Mở URL HTTP(S) trong trình duyệt",
    search_content: "Tìm kiếm nhanh trên YouTube, Spotify, Google, GitHub",
    control_media: "Điều khiển nhạc/video & xem bài đang phát",
    take_screenshot: "Chụp ảnh màn hình lưu vào Pictures/Screenshots",
    game_capture: "Quay màn hình / Lưu highlight game (Game Bar, Adrenalin, OBS)",
    open_folder: "Mở nhanh thư mục Downloads, Screenshots, Documents, Desktop",
    manage_timer: "Hẹn giờ / Pomodoro đếm ngược có báo giọng nói",
    manage_notes: "Ghi chú nhanh & việc cần làm (Todo) theo workspace",
    read_clipboard: "Đọc văn bản trong Clipboard khi được yêu cầu",
    inspect_active_window: "Nhìn cửa sổ đang mở trên màn hình (Multimodal Vision)",
    remember_fact: "Ghi nhớ sở thích / thông tin cá nhân xuyên phiên",
    forget_fact: "Xóa mục ghi nhớ cá nhân theo yêu cầu",
    list_dir: "Dev: Duyệt cây thư mục dự án trong Workspace",
    read_file: "Dev: Đọc tệp mã nguồn / tài liệu theo khoảng dòng",
    write_file: "Dev: Tạo mới hoặc ghi đè tệp trong Workspace",
    edit_file: "Dev: Sửa chính xác đoạn văn bản trong tệp",
    search_files: "Dev: Tìm kiếm nhanh chuỗi / regex trong dự án",
    run_command: "Dev: Chạy lệnh PowerShell / Git / build trong Workspace",
    manage_windows: "Automation: Quản lý cửa sổ Windows (list, focus, snap, đóng)",
    send_input: "Automation: Gõ chữ tiếng Việt Unicode, phím tắt & chuột",
    ui_inspect: "Automation: Đọc cây giao diện nút bấm / ô nhập (UI Automation)",
    ui_action: "Automation: Bấm nút / điền ô chính xác qua UI Automation",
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
  let voicePhase = "idle";
  let editingMcpId: string | null = null;
  let wsMcpSelected = new Set<string>();

  function friendlyToolStepName(name: string): string {
    if (name.startsWith("mcp__")) {
      const parts = name.slice(5).split("__");
      if (parts.length >= 2) return `MCP ${parts[0]} · ${parts.slice(1).join("__")}`;
    }
    const shortLabels: Record<string, string> = {
      list_dir: "Duyệt thư mục",
      read_file: "Đọc tệp",
      write_file: "Ghi tệp",
      edit_file: "Sửa tệp",
      search_files: "Tìm kiếm mã nguồn",
      run_command: "Chạy lệnh Terminal",
      manage_windows: "Quản lý cửa sổ",
      send_input: "Thao tác phím/chuột",
      ui_inspect: "Đọc cây giao diện UI",
      ui_action: "Tương tác phần tử UI",
      inspect_active_window: "Quan sát cửa sổ (Vision)",
      read_clipboard: "Đọc Clipboard",
      get_hardware_status: "Kiểm tra phần cứng",
      diagnose_windows: "Chẩn đoán Windows",
      set_volume: "Chỉnh âm lượng",
      launch_or_focus_app: "Mở / chuyển ứng dụng",
      open_url: "Mở URL",
      search_content: "Tìm kiếm nội dung",
      control_media: "Điều khiển Media",
      take_screenshot: "Chụp màn hình",
      game_capture: "Quay màn hình game",
      open_folder: "Mở thư mục",
      manage_timer: "Hẹn giờ",
      manage_notes: "Ghi chú / Todo",
      remember_fact: "Lưu bộ nhớ cá nhân",
      forget_fact: "Xóa mục bộ nhớ",
    };
    return shortLabels[name] ?? name;
  }

  function upsertStep(list: ToolStepPayload[], incoming: ToolStepPayload) {
    const idx = list.findIndex((s) => s.step_id === incoming.step_id);
    if (idx >= 0) list[idx] = incoming;
    else list.push(incoming);
  }

  function renderTimelineInto(article: HTMLElement, steps: ToolStepPayload[], isLive: boolean) {
    let details = article.querySelector<HTMLDetailsElement>("details.tool-timeline");
    if (!steps.length) {
      details?.remove();
      return;
    }
    if (!details) {
      details = document.createElement("details");
      details.className = "tool-timeline";
      if (isLive) details.open = true;
      const bodyP = article.querySelector("p");
      if (bodyP) article.insertBefore(details, bodyP);
      else article.append(details);
    }
    const running = steps.find((s) => s.status === "running");
    const errCount = steps.filter((s) => s.status === "error").length;
    if (running && isLive) {
      details.open = true;
    }
    const summary = document.createElement("summary");
    if (running) {
      const label = friendlyToolStepName(running.name);
      summary.textContent = running.summary
        ? `Đang chạy bước ${running.step_index}: ${label} (${running.summary})`
        : `Đang chạy bước ${running.step_index}: ${label}…`;
    } else if (errCount > 0) {
      summary.textContent = `Đã thực thi ${steps.length} bước công cụ (${errCount} bước báo lỗi)`;
    } else {
      summary.textContent = `Đã thực thi ${steps.length} bước công cụ`;
    }

    const ul = document.createElement("ul");
    ul.className = "tool-step-list";
    for (const s of steps) {
      const li = document.createElement("li");
      li.className = "tool-step";
      li.dataset.status = s.status;

      const dot = document.createElement("span");
      dot.className = "step-icon";
      dot.textContent = s.status === "running" ? "●" : s.status === "error" ? "✕" : "✓";

      const title = document.createElement("span");
      title.className = "step-title";
      title.textContent = friendlyToolStepName(s.name);

      li.append(dot, title);
      if (s.summary) {
        const arg = document.createElement("code");
        arg.className = "step-arg";
        arg.textContent = s.summary;
        li.append(arg);
      }
      if (s.duration_ms != null) {
        const dur = document.createElement("span");
        dur.className = "step-duration";
        dur.textContent = s.duration_ms >= 1000
          ? `${(s.duration_ms / 1000).toFixed(1)}s`
          : `${s.duration_ms} ms`;
        li.append(dur);
      }
      ul.append(li);
    }
    details.replaceChildren(summary, ul);
  }

  function syncMcpTransportFields() {
    const isHttp = select("mcp-transport").value === "http";
    el("mcp-stdio-fields").hidden = isHttp;
    el("mcp-http-fields").hidden = !isHttp;
  }

  function clearMcpForm() {
    editingMcpId = null;
    input("mcp-name").value = "";
    input("mcp-id").value = "";
    select("mcp-transport").value = "stdio";
    input("mcp-command").value = "";
    input("mcp-args").value = "";
    input("mcp-cwd").value = "";
    el<HTMLTextAreaElement>("mcp-env").value = "";
    input("mcp-url").value = "";
    el<HTMLTextAreaElement>("mcp-headers").value = "";
    const secretHint = el("mcp-secret-hint");
    secretHint.hidden = true;
    secretHint.textContent = "";
    el("save-mcp").textContent = "Lưu MCP Server";
    syncMcpTransportFields();
  }

  function parseKeyValueLines(raw: string, sep: "=" | ":"): Record<string, string> {
    const out: Record<string, string> = Object.create(null);
    for (const line of raw.split(/\r?\n/)) {
      const trimmed = line.trim();
      if (!trimmed) continue;
      const idx = trimmed.indexOf(sep);
      const fallbackIdx = sep === ":" ? trimmed.indexOf("=") : trimmed.indexOf(":");
      const pos = idx > 0 ? idx : fallbackIdx;
      if (pos <= 0) continue;
      const k = trimmed.slice(0, pos).trim();
      const v = trimmed.slice(pos + 1).trim();
      if (k && v) out[k] = v;
    }
    return out;
  }

  function parseArgsInput(raw: string): string[] {
    const trimmed = raw.trim();
    if (!trimmed) return [];
    if (trimmed.startsWith("[")) {
      try {
        const arr = JSON.parse(trimmed);
        if (Array.isArray(arr)) return arr.map(String);
      } catch { /* fallback to token split */ }
    }
    const matches = trimmed.match(/(?:[^\s,"']+|"[^"]*"|'[^']*')+/g) ?? [];
    return matches.map((t) => t.replace(/^["']|["']$/g, "")).filter(Boolean);
  }

  function renderMcpServers() {
    const servers = snapshot?.mcp_servers ?? [];
    const list = el("mcp-list");
    if (!servers.length) {
      const empty = document.createElement("li");
      const hint = document.createElement("span");
      hint.className = "hint";
      hint.textContent = "Chưa có MCP server nào. Bạn có thể điền form phía trên hoặc bấm “Dán JSON mcpServers”.";
      empty.append(hint);
      list.replaceChildren(empty);
    } else {
      list.replaceChildren(...servers.map((srv) => {
        const li = document.createElement("li");
        const info = document.createElement("div");
        info.className = "mcp-item-info";

        const badge = document.createElement("span");
        badge.className = "mem-badge";
        badge.textContent = srv.transport === "http" ? "HTTP/SSE" : "stdio";

        const title = document.createElement("strong");
        title.textContent = `${srv.name} (${srv.id})`;

        const targetSpan = document.createElement("span");
        targetSpan.className = "mcp-meta";
        targetSpan.textContent = srv.transport === "http"
          ? srv.url
          : `${srv.command} ${srv.args.join(" ")}`.trim();

        info.append(badge, title, targetSpan);

        const secretKeys = [...srv.env_keys, ...srv.header_keys];
        if (secretKeys.length) {
          const sec = document.createElement("span");
          sec.className = "mcp-meta";
          sec.textContent = `DPAPI: ${secretKeys.join(", ")}`;
          info.append(sec);
        }
        if (srv.last_error) {
          const err = document.createElement("span");
          err.className = "mcp-meta danger";
          err.textContent = srv.last_error;
          info.append(err);
        } else if (srv.tool_count != null) {
          const ok = document.createElement("span");
          ok.className = "mcp-meta mcp-ok";
          ok.textContent = `Sẵn sàng · ${srv.tool_count} tool (${srv.tools.slice(0, 5).join(", ")}${srv.tools.length > 5 ? "…" : ""})`;
          info.append(ok);
        }

        const testBtn = document.createElement("button");
        testBtn.type = "button";
        testBtn.className = "secondary";
        testBtn.textContent = "Kiểm tra";
        testBtn.disabled = settingsBusy;
        testBtn.onclick = () => void action(async () => {
          const res = await invoke<{ count: number; tools: string[]; snapshot: Snapshot }>("test_mcp_server", { id: srv.id });
          showState(res.snapshot, false);
          return `Kết nối MCP “${srv.name}” thành công · Tìm thấy ${res.count} công cụ.`;
        }, "mcp-status");

        const editBtn = document.createElement("button");
        editBtn.type = "button";
        editBtn.className = "secondary";
        editBtn.textContent = "Sửa";
        editBtn.disabled = settingsBusy;
        editBtn.onclick = () => {
          editingMcpId = srv.id;
          input("mcp-name").value = srv.name;
          input("mcp-id").value = srv.id;
          select("mcp-transport").value = srv.transport;
          input("mcp-command").value = srv.command;
          input("mcp-args").value = srv.args.join(" ");
          input("mcp-cwd").value = srv.cwd;
          input("mcp-url").value = srv.url;
          el<HTMLTextAreaElement>("mcp-env").value = "";
          el<HTMLTextAreaElement>("mcp-headers").value = "";
          const secretHint = el("mcp-secret-hint");
          if (secretKeys.length) {
            secretHint.hidden = false;
            secretHint.textContent = `Đang giữ nguyên khóa DPAPI đã lưu (${secretKeys.join(", ")}). Nhập lại nếu muốn ghi đè.`;
          } else {
            secretHint.hidden = true;
          }
          el("save-mcp").textContent = `Cập nhật “${srv.name}”`;
          syncMcpTransportFields();
          input("mcp-name").focus();
        };

        const delBtn = document.createElement("button");
        delBtn.type = "button";
        delBtn.className = "secondary danger";
        delBtn.textContent = "Xóa";
        delBtn.disabled = settingsBusy;
        delBtn.onclick = () => {
          if (!window.confirm(`Xóa MCP server “${srv.name}” khỏi Jarvis?`)) return;
          void action(async () => {
            const updated = await invoke<Snapshot>("remove_mcp_server", { id: srv.id });
            wsMcpSelected.delete(srv.id);
            if (editingMcpId === srv.id) clearMcpForm();
            showState(updated, false);
            return `Đã xóa MCP server “${srv.name}”.`;
          }, "mcp-status");
        };

        li.append(info, testBtn, editBtn, delBtn);
        return li;
      }));
    }

    const wsGrid = el("ws-mcp-servers");
    if (!servers.length) {
      const note = document.createElement("p");
      note.className = "hint";
      note.textContent = "Chưa có MCP server nào được khai báo.";
      wsGrid.replaceChildren(note);
      return;
    }
    wsGrid.replaceChildren(...servers.map((srv) => {
      const label = document.createElement("label");
      label.className = "check";
      const box = document.createElement("input");
      box.type = "checkbox";
      box.dataset.mcpId = srv.id;
      box.checked = wsMcpSelected.has(srv.id);
      box.disabled = settingsBusy || !!turn;
      box.onchange = () => {
        if (box.checked) wsMcpSelected.add(srv.id);
        else wsMcpSelected.delete(srv.id);
      };
      const toolTag = srv.tool_count != null ? ` (${srv.tool_count} tool)` : "";
      label.append(box, `${srv.name} [${srv.transport}]${toolTag}`);
      return label;
    }));
  }

  const themeOptions = el("themes").querySelectorAll<HTMLInputElement>('input[name="theme"]');
  themeOptions.forEach((option) => {
    if (option.value === savedTheme) option.checked = true;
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

  function fillSelect(node: HTMLSelectElement, options: { value: string; label: string }[], selected: string) {
    const items = [...options];
    if (selected && !items.some((o) => o.value === selected)) {
      items.push({ value: selected, label: `${selected} (chưa kết nối)` });
    }
    node.replaceChildren(...items.map(({ value, label }) => {
      const opt = document.createElement("option");
      opt.value = value;
      opt.textContent = label;
      opt.selected = value === selected;
      return opt;
    }));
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

  function syncPersonaControls() {
    const globalPreset = snapshot?.settings.persona_preset || "jarvis_ironman";
    const wsOverride = workspace?.config.persona_preset || "";
    const effective = wsOverride || globalPreset;
    select("quick-persona").value = effective;
    const found = personas.find((p) => p.value === select("persona-preset").value) ?? personas[0];
    el("persona-desc").textContent = found.desc;
  }

  fillSelect(
    select("persona-preset"),
    personas.map((p) => ({ value: p.value, label: p.label })),
    "jarvis_ironman",
  );
  fillSelect(
    select("quick-persona"),
    personas.map((p) => ({ value: p.value, label: p.shortLabel })),
    "jarvis_ironman",
  );
  fillSelect(
    select("ws-persona"),
    [{ value: "", label: "Theo tính cách chủ đạo chung" }, ...personas.map((p) => ({ value: p.value, label: p.label }))],
    "",
  );
  select("persona-preset").onchange = syncPersonaControls;

  function renderMemories() {
    const list = el("memories");
    if (!snapshot?.memories.length) {
      const empty = document.createElement("li");
      const text = document.createElement("span");
      text.className = "hint";
      text.textContent = "Chưa có ký ức cá nhân nào. Cứ trò chuyện tự nhiên, Jarvis sẽ tự hiểu dần về bạn!";
      empty.append(text);
      list.replaceChildren(empty);
      return;
    }
    list.replaceChildren(...snapshot.memories.map((mem) => {
      const item = document.createElement("li");
      const detail = document.createElement("span");
      const badge = document.createElement("span");
      badge.className = "mem-badge";
      const scopeName = mem.workspace_id
        ? (workspace?.entries.find((w) => w.id === mem.workspace_id)?.name ?? `WS #${mem.workspace_id}`)
        : "";
      const catName = categoryLabels[mem.category] ?? "Sở thích";
      const sourceTag = mem.auto_learned ? " · Tự học" : "";
      badge.textContent = scopeName ? `${catName} · ${scopeName}${sourceTag}` : `${catName}${sourceTag}`;
      detail.append(badge, mem.fact);
      const remove = document.createElement("button");
      remove.type = "button";
      remove.className = "secondary";
      remove.textContent = "Xóa";
      remove.disabled = settingsBusy;
      remove.onclick = () => void action(async () => {
        const updated = await invoke<Snapshot>("edit_memory", {
          addFact: null,
          category: null,
          workspaceOnly: false,
          removeId: mem.id,
          clearAll: false,
        });
        showState(updated, false);
        return `Đã xóa mục ghi nhớ #${mem.id}.`;
      }, "memory-status");
      item.append(detail, remove);
      return item;
    }));
  }

  function formatNumber(n: number) {
    return n.toLocaleString("vi-VN");
  }

  function renderUsage(usage: UsageSummary) {
    el("usage-turn").textContent = formatNumber(usage.last_turn_tokens);
    el("usage-session").textContent = formatNumber(usage.session_tokens);
    el("usage-workspace").textContent = formatNumber(usage.workspace_tokens);
    el("usage-total").textContent = formatNumber(usage.total_tokens);
    el("usage-cost").textContent = usage.estimated_cost_usd != null
      ? `Chi phí ước tính tích lũy: $${usage.estimated_cost_usd.toFixed(4)} USD`
      : usage.total_tokens > 0
        ? "Nhập đơn giá Input/Output bên dưới để ước tính chi phí USD."
        : "Chưa có số liệu token (sẽ tự động ghi nhận khi endpoint trả về usage).";
    el("usage-models").replaceChildren(...usage.model_totals.map(({ model, tokens }) => {
      const li = document.createElement("li");
      const name = document.createElement("span");
      name.textContent = model;
      const badge = document.createElement("strong");
      badge.textContent = `${formatNumber(tokens)} token`;
      li.append(name, badge);
      return li;
    }));
  }

  async function refreshUsageSummary() {
    if (!workspace || !view) return;
    try {
      const usage = await invoke<UsageSummary>("get_usage_summary", {
        workspaceId: workspace.active,
        sessionId: view.active,
      });
      if (snapshot) snapshot.usage = usage;
      renderUsage(usage);
    } catch {
      // Non-critical UI telemetry refresh
    }
  }

  function formatSpeed(val: number) {
    return `${val.toFixed(2).replace(".", ",")}x`;
  }

  function showState(data: Snapshot, fill: boolean) {
    snapshot = data;
    const settings = data.settings;
    const v = settings.voice;
    if (fill) {
      input("base-url").value = settings.base_url;
      input("api-key").value = "";
      select("persona-preset").value = settings.persona_preset || "jarvis_ironman";
      input("user-title").value = settings.user_title || "bạn";
      el<HTMLTextAreaElement>("persona-note").value = settings.persona_note || "";
      input("auto-memory").checked = settings.auto_memory ?? true;
      select("game-recorder").value = settings.game_recorder || "gamebar";
      input("input-price").value = String(settings.input_price_per_m ?? 0);
      input("output-price").value = String(settings.output_price_per_m ?? 0);
      input("background").checked = settings.background;
      input("fallback").checked = settings.fallback;
      input("local-only").checked = settings.local_only;
      input("autostart").checked = data.autostart;
      el("backend").querySelectorAll<HTMLInputElement>("input").forEach((option) => {
        option.checked = option.value === settings.backend;
      });
      el("ptt-mode").querySelectorAll<HTMLInputElement>("input").forEach((option) => {
        option.checked = option.value === v.ptt_mode;
      });
      el("voice-lang").querySelectorAll<HTMLInputElement>("input").forEach((option) => {
        option.checked = option.value === v.language;
      });
      el("stt-backend").querySelectorAll<HTMLInputElement>("input").forEach((option) => {
        option.checked = option.value === v.stt_backend;
      });
      fillSelect(
        select("mic-device"),
        [{ value: "", label: "Mặc định của Windows" }, ...data.devices.mics.map((m) => ({ value: m, label: m }))],
        v.mic,
      );
      fillSelect(
        select("speaker-device"),
        [{ value: "", label: "Mặc định của Windows" }, ...data.devices.speakers.map((s) => ({ value: s, label: s }))],
        v.speaker,
      );
      fillSelect(
        select("voice-vi"),
        data.devices.vi_voices.map((name) => ({ value: name, label: name })),
        v.voice_vi,
      );
      fillSelect(
        select("voice-en"),
        data.devices.en_voices.map((name) => ({ value: name, label: name })),
        v.voice_en,
      );
      input("voice-speed").value = String(v.speed);
      el("voice-speed-val").textContent = formatSpeed(v.speed);
      select("speak-replies").value = v.speak_replies;
      input("voice-ducking").checked = v.ducking;
      input("voice-wake").checked = v.wake_word;
      input("voice-headphone").checked = v.headphone_mode;
      select("voice-idle").value = String(v.idle_timeout_secs);
      input("hk-open").value = v.open_hotkey;
      input("hk-ptt").value = v.ptt_hotkey;
      input("hk-stop").value = v.stop_hotkey;
    }
    syncPersonaControls();
    renderMemories();
    renderMcpServers();
    renderUsage(data.usage);
    el("key-status").textContent = data.has_key
      ? `Khóa API đã được lưu bằng Windows DPAPI (${settings.base_url || "chưa có URL"}).`
      : "Chưa lưu API key.";
    el("local-status").textContent = data.local_ready ? "Gói Qwen đã cài." : "Gói tùy chọn · khoảng 2,8 GB";
    el("voice-pack-status").textContent = data.voice_ready
      ? `Gói giọng nói đã sẵn sàng · Phím nói: ${v.ptt_hotkey || "Tắt"}`
      : "Chưa cài Gói giọng nói · Bấm Tự nhận gói cục bộ hoặc Chọn thư mục gói.";
    const hkWarn = el("hotkey-warning");
    hkWarn.hidden = !data.hotkey_warning;
    hkWarn.textContent = data.hotkey_warning ?? "";
    const activeModel = workspace?.config.model?.trim() || "";
    const baseMode = settings.local_only
      ? "Qwen cục bộ"
      : data.has_key && settings.base_url
        ? (activeModel || "Thiếu Model ID (vào Cài đặt)")
        : "Chưa kết nối";
    el("mode").textContent = data.voice_ready ? `${baseMode} · Thoại sẵn sàng` : baseMode;
    el("mic-btn").title = v.ptt_mode === "toggle"
      ? `Bấm để nói (${v.ptt_hotkey || "không phím tắt"})`
      : `Giữ để nói (${v.ptt_hotkey || "không phím tắt"})`;
  }

  function busy() {
    el<HTMLButtonElement>("send").disabled = !!turn || !!navigation || settingsBusy || !view || !snapshot;
    el<HTMLButtonElement>("mic-btn").disabled = settingsBusy || !view || !snapshot;
    el<HTMLButtonElement>("mic-btn").classList.toggle("recording", voicePhase === "listening");
    el("stop-turn").hidden = !turn;
    el<HTMLButtonElement>("stop-turn").disabled = false;
    el("stop-voice").hidden = !!turn || (voicePhase !== "listening" && voicePhase !== "speaking");
    const sessionBusy = !!navigation || settingsBusy || !view;
    for (const id of ["workspace", "create-workspace", "create-presets", "attach"]) el<HTMLButtonElement>(id).disabled = sessionBusy;
    select("quick-persona").disabled = !!turn || sessionBusy || !snapshot;
    el("workspace-items").querySelectorAll("button").forEach((button) => { button.disabled = sessionBusy; });
    el<HTMLButtonElement>("attach").disabled ||= !workspace?.config.folders.length;
    for (const id of ["new", "session-actions"]) el<HTMLButtonElement>(id).disabled = sessionBusy;
    el("session-list").querySelectorAll("button").forEach((button) => { button.disabled = sessionBusy; });
    el<HTMLButtonElement>("delete-session").disabled = sessionBusy || (!!turn && turn.workspace === workspace?.active && turn.session === view?.active);
    document.querySelectorAll<HTMLInputElement | HTMLButtonElement | HTMLSelectElement | HTMLTextAreaElement>(
      "#profile :is(input, button, select, textarea)")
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
    select("reasoning-effort").value = data.config.reasoning_effort ?? "";
    select("ws-persona").value = data.config.persona_preset ?? "";
    select("ws-speak").value = data.config.speak_replies ?? "";
    input("ws-low-vram").checked = !!data.config.low_vram;
    input("ws-clipboard").checked = data.config.allow_clipboard ?? true;
    input("ws-vision").checked = data.config.allow_vision ?? true;
    el<HTMLTextAreaElement>("rules").value = data.config.rules;
    for (const name of Object.keys(tools)) input(name).checked = data.config.tools.includes(name);
    wsMcpSelected = new Set(data.config.mcp_servers ?? []);
    apps = Object.assign(Object.create(null), data.config.apps);
    renderApps();
    renderMcpServers();
    renderResources();
    showSession(data.chat);
    if (snapshot) showState(snapshot, false);
    void refreshUsageSummary();
  }

  function changeWorkspace(command?: "create_workspace" | "select_workspace" | "create_preset_workspaces", args?: Record<string, unknown>) {
    if (navigation || settingsBusy || !workspace) return;
    el("session-status").textContent = "";
    navigation = (async () => {
      let note = "";
      if (command === "create_preset_workspaces") note = await invoke<string>(command);
      else if (command) await invoke(command, args);
      showWorkspace(await invoke<WorkspaceView>("get_workspace"));
      if (note) el("session-status").textContent = note;
      tab(false);
    })().catch((error) => {
      el("session-status").textContent = String(error);
    }).finally(() => { navigation = undefined; busy(); });
    busy();
  }

  function showSession(data: SessionView) {
    const switched = view && view.active !== data.active;
    if (switched) { prompt.value = ""; setAttachment(); }
    view = data;
    el("chat-title").textContent = data.sessions.find(({ id }) => id === data.active)!.title.normalize("NFC");
    el("session-list").replaceChildren(...data.sessions.map(({ id, title }) => {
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
      const hasSteps = !!(entry._jarvis_steps && entry._jarvis_steps.length);
      if (!entry.content && !hasSteps) continue;
      if (entry.role === "user" && entry.content) message("Bạn", entry.content, false);
      if (entry.role === "assistant") {
        message("Jarvis", entry.content ?? "", true, entry._jarvis_steps, false);
      }
    }
    if (pending) {
      message("Bạn", pending.prompt, false);
      const body = message("Jarvis", pending.text, true, pending.steps, true);
      body.id = "streaming-response";
      body.parentElement!.id = "streaming-article";
    }
    el("chat-status").textContent = pending?.status ?? "";
    if (switched) void refreshUsageSummary();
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

  async function saveAll(deleteKey: boolean): Promise<string> {
    const old = snapshot.settings;
    const voice: VoiceSettings = deleteKey ? old.voice : {
      ptt_mode: el("ptt-mode").querySelector<HTMLInputElement>("input:checked")!.value,
      language: el("voice-lang").querySelector<HTMLInputElement>("input:checked")!.value,
      mic: select("mic-device").value,
      speaker: select("speaker-device").value,
      voice_vi: select("voice-vi").value,
      voice_en: select("voice-en").value,
      speed: Number(input("voice-speed").value),
      speak_replies: select("speak-replies").value,
      ducking: input("voice-ducking").checked,
      wake_word: input("voice-wake").checked,
      headphone_mode: input("voice-headphone").checked,
      stt_backend: el("stt-backend").querySelector<HTMLInputElement>("input:checked")!.value,
      idle_timeout_secs: Number(select("voice-idle").value),
      open_hotkey: input("hk-open").value.trim(),
      ptt_hotkey: input("hk-ptt").value.trim(),
      stop_hotkey: input("hk-stop").value.trim(),
    };
    const settings: Settings = deleteKey ? old : {
      ...old,
      base_url: input("base-url").value,
      background: input("background").checked,
      fallback: input("fallback").checked,
      local_only: input("local-only").checked,
      backend: el("backend").querySelector<HTMLInputElement>("input:checked")!.value,
      voice,
      persona_preset: select("persona-preset").value || "jarvis_ironman",
      user_title: input("user-title").value.trim() || "bạn",
      persona_note: el<HTMLTextAreaElement>("persona-note").value,
      auto_memory: input("auto-memory").checked,
      game_recorder: select("game-recorder").value,
      input_price_per_m: Number(input("input-price").value) || 0,
      output_price_per_m: Number(input("output-price").value) || 0,
    };
    const auto = input("autostart").checked;
    const saved = await invoke<Snapshot>("save_settings", { settings, apiKey: deleteKey ? "" : input("api-key").value, deleteKey });
    if (!deleteKey) {
      let modelVal = input("model").value.trim();
      if (!modelVal && saved.has_key && saved.settings.base_url && !saved.settings.local_only) {
        try {
          const models = await invoke<string[]>("list_cloud_models", { baseUrl: saved.settings.base_url, apiKey: "" });
          populateModelChoices(models);
          if (models.length) {
            modelVal = models[0];
            input("model").value = modelVal;
          }
        } catch {
          // User can still type Model ID manually if /models is unsupported.
        }
      }
      workspace.config = await invoke<WorkspaceConfig>("save_workspace", {
        workspaceId: workspace.active,
        model: modelVal,
        reasoningEffort: select("reasoning-effort").value,
        personaPreset: select("ws-persona").value,
        rules: el<HTMLTextAreaElement>("rules").value,
        tools: Object.keys(tools).filter((name) => input(name).checked),
        apps,
        speakReplies: select("ws-speak").value,
        lowVram: input("ws-low-vram").checked,
        allowClipboard: input("ws-clipboard").checked,
        allowVision: input("ws-vision").checked,
        mcpServers: Array.from(wsMcpSelected),
      });
      input("model").value = workspace.config.model;
    }
    showState(saved, true);
    if (view.messages.length && (deleteKey || old.base_url !== saved.settings.base_url || old.local_only !== saved.settings.local_only)) {
      showSession(await invoke("edit_session", { workspaceId: workspace.active, edit: { type: "create" } }));
    }
    if (!deleteKey && auto !== saved.autostart) {
      await invoke("set_autostart", { enabled: auto });
      showState(await invoke("get_settings"), true);
    }
    if (deleteKey) return "Đã xóa API key.";
    if (!saved.settings.local_only && saved.has_key && !workspace.config.model) {
      return "Đã lưu URL & khóa API — hãy nhập Model ID phía trên để hoàn tất kết nối.";
    }
    return workspace.config.model && saved.has_key && !saved.settings.local_only
      ? `Đã lưu cài đặt · Đang dùng model ${workspace.config.model}.`
      : "Đã lưu cài đặt.";
  }

  function populateModelChoices(models: string[]) {
    const datalist = el("cloud-models");
    datalist.replaceChildren(...models.map((id) => {
      const opt = document.createElement("option");
      opt.value = id;
      return opt;
    }));
    const picker = select("model-picker");
    if (!models.length) {
      picker.hidden = true;
      return;
    }
    picker.hidden = false;
    const current = input("model").value.trim();
    picker.replaceChildren(
      ...[{ id: "", label: `— Chọn nhanh từ ${models.length} model tìm thấy —` }, ...models.map((id) => ({ id, label: id }))].map(({ id, label }) => {
        const opt = document.createElement("option");
        opt.value = id;
        opt.textContent = label;
        opt.selected = id === current;
        return opt;
      }),
    );
  }

  select("model-picker").onchange = () => {
    const chosen = select("model-picker").value;
    if (chosen) input("model").value = chosen;
  };

  function message(
    label: string,
    content: string,
    assistant: boolean,
    steps?: ToolStepPayload[],
    isLive = false,
  ) {
    welcome.remove();
    const block = document.createElement("article");
    block.className = assistant ? "assistant" : "user";
    const name = document.createElement("strong");
    name.textContent = label;
    const body = document.createElement("p");
    body.textContent = content.normalize("NFC");
    block.append(name, body);
    if (assistant && steps?.length) {
      renderTimelineInto(block, steps, isLive);
    }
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
      el("settings-status").textContent = !snapshot.has_key
        ? "Nhập Base URL, API key và bấm Lưu tất cả cài đặt."
        : "Nhập hoặc tải Model ID trong mục Kết nối AI Cloud rồi bấm Lưu tất cả cài đặt.";
      return;
    }
    const current: Turn = {
      workspace: workspace.active,
      session: view.active,
      history: view.messages,
      prompt: text,
      text: "",
      status: "Đang chờ phản hồi…",
      steps: [],
    };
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
    events.onmessage = (evt) => {
      if (turn !== current) return;
      if (evt.type === "text") {
        current.text += evt.value;
        if (showingTurn()) {
          el("streaming-response").append(evt.value);
          messages.scrollTop = messages.scrollHeight;
        }
      } else if (evt.type === "provider") {
        provider = evt.value;
        current.status = provider;
      } else if (evt.type === "tool_step") {
        upsertStep(current.steps, evt.value);
        current.status = `${friendlyToolStepName(evt.value.name)}${evt.value.summary ? ` · ${evt.value.summary}` : ""}`;
        if (showingTurn()) {
          const art = document.getElementById("streaming-article");
          if (art) renderTimelineInto(art, current.steps, true);
          messages.scrollTop = messages.scrollHeight;
        }
      } else {
        current.status = tools[evt.value] ?? friendlyToolStepName(evt.value);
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
        navigation = Promise.all([
          invoke<SessionView>("get_sessions", { workspaceId: current.workspace }),
          invoke<Snapshot>("get_settings"),
        ]).then(([updated, snap]) => {
          showSession(updated);
          showState(snap, false);
          status.textContent = result;
        }).catch((error) => { status.textContent = String(error); }).finally(() => {
          navigation = undefined;
          busy();
        });
      } else {
        void invoke<Snapshot>("get_settings").then((snap) => showState(snap, false)).catch(() => {});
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

  function bindHotkeyRecorder(node: HTMLInputElement) {
    node.addEventListener("keydown", (event) => {
      if (event.key === "Tab") return;
      event.preventDefault();
      if (event.key === "Backspace" || event.key === "Delete") {
        node.value = "";
        return;
      }
      if (["Control", "Shift", "Alt", "Meta"].includes(event.key)) return;
      const parts: string[] = [];
      if (event.ctrlKey) parts.push("Ctrl");
      if (event.shiftKey) parts.push("Shift");
      if (event.altKey) parts.push("Alt");
      if (event.metaKey) parts.push("Win");
      let mainKey = event.key;
      if (mainKey === " ") mainKey = "Space";
      else if (mainKey === "`" || mainKey === "~") mainKey = "`";
      else if (mainKey === "Escape") mainKey = "Esc";
      else if (mainKey.length === 1) mainKey = mainKey.toUpperCase();
      else if (!/^F([1-9]|1[0-2])$/i.test(mainKey)) return;
      if (!parts.length && !/^F([1-9]|1[0-2])$/i.test(mainKey)) return;
      parts.push(mainKey.toUpperCase().startsWith("F") && mainKey.length <= 3 ? mainKey.toUpperCase() : mainKey);
      node.value = parts.join("+");
    });
  }

  for (const id of ["hk-open", "hk-ptt", "hk-stop"]) bindHotkeyRecorder(input(id));
  input("voice-speed").oninput = () => {
    el("voice-speed-val").textContent = formatSpeed(Number(input("voice-speed").value));
  };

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

  const micBtn = el<HTMLButtonElement>("mic-btn");
  let pointerHeld = false;
  micBtn.onpointerdown = (event) => {
    if (micBtn.disabled) return;
    if (snapshot?.settings.voice.ptt_mode === "toggle") {
      void invoke("voice_ptt", { pressed: true });
      return;
    }
    pointerHeld = true;
    micBtn.setPointerCapture(event.pointerId);
    void invoke("voice_ptt", { pressed: true });
  };
  const releaseMicPointer = () => {
    if (!pointerHeld) return;
    pointerHeld = false;
    void invoke("voice_ptt", { pressed: false });
  };
  micBtn.onpointerup = releaseMicPointer;
  micBtn.onpointercancel = releaseMicPointer;
  micBtn.onclick = (event) => {
    if (event.detail === 0) void invoke("voice_ptt", { pressed: true });
  };
  el("stop-voice").onclick = () => void invoke("stop_voice");
  el("stop-turn").onclick = () => {
    el("chat-status").textContent = "Đang dừng khẩn cấp lượt thực thi…";
    void invoke("cancel_turn");
  };

  select("mcp-transport").onchange = syncMcpTransportFields;
  el("clear-mcp-form").onclick = () => clearMcpForm();
  el("open-mcp-json").onclick = () => {
    const box = el("mcp-json-box");
    box.hidden = !box.hidden;
    if (!box.hidden) el<HTMLTextAreaElement>("mcp-json-input").focus();
  };
  el("cancel-mcp-json").onclick = () => {
    el("mcp-json-box").hidden = true;
  };
  el("save-mcp").onclick = () => void action(async () => {
    const name = input("mcp-name").value.trim();
    if (!name) return "Hãy nhập tên hiển thị cho MCP Server.";
    const transport = select("mcp-transport").value;
    const server = {
      id: editingMcpId || input("mcp-id").value.trim(),
      name,
      transport,
      command: input("mcp-command").value.trim(),
      args: parseArgsInput(input("mcp-args").value),
      cwd: input("mcp-cwd").value.trim(),
      url: input("mcp-url").value.trim(),
      env: parseKeyValueLines(el<HTMLTextAreaElement>("mcp-env").value, "="),
      headers: parseKeyValueLines(el<HTMLTextAreaElement>("mcp-headers").value, ":"),
      keep_existing_secrets: true,
    };
    const updated = await invoke<Snapshot>("save_mcp_server", { server });
    const savedId = server.id || updated.mcp_servers[updated.mcp_servers.length - 1]?.id;
    if (savedId && !editingMcpId) {
      wsMcpSelected.add(savedId);
    }
    clearMcpForm();
    showState(updated, false);
    return `Đã lưu MCP server “${name}” (khóa bí mật được bảo vệ bằng DPAPI). Bấm Kiểm tra để tải danh sách tool.`;
  }, "mcp-status");
  el("import-mcp-btn").onclick = () => void action(async () => {
    const rawJson = el<HTMLTextAreaElement>("mcp-json-input").value.trim();
    if (!rawJson) return "Hãy dán cấu hình JSON trước khi bấm Nhập.";
    const res = await invoke<{ imported: number; snapshot: Snapshot }>("import_mcp_json", { rawJson });
    for (const srv of res.snapshot.mcp_servers) {
      wsMcpSelected.add(srv.id);
    }
    el<HTMLTextAreaElement>("mcp-json-input").value = "";
    el("mcp-json-box").hidden = true;
    showState(res.snapshot, false);
    return `Đã nhập thành công ${res.imported} MCP server và tự chọn cho Workspace hiện tại. Nhớ bấm Lưu tất cả cài đặt!`;
  }, "mcp-status");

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
  el("create-presets").onclick = () => {
    workspaceMenu.hidePopover();
    changeWorkspace("create_preset_workspaces");
  };
  el("cancel-workspace").onclick = () => workspaceDialog.close();
  el<HTMLFormElement>("workspace-dialog-form").onsubmit = (event) => {
    event.preventDefault();
    workspaceDialog.close();
    changeWorkspace("create_workspace", { name: input("workspace-name").value.normalize("NFC") });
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

  select("quick-persona").onchange = () => {
    const chosen = select("quick-persona").value;
    void (async () => {
      try {
        const updated = await invoke<Snapshot>("set_persona_preset", { preset: chosen });
        if (workspace?.config.persona_preset) {
          workspace.config = await invoke<WorkspaceConfig>("save_workspace", {
            workspaceId: workspace.active,
            model: workspace.config.model,
            reasoningEffort: workspace.config.reasoning_effort ?? "",
            personaPreset: chosen,
            rules: workspace.config.rules,
            tools: workspace.config.tools,
            apps: workspace.config.apps,
            speakReplies: workspace.config.speak_replies ?? "",
            lowVram: !!workspace.config.low_vram,
            allowClipboard: workspace.config.allow_clipboard ?? true,
            allowVision: workspace.config.allow_vision ?? true,
            mcpServers: workspace.config.mcp_servers ?? [],
          });
          select("ws-persona").value = chosen;
        }
        showState(updated, true);
        const label = personas.find((p) => p.value === chosen)?.label ?? chosen;
        el("chat-status").textContent = `Đã đổi sang tính cách: ${label}`;
      } catch (error) {
        el("chat-status").textContent = String(error);
      }
    })();
  };

  const addMemoryNow = () => void action(async () => {
    const fact = input("memory-input").value.trim();
    if (!fact) return "Nhập thông tin cần ghi nhớ trước.";
    const wsOnly = input("memory-ws-only").checked;
    const category = select("memory-category").value;
    const updated = await invoke<Snapshot>("edit_memory", {
      addFact: fact.normalize("NFC"),
      category,
      workspaceOnly: wsOnly,
      removeId: null,
      clearAll: false,
    });
    input("memory-input").value = "";
    showState(updated, false);
    return "Đã lưu vào bộ nhớ cá nhân.";
  }, "memory-status");
  el("add-memory").onclick = addMemoryNow;
  el("clear-memories").onclick = () => {
    if (!snapshot?.memories.length) return;
    if (window.confirm("Xóa toàn bộ ký ức cá nhân đã lưu của Jarvis?")) {
      void action(async () => {
        const updated = await invoke<Snapshot>("edit_memory", {
          addFact: null,
          category: null,
          workspaceOnly: false,
          removeId: null,
          clearAll: true,
        });
        showState(updated, false);
        return "Đã xóa toàn bộ bộ nhớ cá nhân.";
      }, "memory-status");
    }
  };
  input("memory-input").onkeydown = (event) => {
    if (event.key === "Enter" && !event.isComposing) {
      event.preventDefault();
      addMemoryNow();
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
  el("example").onclick = () => { prompt.value = "Kiểm tra mức sử dụng CPU, RAM, GPU và dung lượng ổ đĩa hiện tại."; prompt.focus(); };
  el("composer").addEventListener("submit", send);
  prompt.onkeydown = (event) => {
    if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
      event.preventDefault();
      el<HTMLFormElement>("composer").requestSubmit();
    }
  };
  el("profile").onsubmit = (event) => { event.preventDefault(); void action(() => saveAll(false)); };
  el("delete-key").onclick = () => void action(() => saveAll(true));
  el("fetch-models").onclick = () => void action(async () => {
    const models = await invoke<string[]>("list_cloud_models", {
      baseUrl: input("base-url").value,
      apiKey: input("api-key").value,
    });
    populateModelChoices(models);
    if (!input("model").value.trim() && models.length) {
      input("model").value = models[0];
      select("model-picker").value = models[0];
    }
    return `Đã tải ${models.length} model từ endpoint. Bấm Lưu tất cả cài đặt để áp dụng.`;
  });
  el("test-cloud").onclick = () => void action(async () => {
    await saveAll(false);
    return await invoke<string>("test_connection", { workspaceId: workspace.active, useLocal: false });
  });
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
  el("import-voice-auto").onclick = () => void action(async () => {
    showState(await invoke<Snapshot>("import_voice_pack", { autoLocal: true }), true);
    return "Đã kích hoạt Gói giọng nói từ thư mục cục bộ.";
  });
  el("import-voice-folder").onclick = () => void action(async () => {
    const updated = await invoke<Snapshot>("import_voice_pack", { autoLocal: false });
    showState(updated, true);
    return updated.voice_ready ? "Đã nhập Gói giọng nói." : "";
  });
  el("remove-voice").onclick = () => {
    if (window.confirm("Gỡ cấu hình Gói giọng nói khỏi hồ sơ hiện tại?")) void action(async () => {
      showState(await invoke<Snapshot>("remove_voice_pack"), true);
      return "Đã gỡ Gói giọng nói.";
    });
  };
  el("test-mic").onclick = () => void action(() => invoke<string>("test_mic"));
  el("test-tts-vi").onclick = () => void action(() => invoke<string>("test_tts", { english: false }));
  el("test-tts-en").onclick = () => void action(() => invoke<string>("test_tts", { english: true }));
  el("audit").onclick = () => void action(async () => { await invoke("export_audit"); return ""; });
  async function persistAppsToWorkspace() {
    workspace.config = await invoke<WorkspaceConfig>("save_workspace", {
      workspaceId: workspace.active,
      model: input("model").value.trim(),
      reasoningEffort: select("reasoning-effort").value,
      personaPreset: select("ws-persona").value,
      rules: el<HTMLTextAreaElement>("rules").value,
      tools: Object.keys(tools).filter((name) => input(name).checked),
      apps,
      speakReplies: select("ws-speak").value,
      lowVram: input("ws-low-vram").checked,
      allowClipboard: input("ws-clipboard").checked,
      allowVision: input("ws-vision").checked,
      mcpServers: Array.from(wsMcpSelected),
    });
  }

  function inferAppNameFromPath(filePath: string): string {
    const fileName = filePath.split(/[\\/]/).pop() ?? "App";
    const stem = fileName.replace(/\.exe$/i, "").trim() || "App";
    return stem.charAt(0).toUpperCase() + stem.slice(1);
  }

  el("pick-app").onclick = () => void action(async () => {
    const path = await invoke<string | null>("pick_file", { model: false });
    if (!path) return "";
    const typedName = input("app-name").value.trim();
    const name = (typedName || inferAppNameFromPath(path)).slice(0, 80);
    apps[name] = path;
    input("app-name").value = "";
    renderApps();
    await persistAppsToWorkspace();
    return `Đã thêm “${name}” và lưu ngay vào workspace.`;
  }, "apps-status");
  el("scan-apps").onclick = () => void action(async () => {
    const discovered = await invoke<Record<string, string> | null>("scan_installed_apps");
    if (!discovered) return "";
    const totalFound = Object.keys(discovered).length;
    if (totalFound === 0) {
      return "Không tìm thấy tệp .exe ứng dụng phù hợp trong thư mục đã chọn.";
    }
    const existingPaths = new Set(Object.values(apps).map((p) => p.toLowerCase()));
    let added = 0;
    for (const [name, path] of Object.entries(discovered)) {
      if (!apps[name] && !existingPaths.has(path.toLowerCase())) {
        apps[name] = path;
        existingPaths.add(path.toLowerCase());
        added += 1;
      }
    }
    renderApps();
    if (added > 0) {
      await persistAppsToWorkspace();
    }
    return added
      ? `Tìm thấy ${totalFound} ứng dụng trong thư mục · Đã thêm mới ${added} ứng dụng và tự động lưu.`
      : `Tìm thấy ${totalFound} ứng dụng trong thư mục — tất cả đã có sẵn trong danh sách.`;
  }, "apps-status");

  busy();
  try {
    await listen<string | null>("workspace-changed", ({ payload }) => {
      if (payload) el("session-status").textContent = payload;
      else {
        workspaceRefresh = true;
        busy();
      }
    });
    await listen<OverlayState>("voice-state", ({ payload }) => {
      voicePhase = payload.phase;
      if (payload.detail && !turn) el("chat-status").textContent = payload.detail;
      else if (payload.phase === "idle" && !turn) el("chat-status").textContent = "";
      busy();
    });
    await listen<BackgroundTurnEvent>("background-turn", ({ payload }) => {
      if (!workspace || !view) return;
      const isCurrent = workspace.active === payload.workspace && view.active === payload.session;
      if (payload.phase === "started") {
        turn = {
          workspace: payload.workspace,
          session: payload.session,
          history: isCurrent ? view.messages : [],
          prompt: payload.prompt ?? "",
          text: "",
          status: "Đang xử lý lệnh thoại…",
          steps: [],
        };
        if (isCurrent) showSession(view);
        busy();
      } else if (turn && turn.workspace === payload.workspace && turn.session === payload.session) {
        if (payload.phase === "text" && payload.value) {
          turn.text += payload.value;
          if (isCurrent) {
            document.getElementById("streaming-response")?.append(payload.value);
            messages.scrollTop = messages.scrollHeight;
          }
        } else if (payload.phase === "status" && payload.value) {
          turn.status = payload.value;
          if (isCurrent) el("chat-status").textContent = turn.status;
        } else if (payload.phase === "tool_step" && payload.step) {
          upsertStep(turn.steps, payload.step);
          turn.status = `${friendlyToolStepName(payload.step.name)}${payload.step.summary ? ` · ${payload.step.summary}` : ""}`;
          if (isCurrent) {
            const art = document.getElementById("streaming-article");
            if (art) renderTimelineInto(art, turn.steps, true);
            el("chat-status").textContent = turn.status;
            messages.scrollTop = messages.scrollHeight;
          }
        } else if (payload.phase === "tool" && payload.value) {
          turn.status = tools[payload.value] ?? friendlyToolStepName(payload.value);
          if (isCurrent) el("chat-status").textContent = turn.status;
        } else if (payload.phase === "finished") {
          const finalStatus = payload.value ?? "";
          turn = undefined;
          if (isCurrent) {
            void Promise.all([
              invoke<SessionView>("get_sessions", { workspaceId: payload.workspace }),
              invoke<Snapshot>("get_settings"),
            ]).then(([updated, snap]) => {
              showSession(updated);
              showState(snap, false);
              el("chat-status").textContent = finalStatus;
            }).finally(() => busy());
          } else {
            void invoke<Snapshot>("get_settings").then((snap) => showState(snap, false)).catch(() => {});
            busy();
          }
        }
      }
    });
    await listen("memory-updated", () => {
      void invoke<Snapshot>("get_settings").then((snap) => showState(snap, false)).catch(() => {});
    });
    const [initial, initialWorkspace] = await Promise.all([invoke<Snapshot>("get_settings"), invoke<WorkspaceView>("get_workspace")]);
    showState(initial, true);
    showWorkspace(initialWorkspace);
    tab(false);
  } catch (error) {
    el("chat-status").textContent = String(error);
  } finally { busy(); }
}
