# Jarvis chat layout QA

The supplied Codex screenshot informed the dark sidebar, conversation list, compact title bar, and bottom composer. Jarvis uses two panes and retains its own icon and mint accent.

- WebView2 at 1600 × 900 and 560 × 500. The sidebar, title, and composer fit without horizontal scrolling. The new conversation label fits on one line at the minimum width after shortening it.
- WebView2 used Segoe UI for every glyph in the Vietnamese welcome heading. The rendered accents are visible at both widths.
- Verified create, rename with Vietnamese text, switch, settings navigation, delete cancellation, and confirmed deletion against a temporary profile.
- The frontend and debug executable both built successfully. Verification covered the UI and session commands with a temporary profile.

Final result: passed
