# Fork Plan & Upstream Tracking

Tài liệu này theo dõi phiên bản **Smooth** chính thức làm mốc tham chiếu cho **WinDrift**, kiến trúc sau đợt đại tu `0.7.0`, và quy trình đồng bộ khi upstream ra bản mới.

---

## 1. Phiên bản chính thức tham chiếu (Upstream Baseline)

| Thông tin | Giá trị |
|---|---|
| Repo chính thức (upstream) | `https://github.com/fursonek/smooth` |
| Repo fork (origin) | `https://github.com/MinhMPT/WinDrift` |
| Tag chính thức | `v0.7.1` (commit `0b93af7`) |
| Phiên bản WinDrift hiện tại | `0.7.0` |
| Nhánh làm việc | `overhaul/v0.7.1` → fast-forward merge vào `main` |
| Rollback trước đại tu | `v0.6.2` (`eb0a292`) |

---

## 2. Kiến trúc đại tu WinDrift 0.7.0 (trên nền Smooth v0.7.1)

Toàn bộ các thay đổi được chia thành các commit nguyên tử, kiểm thử ở mỗi phase:

1. **Phase 0 (`577fde2`)**: Reset nền sạch sang upstream Smooth `v0.7.1` (`0b93af7`), giữ lịch sử git.
2. **Phase 1 (`d9b50fa`)**: Rebrand sang WinDrift `0.7.0` (`MinhMPT/WinDrift`, `windrift.exe` / `windrift-arm64.exe`, `WINDRIFT_HOME` kèm fallback `SMOOTH_HOME`), gradient logo (`Painter::fill_linear_gradient`, `Drawn::Mark`), chỉ giữ 2 ngôn ngữ `en`/`vi` kèm từ khóa tiếng Việt không dấu.
3. **Phase 2 (`0c91dab`)**: Khôi phục `clip_fix.rs` (12 phép biến đổi nhanh clipboard, `Ctrl+T`, submenu Transform) song song OCR, QR code và vault DPAPI của Smooth `0.7.1`.
4. **Phase 3 (`d682ee0`)**: Khôi phục Antigravity auto-quota runner (`agy usage --json`, cache 120s, tách/gộp nhóm hiển thị, Settings → AI).
5. **Phase 4 (`7294b58`)**: Hệ thống nền: mở app tách tiến trình qua Explorer COM (`IShellWindows`), helper phím tắt nâng quyền (`--key-hook`, đủ 19 biến thể `Key` và 12 cờ), `tray_cache.bin` nguyên tử + UIPI forwarding, bảo vệ Z-order (`EVENT_OBJECT_REORDER`, `Overlay::can_raise`).
6. **Phase 5 (`f82350b`)**: Theo dõi tải xuống trình duyệt thời gian thực (`downloads.rs`, vòng tiến độ trên Pill, panel `What::Downloads`, tab Home `Tab::Downloads`) kèm bảo vệ `starts_something()` của Smooth `0.7.1`.
7. **Phase 6 (`a7d34a5`)**: Nâng cấp thông báo: parser `<input>`/`<action>`/`scenario`/`silent`, `Cmd::Invoke` (`INotificationActivationCallback`), `What::NoteReply(u32)` panel trả lời nổi (giữ nguyên corner card `What::Note` của Smooth `0.7.1`), `Menu::NoteSelect`, nút hành động gọn trên Pill, ghim `incomingCall`/`alarm`/`reminder`, `alerts.only_windrift` (`IQuietHoursSettings` + `quiet.txt`), `alerts.sound` (`windows_silenced()`), vuốt tắt 4 cạnh (`Grab::ToastSwipe`), giữ nguyên bản vá polling `e5fe98a` và click Electron `ffea01f`.
8. **Phase 7**: Hoàn thiện UX & tài liệu:
   - **Home**: Đưa `Tab::Notes` lên đầu, nút `×` ẩn trình phát (`Act::MediaDismiss`), lịch 3 cấp (`Days → Months → Years`) giữ nguyên lịch âm `second_calendar` và Clock Calendar độc lập.
   - **Start & Search**: Phân loại 8 danh mục trong `crates/core/src/start_cat.rs` (`AppsAs::Category`), mở rộng/thu gọn ứng dụng ghim (`search.start_pins_expanded`), 5 tab lọc (`All / Settings / Apps / Documents / Web`, nhấn `Tab` để chuyển), mở rộng `PAGES` (65+ mục Cài đặt/Control Panel/MMC với từ khóa EN + VI không dấu), mở đường dẫn `%VAR%`/URI trực tiếp, `quick_local` cache 30s bổ sung cho Windows Search và Everything.
   - **Bar & Menus**: Nút nhanh `Lock dock layout` trong `Menu::Bar` gắn vào `bar.locked`, `PreviewOrder { Recent, Opened }`, menu chuột phải `StatusBattery` / `StatusNetwork` / `StatusClock`.

---

## 3. Tính năng tiếp nhận trực tiếp từ Smooth 0.7.0 / 0.7.1

- Thanh dock dọc cạnh trái/phải, bố cục 3 vùng (trái / giữa / phải), dải kính liền (strip of glass), cấu hình riêng theo từng màn hình.
- Island Virtual Desktops, GPU, vòng pin Bluetooth, cảm ứng toàn diện, badge & tiến độ taskbar, Thùng rác, Peek cửa sổ, kéo thả file lên app.
- Start Pinned Folders (`start.rs`), `Menu::System` (`Win+X` 17 mục), `jumps.rs`, Alt+Tab đóng bằng `×` / `Ctrl+W`, `What::Note` corner card, `banner.rs`.
- Vault DPAPI (`vault.rs`), `secrets.rs`, `ocr.rs`, `qr.rs`, lịch âm Việt Nam (`calendars.rs`), Stopwatch, thời tiết 7 ngày, lời bài hát & mini-player, Everything search (`everything.rs`), `habits.rs`.
- Tìm kiếm Settings & hot-reload `config.toml`, hỗ trợ Copilot/OpenCode/Orca/DeepSeek/OpenRouter/multi-Claude, build ARM64 trong CI/Release.
