import { Channel, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "./style.css";

interface VoiceSettings {
  ptt_mode: string; language: string; mic: string; speaker: string;
  voice_vi: string; voice_en: string; speed: number; speak_replies: string;
  ducking: boolean; wake_word: boolean; wake_engine: string; headphone_mode: boolean;
  stt_provider: string; stt_local_model: string; stt_cloud_url: string; stt_cloud_model: string;
  stt_backend: string;
  tts_provider: string; tts_cloud_url: string; tts_cloud_model: string; tts_cloud_voice: string;
  idle_timeout_secs: number;
  open_hotkey: string; ptt_hotkey: string; stop_hotkey: string;
}
interface PiperStandaloneStatus {
  has_exe: boolean; has_vi: boolean; has_en: boolean;
}
interface VoiceComponentView {
  id: string; group: string; name: string; subtitle: string; description: string;
  size_label: string; disk_bytes?: number | null; filename: string;
  installed: boolean; active: boolean; removable: boolean; note: string;
  path?: string | null; requires?: string | null; requires_ready: boolean;
}
interface VoicePackSummary {
  stt_ready: boolean; stt_runtime: string; active_stt_model: string;
  python_onnx_ready: boolean; python_tts_ready: boolean; vieneu_ready: boolean;
  piper_vi_ready: boolean; piper_en_ready: boolean;
  oww_models_ready: boolean; oww_runnable: boolean;
  imported_source?: string | null; total_managed_bytes: number;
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
interface ModelPrice {
  input_per_m: number; output_per_m: number;
  cache_read_per_m: number; cache_write_per_m: number;
  source: string;
}
interface DailyTrendPoint {
  day: string; total_tokens: number; by_model: Record<string, number>;
}
interface ModelBreakdownRow {
  model: string; requests: number; success_count: number; failed_count: number; canceled_count: number;
  uncached_input_tokens: number; cache_read_tokens: number; cache_write_tokens: number;
  output_tokens: number; reasoning_tokens: number; total_tokens: number;
  avg_latency_secs: number; tps: number; estimated_cost_usd: number;
  price?: ModelPrice | null;
}
interface UsageAnalytics {
  stored_records: number; filtered_records: number; available_models: string[];
  total_requests: number; success_count: number; failed_count: number; canceled_count: number;
  success_rate: number; tps: number; rpm: number; avg_latency_secs: number;
  total_tokens: number; total_input_tokens: number; uncached_input_tokens: number;
  cache_read_tokens: number; cache_write_tokens: number; output_tokens: number;
  reasoning_tokens: number; cache_hit_rate: number; estimated_cost_usd: number;
  priced_requests: number; unpriced_requests: number;
  catalog_source: string; catalog_count: number; catalog_updated_at: number;
  trend_models: string[]; trend_days: DailyTrendPoint[];
  models: ModelBreakdownRow[];
}
interface McpServerView {
  id: string; name: string; transport: string;
  command: string; args: string[]; cwd: string; url: string;
  env_keys: string[]; header_keys: string[];
  tool_count?: number | null; tools: string[]; last_error?: string | null;
}
interface McpRuntimeStatus {
  npx: boolean; uvx: boolean; node: boolean; python: boolean; docker: boolean; winget: boolean;
}
interface McpCatalogField {
  key: string; label: string; kind: string; placeholder: string;
  required: boolean; secret: boolean; help_url?: string | null;
}
interface McpCatalogItem {
  id: string; name: string; category: string; description: string;
  transport: string; runtime: string; command: string; args: string[];
  url: string; fields: McpCatalogField[]; official: boolean;
}
interface McpCatalogResponse {
  catalog: McpCatalogItem[];
  runtimes: McpRuntimeStatus;
}
interface DiscoveredExternalMcp {
  source: string; source_path: string; id: string; name: string;
  transport: string; command: string; args: string[]; url: string;
  secret_keys: string[];
}
interface ToolStepPayload {
  step_id: string; step_index: number; name: string; summary: string;
  status: "running" | "done" | "error"; duration_ms?: number | null;
}
interface LocalModelView {
  id: string; name: string; family: string; size_label: string; vram_hint: string;
  quality_score: number; speed_score: number; description: string;
  installed: boolean; active: boolean;
  path?: string | null; disk_bytes?: number | null;
}
interface ResourceFolderInfo {
  id: string; label: string; path: string; exists: boolean; size_bytes: number;
}
interface DownloadedResourceItem {
  id: string; category: string; name: string; detail: string;
  path: string; is_dir: boolean; size_bytes: number;
  active: boolean; managed: boolean; removable: boolean;
  remove_kind: string; remove_target: string;
}
interface DownloadedResourcesOverview {
  root_dir: string; total_managed_bytes: number; total_items: number;
  folders: ResourceFolderInfo[]; items: DownloadedResourceItem[];
}
interface RecentRelease {
  tag: string; name: string; published_at: string; notes: string; url: string;
}
interface UpdateCheckResult {
  current_version: string; latest_version: string; has_update: boolean;
  download_url: string; sha256?: string | null; notes: string;
  published_at: string; asset_name: string; size_bytes?: number | null;
}
interface Settings {
  version: number; base_url: string; model: string; background: boolean;
  fallback: boolean; local_only: boolean; local_model: string; backend: string;
  tools: string[]; apps: Record<string, string>; voice: VoiceSettings;
  persona_preset: string; user_title: string; persona_note: string; auto_memory: boolean;
  game_recorder: string; input_price_per_m: number; output_price_per_m: number;
  auto_check_updates: boolean; update_url: string; onboarding_done: boolean;
}
interface Snapshot {
  settings: Settings; has_key: boolean; has_stt_key: boolean; has_tts_key: boolean; local_ready: boolean;
  local_models: LocalModelView[];
  voice_ready: boolean; piper_status: PiperStandaloneStatus; whisper_vulkan_ready: boolean;
  oww_ready: boolean; stt_models: string[];
  voice_summary: VoicePackSummary; voice_components: VoiceComponentView[];
  autostart: boolean; hotkey_warning?: string | null; devices: AudioDevices;
  memories: MemoryItem[]; usage: UsageSummary; mcp_servers: McpServerView[];
  app_version: string;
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
interface ScannedAppCandidate {
  name: string;
  path: string;
  icon_data_url?: string | null;
  recommended: boolean;
}
interface AppScanItem extends ScannedAppCandidate {
  selected: boolean;
  imported: boolean;
}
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
    manage_workspace: "Đổi Workspace hoặc tạo cuộc trò chuyện mới theo yêu cầu",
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
  let mcpCatalog: McpCatalogItem[] = [];
  let mcpRuntimes: McpRuntimeStatus | null = null;
  let selectedCatalogItem: McpCatalogItem | null = null;
  let registryResults: McpCatalogItem[] | null = null;
  let activeChatSuggestion: McpCatalogItem | null = null;
  const dismissedMcpSuggestions = new Set<string>();
  let pendingUpdate: UpdateCheckResult | null = null;
  let updateInstalling = false;
  let lastUpdateBannerText = "";
  let downloadedOverview: DownloadedResourcesOverview | null = null;
  let activeDownloadsFilter = "all";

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
      manage_workspace: "Chuyển Workspace / Cuộc trò chuyện",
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
      const bodyNode = article.querySelector(".msg-body, p");
      if (bodyNode) article.insertBefore(details, bodyNode);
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
          el<HTMLDetailsElement>("mcp-manual-details").open = true;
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
    renderMcpCatalog();
  }

  function isRuntimeAvailable(runtime: string): boolean {
    if (!mcpRuntimes) return true;
    switch (runtime) {
      case "npx": return mcpRuntimes.npx;
      case "uvx": return mcpRuntimes.uvx;
      case "node": return mcpRuntimes.node;
      case "python": return mcpRuntimes.python;
      case "docker": return mcpRuntimes.docker;
      default: return true;
    }
  }

  function renderMcpRuntimeBadges() {
    const box = el("mcp-runtime-badges");
    if (!mcpRuntimes) {
      box.replaceChildren();
      return;
    }
    const items: { key: "npx" | "uvx" | "docker"; label: string; ok: boolean; installRuntime?: string; installLabel?: string }[] = [
      { key: "npx", label: "Node / npx", ok: mcpRuntimes.npx, installRuntime: "npx", installLabel: "Cài Node.js" },
      { key: "uvx", label: "uv / uvx", ok: mcpRuntimes.uvx, installRuntime: "uvx", installLabel: "Cài uv" },
      { key: "docker", label: "Docker", ok: mcpRuntimes.docker },
    ];
    box.replaceChildren(...items.map((rt) => {
      const pill = document.createElement("span");
      pill.className = `mcp-runtime-pill ${rt.ok ? "ok" : "missing"}`;
      pill.textContent = `${rt.ok ? "✓" : "!"} ${rt.label}`;
      if (!rt.ok && rt.installRuntime && mcpRuntimes?.winget) {
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "secondary";
        btn.textContent = rt.installLabel ?? "Cài đặt";
        btn.disabled = settingsBusy;
        btn.onclick = () => {
          if (!window.confirm(`Cài đặt ${rt.label} tự động qua winget?`)) return;
          void action(async () => {
            const res = await invoke<{ message: string; runtimes: McpRuntimeStatus }>("install_mcp_runtime", {
              runtime: rt.installRuntime,
            });
            mcpRuntimes = res.runtimes;
            renderMcpRuntimeBadges();
            renderMcpCatalog();
            return res.message;
          }, "mcp-status");
        };
        pill.append(btn);
      }
      return pill;
    }));
  }

  function closeCatalogInstallPanel() {
    selectedCatalogItem = null;
    el("mcp-install-panel").hidden = true;
    el("mcp-install-fields").replaceChildren();
  }

  function openCatalogInstallPanel(item: McpCatalogItem) {
    selectedCatalogItem = item;
    el("mcp-install-title").textContent = `${item.name} (${item.id})`;
    el("mcp-install-desc").textContent = item.description;

    const note = el("mcp-install-runtime-note");
    if (!isRuntimeAvailable(item.runtime)) {
      note.hidden = false;
      note.textContent = `Lưu ý: Máy chưa có '${item.runtime}'. Bạn có thể bấm nút cài tự động ở thanh trạng thái phía trên trước khi kiểm tra kết nối.`;
    } else {
      note.hidden = true;
      note.textContent = "";
    }

    const fieldsBox = el("mcp-install-fields");
    if (!item.fields.length) {
      const quickHint = document.createElement("p");
      quickHint.className = "hint";
      quickHint.textContent = `Không cần nhập khóa bí mật. Sẽ chạy qua ${item.command} ${item.args.join(" ")}.`;
      fieldsBox.replaceChildren(quickHint);
    } else {
      fieldsBox.replaceChildren(...item.fields.map((field) => {
        const wrap = document.createElement("div");
        const label = document.createElement("label");
        const inputId = `mcp-cat-field-${field.key}`;
        label.htmlFor = inputId;
        label.textContent = field.label + (field.required ? " *" : "");
        if (field.help_url) {
          const link = document.createElement("a");
          link.href = field.help_url;
          link.target = "_blank";
          link.rel = "noopener noreferrer";
          link.className = "mcp-field-help";
          link.textContent = "Lấy token ↗";
          label.append(link);
        }

        const row = document.createElement("div");
        row.className = "mcp-field-row";
        const inp = document.createElement("input");
        inp.id = inputId;
        inp.type = field.secret ? "password" : "text";
        inp.placeholder = field.placeholder;
        inp.dataset.fieldKey = field.key;
        row.append(inp);

        if (field.kind === "folder") {
          const pickBtn = document.createElement("button");
          pickBtn.type = "button";
          pickBtn.className = "secondary";
          pickBtn.textContent = "Chọn thư mục";
          pickBtn.disabled = settingsBusy;
          pickBtn.onclick = () => void (async () => {
            try {
              const folder = await invoke<string | null>("pick_folder");
              if (folder) inp.value = folder;
            } catch (error) {
              el("mcp-status").textContent = String(error);
            }
          })();
          row.append(pickBtn);
        }

        wrap.append(label, row);
        return wrap;
      }));
    }

    const panel = el("mcp-install-panel");
    panel.hidden = false;
    panel.scrollIntoView({ behavior: "smooth", block: "nearest" });
    const firstInput = fieldsBox.querySelector<HTMLInputElement>("input");
    if (firstInput) firstInput.focus();
  }

  function renderMcpCatalog() {
    const grid = el("mcp-catalog-grid");
    const resetBtn = el("reset-mcp-catalog");
    resetBtn.hidden = registryResults === null;

    const sourceList = registryResults ?? mcpCatalog;
    if (!sourceList.length) {
      if (registryResults !== null) {
        const empty = document.createElement("p");
        empty.className = "hint";
        empty.textContent = "Không tìm thấy MCP tương thích (npm / pypi / HTTP) trên Official Registry.";
        grid.replaceChildren(empty);
      } else {
        grid.replaceChildren();
      }
      return;
    }
    const query = input("mcp-catalog-search").value.trim().toLowerCase();
    const installedIds = new Set((snapshot?.mcp_servers ?? []).map((s) => s.id));
    const filtered = registryResults !== null
      ? sourceList
      : sourceList.filter((item) => {
        if (!query) return true;
        return (
          item.name.toLowerCase().includes(query)
          || item.id.toLowerCase().includes(query)
          || item.category.toLowerCase().includes(query)
          || item.description.toLowerCase().includes(query)
        );
      });

    if (!filtered.length) {
      const empty = document.createElement("p");
      empty.className = "hint";
      empty.textContent = "Không tìm thấy MCP gợi ý phù hợp. Bạn có thể bấm “Tìm trên Registry” để tìm thêm.";
      grid.replaceChildren(empty);
      return;
    }

    grid.replaceChildren(...filtered.map((item) => {
      const card = document.createElement("article");
      card.className = "mcp-card";

      const head = document.createElement("div");
      head.className = "mcp-card-head";
      const title = document.createElement("strong");
      title.textContent = item.name;
      const badge = document.createElement("span");
      badge.className = "mem-badge";
      const isInstalled = installedIds.has(item.id);
      badge.textContent = isInstalled ? "Đã cài" : item.category;
      head.append(title, badge);

      const desc = document.createElement("p");
      desc.className = "mcp-card-desc";
      desc.textContent = item.description;

      const foot = document.createElement("div");
      foot.className = "mcp-card-foot";
      const tags = document.createElement("span");
      tags.className = "mcp-card-tags";
      const rtReady = isRuntimeAvailable(item.runtime);
      tags.textContent = `${item.runtime}${rtReady ? " · sẵn sàng" : " · thiếu runtime"}${item.fields.length ? " · cần cấu hình" : ""}`;

      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = isInstalled ? "secondary" : "primary";
      btn.textContent = isInstalled ? "Cấu hình lại" : "Cài nhanh";
      btn.disabled = settingsBusy;
      btn.onclick = () => openCatalogInstallPanel(item);

      foot.append(tags, btn);
      card.append(head, desc, foot);
      return card;
    }));
  }

  function renderExternalDiscovered(items: DiscoveredExternalMcp[]) {
    const box = el("mcp-external-box");
    const list = el("mcp-external-list");
    box.hidden = false;
    if (!items.length) {
      const li = document.createElement("li");
      const hint = document.createElement("span");
      hint.className = "hint";
      hint.textContent = "Không tìm thấy cấu hình MCP nào trong Claude Desktop, Cursor, VS Code, Windsurf hay Antigravity trên máy.";
      li.append(hint);
      list.replaceChildren(li);
      return;
    }

    const installedIds = new Set((snapshot?.mcp_servers ?? []).map((s) => s.id));
    list.replaceChildren(...items.map((item) => {
      const li = document.createElement("li");
      const info = document.createElement("div");
      info.className = "mcp-item-info";

      const badge = document.createElement("span");
      badge.className = "mem-badge";
      badge.textContent = item.source;

      const title = document.createElement("strong");
      title.textContent = `${item.name} (${item.id})`;

      const meta = document.createElement("span");
      meta.className = "mcp-meta";
      meta.textContent = item.transport === "http"
        ? item.url
        : `${item.command} ${item.args.join(" ")}`.trim();

      info.append(badge, title, meta);
      if (item.secret_keys.length) {
        const sec = document.createElement("span");
        sec.className = "mcp-meta";
        sec.textContent = `Khóa bí mật sẽ mã hóa DPAPI: ${item.secret_keys.join(", ")}`;
        info.append(sec);
      }

      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = installedIds.has(item.id) ? "secondary" : "primary";
      btn.textContent = installedIds.has(item.id) ? "Cập nhật từ nguồn" : "Nhập 1-click";
      btn.disabled = settingsBusy;
      btn.onclick = () => void action(async () => {
        const res = await invoke<{
          imported: number;
          ids: string[];
          workspace_mcp_servers?: string[] | null;
          snapshot: Snapshot;
        }>("import_external_mcp", {
          sourcePath: item.source_path,
          ids: [item.id],
          enableInWorkspace: workspace ? workspace.active : null,
        });
        if (res.workspace_mcp_servers && workspace) {
          workspace.config.mcp_servers = res.workspace_mcp_servers;
          wsMcpSelected = new Set(res.workspace_mcp_servers);
        }
        showState(res.snapshot, false);
        renderExternalDiscovered(items);
        return `Đã nhập MCP “${item.name}” từ ${item.source} (mã hóa DPAPI) và bật cho Workspace hiện tại.`;
      }, "mcp-status");

      li.append(info, btn);
      return li;
    }));
  }

  function matchMcpSuggestionForPrompt(text: string): McpCatalogItem | null {
    if (!mcpCatalog.length) return null;
    const lower = text.toLowerCase();
    const rules: { id: string; pattern: RegExp }[] = [
      { id: "github", pattern: /\b(github|pull request|repo|repository|commit|branch|issue)\b|\bpr\b/i },
      { id: "sqlite", pattern: /\b(sqlite|\.db\b|\.sqlite\b|sql query|truy vấn sql|cơ sở dữ liệu)\b/i },
      { id: "playwright", pattern: /\b(playwright|mở trình duyệt|tự động web|scrape|crawl|điền form web)\b/i },
      { id: "brave-search", pattern: /\b(brave search|tìm kiếm web|tra cứu tin tức|search web)\b/i },
      { id: "fetch", pattern: /\b(fetch url|đọc trang web|tóm tắt link|tải trang web|https?:\/\/)\b/i },
      { id: "context7", pattern: /\b(context7|tài liệu thư viện|docs thư viện|api docs)\b/i },
    ];
    for (const rule of rules) {
      if (!rule.pattern.test(lower)) continue;
      if (wsMcpSelected.has(rule.id) || dismissedMcpSuggestions.has(rule.id)) continue;
      const item = mcpCatalog.find((m) => m.id === rule.id);
      if (item) return item;
    }
    return null;
  }

  function updateChatMcpSuggestion(text: string) {
    const banner = el("mcp-chat-suggest");
    const matched = matchMcpSuggestionForPrompt(text);
    if (!matched) {
      activeChatSuggestion = null;
      banner.hidden = true;
      return;
    }
    activeChatSuggestion = matched;
    const installed = (snapshot?.mcp_servers ?? []).some((s) => s.id === matched.id);
    const label = el("mcp-chat-suggest-text");
    const actionBtn = el<HTMLButtonElement>("mcp-chat-suggest-action");
    if (installed) {
      label.textContent = `MCP “${matched.name}” đã cài nhưng đang tắt ở Workspace này.`;
      actionBtn.textContent = "Bật ngay";
    } else {
      label.textContent = `Gợi ý MCP: Cài nhanh “${matched.name}” để Jarvis hỗ trợ tác vụ này trực tiếp.`;
      actionBtn.textContent = "Cài nhanh";
    }
    banner.hidden = false;
  }

  async function loadMcpCatalog() {
    try {
      const res = await invoke<McpCatalogResponse>("get_mcp_catalog");
      mcpCatalog = res.catalog;
      mcpRuntimes = res.runtimes;
      renderMcpRuntimeBadges();
      renderMcpCatalog();
    } catch (error) {
      el("mcp-status").textContent = String(error);
    }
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
    const q = (document.getElementById("app-search") as HTMLInputElement | null)?.value.trim().toLowerCase() ?? "";
    const entries = Object.entries(apps).filter(([name, path]) =>
      !q || name.toLowerCase().includes(q) || path.toLowerCase().includes(q)
    );
    if (!entries.length) {
      const empty = document.createElement("li");
      const hint = document.createElement("span");
      hint.className = "hint";
      hint.textContent = q
        ? `Không tìm thấy ứng dụng nào khớp “${q}”.`
        : "Chưa có ứng dụng nào. Bấm “Chọn tệp .exe” hoặc “Quét thư mục ứng dụng”.";
      empty.append(hint);
      el("apps").replaceChildren(empty);
      return;
    }
    el("apps").replaceChildren(...entries.map(([name, path]) => {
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

  let activeSettingsTab = "general";
  function setSettingsTab(tabName: string) {
    activeSettingsTab = tabName;
    document.querySelectorAll<HTMLButtonElement>("#settings-tabs .tab-btn").forEach((btn) => {
      btn.setAttribute("aria-selected", String(btn.dataset.settingsTab === tabName));
    });
    document.querySelectorAll<HTMLElement>("#settings [data-tab]").forEach((panel) => {
      panel.hidden = panel.dataset.tab !== tabName;
    });
    el("settings-save-bar").hidden = tabName === "about" || tabName === "downloads";
    const mainEl = document.querySelector("main");
    if (mainEl) mainEl.scrollTop = 0;
    if (tabName === "memory") void refreshUsageAnalytics();
    if (tabName === "downloads") void refreshDownloadedResources();
  }

  function openSettingsAt(tabName: string) {
    setSettingsTab(tabName);
    tab(true);
  }

  function renderStatusBadges() {
    const box = document.getElementById("status-badges");
    if (!box || !snapshot) return;
    const v = snapshot.settings.voice;
    const sum = snapshot.voice_summary;
    const cloudSttSelected = v.stt_provider === "cloud" && !snapshot.settings.local_only;
    const sttActive = cloudSttSelected
      ? (snapshot.has_stt_key || (snapshot.has_key && !v.stt_cloud_url)) || !!sum?.stt_ready
      : !!sum?.stt_ready;
    const sttLabel = cloudSttSelected
      ? "STT: Cloud"
      : !sum?.stt_ready
        ? "STT: Chưa cài"
        : sum.stt_runtime === "vulkan" && v.stt_backend !== "cpu"
          ? "STT: Vulkan GPU"
          : "STT: CPU";

    const cloudTtsReady = v.tts_provider === "cloud" && !snapshot.settings.local_only;
    const ttsReady = !!sum?.vieneu_ready || !!sum?.piper_vi_ready || cloudTtsReady;
    const ttsTag = v.tts_provider === "cloud"
      ? "Cloud"
      : v.tts_provider === "sapi"
        ? "SAPI"
        : v.tts_provider === "local_python"
          ? (sum?.vieneu_ready ? "VieNeu" : sum?.python_tts_ready ? "Python" : "Chưa cài")
          : v.tts_provider === "piper_standalone"
            ? (sum?.piper_vi_ready ? "Piper" : "Chưa cài")
            : sum?.vieneu_ready
              ? "VieNeu"
              : sum?.piper_vi_ready
                ? "Piper"
                : cloudTtsReady
                  ? "Cloud"
                  : "SAPI";
    const ttsLabel = `TTS: ${ttsTag}`;
    const wakeActive = v.wake_word;
    const wakeEngineTag = v.wake_engine === "whisper"
      ? "Whisper"
      : (sum?.oww_runnable ? "OWW" : "Whisper");
    const wakeLabel = wakeActive ? `Wake: ${wakeEngineTag}` : "Wake: Tắt";
    const mcpCount = wsMcpSelected.size;
    const mcpLabel = `MCP: ${mcpCount}`;

    const mkPill = (text: string, active: boolean, targetTab: string, title: string) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = active ? "status-pill active" : "status-pill";
      btn.textContent = text;
      btn.title = title;
      btn.onclick = () => openSettingsAt(targetTab);
      return btn;
    };

    box.replaceChildren(
      mkPill(sttLabel, sttActive, "voice", "Mở cài đặt nguồn nhận dạng giọng nói (STT)"),
      mkPill(ttsLabel, ttsReady, "voice", "Mở cài đặt giọng đọc phản hồi tiếng Việt (TTS)"),
      mkPill(wakeLabel, wakeActive, "voice", "Mở cài đặt từ đánh thức rảnh tay"),
      mkPill(mcpLabel, mcpCount > 0, mcpCount > 0 ? "workspace" : "mcp", "Mở cài đặt MCP Servers"),
    );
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

  function formatCompact(n: number): string {
    if (n >= 1_000_000_000) return `${(n / 1_000_000_000).toFixed(1)}B`;
    if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
    if (n >= 10_000) return `${(n / 1_000).toFixed(1)}K`;
    if (n >= 1_000) return `${(n / 1_000).toFixed(2).replace(/\.00$/, "")}K`;
    return String(n);
  }

  function formatUsd(val: number): string {
    if (val >= 10) return `$${val.toFixed(2)}`;
    if (val >= 0.01) return `$${val.toFixed(3)}`;
    if (val > 0) return `$${val.toFixed(4)}`;
    return "$0.00";
  }

  const TREND_COLORS = ["#4da3ff", "#22c55e", "#a855f7", "#f59e0b", "#ec4899", "#14b8a6", "#64748b"];
  let activeUsageView = "overview";

  function setUsageSubView(viewName: string) {
    activeUsageView = viewName;
    document.querySelectorAll<HTMLButtonElement>(".usage-subtab").forEach((btn) => {
      btn.setAttribute("aria-selected", String(btn.dataset.usageView === viewName));
    });
    el("usage-view-overview").hidden = viewName !== "overview";
    el("usage-view-pricing").hidden = viewName !== "pricing";
  }

  function svgEl(tag: string, attrs: Record<string, string | number>): SVGElement {
    const node = document.createElementNS("http://www.w3.org/2000/svg", tag);
    for (const [k, v] of Object.entries(attrs)) {
      node.setAttribute(k, String(v));
    }
    return node;
  }

  function renderTokenTrend(data: UsageAnalytics) {
    const legend = el("usage-trend-legend");
    const chartWrap = el("usage-trend-chart");
    const colorMap = new Map<string, string>();
    data.trend_models.forEach((m, idx) => {
      colorMap.set(m, TREND_COLORS[idx % TREND_COLORS.length]);
    });

    legend.replaceChildren(...data.trend_models.map((m) => {
      const span = document.createElement("span");
      span.className = "trend-legend-item";
      const dot = document.createElement("i");
      dot.className = "kpi-dot";
      dot.style.background = colorMap.get(m) ?? "#64748b";
      span.append(dot, document.createTextNode(m));
      return span;
    }));

    if (!data.trend_days.length || data.total_tokens === 0) {
      const empty = document.createElement("p");
      empty.className = "hint";
      empty.textContent = "Chưa có dữ liệu token trong khoảng thời gian đã chọn.";
      chartWrap.replaceChildren(empty);
      return;
    }

    const W = 520;
    const H = 200;
    const padL = 46;
    const padR = 12;
    const padT = 10;
    const padB = 26;
    const plotW = W - padL - padR;
    const plotH = H - padT - padB;
    const maxTotal = Math.max(...data.trend_days.map((d) => d.total_tokens), 1);

    const svg = svgEl("svg", { viewBox: `0 0 ${W} ${H}`, role: "img", "aria-label": "Biểu đồ xu hướng token theo ngày" });

    // Grid lines
    for (let i = 0; i <= 4; i++) {
      const ratio = i / 4;
      const y = padT + plotH * (1 - ratio);
      svg.append(svgEl("line", {
        x1: padL, y1: y.toFixed(1), x2: W - padR, y2: y.toFixed(1),
        stroke: "currentColor", "stroke-opacity": "0.12", "stroke-width": "1",
      }));
      const lbl = svgEl("text", {
        x: padL - 6, y: (y + 3).toFixed(1),
        "text-anchor": "end", fill: "currentColor", "fill-opacity": "0.55", "font-size": "10",
      });
      lbl.textContent = i === 0 ? "0" : formatCompact(Math.round(maxTotal * ratio));
      svg.append(lbl);
    }

    const count = data.trend_days.length;
    const slotW = plotW / Math.max(count, 1);
    const barW = Math.max(6, Math.min(24, slotW * 0.62));
    const labelStep = count <= 8 ? 1 : Math.ceil(count / 6);

    data.trend_days.forEach((day, idx) => {
      const x = padL + idx * slotW + (slotW - barW) / 2;
      let yCursor = padT + plotH;
      for (const m of data.trend_models) {
        const val = day.by_model[m] ?? 0;
        if (val <= 0) continue;
        const h = Math.max(1.5, (val / maxTotal) * plotH);
        yCursor -= h;
        const rect = svgEl("rect", {
          x: x.toFixed(1), y: yCursor.toFixed(1), width: barW.toFixed(1), height: h.toFixed(1),
          rx: "1.5", fill: colorMap.get(m) ?? "#64748b",
        });
        const title = svgEl("title", {});
        title.textContent = `${day.day} · ${m}: ${formatNumber(val)} token`;
        rect.append(title);
        svg.append(rect);
      }

      if (idx % labelStep === 0 || idx === count - 1) {
        const xLbl = svgEl("text", {
          x: (x + barW / 2).toFixed(1), y: H - 6,
          "text-anchor": "middle", fill: "currentColor", "fill-opacity": "0.55", "font-size": "10",
        });
        xLbl.textContent = day.day;
        svg.append(xLbl);
      }
    });

    chartWrap.replaceChildren(svg);
  }

  function renderTokenBreakdown(data: UsageAnalytics) {
    const sum = data.uncached_input_tokens + data.cache_read_tokens + data.cache_write_tokens + data.output_tokens;
    const denom = Math.max(sum, 1);
    const segments = [
      { id: "uncached", val: data.uncached_input_tokens, color: "#4da3ff" },
      { id: "cache-read", val: data.cache_read_tokens, color: "#f59e0b" },
      { id: "cache-write", val: data.cache_write_tokens, color: "#ec4899" },
      { id: "output", val: data.output_tokens, color: "#22c55e" },
    ];

    const svg = el("usage-donut-svg");
    const r = 46;
    const cx = 60;
    const cy = 60;
    const circ = 2 * Math.PI * r;
    const ringBg = svgEl("circle", {
      cx, cy, r, fill: "none", stroke: "currentColor", "stroke-opacity": "0.12", "stroke-width": "14",
    });
    const nodes: SVGElement[] = [ringBg];
    if (sum > 0) {
      let offset = 0;
      for (const seg of segments) {
        if (seg.val <= 0) continue;
        const len = (seg.val / denom) * circ;
        const arc = svgEl("circle", {
          cx, cy, r, fill: "none", stroke: seg.color, "stroke-width": "14",
          "stroke-dasharray": `${len.toFixed(2)} ${(circ - len).toFixed(2)}`,
          "stroke-dashoffset": (-offset).toFixed(2),
          transform: `rotate(-90 ${cx} ${cy})`,
        });
        nodes.push(arc);
        offset += len;
      }
    }
    svg.replaceChildren(...nodes);

    const cacheShare = sum > 0 ? (data.cache_read_tokens / denom) * 100 : 0;
    el("usage-donut-pct").textContent = `${cacheShare.toFixed(1)}%`;
    el("usage-donut-sub").textContent = "Cache read share";

    for (const seg of segments) {
      const pct = sum > 0 ? (seg.val / denom) * 100 : 0;
      el(`tb-${seg.id}-val`).textContent = `${formatCompact(seg.val)} · ${pct.toFixed(1)}%`;
      el(`tb-${seg.id}-fill`).style.width = `${Math.min(100, pct).toFixed(1)}%`;
    }

    el("tb-input-total").textContent = formatCompact(data.total_input_tokens);
    el("tb-output-total").textContent = formatCompact(data.output_tokens);
    el("tb-reasoning-total").textContent = formatCompact(data.reasoning_tokens);
    el("tb-cache-hit-sub").textContent = `${data.cache_hit_rate.toFixed(1)}%`;

    el("res-success").textContent = formatCompact(data.success_count);
    el("res-failed").textContent = formatCompact(data.failed_count);
    el("res-canceled").textContent = formatCompact(data.canceled_count);
    el("perf-rpm").textContent = data.rpm.toFixed(2);
    el("perf-latency").textContent = `${data.avg_latency_secs.toFixed(1)} s`;
    el("cov-priced").textContent = formatCompact(data.priced_requests);
    el("cov-unpriced").textContent = formatCompact(data.unpriced_requests);
  }

  function renderPricingTable(data: UsageAnalytics) {
    const info = el("pricing-catalog-info");
    if (data.catalog_count > 0) {
      const when = data.catalog_updated_at
        ? new Date(data.catalog_updated_at * 1000).toLocaleString("vi-VN")
        : "";
      info.textContent = `Bảng giá đang dùng: ${data.catalog_source} (${formatNumber(data.catalog_count)} model${when ? `, cập nhật ${when}` : ""}) + bảng giá tích hợp offline.`;
    } else {
      info.textContent = "Đang dùng bảng giá tích hợp sẵn (offline) cho OpenAI, Anthropic Claude, Google Gemini, DeepSeek. Bấm “Đồng bộ models.dev” hoặc “Đồng bộ LiteLLM” ở trên để tải bảng giá mới nhất.";
    }

    const tbody = el("usage-models-tbody");
    if (!data.models.length) {
      const tr = document.createElement("tr");
      const td = document.createElement("td");
      td.colSpan = 8;
      td.className = "hint";
      td.textContent = "Chưa có dữ liệu model nào trong bộ lọc hiện tại.";
      tr.append(td);
      tbody.replaceChildren(tr);
      return;
    }

    tbody.replaceChildren(...data.models.map((row) => {
      const tr = document.createElement("tr");

      const tdModel = document.createElement("td");
      const strongModel = document.createElement("strong");
      strongModel.textContent = row.model;
      tdModel.append(strongModel);

      const tdReq = document.createElement("td");
      tdReq.textContent = `${formatNumber(row.requests)} (${row.success_count}/${row.failed_count}/${row.canceled_count})`;
      tdReq.title = "Tổng (Thành công / Thất bại / Đã hủy)";

      const tdTok = document.createElement("td");
      tdTok.textContent = `${formatCompact(row.uncached_input_tokens)} / ${formatCompact(row.cache_read_tokens)} / ${formatCompact(row.output_tokens)}`;
      tdTok.title = `Uncached: ${formatNumber(row.uncached_input_tokens)}, Cache Read: ${formatNumber(row.cache_read_tokens)}, Cache Write: ${formatNumber(row.cache_write_tokens)}, Output: ${formatNumber(row.output_tokens)}, Reasoning: ${formatNumber(row.reasoning_tokens)}`;

      const tdPerf = document.createElement("td");
      tdPerf.textContent = `${row.tps.toFixed(1)} · ${row.avg_latency_secs.toFixed(1)}s`;

      const tdRate = document.createElement("td");
      tdRate.textContent = row.price
        ? `$${row.price.input_per_m.toFixed(2)} / $${row.price.output_per_m.toFixed(2)}`
        : "Chưa có giá";
      if (row.price) {
        tdRate.title = `Input: $${row.price.input_per_m}/1M · Output: $${row.price.output_per_m}/1M · Cache Read: $${row.price.cache_read_per_m}/1M · Cache Write: $${row.price.cache_write_per_m}/1M`;
      }

      const tdCost = document.createElement("td");
      const costStrong = document.createElement("strong");
      costStrong.textContent = row.price ? formatUsd(row.estimated_cost_usd) : "—";
      tdCost.append(costStrong);

      const tdSrc = document.createElement("td");
      const badge = document.createElement("span");
      badge.className = `price-source-badge ${row.price ? "priced" : "unpriced"}`;
      badge.textContent = row.price ? row.price.source : "unpriced";
      tdSrc.append(badge);

      const tdAct = document.createElement("td");
      const editBtn = document.createElement("button");
      editBtn.type = "button";
      editBtn.className = "secondary";
      editBtn.textContent = "Sửa giá";
      editBtn.onclick = () => {
        input("price-override-model").value = row.model;
        input("price-override-in").value = String(row.price?.input_per_m ?? 0);
        input("price-override-out").value = String(row.price?.output_per_m ?? 0);
        input("price-override-cache-read").value = String(row.price?.cache_read_per_m ?? 0);
        input("price-override-cache-write").value = String(row.price?.cache_write_per_m ?? 0);
        setUsageSubView("pricing");
        input("price-override-in").focus();
      };
      tdAct.append(editBtn);

      tr.append(tdModel, tdReq, tdTok, tdPerf, tdRate, tdCost, tdSrc, tdAct);
      return tr;
    }));
  }

  function syncUsageFilterOptions(data: UsageAnalytics) {
    const modelSel = select("usage-filter-model");
    const prevModel = modelSel.value;
    fillSelect(
      modelSel,
      [{ value: "", label: "Tất cả model" }, ...data.available_models.map((m) => ({ value: m, label: m }))],
      data.available_models.includes(prevModel) ? prevModel : "",
    );

    const wsSel = select("usage-filter-workspace");
    const prevWs = wsSel.value;
    const wsOpts = [
      { value: "", label: "Tất cả workspace" },
      ...(workspace?.entries ?? []).map((w) => ({ value: String(w.id), label: w.name })),
    ];
    fillSelect(wsSel, wsOpts, wsOpts.some((o) => o.value === prevWs) ? prevWs : "");
  }

  function renderUsageAnalytics(data: UsageAnalytics) {
    syncUsageFilterOptions(data);
    el("usage-records-badge").textContent = `Đang thu thập cục bộ · ${formatCompact(data.stored_records)} bản ghi`;
    el("kpi-requests").textContent = formatCompact(data.total_requests);
    el("kpi-tps").textContent = data.tps.toFixed(1);
    el("kpi-tokens").textContent = formatCompact(data.total_tokens);
    el("kpi-success-rate").textContent = `${data.success_rate.toFixed(1)}%`;
    el("kpi-cache-hit").textContent = `${data.cache_hit_rate.toFixed(1)}%`;
    el("kpi-cost").textContent = formatUsd(data.estimated_cost_usd);

    renderTokenTrend(data);
    renderTokenBreakdown(data);
    renderPricingTable(data);
  }

  function renderUsage(usage: UsageSummary) {
    el("usage-turn").textContent = formatNumber(usage.last_turn_tokens);
    el("usage-session").textContent = formatNumber(usage.session_tokens);
    el("usage-workspace").textContent = formatNumber(usage.workspace_tokens);
    el("usage-total").textContent = formatNumber(usage.total_tokens);
  }

  async function refreshUsageAnalytics() {
    try {
      const timeRange = select("usage-filter-time").value || "all";
      const model = select("usage-filter-model").value || null;
      const wsRaw = select("usage-filter-workspace").value;
      const workspaceId = wsRaw ? Number(wsRaw) : null;
      const status = select("usage-filter-status").value || null;
      const analytics = await invoke<UsageAnalytics>("get_usage_analytics", {
        timeRange,
        model,
        workspaceId,
        status,
      });
      renderUsageAnalytics(analytics);
    } catch {
      // Non-critical UI telemetry refresh
    }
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
      if (activeSettingsTab === "memory" && !el("settings").hidden) {
        void refreshUsageAnalytics();
      }
    } catch {
      // Non-critical UI telemetry refresh
    }
  }

  function formatSpeed(val: number) {
    return `${val.toFixed(2).replace(".", ",")}x`;
  }

  function formatBytes(bytes?: number | null, showZero = false): string {
    if (bytes == null || bytes <= 0) return showZero ? "0 MB" : "";
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
    const mb = bytes / (1024 * 1024);
    if (mb >= 1024) return `${(mb / 1024).toFixed(2).replace(".", ",")} GB`;
    return `${mb.toFixed(1).replace(".", ",")} MB`;
  }

  async function revealInExplorer(path: string, statusId = "downloads-status") {
    try {
      await invoke("open_in_explorer", { path });
    } catch (error) {
      el(statusId).textContent = String(error);
    }
  }

  async function openManagedFolder(folderId: string, statusId: string) {
    try {
      const overview = downloadedOverview ?? await invoke<DownloadedResourcesOverview>("get_downloaded_resources");
      downloadedOverview = overview;
      const folder = overview.folders.find((f) => f.id === folderId);
      const target = folder?.path || overview.root_dir;
      await invoke("open_in_explorer", { path: target });
    } catch (error) {
      el(statusId).textContent = String(error);
    }
  }

  function downloadCategoryLabel(category: string): string {
    switch (category) {
      case "llm_model": return "Model AI cục bộ";
      case "llm_runtime": return "Runtime AI cục bộ";
      case "stt_runtime": return "Runtime STT";
      case "stt_model": return "Model nhận diện giọng";
      case "voice_runtime": return "Nền tảng Python ONNX";
      case "tts": return "Giọng đọc (TTS)";
      case "wake": return "Từ đánh thức";
      case "update": return "Bản cập nhật";
      default: return category;
    }
  }

  function matchesDownloadsFilter(category: string, filter: string): boolean {
    if (filter === "all") return true;
    if (filter === "llm") return category === "llm_model" || category === "llm_runtime";
    if (filter === "stt") return category === "stt_runtime" || category === "stt_model";
    if (filter === "tts") return category === "tts" || category === "voice_runtime";
    if (filter === "wake") return category === "wake" || category === "voice_runtime";
    return category === filter;
  }

  function renderDownloadedResources() {
    const data = downloadedOverview;
    if (!data) return;
    el("downloads-root-path").textContent = data.root_dir;
    el("downloads-total-size").textContent = formatBytes(data.total_managed_bytes, true);
    el("downloads-item-count").textContent = `${data.total_items} mục`;

    const folderBar = el("downloads-folder-buttons");
    folderBar.replaceChildren(...data.folders.map((folder) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "secondary";
      const sizeStr = folder.size_bytes > 0 ? ` (${formatBytes(folder.size_bytes)})` : "";
      btn.textContent = `${folder.label}${sizeStr}`;
      btn.title = folder.path;
      btn.onclick = () => void revealInExplorer(folder.path, "downloads-status");
      return btn;
    }));

    document.querySelectorAll<HTMLButtonElement>("#downloads-filters .downloads-filter-btn").forEach((btn) => {
      btn.setAttribute("aria-pressed", String((btn.dataset.dlFilter || "all") === activeDownloadsFilter));
    });

    const filtered = data.items.filter((item) => matchesDownloadsFilter(item.category, activeDownloadsFilter));
    const list = el("downloads-list");
    if (!filtered.length) {
      const emptyCard = document.createElement("div");
      emptyCard.className = "downloads-empty-card";
      const msg = document.createElement("p");
      msg.className = "hint";
      msg.textContent = data.items.length === 0
        ? "Chưa có model AI hay gói giọng nói nào được tải về máy. Bạn có thể tải từ tab “Chung & AI” hoặc “Giọng nói”."
        : "Không có tài nguyên nào thuộc nhóm đã chọn.";
      emptyCard.append(msg);
      if (data.items.length === 0) {
        const navActions = document.createElement("div");
        navActions.className = "actions";
        const goAiBtn = document.createElement("button");
        goAiBtn.type = "button";
        goAiBtn.className = "secondary";
        goAiBtn.textContent = "Đi tới Chung & AI";
        goAiBtn.onclick = () => setSettingsTab("general");
        const goVoiceBtn = document.createElement("button");
        goVoiceBtn.type = "button";
        goVoiceBtn.className = "secondary";
        goVoiceBtn.textContent = "Đi tới Giọng nói";
        goVoiceBtn.onclick = () => setSettingsTab("voice");
        navActions.append(goAiBtn, goVoiceBtn);
        emptyCard.append(navActions);
      }
      list.replaceChildren(emptyCard);
      return;
    }

    const lockEdits = settingsBusy || !!turn || !!navigation || updateInstalling || !snapshot;
    list.replaceChildren(...filtered.map((item) => {
      const card = document.createElement("article");
      card.className = `download-item-card${item.active ? " active" : ""}`;

      const head = document.createElement("div");
      head.className = "download-item-head";

      const left = document.createElement("div");
      const titleRow = document.createElement("div");
      titleRow.className = "download-item-title-row";
      const title = document.createElement("strong");
      title.textContent = item.name;
      const catBadge = document.createElement("span");
      catBadge.className = "mem-badge";
      catBadge.textContent = downloadCategoryLabel(item.category);
      titleRow.append(title, catBadge);

      const meta = document.createElement("div");
      meta.className = "download-item-meta";
      meta.textContent = item.detail;
      left.append(titleRow, meta);

      const badges = document.createElement("div");
      badges.className = "download-item-badges";
      const sizeTag = document.createElement("span");
      sizeTag.className = "download-size-tag";
      sizeTag.textContent = formatBytes(item.size_bytes, true);
      const stateBadge = document.createElement("span");
      stateBadge.className = "mem-badge";
      stateBadge.textContent = item.active
        ? "Đang dùng"
        : item.managed
          ? "Đã tải"
          : "Nguồn cục bộ";
      badges.append(sizeTag, stateBadge);

      head.append(left, badges);

      const pathRow = document.createElement("div");
      pathRow.className = "download-path-row";
      const pathCode = document.createElement("code");
      pathCode.className = "download-path-code";
      pathCode.textContent = item.path;
      pathCode.title = item.path;
      const copyBtn = document.createElement("button");
      copyBtn.type = "button";
      copyBtn.className = "secondary downloads-mini-btn";
      copyBtn.textContent = "Sao chép";
      copyBtn.onclick = () => copyTextFeedback(copyBtn, item.path, "Sao chép");
      pathRow.append(pathCode, copyBtn);

      const actions = document.createElement("div");
      actions.className = "download-item-actions";
      const openBtn = document.createElement("button");
      openBtn.type = "button";
      openBtn.className = "secondary";
      openBtn.textContent = "Xem trong Explorer";
      openBtn.onclick = () => void revealInExplorer(item.path, "downloads-status");
      actions.append(openBtn);

      if (item.removable) {
        const rmBtn = document.createElement("button");
        rmBtn.type = "button";
        rmBtn.className = "secondary danger downloads-delete-btn";
        rmBtn.textContent = "Gỡ";
        rmBtn.disabled = lockEdits;
        rmBtn.onclick = () => {
          if (!window.confirm(`Gỡ “${item.name}” (${formatBytes(item.size_bytes, true)}) khỏi ổ đĩa?`)) return;
          void action(async () => {
            const [updatedSnap, updatedOverview, msg] = await invoke<[Snapshot, DownloadedResourcesOverview, string]>(
              "delete_downloaded_resource",
              { kind: item.remove_kind, target: item.remove_target },
            );
            downloadedOverview = updatedOverview;
            showState(updatedSnap, false);
            syncVoiceDerivedUI(updatedSnap);
            renderDownloadedResources();
            return msg;
          }, "downloads-status");
        };
        actions.append(rmBtn);
      }

      card.append(head, pathRow, actions);
      return card;
    }));
  }

  async function refreshDownloadedResources() {
    try {
      downloadedOverview = await invoke<DownloadedResourcesOverview>("get_downloaded_resources");
      renderDownloadedResources();
    } catch (error) {
      el("downloads-status").textContent = String(error);
    }
  }

  function friendlySttModelLabel(fname: string): string {
    switch (fname.toLowerCase()) {
      case "ggml-small-q5_1.bin": return "Whisper Small Q5_1";
      case "ggml-large-v3-turbo-q5_0.bin": return "Large v3 Turbo Q5_0";
      case "ggml-large-v3-turbo-q8_0.bin": return "Large v3 Turbo Q8_0";
      case "ggml-large-v3-q5_0.bin": return "Large v3 Q5_0";
      case "ggml-large-v3-q8_0.bin": return "Large v3 Q8_0";
      case "ggml-phowhisper-large-q8_0.bin": return "PhoWhisper Large Q8_0";
      default: return fname;
    }
  }

  function friendlyViVoiceLabel(name: string, data: Snapshot): string {
    const vieneuReady = !!data.voice_summary?.vieneu_ready;
    const piperViReady = !!data.voice_summary?.piper_vi_ready;
    if (name === "Piper (Nhẹ)") {
      return piperViReady ? "Piper (Nữ · Sẵn sàng)" : "Piper (Nữ · Chưa tải)";
    }
    const gender = name === "Hải Đăng" || name === "Thiện Minh" ? "Nam" : "Nữ";
    return vieneuReady ? `${name} (${gender} · VieNeu)` : `${name} (${gender} · Cần gói VieNeu)`;
  }

  function updateTtsVoiceHint(data: Snapshot) {
    const sum = data.voice_summary;
    const chosenVi = select("voice-vi").value || data.settings.voice.voice_vi;
    const chosenProvider = select("tts-provider").value || data.settings.voice.tts_provider || "auto";
    const hintEl = el("tts-voice-hint");
    if (chosenProvider === "piper_standalone" && chosenVi !== "Piper (Nhẹ)") {
      hintEl.textContent = `Nguồn TTS đang khóa ở “Piper Standalone” (chỉ có 1 giọng nữ vi_VN-vais1000-medium), nên giọng “${chosenVi}” sẽ không được áp dụng. Chọn “Tự động” hoặc “Gói Python cục bộ” để dùng ${chosenVi}.`;
    } else if (!sum?.vieneu_ready && chosenVi !== "Piper (Nhẹ)") {
      hintEl.textContent = sum?.python_onnx_ready
        ? `Giọng “${chosenVi}” thuộc gói VieNeu-TTS v3 Turbo (chưa cài) — bấm “Tải & Cài” ở thẻ VieNeu phía trên để dùng giọng này; hiện tạm phát bằng ${sum?.piper_vi_ready ? "Piper Standalone (giọng nữ)" : "Windows SAPI"}.`
        : `Giọng “${chosenVi}” cần “Python 3.12 + ONNX Runtime” (mục 1) rồi cài “VieNeu-TTS v3 Turbo” (mục 3); hiện tạm phát bằng ${sum?.piper_vi_ready ? "Piper Standalone (giọng nữ)" : "Windows SAPI"}.`;
    } else if (sum?.vieneu_ready) {
      hintEl.textContent = "Gói Python VieNeu đang sẵn sàng (Hải Đăng & Thiện Minh: giọng Nam · Trúc Ly, Mai Anh, Thùy Dung: giọng Nữ).";
    } else {
      hintEl.textContent = "Đang dùng giọng nhẹ Piper Standalone (Nữ · vi_VN-vais1000-medium).";
    }
  }

  function syncVoiceDerivedUI(data: Snapshot) {
    const v = data.settings.voice;
    const sum = data.voice_summary;
    const autoTarget = sum?.active_stt_model ? ` · đang chọn ${friendlySttModelLabel(sum.active_stt_model)}` : "";
    const knownModels = new Set(data.stt_models || []);
    const selectedModel = v.stt_local_model && knownModels.has(v.stt_local_model) ? v.stt_local_model : "";
    fillSelect(
      select("stt-local-model"),
      [
        { value: "", label: `Tự động (ưu tiên chuẩn nhất${autoTarget})` },
        ...(data.stt_models || []).map((m) => ({ value: m, label: `${friendlySttModelLabel(m)} (${m})` })),
      ],
      selectedModel,
    );
    const currentVi = select("voice-vi").value || v.voice_vi;
    fillSelect(
      select("voice-vi"),
      data.devices.vi_voices.map((name) => ({ value: name, label: friendlyViVoiceLabel(name, data) })),
      currentVi,
    );
    el("oww-hint").textContent = sum?.oww_runnable
      ? "openWakeWord ONNX đã sẵn sàng (<80ms, CPU <1%)."
      : sum?.oww_models_ready
        ? "Đã tải file ONNX nhưng máy chưa có Python onnxruntime — chế độ Tự động sẽ dùng Whisper."
        : "Chưa có bộ openWakeWord (chế độ Tự động sẽ dùng Whisper nhận diện “Jarvis”).";
    updateTtsVoiceHint(data);
    el("clear-stt-key").hidden = !data.has_stt_key;
    el("clear-tts-key").hidden = !data.has_tts_key;
  }

  function renderVoicePackManager() {
    if (!snapshot) return;
    const sum = snapshot.voice_summary;
    const comps = snapshot.voice_components || [];

    const strip = el("voice-health-strip");
    const mkHealthPill = (text: string, cls: "ok" | "warn" | "") => {
      const span = document.createElement("span");
      span.className = `voice-health-pill${cls ? ` ${cls}` : ""}`;
      span.textContent = text;
      return span;
    };
    const sttPill = sum.stt_ready
      ? mkHealthPill(`STT: ${sum.stt_runtime === "vulkan" ? "GPU Vulkan" : "CPU"} · ${friendlySttModelLabel(sum.active_stt_model || "whisper")}`, "ok")
      : mkHealthPill("STT cục bộ: Chưa cài", "warn");
    const ttsPill = sum.vieneu_ready
      ? mkHealthPill("TTS Việt: VieNeu Python", "ok")
      : sum.piper_vi_ready
        ? mkHealthPill("TTS Việt: Piper Standalone", "ok")
        : mkHealthPill("TTS Việt: Windows SAPI dự phòng", "");
    const pyOnnxPill = sum.python_onnx_ready
      ? mkHealthPill("Python ONNX: Sẵn sàng", "ok")
      : (sum.oww_models_ready
        ? mkHealthPill("Python ONNX: Chưa cài (OWW cần gói này)", "warn")
        : mkHealthPill("Python ONNX: Chưa cài", ""));
    const owwPill = sum.oww_runnable
      ? mkHealthPill("Wake: openWakeWord sẵn sàng", "ok")
      : sum.oww_models_ready
        ? mkHealthPill("Wake: OWW thiếu Python ONNX (dùng Whisper)", "")
        : mkHealthPill("Wake: Whisper", "");
    const pills = [sttPill, ttsPill, pyOnnxPill, owwPill];
    if (sum.total_managed_bytes > 0) {
      pills.push(mkHealthPill(`Dung lượng: ${formatBytes(sum.total_managed_bytes)}`, ""));
    }
    if (sum.imported_source) {
      pills.push(mkHealthPill(`Nguồn cục bộ: ${sum.imported_source}`, ""));
    }
    strip.replaceChildren(...pills);

    const grid = el("voice-components-grid");
    const groups: { key: string; title: string }[] = [
      { key: "stt_runtime", title: "1. Nền tảng Runtime (STT GPU & Python ONNX)" },
      { key: "stt_model", title: "2. Model nhận diện giọng nói (Whisper Offline)" },
      { key: "tts", title: "3. Giọng đọc phản hồi Offline (VieNeu & Piper)" },
      { key: "wake", title: "4. Từ đánh thức rảnh tay (Wake Word)" },
    ];

    const jumpToVoiceComponent = (targetId: string, msg: string) => {
      el("voice-download-status").textContent = msg;
      const target = document.getElementById(`voice-card-${targetId}`);
      if (target) {
        target.scrollIntoView({ behavior: "smooth", block: "center" });
        target.classList.add("highlight-target");
        window.setTimeout(() => target.classList.remove("highlight-target"), 1800);
      }
    };

    const nodes: HTMLElement[] = [];
    for (const grp of groups) {
      const items = comps.filter((c) => c.group === grp.key);
      if (!items.length) continue;
      const heading = document.createElement("h4");
      heading.className = "voice-group-title";
      heading.textContent = grp.title;
      nodes.push(heading);

      const section = document.createElement("div");
      section.className = "voice-pack-grid";
      for (const comp of items) {
        const card = document.createElement("article");
        card.id = `voice-card-${comp.id}`;
        card.className = `voice-pack-card${comp.installed ? " installed" : ""}${comp.active ? " active" : ""}`;

        const head = document.createElement("div");
        head.className = "local-card-head";
        const titleWrap = document.createElement("div");
        const title = document.createElement("strong");
        title.textContent = comp.name;
        const meta = document.createElement("div");
        meta.className = "voice-pack-meta";
        const diskStr = comp.disk_bytes ? ` · ${formatBytes(comp.disk_bytes)}` : "";
        meta.textContent = `${comp.subtitle} · ${comp.size_label}${diskStr}`;
        titleWrap.append(title, meta);

        const badge = document.createElement("span");
        badge.className = "mem-badge";
        badge.textContent = comp.active && comp.installed
          ? "Đang dùng"
          : comp.installed
            ? "Đã cài"
            : "Chưa cài";
        head.append(titleWrap, badge);

        const desc = document.createElement("p");
        desc.className = "local-card-desc";
        desc.textContent = comp.description;
        card.append(head, desc);

        if (comp.note) {
          const note = document.createElement("p");
          note.className = "voice-pack-note";
          note.textContent = comp.note;
          card.append(note);
        }

        const actions = document.createElement("div");
        actions.className = "voice-pack-actions";

        if (!comp.installed) {
          const missingPrereq = !!comp.requires && !comp.requires_ready;
          if (missingPrereq) {
            const lockedBtn = document.createElement("button");
            lockedBtn.type = "button";
            lockedBtn.className = "secondary";
            lockedBtn.textContent = "Tải & Cài (chờ Python ONNX)";
            lockedBtn.disabled = true;
            lockedBtn.title = "Cần tải & cài “Python 3.12 + ONNX Runtime” ở mục 1 trước.";

            const jumpBtn = document.createElement("button");
            jumpBtn.type = "button";
            jumpBtn.className = "primary";
            jumpBtn.textContent = "Cài Python ONNX trước ↑";
            jumpBtn.disabled = settingsBusy;
            jumpBtn.onclick = () => jumpToVoiceComponent(
              comp.requires!,
              `Vui lòng bấm “Tải & Cài” trên thẻ “Python 3.12 + ONNX Runtime” ở mục 1 trước, sau đó quay lại cài ${comp.name}.`,
            );
            actions.append(jumpBtn, lockedBtn);
          } else {
            const dlBtn = document.createElement("button");
            dlBtn.type = "button";
            dlBtn.className = comp.id === "python_onnx_runtime"
              || comp.id === "vieneu_python"
              || comp.id === "piper_vi_standalone"
              || comp.id === "whisper_turbo_q5"
              ? "primary"
              : "secondary";
            dlBtn.textContent = "Tải & Cài";
            dlBtn.disabled = settingsBusy;
            dlBtn.onclick = () => void action(async () => {
              const statusEl = el("voice-download-status");
              statusEl.textContent = `Đang chuẩn bị tải ${comp.name}…`;
              const progress = new Channel<string>();
              progress.onmessage = (text) => { statusEl.textContent = text; };
              const [updated, msg] = await invoke<[Snapshot, string]>("download_voice_component", { component: comp.id, progress });
              showState(updated, false);
              syncVoiceDerivedUI(updated);
              return msg;
            }, "voice-download-status");
            actions.append(dlBtn);
          }

          if (comp.id === "vieneu_python") {
            const impBtn = document.createElement("button");
            impBtn.type = "button";
            impBtn.className = "secondary";
            impBtn.textContent = "Tự nhận gói cục bộ";
            impBtn.disabled = settingsBusy;
            impBtn.onclick = () => void action(async () => {
              const updated = await invoke<Snapshot>("import_voice_pack", { autoLocal: true });
              showState(updated, false);
              syncVoiceDerivedUI(updated);
              return updated.voice_summary?.vieneu_ready
                ? "Đã kích hoạt gói VieNeu Python (5 giọng Việt Nam/Nữ)."
                : "Đã quét thư mục cục bộ nhưng chưa thấy gói VieNeu ONNX + Python.";
            }, "voice-download-status");
            actions.append(impBtn);
          }
        } else {
          if (comp.requires && !comp.requires_ready) {
            const jumpBtn = document.createElement("button");
            jumpBtn.type = "button";
            jumpBtn.className = "primary";
            jumpBtn.textContent = "Đi tới cài Python ONNX ↑";
            jumpBtn.disabled = settingsBusy;
            jumpBtn.onclick = () => jumpToVoiceComponent(
              comp.requires!,
              `Hãy bấm “Tải & Cài” ở thẻ “Python 3.12 + ONNX Runtime” mục 1 để kích hoạt ${comp.name}.`,
            );
            actions.append(jumpBtn);
          }
          if (comp.group === "stt_model" && !comp.active) {
            const useBtn = document.createElement("button");
            useBtn.type = "button";
            useBtn.className = "primary";
            useBtn.textContent = "Chọn dùng";
            useBtn.disabled = settingsBusy;
            useBtn.onclick = () => void action(async () => {
              const updated = await invoke<Snapshot>("select_stt_model", { modelFile: comp.filename });
              showState(updated, false);
              syncVoiceDerivedUI(updated);
              return `Đã chuyển sang model ${comp.name}.`;
            }, "voice-download-status");
            actions.append(useBtn);
          }
          if (!comp.requires || comp.requires_ready) {
            const reinstallBtn = document.createElement("button");
            reinstallBtn.type = "button";
            reinstallBtn.className = "secondary";
            reinstallBtn.textContent = "Cài lại";
            reinstallBtn.disabled = settingsBusy;
            reinstallBtn.onclick = () => void action(async () => {
              const statusEl = el("voice-download-status");
              statusEl.textContent = `Đang cài lại ${comp.name}…`;
              const progress = new Channel<string>();
              progress.onmessage = (text) => { statusEl.textContent = text; };
              const [updated, msg] = await invoke<[Snapshot, string]>("download_voice_component", { component: comp.id, progress });
              showState(updated, false);
              syncVoiceDerivedUI(updated);
              return msg;
            }, "voice-download-status");
            actions.append(reinstallBtn);
          }

          if (comp.path) {
            const explorerBtn = document.createElement("button");
            explorerBtn.type = "button";
            explorerBtn.className = "secondary";
            explorerBtn.textContent = "Xem trong Explorer";
            explorerBtn.title = comp.path;
            explorerBtn.onclick = () => void revealInExplorer(comp.path!, "voice-download-status");
            actions.append(explorerBtn);
          }

          if (comp.removable) {
            const rmBtn = document.createElement("button");
            rmBtn.type = "button";
            rmBtn.className = "secondary danger";
            rmBtn.textContent = "Gỡ";
            rmBtn.disabled = settingsBusy;
            rmBtn.onclick = () => {
              if (!window.confirm(`Gỡ ${comp.name} khỏi máy?`)) return;
              void action(async () => {
                const [updated, msg] = await invoke<[Snapshot, string]>("remove_voice_component", { component: comp.id });
                showState(updated, false);
                syncVoiceDerivedUI(updated);
                return msg;
              }, "voice-download-status");
            };
            actions.append(rmBtn);
          }
        }
        card.append(actions);
        section.append(card);
      }
      nodes.push(section);
    }
    grid.replaceChildren(...nodes);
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
      input("auto-check-updates").checked = settings.auto_check_updates ?? true;
      input("about-auto-update").checked = settings.auto_check_updates ?? true;
      input("update-url").value = settings.update_url || "";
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
      el("stt-provider").querySelectorAll<HTMLInputElement>("input").forEach((option) => {
        option.checked = option.value === (v.stt_provider || "local");
      });
      syncVoiceDerivedUI(data);
      input("stt-cloud-url").value = v.stt_cloud_url || "";
      input("stt-cloud-model").value = v.stt_cloud_model || "whisper-1";
      input("stt-cloud-key").value = "";
      input("stt-cloud-key").placeholder = data.has_stt_key
        ? "Đã lưu API key riêng (để trống để giữ nguyên)"
        : "Để trống = dùng chung API key chính";
      select("tts-provider").value = v.tts_provider || "auto";
      el("tts-cloud-box").hidden = (v.tts_provider || "auto") !== "cloud";
      input("tts-cloud-url").value = v.tts_cloud_url || "";
      input("tts-cloud-model").value = v.tts_cloud_model || "tts-1";
      input("tts-cloud-voice").value = v.tts_cloud_voice || "alloy";
      input("tts-cloud-key").value = "";
      input("tts-cloud-key").placeholder = data.has_tts_key
        ? "Đã lưu API key riêng (để trống để giữ nguyên)"
        : "Để trống = dùng chung API key chính";
      select("wake-engine").value = v.wake_engine || "auto";
      el("stt-cloud-box").hidden = (v.stt_provider || "local") !== "cloud";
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
        data.devices.vi_voices.map((name) => ({ value: name, label: friendlyViVoiceLabel(name, data) })),
        v.voice_vi,
      );
      updateTtsVoiceHint(data);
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
    const pttHint = v.ptt_hotkey ? ` (${v.ptt_hotkey})` : "";
    el("mic-btn").title = `Nhấn để nói${pttHint}`;
    renderStatusBadges();
    renderVoicePackManager();
    syncPersonaControls();
    renderMemories();
    renderMcpServers();
    renderLocalModels();
    renderUsage(data.usage);
    if (activeSettingsTab === "downloads" && !el("settings").hidden) {
      void refreshDownloadedResources();
    } else {
      downloadedOverview = null;
    }
    el("app-version-label").textContent = `v${data.app_version || "0.1.0"}`;
    el("about-version").textContent = `Phiên bản v${data.app_version || "0.1.0"}`;
    el("key-status").textContent = data.has_key
      ? `Khóa API đã được lưu bằng Windows DPAPI (${settings.base_url || "chưa có URL"}).`
      : "Chưa lưu API key.";
    const activeLocal = data.local_models.find((m) => m.active) ?? data.local_models[0];
    const installedCount = data.local_models.filter((m) => m.installed).length;
    el("local-status").textContent = data.local_ready && activeLocal
      ? `Đang dùng: ${activeLocal.name} (${installedCount}/${data.local_models.length} model đã cài).`
      : activeLocal
        ? `Chưa cài ${activeLocal.name} (${activeLocal.size_label}). Hãy bấm Tải về hoặc Nhập GGUF ở thẻ bên dưới.`
        : "Chưa cài model cục bộ nào.";
    const vSum = data.voice_summary;
    const sttStatusText = vSum?.stt_ready
      ? `STT sẵn sàng (${vSum.stt_runtime === "vulkan" ? "GPU Vulkan" : "CPU"} · ${friendlySttModelLabel(vSum.active_stt_model || "whisper")})`
      : v.stt_provider === "cloud"
        ? "STT dùng Cloud"
        : "Chưa cài STT cục bộ";
    const ttsStatusText = vSum?.vieneu_ready
      ? "Giọng Việt VieNeu Python sẵn sàng"
      : vSum?.piper_vi_ready
        ? "Giọng Việt Piper Standalone sẵn sàng"
        : v.tts_provider === "cloud"
          ? "Cloud TTS"
          : "Chưa tải giọng Việt Piper (đang dùng SAPI dự phòng)";
    el("voice-pack-status").textContent = `${sttStatusText} · ${ttsStatusText} · Phím nói: ${v.ptt_hotkey || "Tắt"}`;
    const hkWarn = el("hotkey-warning");
    hkWarn.hidden = !data.hotkey_warning;
    hkWarn.textContent = data.hotkey_warning ?? "";
    const activeModel = workspace?.config.model?.trim() || "";
    const baseMode = settings.local_only
      ? `${activeLocal?.name ?? "Model cục bộ"} (Offline)`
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
      .forEach((control) => { control.disabled = !!turn || !!navigation || settingsBusy || updateInstalling || !snapshot; });
    el<HTMLButtonElement>("app-update-banner-install").disabled = updateInstalling || settingsBusy || !snapshot;
    el<HTMLButtonElement>("app-update-banner-dismiss").disabled = updateInstalling;
    el<HTMLButtonElement>("about-primary-btn").disabled = updateInstalling || settingsBusy || !!turn || !!navigation || !snapshot;
    const dlEditDisabled = updateInstalling || settingsBusy || !!turn || !!navigation || !snapshot;
    el<HTMLButtonElement>("downloads-refresh").disabled = dlEditDisabled;
    document.querySelectorAll<HTMLButtonElement>("#downloads-list .downloads-delete-btn").forEach((btn) => {
      btn.disabled = dlEditDisabled;
    });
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
    const utf8Encoder = new TextEncoder();
    const skillByteLen = (s: string) => utf8Encoder.encode(s).length;
    const enabledSkills = settings.skills.filter((s) => s.enabled);
    const enabledBytes = enabledSkills.reduce((acc, s) => acc + skillByteLen(s.content), 0);
    el("skills-budget-hint").textContent = settings.skills.length === 0
      ? "Chưa có skill nào trong workspace này. Bấm “Nạp bộ skill mặc định” để cài sẵn 8 skill thông dụng hoặc “Nhập skill” từ thư mục SKILL.md."
      : `Đã bật ${enabledSkills.length}/${settings.skills.length} skill · ${(enabledBytes / 1024).toFixed(1).replace(".", ",")} KB / 23,4 KB tối đa — bấm vào tên skill để xem nội dung chi tiết.`;

    el("skills").replaceChildren(...settings.skills.map((skill) => {
      const item = document.createElement("li");
      const details = document.createElement("details");
      const summary = document.createElement("summary");
      const kbLabel = (skillByteLen(skill.content) / 1024).toFixed(1).replace(".", ",");
      summary.textContent = `${skill.name} (${kbLabel} KB)`;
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

  let contextSessionId: number | null = null;
  const sessionCtxMenu = el("session-context-menu");

  function hideSessionContextMenu() {
    sessionCtxMenu.hidden = true;
    contextSessionId = null;
  }

  function showSessionContextMenu(id: number, x: number, y: number) {
    contextSessionId = id;
    sessionCtxMenu.hidden = false;
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    const rect = sessionCtxMenu.getBoundingClientRect();
    const left = Math.min(x, Math.max(8, vw - rect.width - 8));
    const top = Math.min(y, Math.max(8, vh - rect.height - 8));
    sessionCtxMenu.style.left = `${left}px`;
    sessionCtxMenu.style.top = `${top}px`;
  }

  function showSession(data: SessionView) {
    const switched = view && view.active !== data.active;
    if (switched) { prompt.value = ""; setAttachment(); }
    view = data;
    hideSessionContextMenu();
    el("chat-title").textContent = data.sessions.find(({ id }) => id === data.active)!.title.normalize("NFC");
    el("session-list").replaceChildren(...data.sessions.map(({ id, title }) => {
      const item = document.createElement("li");
      const button = document.createElement("button");
      button.type = "button";
      button.className = "session-open";
      button.textContent = title.normalize("NFC");
      button.title = button.textContent;
      if (id === data.active) button.setAttribute("aria-current", "true");
      button.onclick = () => {
        if (id === view.active) tab(false);
        else editSession({ type: "open", id });
      };
      const rowActions = document.createElement("span");
      rowActions.className = "session-row-actions";
      const renameBtn = document.createElement("button");
      renameBtn.type = "button";
      renameBtn.title = "Đổi tên";
      renameBtn.setAttribute("aria-label", `Đổi tên ${button.textContent}`);
      renameBtn.innerHTML = '<span class="icon" aria-hidden="true">&#xE70F;</span>';
      renameBtn.onclick = (e) => { e.stopPropagation(); confirmSessionEdit(true, id); };
      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "danger";
      delBtn.title = "Xóa cuộc trò chuyện";
      delBtn.setAttribute("aria-label", `Xóa ${button.textContent}`);
      delBtn.innerHTML = '<span class="icon" aria-hidden="true">&#xE74D;</span>';
      delBtn.onclick = (e) => { e.stopPropagation(); confirmSessionEdit(false, id); };
      rowActions.append(renameBtn, delBtn);
      item.oncontextmenu = (e) => {
        e.preventDefault();
        e.stopPropagation();
        showSessionContextMenu(id, e.clientX, e.clientY);
      };
      item.append(button, rowActions);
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
      wake_engine: select("wake-engine").value || "auto",
      headphone_mode: input("voice-headphone").checked,
      stt_provider: el("stt-provider").querySelector<HTMLInputElement>("input:checked")!.value,
      stt_local_model: select("stt-local-model").value,
      stt_cloud_url: input("stt-cloud-url").value.trim(),
      stt_cloud_model: input("stt-cloud-model").value.trim() || "whisper-1",
      stt_backend: el("stt-backend").querySelector<HTMLInputElement>("input:checked")!.value,
      tts_provider: select("tts-provider").value || "auto",
      tts_cloud_url: input("tts-cloud-url").value.trim(),
      tts_cloud_model: input("tts-cloud-model").value.trim() || "tts-1",
      tts_cloud_voice: input("tts-cloud-voice").value.trim() || "alloy",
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
      auto_check_updates: input("auto-check-updates").checked,
      update_url: input("update-url").value.trim(),
    };
    const auto = input("autostart").checked;
    const saved = await invoke<Snapshot>("save_settings", {
      settings,
      apiKey: deleteKey ? "" : input("api-key").value,
      deleteKey,
      sttApiKey: deleteKey ? "" : input("stt-cloud-key").value,
      deleteSttKey: false,
      ttsApiKey: deleteKey ? "" : input("tts-cloud-key").value,
      deleteTtsKey: false,
    });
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

  function copyTextFeedback(btn: HTMLButtonElement, text: string, defaultLabel: string) {
    void navigator.clipboard.writeText(text).then(() => {
      btn.textContent = "Đã chép";
      setTimeout(() => { btn.textContent = defaultLabel; }, 1400);
    }).catch(() => {});
  }

  function renderInlineMarkdown(text: string): DocumentFragment {
    const frag = document.createDocumentFragment();
    const tokenRe = /(`[^`]+`|\*\*[^*]+\*\*|\*[^*]+\*|\[([^\]]+)\]\((https?:\/\/[^\s)]+)\))/g;
    let last = 0;
    let match: RegExpExecArray | null;
    while ((match = tokenRe.exec(text)) !== null) {
      if (match.index > last) frag.append(text.slice(last, match.index));
      const full = match[0];
      if (full.startsWith("`")) {
        const code = document.createElement("code");
        code.className = "md-inline";
        code.textContent = full.slice(1, -1);
        frag.append(code);
      } else if (full.startsWith("**")) {
        const b = document.createElement("b");
        b.textContent = full.slice(2, -2);
        frag.append(b);
      } else if (full.startsWith("*")) {
        const em = document.createElement("em");
        em.textContent = full.slice(1, -1);
        frag.append(em);
      } else if (full.startsWith("[")) {
        const a = document.createElement("a");
        a.textContent = match[2];
        a.href = match[3];
        a.target = "_blank";
        a.rel = "noreferrer noopener";
        frag.append(a);
      }
      last = match.index + full.length;
    }
    if (last < text.length) frag.append(text.slice(last));
    return frag;
  }

  function renderMarkdown(raw: string): DocumentFragment {
    const frag = document.createDocumentFragment();
    const normalized = raw.normalize("NFC").replace(/\r\n/g, "\n");
    if (!normalized) return frag;

    const lines = normalized.split("\n");
    let i = 0;
    while (i < lines.length) {
      const line = lines[i];

      // Fenced code block
      const fenceMatch = line.match(/^```([\w.+-]*)\s*$/);
      if (fenceMatch) {
        const lang = fenceMatch[1] || "code";
        const codeLines: string[] = [];
        i += 1;
        while (i < lines.length && !lines[i].startsWith("```")) {
          codeLines.push(lines[i]);
          i += 1;
        }
        if (i < lines.length) i += 1;
        const codeText = codeLines.join("\n");
        const wrap = document.createElement("div");
        wrap.className = "md-code-wrap";
        const head = document.createElement("div");
        head.className = "md-code-head";
        const langSpan = document.createElement("span");
        langSpan.textContent = lang;
        const copyBtn = document.createElement("button");
        copyBtn.type = "button";
        copyBtn.className = "md-code-copy";
        copyBtn.textContent = "Copy";
        copyBtn.onclick = () => copyTextFeedback(copyBtn, codeText, "Copy");
        head.append(langSpan, copyBtn);
        const pre = document.createElement("pre");
        const code = document.createElement("code");
        code.textContent = codeText;
        pre.append(code);
        wrap.append(head, pre);
        frag.append(wrap);
        continue;
      }

      // Blank line
      if (!line.trim()) {
        i += 1;
        continue;
      }

      // Headings
      const hMatch = line.match(/^(#{1,3})\s+(.+)$/);
      if (hMatch) {
        const tag = hMatch[1].length === 1 ? "h1" : hMatch[1].length === 2 ? "h2" : "h3";
        const h = document.createElement(tag);
        h.append(renderInlineMarkdown(hMatch[2].trim()));
        frag.append(h);
        i += 1;
        continue;
      }

      // Markdown table
      if (
        line.trim().startsWith("|") &&
        i + 1 < lines.length &&
        /^\s*\|?[\s:-]+\|[\s|:-]*$/.test(lines[i + 1])
      ) {
        const parseRow = (r: string) =>
          r.trim().replace(/^\|/, "").replace(/\|$/, "").split("|").map((c) => c.trim());
        const headers = parseRow(line);
        i += 2;
        const rows: string[][] = [];
        while (i < lines.length && lines[i].trim().startsWith("|")) {
          rows.push(parseRow(lines[i]));
          i += 1;
        }
        const wrap = document.createElement("div");
        wrap.className = "md-table-wrap";
        const table = document.createElement("table");
        table.className = "md-table";
        const thead = document.createElement("thead");
        const hr = document.createElement("tr");
        for (const h of headers) {
          const th = document.createElement("th");
          th.append(renderInlineMarkdown(h));
          hr.append(th);
        }
        thead.append(hr);
        const tbody = document.createElement("tbody");
        for (const row of rows) {
          const tr = document.createElement("tr");
          for (let c = 0; c < headers.length; c += 1) {
            const td = document.createElement("td");
            td.append(renderInlineMarkdown(row[c] ?? ""));
            tr.append(td);
          }
          tbody.append(tr);
        }
        table.append(thead, tbody);
        wrap.append(table);
        frag.append(wrap);
        continue;
      }

      // Blockquote
      if (line.trimStart().startsWith("> ")) {
        const quoteLines: string[] = [];
        while (i < lines.length && lines[i].trimStart().startsWith("> ")) {
          quoteLines.push(lines[i].trimStart().slice(2));
          i += 1;
        }
        const bq = document.createElement("blockquote");
        bq.append(renderInlineMarkdown(quoteLines.join("\n")));
        frag.append(bq);
        continue;
      }

      // Unordered list
      if (/^\s*[-*•]\s+/.test(line)) {
        const ul = document.createElement("ul");
        while (i < lines.length && /^\s*[-*•]\s+/.test(lines[i])) {
          const li = document.createElement("li");
          li.append(renderInlineMarkdown(lines[i].replace(/^\s*[-*•]\s+/, "")));
          ul.append(li);
          i += 1;
        }
        frag.append(ul);
        continue;
      }

      // Ordered list
      if (/^\s*\d+\.\s+/.test(line)) {
        const ol = document.createElement("ol");
        while (i < lines.length && /^\s*\d+\.\s+/.test(lines[i])) {
          const li = document.createElement("li");
          li.append(renderInlineMarkdown(lines[i].replace(/^\s*\d+\.\s+/, "")));
          ol.append(li);
          i += 1;
        }
        frag.append(ol);
        continue;
      }

      // Normal paragraph
      const paraLines: string[] = [];
      while (
        i < lines.length &&
        lines[i].trim() &&
        !lines[i].startsWith("```") &&
        !/^#{1,3}\s+/.test(lines[i]) &&
        !/^\s*[-*•]\s+/.test(lines[i]) &&
        !/^\s*\d+\.\s+/.test(lines[i]) &&
        !lines[i].trimStart().startsWith("> ")
      ) {
        paraLines.push(lines[i]);
        i += 1;
      }
      const p = document.createElement("p");
      p.append(renderInlineMarkdown(paraLines.join("\n")));
      frag.append(p);
    }
    return frag;
  }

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
    const head = document.createElement("div");
    head.className = "msg-head";
    const name = document.createElement("strong");
    name.textContent = label;
    head.append(name);
    if (assistant && !isLive && content.trim()) {
      const copyBtn = document.createElement("button");
      copyBtn.type = "button";
      copyBtn.className = "copy-msg-btn";
      copyBtn.textContent = "Sao chép";
      copyBtn.onclick = () => copyTextFeedback(copyBtn, content.normalize("NFC"), "Sao chép");
      head.append(copyBtn);
    }
    let body: HTMLElement;
    if (assistant) {
      body = document.createElement("div");
      body.className = "msg-body md-body";
      body.append(renderMarkdown(content));
    } else {
      body = document.createElement("p");
      body.className = "msg-body";
      body.textContent = content.normalize("NFC");
    }
    block.append(head, body);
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
    updateChatMcpSuggestion(text);
    if (!snapshot.settings.local_only && (!snapshot.has_key || !workspace.config.model)) {
      openSettingsAt("general");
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
    prompt.style.height = "auto";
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
          const streamEl = el("streaming-response");
          streamEl.replaceChildren(renderMarkdown(current.text));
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

  function renderRatingRow(label: string, score: number, kind: "quality" | "speed"): HTMLElement {
    const row = document.createElement("div");
    row.className = "rating-row";
    const nameEl = document.createElement("span");
    nameEl.textContent = label;
    const bar = document.createElement("div");
    bar.className = "rating-bar";
    const fill = document.createElement("div");
    fill.className = `rating-fill ${kind}`;
    fill.style.width = `${Math.max(0, Math.min(100, (score / 5) * 100))}%`;
    bar.append(fill);
    const val = document.createElement("span");
    val.className = "rating-val";
    val.textContent = `${score.toFixed(1)}/5`;
    row.append(nameEl, bar, val);
    return row;
  }

  function renderLocalModels() {
    const grid = el("local-models-grid");
    const models = snapshot?.local_models ?? [];
    if (!models.length) {
      grid.replaceChildren();
      return;
    }
    grid.replaceChildren(...models.map((m) => {
      const card = document.createElement("article");
      card.className = `local-card${m.active ? " active" : ""}`;

      const head = document.createElement("div");
      head.className = "local-card-head";
      const titleWrap = document.createElement("div");
      const title = document.createElement("strong");
      title.textContent = m.name;
      const sub = document.createElement("div");
      sub.className = "local-card-sub";
      sub.textContent = `${m.family} · ${m.size_label} · ${m.vram_hint}`;
      titleWrap.append(title, sub);

      const badge = document.createElement("span");
      badge.className = "mem-badge";
      badge.textContent = m.active && m.installed
        ? "Đang dùng"
        : m.installed
          ? "Đã cài"
          : m.active
            ? "Đã chọn"
            : "Chưa cài";
      head.append(titleWrap, badge);

      const ratings = document.createElement("div");
      ratings.className = "local-ratings";
      ratings.append(
        renderRatingRow("Chất lượng", m.quality_score, "quality"),
        renderRatingRow("Tốc độ", m.speed_score, "speed"),
      );

      const desc = document.createElement("p");
      desc.className = "local-card-desc";
      desc.textContent = m.description;

      const actions = document.createElement("div");
      actions.className = "local-card-actions";
      if (!m.installed) {
        const dlBtn = document.createElement("button");
        dlBtn.type = "button";
        dlBtn.className = "primary";
        dlBtn.textContent = "Tải về";
        dlBtn.disabled = settingsBusy;
        dlBtn.onclick = () => void action(() => install(m.id, m.name, false));

        const impBtn = document.createElement("button");
        impBtn.type = "button";
        impBtn.className = "secondary";
        impBtn.textContent = "Nhập GGUF";
        impBtn.disabled = settingsBusy;
        impBtn.onclick = () => void action(() => install(m.id, m.name, true));
        actions.append(dlBtn, impBtn);
      } else {
        if (!m.active) {
          const useBtn = document.createElement("button");
          useBtn.type = "button";
          useBtn.className = "primary";
          useBtn.textContent = "Chọn dùng";
          useBtn.disabled = settingsBusy;
          useBtn.onclick = () => void action(async () => {
            const updated = await invoke<Snapshot>("select_local_model", { modelId: m.id });
            showState(updated, false);
            return `Đã chuyển model cục bộ sang ${m.name}.`;
          });
          actions.append(useBtn);
        } else {
          const testBtn = document.createElement("button");
          testBtn.type = "button";
          testBtn.className = "secondary";
          testBtn.textContent = "Thử model";
          testBtn.disabled = settingsBusy;
          testBtn.onclick = () => void action(() => invoke<string>("test_connection", { workspaceId: workspace.active, useLocal: true }));
          actions.append(testBtn);
        }
        if (m.path) {
          const explorerBtn = document.createElement("button");
          explorerBtn.type = "button";
          explorerBtn.className = "secondary";
          explorerBtn.textContent = "Xem trong Explorer";
          explorerBtn.title = m.path;
          explorerBtn.onclick = () => void revealInExplorer(m.path!, "settings-status");
          actions.append(explorerBtn);
        }
        const delBtn = document.createElement("button");
        delBtn.type = "button";
        delBtn.className = "secondary danger";
        delBtn.textContent = "Xóa";
        delBtn.disabled = settingsBusy;
        delBtn.onclick = () => {
          if (!window.confirm(`Xóa tệp model ${m.name} khỏi máy?`)) return;
          void action(async () => {
            await invoke("remove_local", { modelId: m.id });
            showState(await invoke("get_settings"), false);
            return `Đã xóa model ${m.name}.`;
          });
        };
        actions.append(delBtn);
      }

      card.append(head, ratings, desc, actions);
      return card;
    }));
  }

  async function install(modelId: string, modelName: string, importFile: boolean) {
    const imported = importFile ? await invoke<string | null>("pick_file", { model: true }) : null;
    if (importFile && !imported) return "";
    const progress = new Channel<string>();
    progress.onmessage = (text) => { el("settings-status").textContent = text; };
    try { await invoke("install_local", { modelId, imported, progress }); }
    finally { showState(await invoke("get_settings"), false); }
    return `Đã cài đặt và kích hoạt model ${modelName}.`;
  }

  function confirmAppUpdate(target: UpdateCheckResult): Promise<boolean> {
    const dialog = document.getElementById("update-confirm-dialog") as HTMLDialogElement | null;
    if (!dialog) {
      return Promise.resolve(
        window.confirm(`Tải và cập nhật Jarvis lên v${target.latest_version} ngay bây giờ? Ứng dụng sẽ tự khởi động lại sau khi cập nhật xong (dữ liệu và cài đặt được giữ nguyên).`),
      );
    }
    const sizeText = target.size_bytes ? ` (${(target.size_bytes / 1_048_576).toFixed(1)} MB)` : "";
    el("update-confirm-body").textContent =
      `Tải và cài đặt Jarvis v${target.latest_version}${sizeText} ngay bây giờ? Ứng dụng sẽ tự đóng để cập nhật rồi khởi động lại (dữ liệu và cài đặt của bạn được giữ nguyên).`;
    const notesEl = el("update-confirm-notes");
    if (target.notes) {
      notesEl.hidden = false;
      notesEl.textContent = target.notes;
    } else {
      notesEl.hidden = true;
    }
    return new Promise((resolve) => {
      let settled = false;
      const finish = (accepted: boolean) => {
        if (settled) return;
        settled = true;
        okBtn.onclick = null;
        cancelBtn.onclick = null;
        dialog.oncancel = null;
        if (dialog.open) dialog.close();
        resolve(accepted);
      };
      const okBtn = el<HTMLButtonElement>("update-confirm-ok");
      const cancelBtn = el<HTMLButtonElement>("update-confirm-cancel");
      okBtn.onclick = () => finish(true);
      cancelBtn.onclick = () => finish(false);
      dialog.oncancel = (e) => {
        e.preventDefault();
        finish(false);
      };
      dialog.showModal();
    });
  }

  function applyUpdateResult(res: UpdateCheckResult, silent: boolean): string {
    const statusEl = el("update-status");
    const notesEl = el("update-notes");
    const installBtn = el<HTMLButtonElement>("install-update-btn");
    const banner = el("app-update-banner");
    const bannerText = el("app-update-banner-text");
    const aboutPrimary = el<HTMLButtonElement>("about-primary-btn");
    const aboutStatus = el("about-status");

    if (res.has_update && res.download_url) {
      pendingUpdate = res;
      const sizeText = res.size_bytes ? ` (${(res.size_bytes / 1_048_576).toFixed(1)} MB)` : "";
      const msg = `Có bản cập nhật mới Jarvis v${res.latest_version}${sizeText} — bạn đang dùng v${res.current_version}.`;
      lastUpdateBannerText = msg;
      statusEl.textContent = msg;
      installBtn.hidden = false;
      installBtn.textContent = `Cập nhật lên v${res.latest_version}`;
      aboutPrimary.className = "about-update-cta";
      aboutPrimary.textContent = `⬇ Cập nhật lên v${res.latest_version}`;
      aboutStatus.textContent = `Phiên bản mới khả dụng: v${res.latest_version}${sizeText}`;
      banner.classList.remove("is-error");
      bannerText.textContent = msg;
      banner.hidden = false;
      if (res.notes) {
        notesEl.hidden = false;
        notesEl.textContent = res.notes;
      } else {
        notesEl.hidden = true;
      }
      return msg;
    } else {
      pendingUpdate = null;
      lastUpdateBannerText = "";
      installBtn.hidden = true;
      banner.classList.remove("is-error");
      banner.hidden = true;
      notesEl.hidden = true;
      aboutPrimary.className = "secondary";
      aboutPrimary.textContent = "Kiểm tra cập nhật";
      const msg = res.notes
        ? `Bạn đang dùng phiên bản mới nhất (v${res.current_version}). ${res.notes}`
        : `Bạn đang dùng phiên bản mới nhất (v${res.current_version}).`;
      if (!silent) statusEl.textContent = msg;
      aboutStatus.textContent = !silent
        ? msg
        : `Bạn đang dùng phiên bản v${res.current_version}. Nhấn “Kiểm tra cập nhật” để kiểm tra bản mới.`;
      return msg;
    }
  }

  async function runInstallUpdate(): Promise<string> {
    if (updateInstalling) return "";
    if (!pendingUpdate?.download_url) return "Chưa có bản cập nhật nào để cài đặt.";
    const target = pendingUpdate;
    const confirmed = await confirmAppUpdate(target);
    if (!confirmed) return "";

    updateInstalling = true;
    const banner = el("app-update-banner");
    const bannerText = el("app-update-banner-text");
    const bannerBtn = el<HTMLButtonElement>("app-update-banner-install");
    const installBtn = el<HTMLButtonElement>("install-update-btn");
    const aboutPrimary = el<HTMLButtonElement>("about-primary-btn");
    banner.classList.remove("is-error");
    bannerBtn.textContent = "Đang cập nhật…";
    installBtn.textContent = "Đang cập nhật…";
    aboutPrimary.textContent = "Đang cập nhật…";
    busy();

    const progress = new Channel<string>();
    const syncProgress = (text: string) => {
      el("update-status").textContent = text;
      el("about-status").textContent = text;
      bannerText.textContent = text;
    };
    progress.onmessage = syncProgress;
    syncProgress("Đang chuẩn bị tải bản cập nhật…");

    try {
      const result = await invoke<string>("install_app_update", {
        downloadUrl: target.download_url,
        sha256: target.sha256 ?? null,
        progress,
      });
      syncProgress(result);
      return result;
    } catch (error) {
      const errMsg = String(error);
      banner.classList.add("is-error");
      bannerText.textContent = lastUpdateBannerText
        ? `${lastUpdateBannerText} (Lỗi: ${errMsg})`
        : `Cập nhật thất bại: ${errMsg}`;
      el("update-status").textContent = errMsg;
      el("about-status").textContent = errMsg;
      bannerBtn.textContent = "Thử lại";
      installBtn.textContent = `Cập nhật lên v${target.latest_version}`;
      aboutPrimary.textContent = `⬇ Cập nhật lên v${target.latest_version}`;
      updateInstalling = false;
      busy();
      return errMsg;
    }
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

  const toolGroups: { title: string; names: string[] }[] = [
    {
      title: "Hệ thống & Chẩn đoán",
      names: ["get_hardware_status", "diagnose_windows", "take_screenshot", "inspect_active_window", "read_clipboard"],
    },
    {
      title: "Tiện ích, Media & Bộ nhớ",
      names: ["set_volume", "launch_or_focus_app", "open_url", "search_content", "control_media", "game_capture", "open_folder", "manage_timer", "manage_notes", "remember_fact", "forget_fact", "manage_workspace"],
    },
    {
      title: "Dev · File & Terminal",
      names: ["list_dir", "read_file", "write_file", "edit_file", "search_files", "run_command"],
    },
    {
      title: "Tự động hóa Windows (2 tầng)",
      names: ["manage_windows", "send_input", "ui_inspect", "ui_action"],
    },
  ];
  const groupedSet = new Set<string>();
  for (const grp of toolGroups) {
    const validNames = grp.names.filter((n) => n in tools);
    if (!validNames.length) continue;
    validNames.forEach((n) => groupedSet.add(n));
    const card = document.createElement("div");
    card.className = "tool-group";
    const head = document.createElement("div");
    head.className = "tool-group-head";
    const heading = document.createElement("strong");
    heading.textContent = grp.title;
    const toggleBtn = document.createElement("button");
    toggleBtn.type = "button";
    toggleBtn.className = "secondary tool-group-toggle";
    toggleBtn.textContent = "Bật/Tắt nhóm";
    toggleBtn.onclick = () => {
      const boxes = validNames.map((n) => input(n));
      const allChecked = boxes.every((b) => b.checked);
      boxes.forEach((b) => { b.checked = !allChecked; });
    };
    head.append(heading, toggleBtn);
    const grid = document.createElement("div");
    grid.className = "tools-grid";
    for (const name of validNames) {
      const label = document.createElement("label");
      label.className = "check";
      const box = document.createElement("input");
      box.type = "checkbox";
      box.id = name;
      label.append(box, tools[name]);
      grid.append(label);
    }
    card.append(head, grid);
    el("tools").append(card);
  }
  for (const [name, title] of Object.entries(tools)) {
    if (groupedSet.has(name)) continue;
    const label = document.createElement("label");
    label.className = "check";
    const box = document.createElement("input");
    box.type = "checkbox";
    box.id = name;
    label.append(box, title);
    el("tools").append(label);
  }

  document.querySelectorAll<HTMLButtonElement>("#settings-tabs .tab-btn").forEach((btn) => {
    btn.onclick = () => setSettingsTab(btn.dataset.settingsTab || "general");
  });
  setSettingsTab(activeSettingsTab);
  document.querySelectorAll<HTMLButtonElement>("#downloads-filters .downloads-filter-btn").forEach((btn) => {
    btn.onclick = () => {
      activeDownloadsFilter = btn.dataset.dlFilter || "all";
      renderDownloadedResources();
    };
  });
  el("downloads-refresh").onclick = () => void (async () => {
    el("downloads-status").textContent = "Đang làm mới danh sách tài nguyên…";
    await refreshDownloadedResources();
    el("downloads-status").textContent = downloadedOverview
      ? `Đã cập nhật: ${downloadedOverview.total_items} mục (${formatBytes(downloadedOverview.total_managed_bytes, true)}).`
      : "";
  })();
  el("downloads-copy-root").onclick = () => {
    if (downloadedOverview?.root_dir) {
      copyTextFeedback(el<HTMLButtonElement>("downloads-copy-root"), downloadedOverview.root_dir, "Sao chép");
    }
  };
  el("downloads-open-root").onclick = () => {
    if (downloadedOverview?.root_dir) {
      void revealInExplorer(downloadedOverview.root_dir, "downloads-status");
    } else {
      void openManagedFolder("root", "downloads-status");
    }
  };
  el("open-voice-folder").onclick = () => void openManagedFolder("voice", "voice-download-status");
  el("open-local-folder").onclick = () => void openManagedFolder("llm", "settings-status");
  document.querySelectorAll<HTMLButtonElement>(".usage-subtab").forEach((btn) => {
    btn.onclick = () => setUsageSubView(btn.dataset.usageView || "overview");
  });
  setUsageSubView(activeUsageView);
  el("open-pricing-tab").onclick = () => setUsageSubView("pricing");
  el("usage-refresh").onclick = () => void refreshUsageAnalytics();
  for (const fid of ["usage-filter-time", "usage-filter-model", "usage-filter-workspace", "usage-filter-status"]) {
    select(fid).onchange = () => void refreshUsageAnalytics();
  }
  const runPricingSync = async (source: "models.dev" | "litellm") => {
    const status = el("usage-sync-status");
    status.textContent = `Đang tải bảng giá từ ${source}…`;
    try {
      const res = await invoke<{ source: string; count: number }>("sync_model_pricing", { source });
      status.textContent = `Đã đồng bộ ${formatNumber(res.count)} đơn giá model từ ${res.source}.`;
      await refreshUsageAnalytics();
    } catch (err) {
      status.textContent = String(err);
    }
  };
  el("sync-pricing-modelsdev").onclick = () => void runPricingSync("models.dev");
  el("sync-pricing-litellm").onclick = () => void runPricingSync("litellm");
  el("usage-clear").onclick = () => void action(async () => {
    const count = await invoke<number>("clear_usage_history");
    await refreshUsageSummary();
    await refreshUsageAnalytics();
    return `Đã xóa ${formatNumber(count)} bản ghi thống kê.`;
  }, "usage-sync-status");
  el("save-price-override").onclick = () => void action(async () => {
    const model = input("price-override-model").value.trim();
    if (!model) return "Hãy nhập Model ID hoặc bấm “Sửa giá” ở bảng trên.";
    await invoke("set_model_price_override", {
      model,
      inputPerM: Number(input("price-override-in").value) || 0,
      outputPerM: Number(input("price-override-out").value) || 0,
      cacheReadPerM: Number(input("price-override-cache-read").value) || 0,
      cacheWritePerM: Number(input("price-override-cache-write").value) || 0,
    });
    await refreshUsageAnalytics();
    return `Đã lưu đơn giá riêng cho ${model}.`;
  }, "price-override-status");
  el("clear-price-override").onclick = () => void action(async () => {
    const model = input("price-override-model").value.trim();
    if (!model) return "Hãy nhập Model ID cần xóa đơn giá riêng.";
    await invoke("clear_model_price_override", { model });
    await refreshUsageAnalytics();
    return `Đã xóa đơn giá riêng của ${model}.`;
  }, "price-override-status");
  input("app-search").oninput = () => renderApps();
  el("toggle-rail").onclick = () => {
    el("app-shell").classList.toggle("rail-collapsed");
  };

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
    const btn = el<HTMLButtonElement>("stop-turn");
    btn.disabled = true;
    el("chat-status").textContent = "Đang dừng khẩn cấp lượt thực thi…";
    void invoke<boolean>("cancel_turn").then((hadActiveTurn) => {
      if (!hadActiveTurn && turn) {
        const stalled = turn;
        turn = undefined;
        el("chat-status").textContent = "Đã dừng lượt thực thi.";
        if (workspace && view && workspace.active === stalled.workspace && view.active === stalled.session) {
          void invoke<SessionView>("get_sessions", { workspaceId: stalled.workspace })
            .then((updated) => showSession(updated))
            .catch(() => showSession(view!))
            .finally(() => busy());
        } else {
          busy();
        }
      }
    }).catch(() => {
      btn.disabled = false;
    });
  };

  el("refresh-mcp-catalog").onclick = () => void action(async () => {
    registryResults = null;
    await loadMcpCatalog();
    return "Đã quét lại runtime & danh mục MCP gợi ý.";
  }, "mcp-status");
  el("discover-external-mcp").onclick = () => void action(async () => {
    const items = await invoke<DiscoveredExternalMcp[]>("discover_external_mcp");
    renderExternalDiscovered(items);
    return items.length
      ? `Phát hiện ${items.length} MCP server từ các ứng dụng khác trên máy.`
      : "Không phát hiện MCP server nào trong Claude Desktop, Cursor, VS Code, Windsurf hay Antigravity.";
  }, "mcp-status");
  el("close-external-mcp").onclick = () => {
    el("mcp-external-box").hidden = true;
  };
  el("search-mcp-registry").onclick = () => void action(async () => {
    const query = input("mcp-catalog-search").value.trim();
    const items = await invoke<McpCatalogItem[]>("search_mcp_registry", { query });
    registryResults = items;
    renderMcpCatalog();
    return items.length
      ? `Tìm thấy ${items.length} MCP trên Official MCP Registry.`
      : "Không tìm thấy MCP tương thích trên Official MCP Registry.";
  }, "mcp-status");
  el("reset-mcp-catalog").onclick = () => {
    registryResults = null;
    input("mcp-catalog-search").value = "";
    renderMcpCatalog();
    el("mcp-status").textContent = "Đã quay lại danh mục MCP gợi ý.";
  };
  el("mcp-catalog-search").oninput = () => {
    if (registryResults === null) renderMcpCatalog();
  };
  el("mcp-catalog-search").addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      el<HTMLButtonElement>("search-mcp-registry").click();
    }
  });
  el("mcp-chat-suggest-dismiss").onclick = () => {
    if (activeChatSuggestion) dismissedMcpSuggestions.add(activeChatSuggestion.id);
    activeChatSuggestion = null;
    el("mcp-chat-suggest").hidden = true;
  };
  el("mcp-chat-suggest-action").onclick = () => {
    const item = activeChatSuggestion;
    if (!item) return;
    const installed = (snapshot?.mcp_servers ?? []).some((s) => s.id === item.id);
    el("mcp-chat-suggest").hidden = true;
    activeChatSuggestion = null;
    if (installed) {
      wsMcpSelected.add(item.id);
      renderMcpServers();
      void action(async () => {
        await persistAppsToWorkspace();
        return "";
      }, "chat-status").then(() => {
        el("chat-status").textContent = `Đã bật MCP “${item.name}” cho Workspace hiện tại.`;
      });
      return;
    }
    openSettingsAt("mcp");
    openCatalogInstallPanel(item);
  };
  el("cancel-mcp-install").onclick = () => closeCatalogInstallPanel();
  el("confirm-mcp-install").onclick = () => void action(async () => {
    if (!selectedCatalogItem) return "Hãy chọn một MCP gợi ý trước.";
    const item = selectedCatalogItem;
    const values: Record<string, string> = {};
    for (const field of item.fields) {
      const fieldInput = el("mcp-install-fields").querySelector<HTMLInputElement>(`input[data-field-key="${field.key}"]`);
      const val = fieldInput?.value.trim() ?? "";
      if (field.required && !val) {
        fieldInput?.focus();
        return `Vui lòng nhập “${field.label}”.`;
      }
      if (val) values[field.key] = val;
    }
    const enableWs = input("mcp-install-enable-ws").checked;
    const verify = input("mcp-install-verify").checked;
    const res = await invoke<{
      id: string;
      verified: boolean;
      count: number;
      tools: string[];
      verify_error?: string | null;
      workspace_mcp_servers?: string[] | null;
      snapshot: Snapshot;
    }>("install_mcp_from_catalog", {
      catalogId: item.id,
      values,
      enableInWorkspace: enableWs && workspace ? workspace.active : null,
      verify,
      catalogItem: item,
    });
    if (res.workspace_mcp_servers && workspace) {
      workspace.config.mcp_servers = res.workspace_mcp_servers;
      wsMcpSelected = new Set(res.workspace_mcp_servers);
    } else if (enableWs) {
      wsMcpSelected.add(res.id);
    }
    closeCatalogInstallPanel();
    showState(res.snapshot, false);
    if (verify) {
      if (res.verified) {
        return `Đã cài “${item.name}”${enableWs ? ", bật cho Workspace" : ""} và kết nối thành công (${res.count} công cụ).`;
      }
      return `Đã lưu “${item.name}”${enableWs ? " và bật cho Workspace" : ""}, nhưng kiểm tra kết nối chưa thành công: ${res.verify_error ?? "không rõ lỗi"}.`;
    }
    return `Đã lưu MCP “${item.name}”${enableWs ? " và bật cho Workspace hiện tại" : ""}.`;
  }, "mcp-status");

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
  el("install-default-skills").onclick = () => editResource({ type: "install_default_skills" });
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

  let editingSessionTargetId: number | null = null;
  function confirmSessionEdit(rename: boolean, targetId?: number) {
    if (!view || turn || navigation || settingsBusy) return;
    sessionMenu.hidePopover();
    hideSessionContextMenu();
    const id = targetId ?? view.active;
    editingSessionTargetId = id;
    const title = input("session-title");
    title.value = view.sessions.find((s) => s.id === id)?.title.normalize("NFC") ?? (el("chat-title").textContent ?? "");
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
  el("ctx-rename-session").onclick = () => {
    const id = contextSessionId;
    hideSessionContextMenu();
    if (id != null) confirmSessionEdit(true, id);
  };
  el("ctx-delete-session").onclick = () => {
    const id = contextSessionId;
    hideSessionContextMenu();
    if (id != null) confirmSessionEdit(false, id);
  };
  document.addEventListener("click", () => hideSessionContextMenu());
  document.addEventListener("keydown", (e) => { if (e.key === "Escape") hideSessionContextMenu(); });
  // Disable default WebView2 browser context menu (Back / Refresh / Save as / Print)
  // while preserving native copy/paste inside text inputs and on selected text.
  document.addEventListener("contextmenu", (event) => {
    const target = event.target as HTMLElement | null;
    if (target?.closest("#session-list li")) return;
    const isEditable = !!target?.closest("input, textarea, [contenteditable='true']");
    const hasSelection = (window.getSelection()?.toString().trim().length ?? 0) > 0;
    if (!isEditable && !hasSelection) {
      event.preventDefault();
    }
  });
  el("cancel-session-edit").onclick = () => sessionDialog.close();
  el<HTMLFormElement>("session-dialog-form").onsubmit = (event) => {
    event.preventDefault();
    const title = input("session-title");
    const targetId = editingSessionTargetId ?? view.active;
    const edit: SessionEdit = title.required
      ? { type: "rename", id: targetId, title: title.value.normalize("NFC") }
      : { type: "delete", id: targetId };
    sessionDialog.close();
    editSession(edit);
  };
  function autoResizePrompt() {
    prompt.style.height = "auto";
    prompt.style.height = `${Math.min(prompt.scrollHeight, 180)}px`;
  }
  prompt.addEventListener("input", autoResizePrompt);
  document.querySelectorAll<HTMLButtonElement>(".welcome-card").forEach((btn) => {
    btn.onclick = () => {
      prompt.value = btn.dataset.prompt || "Kiểm tra mức sử dụng CPU, RAM, GPU và dung lượng ổ đĩa hiện tại.";
      autoResizePrompt();
      prompt.focus();
    };
  });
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
  el("check-update-btn").onclick = () => void action(async () => {
    const customUrl = input("update-url").value.trim();
    const res = await invoke<UpdateCheckResult>("check_app_update", { customUrl: customUrl || null });
    return applyUpdateResult(res, false);
  }, "update-status");
  el("install-update-btn").onclick = () => void action(() => runInstallUpdate(), "update-status");
  el("app-update-banner-install").onclick = () => {
    if (turn) {
      el("chat-status").textContent = "Hãy đợi Jarvis trả lời xong hoặc bấm “Dừng ngay” trước khi cập nhật.";
      return;
    }
    void action(() => runInstallUpdate(), "chat-status");
  };
  el("app-update-banner-dismiss").onclick = () => {
    el("app-update-banner").hidden = true;
  };
  const starDismissKey = "jarvis.about.starDismissed";
  try {
    if (localStorage.getItem(starDismissKey) === "1") {
      el("about-star-banner").hidden = true;
    }
  } catch { /* ignore */ }
  el("about-star-dismiss").onclick = () => {
    el("about-star-banner").hidden = true;
    try { localStorage.setItem(starDismissKey, "1"); } catch { /* ignore */ }
  };
  const openExternal = (url: string) => void invoke("open_external_url", { url }).catch((err) => {
    el("about-status").textContent = String(err);
  });
  el("about-website-btn").onclick = () => openExternal("https://github.com/ducanh040102/Jarvis-AI");
  el("about-releases-btn").onclick = () => openExternal("https://github.com/ducanh040102/Jarvis-AI/releases");
  el("about-star-btn").onclick = () => openExternal("https://github.com/ducanh040102/Jarvis-AI");
  el("about-primary-btn").onclick = () => void action(async () => {
    if (pendingUpdate?.download_url) {
      return await runInstallUpdate();
    }
    el("about-status").textContent = "Đang kiểm tra bản cập nhật mới trên GitHub…";
    const customUrl = input("update-url").value.trim();
    const res = await invoke<UpdateCheckResult>("check_app_update", { customUrl: customUrl || null });
    return applyUpdateResult(res, false);
  }, "about-status");
  input("about-auto-update").onchange = () => {
    const enabled = input("about-auto-update").checked;
    input("auto-check-updates").checked = enabled;
    void (async () => {
      try {
        const snap = await invoke<Snapshot>("set_auto_check_updates", { enabled });
        showState(snap, false);
        el("about-status").textContent = enabled
          ? "Đã bật tự động kiểm tra cập nhật khi mở Jarvis."
          : "Đã tắt tự động kiểm tra cập nhật.";
      } catch (err) {
        el("about-status").textContent = String(err);
      }
    })();
  };
  input("auto-check-updates").onchange = () => {
    input("about-auto-update").checked = input("auto-check-updates").checked;
  };
  el("about-recent-btn").onclick = () => void (async () => {
    const box = el("about-recent-box");
    if (!box.hidden) {
      box.hidden = true;
      return;
    }
    const btn = el<HTMLButtonElement>("about-recent-btn");
    btn.disabled = true;
    try {
      const items = await invoke<RecentRelease[]>("get_recent_releases");
      box.replaceChildren(...items.map((rel) => {
        const card = document.createElement("article");
        card.className = "about-release-item";
        const head = document.createElement("div");
        head.className = "about-release-head";
        const title = document.createElement("strong");
        title.textContent = rel.name || rel.tag;
        const date = document.createElement("span");
        date.textContent = rel.published_at || rel.tag;
        head.append(title, date);
        const notes = document.createElement("pre");
        notes.className = "about-release-notes";
        notes.textContent = rel.notes || "Không có ghi chú chi tiết.";
        card.append(head, notes);
        return card;
      }));
      box.hidden = false;
    } catch (err) {
      el("about-status").textContent = String(err);
    } finally {
      btn.disabled = false;
    }
  })();
  el("remove").onclick = () => {
    if (window.confirm("Gỡ toàn bộ các model cục bộ và runtime llama.cpp khỏi máy?")) void action(async () => {
      await invoke("remove_local", { modelId: null });
      showState(await invoke("get_settings"), false);
      return "Đã gỡ toàn bộ gói model cục bộ.";
    });
  };
  el("import-voice-auto").onclick = () => void action(async () => {
    const updated = await invoke<Snapshot>("import_voice_pack", { autoLocal: true });
    showState(updated, false);
    syncVoiceDerivedUI(updated);
    return "Đã kích hoạt Gói giọng nói từ thư mục cục bộ.";
  }, "voice-download-status");
  el("import-voice-folder").onclick = () => void action(async () => {
    const updated = await invoke<Snapshot>("import_voice_pack", { autoLocal: false });
    showState(updated, false);
    syncVoiceDerivedUI(updated);
    return updated.voice_ready ? "Đã nhập Gói giọng nói." : "";
  }, "voice-download-status");
  el("remove-voice").onclick = () => {
    if (window.confirm("Gỡ toàn bộ Gói giọng nói (Whisper STT, Piper, Wake Word) khỏi thư mục Jarvis?")) void action(async () => {
      const updated = await invoke<Snapshot>("remove_voice_pack");
      showState(updated, false);
      syncVoiceDerivedUI(updated);
      return "Đã gỡ toàn bộ Gói giọng nói.";
    }, "voice-download-status");
  };
  el("clear-stt-key").onclick = () => void action(async () => {
    const updated = await invoke<Snapshot>("save_settings", {
      settings: snapshot.settings,
      apiKey: "",
      deleteKey: false,
      sttApiKey: "",
      deleteSttKey: true,
      ttsApiKey: "",
      deleteTtsKey: false,
    });
    showState(updated, false);
    syncVoiceDerivedUI(updated);
    return "Đã xóa API key Cloud STT riêng.";
  }, "voice-test-status");
  el("clear-tts-key").onclick = () => void action(async () => {
    const updated = await invoke<Snapshot>("save_settings", {
      settings: snapshot.settings,
      apiKey: "",
      deleteKey: false,
      sttApiKey: "",
      deleteSttKey: false,
      ttsApiKey: "",
      deleteTtsKey: true,
    });
    showState(updated, false);
    syncVoiceDerivedUI(updated);
    return "Đã xóa API key Cloud TTS riêng.";
  }, "voice-test-status");
  el("stt-provider").querySelectorAll<HTMLInputElement>("input").forEach((option) => {
    option.onchange = () => {
      el("stt-cloud-box").hidden = option.value !== "cloud";
    };
  });
  select("tts-provider").onchange = () => {
    el("tts-cloud-box").hidden = select("tts-provider").value !== "cloud";
    if (snapshot) updateTtsVoiceHint(snapshot);
  };
  select("voice-vi").onchange = () => {
    if (snapshot) updateTtsVoiceHint(snapshot);
  };
  el("test-mic").onclick = () => void action(() => {
    el("voice-test-status").textContent = "Đang thu thử microphone 2,5 giây… hãy nói một câu ngắn.";
    return invoke<string>("test_mic", {
      mic: select("mic-device").value,
      language: el("voice-lang").querySelector<HTMLInputElement>("input:checked")?.value ?? "vi",
      sttProvider: el("stt-provider").querySelector<HTMLInputElement>("input:checked")?.value ?? "local",
      sttBackend: el("stt-backend").querySelector<HTMLInputElement>("input:checked")?.value ?? "auto",
      sttLocalModel: select("stt-local-model").value,
    });
  }, "voice-test-status");
  el("test-tts-vi").onclick = () => void action(() => {
    el("voice-test-status").textContent = "Đang phát thử giọng tiếng Việt…";
    return invoke<string>("test_tts", {
      english: false,
      speaker: select("speaker-device").value,
      speed: Number(input("voice-speed").value),
      ttsProvider: select("tts-provider").value || "auto",
      voiceVi: select("voice-vi").value,
      voiceEn: select("voice-en").value,
    });
  }, "voice-test-status");
  el("test-tts-en").onclick = () => void action(() => {
    el("voice-test-status").textContent = "Đang phát thử giọng tiếng Anh…";
    return invoke<string>("test_tts", {
      english: true,
      speaker: select("speaker-device").value,
      speed: Number(input("voice-speed").value),
      ttsProvider: select("tts-provider").value || "auto",
      voiceVi: select("voice-vi").value,
      voiceEn: select("voice-en").value,
    });
  }, "voice-test-status");
  el("audit").onclick = () => void action(async () => { await invoke("export_audit"); return ""; });
  el("export-diagnostics").onclick = () => void action(() => invoke<string>("export_diagnostics"));

  // ── 3-Step Onboarding Wizard ─────────────────────────────────────────────────
  const obDialog = el<HTMLDialogElement>("onboarding-dialog");
  let obStep = 1;
  let obBusy = false;
  let obChosenLocalId = "qwen3.5-4b";

  fillSelect(
    select("ob-persona"),
    personas.map((p) => ({ value: p.value, label: p.label })),
    "jarvis_ironman",
  );
  const syncObPersonaDesc = () => {
    const found = personas.find((p) => p.value === select("ob-persona").value) ?? personas[0];
    el("ob-persona-desc").textContent = found.desc;
  };
  select("ob-persona").onchange = syncObPersonaDesc;
  syncObPersonaDesc();

  function setObBusyState(busyNow: boolean) {
    obBusy = busyNow;
    obDialog.querySelectorAll<HTMLButtonElement | HTMLInputElement | HTMLSelectElement>("button, input, select").forEach((node) => {
      node.disabled = busyNow;
    });
  }

  function renderOnboardingLocalCards() {
    const container = el("ob-local-cards");
    const catalog = snapshot?.local_models ?? [];
    const tiers: { id: string; tierLabel: string }[] = [
      { id: "llama-3.2-3b", tierLabel: "Nhẹ · Laptop / CPU" },
      { id: "qwen3.5-4b", tierLabel: "Cân bằng · Tiếng Việt tốt" },
      { id: "gemma-3-4b", tierLabel: "Cân bằng · Hội thoại mượt" },
      { id: "qwen3.5-9b", tierLabel: "Mạnh · GPU rời 8GB+" },
    ];
    const items = tiers
      .map((t) => ({ tierLabel: t.tierLabel, spec: catalog.find((m) => m.id === t.id) }))
      .filter((x): x is { tierLabel: string; spec: LocalModelView } => !!x.spec);

    container.replaceChildren(...items.map(({ tierLabel, spec }) => {
      const card = document.createElement("article");
      const isSelected = obChosenLocalId === spec.id;
      card.className = `ob-tier-card${isSelected ? " selected" : ""}`;

      const tag = document.createElement("span");
      tag.className = "ob-tier-tag";
      tag.textContent = tierLabel;

      const title = document.createElement("strong");
      title.textContent = `${spec.name} (${spec.size_label})`;

      const ratings = document.createElement("div");
      ratings.className = "local-ratings";
      ratings.append(
        renderRatingRow("Chất lượng", spec.quality_score, "quality"),
        renderRatingRow("Tốc độ", spec.speed_score, "speed"),
      );

      const btn = document.createElement("button");
      btn.type = "button";
      btn.disabled = obBusy;
      if (spec.installed) {
        btn.className = isSelected ? "primary" : "secondary";
        btn.textContent = isSelected ? "✓ Đã cài & Đang chọn" : "Chọn dùng";
        btn.onclick = () => {
          obChosenLocalId = spec.id;
          renderOnboardingLocalCards();
          el("ob-step1-status").textContent = `Đã chọn model cục bộ ${spec.name}.`;
        };
      } else {
        btn.className = "primary";
        btn.textContent = `Tải ngay (${spec.size_label})`;
        btn.onclick = () => void (async () => {
          if (obBusy) return;
          setObBusyState(true);
          const st = el("ob-step1-status");
          st.textContent = `Đang bắt đầu tải ${spec.name}…`;
          const progress = new Channel<string>();
          progress.onmessage = (msg) => { st.textContent = msg; };
          try {
            await invoke("install_local", { modelId: spec.id, imported: null, progress });
            obChosenLocalId = spec.id;
            const snap = await invoke<Snapshot>("get_settings");
            showState(snap, true);
            st.textContent = `✓ Đã tải và kích hoạt ${spec.name}! Bấm Tiếp tục để sang bước Giọng nói.`;
          } catch (err) {
            st.textContent = String(err);
          } finally {
            setObBusyState(false);
            renderOnboardingLocalCards();
          }
        })();
      }

      card.append(tag, title, ratings, btn);
      return card;
    }));
  }

  function syncOnboardingStepUI() {
    el("ob-step-1").hidden = obStep !== 1;
    el("ob-step-2").hidden = obStep !== 2;
    el("ob-step-3").hidden = obStep !== 3;
    el("ob-back").hidden = obStep === 1;
    el("ob-next").textContent = obStep === 3 ? "Bắt đầu dùng Jarvis" : "Tiếp tục";
    el("ob-skip").textContent = obStep === 3 ? "Để mặc định & Hoàn tất" : "Bỏ qua bước này";

    document.querySelectorAll<HTMLElement>("[data-ob-pill]").forEach((pill) => {
      const n = Number(pill.dataset.obPill);
      pill.classList.toggle("active", n === obStep);
      pill.classList.toggle("done", n < obStep);
    });

    if (obStep === 1) {
      renderOnboardingLocalCards();
    } else if (obStep === 2 && snapshot) {
      fillSelect(
        select("ob-mic"),
        [{ value: "", label: "Mặc định của Windows" }, ...snapshot.devices.mics.map((m) => ({ value: m, label: m }))],
        snapshot.settings.voice.mic || "",
      );
      const sttMode = snapshot.settings.voice.stt_provider || "local";
      el("ob-stt-mode").querySelectorAll<HTMLInputElement>("input").forEach((r) => {
        r.checked = r.value === sttMode;
      });
      el("ob-stt-dl-row").hidden = sttMode === "cloud";
      const sttBadge = el("ob-stt-badge");
      const vSum = snapshot.voice_summary;
      if (vSum?.stt_ready) {
        sttBadge.textContent = `✓ ${vSum.stt_runtime === "vulkan" ? "Vulkan GPU" : "CPU"} · ${friendlySttModelLabel(vSum.active_stt_model || "Whisper")}`;
      } else {
        sttBadge.textContent = sttMode === "cloud" ? "Cloud STT" : "Chưa cài STT";
      }
      const badge = el("ob-tts-badge");
      if (vSum?.piper_vi_ready) {
        badge.textContent = "✓ Piper Việt đã cài";
        el("ob-dl-piper-vi").textContent = "Cài lại giọng Việt Piper";
        el("ob-dl-piper-vi").className = "secondary";
      } else if (vSum?.vieneu_ready) {
        badge.textContent = "✓ VieNeu Python sẵn sàng";
        el("ob-dl-piper-vi").textContent = "Tải thêm Piper dự phòng (~75 MB)";
        el("ob-dl-piper-vi").className = "secondary";
      } else {
        badge.textContent = "Chưa cài (~75 MB)";
        el("ob-dl-piper-vi").textContent = "Tải giọng Việt Piper (~75 MB)";
        el("ob-dl-piper-vi").className = "primary";
      }
    } else if (obStep === 3 && snapshot) {
      select("ob-persona").value = snapshot.settings.persona_preset || "jarvis_ironman";
      input("ob-user-title").value = snapshot.settings.user_title || "bạn";
      syncObPersonaDesc();
    }
  }

  function openOnboarding(startStep = 1) {
    if (!snapshot) return;
    obStep = startStep;
    obChosenLocalId = snapshot.settings.local_model || "qwen3.5-4b";
    const isLocalMode = snapshot.settings.local_only;
    el("ob-ai-mode").querySelectorAll<HTMLInputElement>("input").forEach((r) => {
      r.checked = r.value === (isLocalMode ? "local" : "cloud");
    });
    el("ob-cloud-pane").hidden = isLocalMode;
    el("ob-local-pane").hidden = !isLocalMode;
    input("ob-base-url").value = snapshot.settings.base_url || "";
    input("ob-api-key").value = "";
    input("ob-api-key").placeholder = snapshot.has_key ? "Đã lưu API key (để trống nếu giữ nguyên)" : "sk-...";
    input("ob-model").value = workspace?.config.model || "";
    el("ob-step1-status").textContent = "";
    el("ob-step2-status").textContent = "";
    el("ob-step3-status").textContent = "";
    syncOnboardingStepUI();
    if (!obDialog.open) obDialog.showModal();
  }

  async function finishOnboardingDismiss() {
    try {
      const snap = await invoke<Snapshot>("complete_onboarding");
      showState(snap, true);
    } catch { /* ignore */ }
    if (obDialog.open) obDialog.close();
    tab(false);
  }

  el("reopen-onboarding").onclick = () => openOnboarding(1);
  el("ob-skip-top").onclick = () => void finishOnboardingDismiss();
  obDialog.addEventListener("cancel", (e) => {
    e.preventDefault();
    if (!obBusy) void finishOnboardingDismiss();
  });

  el("ob-ai-mode").querySelectorAll<HTMLInputElement>("input").forEach((radio) => {
    radio.onchange = () => {
      const localChosen = radio.value === "local" && radio.checked;
      el("ob-cloud-pane").hidden = localChosen;
      el("ob-local-pane").hidden = !localChosen;
      if (localChosen) renderOnboardingLocalCards();
    };
  });

  document.querySelectorAll<HTMLButtonElement>(".ob-preset-btn").forEach((btn) => {
    btn.onclick = () => {
      input("ob-base-url").value = btn.dataset.url || "";
      input("ob-api-key").focus();
    };
  });

  el("ob-fetch-models").onclick = () => void (async () => {
    if (obBusy) return;
    setObBusyState(true);
    const st = el("ob-step1-status");
    st.textContent = "Đang tải danh sách model từ endpoint…";
    try {
      const models = await invoke<string[]>("list_cloud_models", {
        baseUrl: input("ob-base-url").value.trim(),
        apiKey: input("ob-api-key").value.trim(),
      });
      populateModelChoices(models);
      const obPicker = select("ob-model-picker");
      obPicker.hidden = !models.length;
      obPicker.replaceChildren(
        ...[{ id: "", label: `— Chọn nhanh từ ${models.length} model —` }, ...models.map((id) => ({ id, label: id }))].map(({ id, label }) => {
          const opt = document.createElement("option");
          opt.value = id;
          opt.textContent = label;
          return opt;
        }),
      );
      if (!input("ob-model").value.trim() && models.length) {
        input("ob-model").value = models[0];
        obPicker.value = models[0];
      }
      st.textContent = `✓ Tìm thấy ${models.length} model.`;
    } catch (err) {
      st.textContent = String(err);
    } finally {
      setObBusyState(false);
    }
  })();

  select("ob-model-picker").onchange = () => {
    const val = select("ob-model-picker").value;
    if (val) input("ob-model").value = val;
  };

  el("ob-stt-mode").querySelectorAll<HTMLInputElement>("input").forEach((r) => {
    r.onchange = () => {
      el("ob-stt-dl-row").hidden = r.value === "cloud" && r.checked;
    };
  });

  async function downloadInOnboarding(component: string) {
    if (obBusy) return;
    setObBusyState(true);
    const st = el("ob-step2-status");
    st.textContent = "Đang kết nối tải gói…";
    const progress = new Channel<string>();
    progress.onmessage = (msg) => { st.textContent = msg; };
    try {
      const [updated, msg] = await invoke<[Snapshot, string]>("download_voice_component", { component, progress });
      showState(updated, true);
      st.textContent = `✓ ${msg}`;
    } catch (err) {
      st.textContent = String(err);
    } finally {
      setObBusyState(false);
      syncOnboardingStepUI();
    }
  }

  el("ob-dl-whisper").onclick = () => void downloadInOnboarding("whisper_small_q5");
  el("ob-dl-vulkan").onclick = () => void downloadInOnboarding("whisper_vulkan_gpu");
  el("ob-dl-piper-vi").onclick = () => void downloadInOnboarding("piper_vi_standalone");

  el("ob-test-mic").onclick = () => void (async () => {
    if (obBusy || !snapshot) return;
    setObBusyState(true);
    const st = el("ob-step2-status");
    st.textContent = "Hãy nói thử vào micro trong 2,5 giây…";
    try {
      const chosenMic = select("ob-mic").value;
      const chosenStt = el("ob-stt-mode").querySelector<HTMLInputElement>("input:checked")?.value || "local";
      if (chosenMic !== snapshot.settings.voice.mic || chosenStt !== snapshot.settings.voice.stt_provider) {
        const nextSettings: Settings = {
          ...snapshot.settings,
          voice: { ...snapshot.settings.voice, mic: chosenMic, stt_provider: chosenStt },
        };
        const saved = await invoke<Snapshot>("save_settings", {
          settings: nextSettings,
          apiKey: "",
          deleteKey: false,
          sttApiKey: "",
          deleteSttKey: false,
          ttsApiKey: "",
          deleteTtsKey: false,
        });
        showState(saved, true);
      }
      st.textContent = await invoke<string>("test_mic");
    } catch (err) {
      st.textContent = String(err);
    } finally {
      setObBusyState(false);
    }
  })();

  el("ob-test-tts").onclick = () => void (async () => {
    if (obBusy) return;
    setObBusyState(true);
    const st = el("ob-step2-status");
    st.textContent = "Đang phát thử giọng nói tiếng Việt…";
    try {
      st.textContent = await invoke<string>("test_tts", { english: false });
    } catch (err) {
      st.textContent = String(err);
    } finally {
      setObBusyState(false);
    }
  })();

  el("ob-back").onclick = () => {
    if (obBusy || obStep <= 1) return;
    obStep -= 1;
    syncOnboardingStepUI();
  };

  el("ob-skip").onclick = () => {
    if (obBusy) return;
    if (obStep < 3) {
      obStep += 1;
      syncOnboardingStepUI();
    } else {
      void finishOnboardingDismiss();
    }
  };

  el("ob-next").onclick = () => void (async () => {
    if (obBusy || !snapshot) return;
    setObBusyState(true);
    try {
      if (obStep === 1) {
        const aiMode = el("ob-ai-mode").querySelector<HTMLInputElement>("input:checked")?.value || "cloud";
        if (aiMode === "cloud") {
          const urlVal = input("ob-base-url").value.trim();
          const keyVal = input("ob-api-key").value.trim();
          let modelVal = input("ob-model").value.trim();
          if (urlVal || keyVal) {
            const nextSettings: Settings = {
              ...snapshot.settings,
              base_url: urlVal,
              local_only: false,
            };
            const saved = await invoke<Snapshot>("save_settings", {
              settings: nextSettings,
              apiKey: keyVal,
              deleteKey: false,
              sttApiKey: "",
              deleteSttKey: false,
              ttsApiKey: "",
              deleteTtsKey: false,
            });
            showState(saved, true);
            if (!modelVal && saved.has_key && saved.settings.base_url) {
              try {
                const models = await invoke<string[]>("list_cloud_models", { baseUrl: saved.settings.base_url, apiKey: "" });
                if (models.length) modelVal = models[0];
              } catch { /* optional */ }
            }
            if (modelVal && workspace) {
              workspace.config = await invoke<WorkspaceConfig>("save_workspace", {
                workspaceId: workspace.active,
                model: modelVal,
                reasoningEffort: workspace.config.reasoning_effort ?? "",
                personaPreset: workspace.config.persona_preset ?? "",
                rules: workspace.config.rules,
                tools: workspace.config.tools,
                apps: workspace.config.apps,
                speakReplies: workspace.config.speak_replies ?? "",
                lowVram: !!workspace.config.low_vram,
                allowClipboard: workspace.config.allow_clipboard ?? true,
                allowVision: workspace.config.allow_vision ?? true,
                mcpServers: workspace.config.mcp_servers ?? [],
              });
              input("model").value = workspace.config.model;
            }
          }
        } else {
          const nextSettings: Settings = {
            ...snapshot.settings,
            local_only: true,
            local_model: obChosenLocalId,
          };
          const saved = await invoke<Snapshot>("save_settings", {
            settings: nextSettings,
            apiKey: "",
            deleteKey: false,
            sttApiKey: "",
            deleteSttKey: false,
            ttsApiKey: "",
            deleteTtsKey: false,
          });
          showState(saved, true);
        }
        obStep = 2;
        syncOnboardingStepUI();
      } else if (obStep === 2) {
        const chosenMic = select("ob-mic").value;
        const chosenStt = el("ob-stt-mode").querySelector<HTMLInputElement>("input:checked")?.value || "local";
        const nextSettings: Settings = {
          ...snapshot.settings,
          voice: {
            ...snapshot.settings.voice,
            mic: chosenMic,
            stt_provider: chosenStt,
          },
        };
        const saved = await invoke<Snapshot>("save_settings", {
          settings: nextSettings,
          apiKey: "",
          deleteKey: false,
          sttApiKey: "",
          deleteSttKey: false,
          ttsApiKey: "",
          deleteTtsKey: false,
        });
        showState(saved, true);
        obStep = 3;
        syncOnboardingStepUI();
      } else {
        const chosenPersona = select("ob-persona").value || "jarvis_ironman";
        const chosenTitle = input("ob-user-title").value.trim() || "bạn";
        const createPresets = input("ob-create-presets").checked;
        const nextSettings: Settings = {
          ...snapshot.settings,
          persona_preset: chosenPersona,
          user_title: chosenTitle,
          onboarding_done: true,
        };
        const saved = await invoke<Snapshot>("save_settings", {
          settings: nextSettings,
          apiKey: "",
          deleteKey: false,
          sttApiKey: "",
          deleteSttKey: false,
          ttsApiKey: "",
          deleteTtsKey: false,
        });
        showState(saved, true);
        if (createPresets) {
          try {
            await invoke<string>("create_preset_workspaces");
            showWorkspace(await invoke<WorkspaceView>("get_workspace"));
          } catch { /* non-fatal */ }
        }
        obDialog.close();
        tab(false);
      }
    } catch (err) {
      const targetStatus = obStep === 1 ? "ob-step1-status" : obStep === 2 ? "ob-step2-status" : "ob-step3-status";
      el(targetStatus).textContent = String(err);
    } finally {
      setObBusyState(false);
    }
  })();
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
  const appScanDialog = el<HTMLDialogElement>("app-scan-dialog");
  let appScanItems: AppScanItem[] = [];
  let appScanBusy = false;

  function setAppScanBusy(busyNow: boolean) {
    appScanBusy = busyNow;
    appScanDialog.querySelectorAll<HTMLButtonElement | HTMLInputElement>("button, input").forEach((node) => {
      node.disabled = busyNow;
    });
    if (!busyNow) syncAppScanAddButton();
  }

  function existingAppPathsLower(): Set<string> {
    return new Set(Object.values(apps).map((p) => p.toLowerCase()));
  }

  function filteredAppScanItems(): AppScanItem[] {
    const q = input("app-scan-filter").value.trim().toLowerCase();
    const hideImported = input("app-scan-hide-imported").checked;
    const onlyMain = input("app-scan-only-main").checked;
    return appScanItems.filter((item) => {
      if (hideImported && item.imported) return false;
      if (onlyMain && !item.recommended) return false;
      if (q && !item.name.toLowerCase().includes(q) && !item.path.toLowerCase().includes(q)) return false;
      return true;
    });
  }

  function syncAppScanAddButton() {
    const selectedCount = appScanItems.filter((i) => i.selected).length;
    const addBtn = el<HTMLButtonElement>("app-scan-add");
    addBtn.textContent = `Thêm ứng dụng (${selectedCount})`;
    addBtn.disabled = appScanBusy || selectedCount === 0;

    const visible = filteredAppScanItems();
    const selectableVisible = visible.filter((i) => !i.imported);
    const selectAllBox = input("app-scan-select-all");
    if (!selectableVisible.length) {
      selectAllBox.checked = false;
      selectAllBox.indeterminate = false;
    } else {
      const checkedVisible = selectableVisible.filter((i) => i.selected).length;
      selectAllBox.checked = checkedVisible === selectableVisible.length;
      selectAllBox.indeterminate = checkedVisible > 0 && checkedVisible < selectableVisible.length;
    }
    el("app-scan-summary").textContent =
      `Tìm thấy ${appScanItems.length} tệp .exe · Đang hiện ${visible.length} · Đã chọn ${selectedCount}`;
  }

  function renderAppScanTable() {
    const tbody = el("app-scan-tbody");
    const visible = filteredAppScanItems();
    if (!visible.length) {
      const tr = document.createElement("tr");
      const td = document.createElement("td");
      td.colSpan = 3;
      td.className = "hint";
      td.style.padding = "18px 12px";
      td.style.textAlign = "center";
      td.textContent = appScanItems.length
        ? "Không có tệp .exe nào khớp bộ lọc (thử bỏ chọn “Ẩn ứng dụng đã thêm” hoặc xóa từ khóa lọc)."
        : "Chưa có tệp .exe nào. Bấm “Quét thư mục…”, “Chọn tệp .exe…” hoặc “Quét ứng dụng trên máy”.";
      tr.append(td);
      tbody.replaceChildren(tr);
      syncAppScanAddButton();
      return;
    }

    tbody.replaceChildren(...visible.map((item) => {
      const tr = document.createElement("tr");
      if (item.selected) tr.classList.add("selected");
      if (item.imported) tr.classList.add("imported");

      const tdCheck = document.createElement("td");
      tdCheck.className = "col-check";
      const box = document.createElement("input");
      box.type = "checkbox";
      box.className = "app-scan-check";
      box.checked = item.selected;
      box.disabled = appScanBusy;
      box.setAttribute("aria-label", `Chọn ${item.name}`);
      box.onclick = (e) => e.stopPropagation();
      box.onchange = () => {
        item.selected = box.checked;
        tr.classList.toggle("selected", item.selected);
        syncAppScanAddButton();
      };
      tdCheck.append(box);

      const tdName = document.createElement("td");
      tdName.className = "col-name";
      const nameCell = document.createElement("div");
      nameCell.className = "app-scan-name-cell";

      if (item.icon_data_url) {
        const img = document.createElement("img");
        img.className = "app-scan-icon";
        img.src = item.icon_data_url;
        img.alt = "";
        nameCell.append(img);
      } else {
        const fallbackIcon = document.createElement("span");
        fallbackIcon.className = "app-scan-icon-fallback";
        fallbackIcon.textContent = "EXE";
        nameCell.append(fallbackIcon);
      }

      const nameInp = document.createElement("input");
      nameInp.type = "text";
      nameInp.className = "app-scan-name-input";
      nameInp.value = item.name;
      nameInp.maxLength = 80;
      nameInp.title = "Bấm để sửa tên hiển thị của ứng dụng";
      nameInp.onclick = (e) => e.stopPropagation();
      nameInp.oninput = () => {
        item.name = nameInp.value;
      };
      nameCell.append(nameInp);

      if (item.imported) {
        const badge = document.createElement("span");
        badge.className = "app-scan-badge";
        badge.textContent = "Đã có";
        nameCell.append(badge);
      }
      tdName.append(nameCell);

      const tdPath = document.createElement("td");
      tdPath.className = "col-path";
      const pathSpan = document.createElement("span");
      pathSpan.className = "app-scan-path";
      pathSpan.textContent = item.path;
      pathSpan.title = item.path;
      tdPath.append(pathSpan);

      tr.onclick = () => {
        if (appScanBusy) return;
        item.selected = !item.selected;
        box.checked = item.selected;
        tr.classList.toggle("selected", item.selected);
        syncAppScanAddButton();
      };

      tr.append(tdCheck, tdName, tdPath);
      return tr;
    }));
    syncAppScanAddButton();
  }

  function loadScanCandidates(candidates: ScannedAppCandidate[], autoSelectNew: boolean, append: boolean) {
    const existing = existingAppPathsLower();
    if (!append) {
      appScanItems = candidates.map((c) => {
        const imported = existing.has(c.path.toLowerCase());
        return { ...c, imported, selected: autoSelectNew && !imported };
      });
    } else {
      const seen = new Set(appScanItems.map((i) => i.path.toLowerCase()));
      for (const c of candidates) {
        const key = c.path.toLowerCase();
        const imported = existing.has(key);
        const existingItem = appScanItems.find((i) => i.path.toLowerCase() === key);
        if (existingItem) {
          existingItem.imported = imported;
          if (autoSelectNew && !imported) existingItem.selected = true;
        } else if (!seen.has(key)) {
          seen.add(key);
          appScanItems.push({ ...c, imported, selected: autoSelectNew && !imported });
        }
      }
    }
    renderAppScanTable();
  }

  function openAppScanModal(candidates: ScannedAppCandidate[], statusMessage = "") {
    input("app-scan-filter").value = "";
    input("app-scan-only-main").checked = false;
    input("app-scan-hide-imported").checked = true;
    el("app-scan-status").textContent = statusMessage;
    loadScanCandidates(candidates, false, false);
    if (!appScanDialog.open) appScanDialog.showModal();
  }

  input("app-scan-filter").oninput = () => renderAppScanTable();
  input("app-scan-hide-imported").onchange = () => renderAppScanTable();
  input("app-scan-only-main").onchange = () => renderAppScanTable();
  input("app-scan-select-all").onchange = () => {
    const checked = input("app-scan-select-all").checked;
    for (const item of filteredAppScanItems()) {
      if (!item.imported || !checked) item.selected = checked;
    }
    renderAppScanTable();
  };

  el("app-scan-close").onclick = () => { if (!appScanBusy) appScanDialog.close(); };
  el("app-scan-cancel").onclick = () => { if (!appScanBusy) appScanDialog.close(); };
  appScanDialog.addEventListener("cancel", (e) => {
    if (appScanBusy) e.preventDefault();
  });

  el("app-scan-folder").onclick = () => void (async () => {
    if (appScanBusy) return;
    setAppScanBusy(true);
    el("app-scan-status").textContent = "Đang chọn và quét thư mục…";
    try {
      const found = await invoke<ScannedAppCandidate[] | null>("scan_app_candidates");
      if (!found) {
        el("app-scan-status").textContent = "";
        return;
      }
      loadScanCandidates(found, false, false);
      el("app-scan-status").textContent = found.length
        ? `Đã quét được ${found.length} tệp .exe. Tick chọn các ứng dụng bạn muốn thêm.`
        : "Không tìm thấy tệp .exe nào trong thư mục đã chọn.";
    } catch (err) {
      el("app-scan-status").textContent = String(err);
    } finally {
      setAppScanBusy(false);
    }
  })();

  el("app-scan-browse").onclick = () => void (async () => {
    if (appScanBusy) return;
    setAppScanBusy(true);
    try {
      const picked = await invoke<ScannedAppCandidate[]>("browse_app_candidates");
      if (picked.length) {
        loadScanCandidates(picked, true, true);
        el("app-scan-status").textContent = `Đã thêm ${picked.length} tệp .exe vào danh sách chọn.`;
      }
    } catch (err) {
      el("app-scan-status").textContent = String(err);
    } finally {
      setAppScanBusy(false);
    }
  })();

  el("app-scan-detect").onclick = () => void (async () => {
    if (appScanBusy) return;
    setAppScanBusy(true);
    el("app-scan-status").textContent = "Đang quét ứng dụng đã cài trên Windows…";
    try {
      const detected = await invoke<ScannedAppCandidate[]>("detect_installed_app_candidates");
      loadScanCandidates(detected, false, true);
      el("app-scan-status").textContent = `Đã nạp ${detected.length} ứng dụng phổ biến phát hiện trên máy.`;
    } catch (err) {
      el("app-scan-status").textContent = String(err);
    } finally {
      setAppScanBusy(false);
    }
  })();

  el("app-scan-add").onclick = () => void (async () => {
    if (appScanBusy) return;
    const chosen = appScanItems.filter((i) => i.selected);
    if (!chosen.length) return;
    setAppScanBusy(true);
    el("app-scan-status").textContent = "Đang lưu các ứng dụng đã chọn…";
    try {
      const existingPaths = existingAppPathsLower();
      let added = 0;
      for (const item of chosen) {
        const pLower = item.path.toLowerCase();
        if (existingPaths.has(pLower)) continue;
        let baseName = item.name.trim().slice(0, 80) || inferAppNameFromPath(item.path);
        let finalName = baseName;
        let suffix = 2;
        while (apps[finalName] && apps[finalName].toLowerCase() !== pLower) {
          const tag = ` (${suffix})`;
          finalName = `${baseName.slice(0, 80 - tag.length)}${tag}`;
          suffix += 1;
        }
        apps[finalName] = item.path;
        existingPaths.add(pLower);
        added += 1;
      }
      renderApps();
      if (added > 0) {
        await persistAppsToWorkspace();
      }
      appScanDialog.close();
      el("apps-status").textContent = added
        ? `Đã thêm ${added} ứng dụng đã chọn và lưu vào workspace.`
        : "Các ứng dụng đã chọn đều đã có sẵn trong workspace.";
    } catch (err) {
      el("app-scan-status").textContent = String(err);
    } finally {
      setAppScanBusy(false);
    }
  })();

  el("scan-apps").onclick = () => void action(async () => {
    const candidates = await invoke<ScannedAppCandidate[] | null>("scan_app_candidates");
    if (!candidates) return "";
    if (!candidates.length) {
      return "Không tìm thấy tệp .exe nào trong thư mục đã chọn.";
    }
    openAppScanModal(
      candidates,
      `Tìm thấy ${candidates.length} tệp .exe — hãy tick chọn những ứng dụng bạn muốn thêm.`,
    );
    return `Đã mở danh sách ${candidates.length} tệp .exe tìm thấy.`;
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
            const streamEl = document.getElementById("streaming-response");
            if (streamEl) streamEl.replaceChildren(renderMarkdown(turn.text));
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
            }).catch((error) => {
              showSession(view!);
              el("chat-status").textContent = finalStatus || String(error);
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
    void loadMcpCatalog();
    if (initial.settings.auto_check_updates ?? true) {
      window.setTimeout(() => {
        void invoke<UpdateCheckResult>("check_app_update", { customUrl: null })
          .then((res) => applyUpdateResult(res, true))
          .catch(() => {});
      }, 3000);
    }
    tab(false);
    if (!initial.settings.onboarding_done) {
      openOnboarding(1);
    }
  } catch (error) {
    el("chat-status").textContent = String(error);
  } finally { busy(); }
}
