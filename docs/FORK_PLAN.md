# Fork Plan & Upstream Tracking

Tài liệu này theo dõi phiên bản **Smooth** chính thức làm mốc tham chiếu cho **WinDrift**, kiến trúc sau đợt đại tu `0.7.0`, và **danh sách kiểm tra (TODO) đối chiếu từng chi tiết với bản cũ `previous/` (`v0.6.2`)** để đảm bảo toàn bộ thao tác, trải nghiệm và file cấu hình cũ tương thích 100%.

---

## 1. Phiên bản tham chiếu & Quy tắc Read-Only

| Thông tin | Giá trị |
|---|---|
| Repo chính thức (upstream) | `https://github.com/fursonek/smooth` |
| Repo fork (origin) | `https://github.com/MinhMPT/WinDrift` |
| Tag upstream tham chiếu | `v0.7.1` (commit `0b93af7`) — thư mục `..\smooth` (**strictly read-only**) |
| Bản WinDrift cũ tham chiếu | `v0.6.2` (commit `eb0a292`) — thư mục `.\previous` (**strictly read-only**, chỉ để đối chiếu UX/logic/config) |
| Phiên bản WinDrift hiện tại | `0.7.0` (nhánh `main`, tag `v0.7.0` — gồm bản vá Show Desktop / Virtual Desktop `2663e84` và bản vá tối ưu phần cứng / SSD longevity) |

> **Quy tắc bắt buộc:** Cả `D:\Programing\Rust\smooth` và `D:\Programing\Rust\WinDrift\previous` đều là **read-only** đối với agent — tuyệt đối không chỉnh sửa.

---

## 2. Kiến trúc đại tu WinDrift 0.7.0 đã hoàn thành (trên nền Smooth v0.7.1)

1. **Phase 0 (`577fde2`)**: Reset nền sạch sang upstream Smooth `v0.7.1` (`0b93af7`), giữ lịch sử git.
2. **Phase 1 (`d9b50fa`)**: Rebrand sang WinDrift `0.7.0` (`MinhMPT/WinDrift`, `windrift.exe` / `windrift-arm64.exe`, `WINDRIFT_HOME` kèm fallback `SMOOTH_HOME`), gradient logo (`Painter::fill_linear_gradient`, `Drawn::Mark`), chỉ giữ 2 ngôn ngữ `en`/`vi` kèm từ khóa tiếng Việt không dấu.
3. **Phase 2 (`0c91dab`)**: Khôi phục `clip_fix.rs` (12 phép biến đổi nhanh clipboard, `Ctrl+T`, submenu Transform) song song OCR, QR code và vault DPAPI của Smooth `0.7.1`.
4. **Phase 3 (`d682ee0`)**: Khôi phục Antigravity auto-quota runner (`agy usage --json`, cache 120s, tách/gộp nhóm hiển thị, Settings → AI).
5. **Phase 4 (`7294b58`)**: Hệ thống nền: mở app tách tiến trình qua Explorer COM (`IShellWindows`), helper phím tắt nâng quyền (`--key-hook`, đủ 19 biến thể `Key` và 12 cờ), `tray_cache.bin` nguyên tử + UIPI forwarding, bảo vệ Z-order (`EVENT_OBJECT_REORDER`, `Overlay::can_raise`).
6. **Phase 5 (`f82350b`)**: Theo dõi tải xuống trình duyệt thời gian thực (`downloads.rs`, vòng tiến độ trên Pill, panel `What::Downloads`, tab Home `Tab::Downloads`) kèm bảo vệ `starts_something()` của Smooth `0.7.1`.
7. **Phase 6 (`a7d34a5`)**: Nâng cấp thông báo: parser `<input>`/`<action>`/`scenario`/`silent`, `Cmd::Invoke` (`INotificationActivationCallback`), `What::NoteReply(u32)` panel trả lời nổi (giữ nguyên corner card `What::Note` của Smooth `0.7.1`), `Menu::NoteSelect`, nút hành động gọn trên Pill, ghim `incomingCall`/`alarm`/`reminder`, `alerts.only_windrift` (`IQuietHoursSettings` + `quiet.txt`), `alerts.sound` (`windows_silenced()`), vuốt tắt 4 cạnh (`Grab::ToastSwipe`), giữ nguyên bản vá polling `e5fe98a` và click Electron `ffea01f`.
8. **Phase 7 (`f0d260f`)**: Home polish (`Tab::Notes` đầu tiên, `Act::MediaDismiss`, lịch 3 cấp), `crates/core/src/start_cat.rs` (`AppsAs::Category`), `search.start_pins_expanded`, 5 tab lọc Search (`Tab`), mở rộng `PAGES`, `quick_local`, `Lock dock layout` gắn `bar.locked`, `PreviewOrder`, menu chuột phải `StatusBattery` / `StatusNetwork` / `StatusClock`, cập nhật `CHANGELOG.md` / `README.md`.
9. **Bản vá `v0.7.0` (`2663e84`)**: Sửa lỗi **Show Desktop** làm dock kẹt hiện không tự ẩn (`AllowSetForegroundWindow(ASFW_ANY)`, bỏ qua `HSHELL_FLASH` giả trong cửa sổ 800ms, hẹn `Tick::Look` 400ms, luôn xóa `attention` cho cả `h` và `front`), sửa lỗi **Virtual Desktop** đảo thứ tự danh sách app (thứ tự riêng theo GUID desktop, đồng bộ vị trí pin toàn cục qua `sync_pins`, giữ `win_order`/`opened`/`known_owner` bằng `wins::exists`, luôn bật `desks::watch` và đọc đồng bộ `desks::current()`), và bổ sung `gh release edit` vào `.github/workflows/release.yml` để cập nhật cả release notes khi đẩy lại tag.
10. **Bản vá `v0.7.0` — Tối ưu tuổi thọ phần cứng (Hardware Longevity)**:
    - `crates/platform/src/tray.rs`: Thay ghi đè `tray_cache.bin` vô điều kiện mỗi 2s bằng `CacheSchedule` (chỉ đánh dấu bẩn khi icon thực sự đổi, chờ lắng `5s`, giãn tối thiểu `30s` giữa hai lần ghi, chống ghi trùng bằng hash FNV-1a, seed hash từ file đã nạp, và flush khi thoát trong `WM_DESTROY`).
    - `crates/core/src/downloads.rs` & `crates/platform/src/downloads.rs`: Chấm dứt copy lặp lại file `History`/`places.sqlite` (tối đa 64 MB + 16 MB WAL) mỗi 1,5s bằng cách ưu tiên truy vấn SQLite read-only trực tiếp (chỉ fallback copy tạm khi DB bị khóa), cache theo dấu vết `(len, mtime)` của DB/`-wal` (`DbStamp`), chỉ hỏi lại DB khi còn thiếu tên/dung lượng (`Tracker::needs_hints_for`), tăng backoff lên `3s`, dọn `dl_probe.db` sót lại khi khởi động, và bỏ qua file tạm cũ/treo quá `120s` (`STALE_PARTIAL_SECS`).
    - `crates/shell/src/app.rs`: Giãn chu kỳ lưu `screen.json` nền từ `60s` lên `300s` (5 phút), vẫn lưu đầy đủ khi thoát/tắt máy (`Ev::Ending` / `leave()`).
    - `crates/platform/src/gpu.rs`: Tách `should_query_celsius(...)` để không vô tình gọi `D3DKMTQueryAdapterInfo` đánh thức dGPU phụ đang ngủ khi `wanted` ở chế độ tự động.
    - `crates/platform/src/stats.rs`: Cache truy vấn dung lượng/nhãn ổ đĩa cố định `15s` (`DISK_TTL`, làm mới ngay nếu danh sách ký tự ổ thay đổi) để nhẹ hơn cho HDD phụ, trong khi vẫn giữ cập nhật `% hoạt động` thời gian thực.

---

## 3. Tính năng tiếp nhận trực tiếp từ Smooth 0.7.0 / 0.7.1

- Thanh dock dọc cạnh trái/phải, bố cục 3 vùng (trái / giữa / phải), dải kính liền (strip of glass), cấu hình riêng theo từng màn hình.
- Island Virtual Desktops, GPU, vòng pin Bluetooth, cảm ứng toàn diện, badge & tiến độ taskbar, Thùng rác, Peek cửa sổ, kéo thả file lên app.
- Start Pinned Folders (`start.rs`), `Menu::System` (`Win+X` 17 mục), `jumps.rs` (thay thế `jumplist.rs`), Alt+Tab đóng bằng `×` / `Ctrl+W`, `What::Note` corner card, `banner.rs`.
- Vault DPAPI (`vault.rs`), `secrets.rs`, `ocr.rs`, `qr.rs`, lịch âm Việt Nam (`calendars.rs`), Stopwatch, thời tiết 7 ngày, lời bài hát & mini-player, Everything search (`everything.rs`), `habits.rs`.
- Tìm kiếm Settings & hot-reload `config.toml`, hỗ trợ Copilot/OpenCode/Orca/DeepSeek/OpenRouter/multi-Claude, build ARM64 trong CI/Release.

---

## 4. Đối chiếu chi tiết với `previous/` (`v0.6.2`) & Danh sách TODO cần hoàn thiện

Phần này ghi lại toàn bộ khác biệt về **tương thích `config.toml`**, **logic code**, **thao tác UX** và **tài liệu** giữa bản mới (`0.7.0` / `f0d260f`) và bản cũ (`previous` / `v0.6.2` / `eb0a292`).

### P0 — Tương thích ngược 100% file `config.toml` từ `v0.6.2` (`previous`) — **Hoàn thành (`5609440`)**

- [x] **`bar.pill_mode` (`PillMode { Dynamic, Greeting, Icon }`) & `bar.pill_media` (`bool`)**:
  - Đã migrate tự động trong `crates/core/src/config.rs::load`: đọc `bar.pill_mode` → map sang `pill.at_rest` (khôi phục `AtRest::Icon` chỉ hiện icon WinDrift gradient), và đọc `bar.pill_media` → gán sang `pill.music` khi `[pill] music` chưa có.
- [x] **`bar.hover_speed` (`HoverSpeed { Windows, Instant, Relaxed }`)**:
  - Đã khôi phục `HoverSpeed` và `hover_delays(speed, calling)` trong `crates/shell/src/input.rs` + unit test.
- [x] **`bar.lock_layout` vs `bar.locked` (khác biệt hành vi)**:
  - `#[serde(alias = "lock_layout")]` đọc được file cũ; chỉ khóa kéo sắp xếp **island** và vẫn cho phép kéo sắp xếp **icon app** trên `Island::Apps`.
  - Settings → Bar làm rõ mô tả và đồng bộ trạng thái khóa.
- [x] **`search.start_style` (`StartStyle { Smooth, Win11 }`) & `search.apps_view` (`StartAppsView { Category, Grid, List }`)**:
  - Đã migrate `search.apps_view` → `search.apps_as` (P0) và khôi phục `StartStyle` (P4).
- [x] **`general.size` (`Size`), `general.week_starts_monday` (`bool`), `bar.start_pins` (`Option<Vec<String>>`), `ai.accounts` (`BTreeMap<String, Seat>`)**:
  - Đã migrate `general.size` (`"small"`→`88.0`, `"normal"`→`100.0`, `"large"`→`114.0`, `"larger"`→`130.0`), kiểm chứng `week_starts_monday`, `start_pins`, `ai.accounts`.
- [x] **Unit test migration đầy đủ**: Đã thêm `loads_v062_config_without_losing_settings` trong `crates/core/src/config.rs`.

### P1 — Home Panel, Trình phát nhạc (`×`) & Lịch 3 cấp — **Hoàn thành (`05c8d60`)**

- [x] **Nút `Clear everything` cố định phía trên danh sách cuộn** cho cả **Notifications** (`Tab::Notes`) và **Stash** (`Tab::Stash`, chung hàng với `Show everything`).
- [x] **Nới chiều cao danh sách Home (`186px → 250px`)** khi mở khung trả lời inline trong `Tab::Notes` (`LIST_EXPANDED = 250.0`).
- [x] **Nút `×` trên thẻ Media (`Act::MediaDismiss`)**:
  - Đã thêm `media::Cmd::Pause` rõ ràng (không tự resume session đang pause).
  - Tự động hiện lại khi chuyển bài/nguồn mới, `playing && elapsed >= 600ms`, hoặc quay lại đúng cửa sổ đang phát sau `1200ms` grace period.
- [x] **Lịch 3 cấp (`Days → Months → Years`)**: Chọn tháng ở cấp `Months` tự bật `st.month = true` để mở lưới đầy đủ cả tháng **và ghi nhớ trạng thái mở rộng/thu gọn trong `config.toml` (`home.calendar_expanded`)**.

### P2 — Thông báo, Âm thanh & Chế độ `only_windrift` — **Hoàn thành (`50d388a`)**

- [x] **Hệ thống chuông `App::chime(silent, windows_played)` & `SOUND_COOLDOWN` (`1s`)** kèm unit test `sound_respects_cooldown_quiet_game_silent_and_windows_chime`.
- [x] **Khôi phục `only_windrift` (`restore_windows_banners`) ở mọi điểm thoát**: Đã bổ sung trong `install.rs` (gỡ cài đặt) và `main.rs` (startup recovery, lỗi `app::start`, panic handler).
- [x] **Pill Toast interactive UI parity**: Nút `⋯` (`g::MORE`) mở `What::NoteReply(id)` khi `> 2` actions hoặc có input/selection + extra actions; click thân Pill toast có input/action mở `What::NoteReply(id)`.
- [x] **CLSID activator fallback**: Đã xác minh `crates/platform/src/apps.rs::listener()` kiểm tra đủ `HKCU/HKLM CustomActivator`, `AppxManifest.xml`, và Start Menu `.lnk` `PKEY_AppUserModel_ToastActivatorCLSID`.

### P3 — Dock / Bar, Pill, Quick Settings & Menu chuột phải Status — **Hoàn thành (`f584431`)**

- [x] **Tách riêng vùng chuột phải Status icons (`StatusNetwork`, `StatusBattery`, `StatusClock`)**: Không còn bị mở nhầm `Menu::StatusBattery` khi chuột phải vào Wi-Fi/Network.
- [x] **Vạch/chấm chỉ báo nhiều cửa sổ (`Drawn::Dot`, tối đa 3 chấm)** dưới icon app đang mở trên dock.
- [x] **`AtRest::Icon` (chỉ hiện icon WinDrift gradient gọn)** và **`HoverSpeed` (`Windows` / `Instant` / `Relaxed`)** (đã hoàn tất từ P0).
- [x] **Quick Settings `%` trên thanh trượt**: Đã đặt mặc định `QuickCfg::default().percent = true`.
- [x] **Tooltips trạng thái trên Bar & đồng bộ `bar.locked`** trong Settings → Bar.

### P4 — Start Menu 25H2, Category & Frecency — **Hoàn thành (`22e06ff`)**

- [x] **Tùy chọn `StartStyle { Smooth, Win11 }` & menu chuyển nhanh `View: Categories / Grid / List`** ngay trong Start menu (`Menu::StartView`).
- [x] **Category & Subfolder Modal trên DirectComposition**: Đã khôi phục đầy đủ `ModalSpec`, `Place::ModalChrome` / `Place::ModalBody` / `Place::ModalScrim`, `struct Modal` với spring `category_open()` / `category_close()` phóng từ `start_origin` dưới nền scrim mờ (tách riêng `start_category`/`start_cat_folder` khỏi `start_folder` của Pinned Folders), lưới **Category Cards 4 cột kiểu Windows 11 25H2** (ô thứ 4 thu nhỏ `2×2`, nền đồng bộ `c.card`), và hỗ trợ UIA 3-bit đầy đủ.
- [x] **Thu gọn thư mục con `.lnk` (`start_cat::collapse_folders`)** thành expandable folder tiles và hành động **Open file location** ưu tiên mở trực tiếp file shortcut `.lnk` (`App.shortcut` + `search::start_place`).
- [x] **Xếp hạng Frecency (`AppUsage`, bán rã 7 ngày)** lưu tại `usage.json`, ghi nhận khi mở app (`1.0`) và focus foreground (`0.3`), truyền vào `group_by_category_ranked`.
- [x] **Đồng bộ `pins_height` với `search.start_pins_expanded`** trong `crates/shell/src/views/start.rs`.

### P5 — Tìm kiếm Start kiểu Windows 11 Search — **Hoàn thành (`56aa535`)**

- [x] **Phân nhóm `SearchGroup` & chiều cao lớn (`720px`)**: Tăng `SEARCH_H` lên `720.0` (tối đa `10` dòng, tự giới hạn khi màn hình thấp hoặc Start ở giữa màn hình), hiển thị tiêu đề từng nhóm (`Best match`, `Settings`, `Apps`, `Documents`, `Folders`, `Commands`, `Open windows`, `Web`), điều hướng `↑`/`↓`/`Enter` đồng bộ qua `visible_indices`.
- [x] **Pane chi tiết bên phải có mục `Quick access`** cho các trang Settings chính, `WinDrift Settings`, và **Jump Lists** cho kết quả App khớp mạnh (`jumps::read`, tối đa 5 mục).
- [x] **Ưu tiên Windows `Settings` (`ms-settings:`) và exact-match Settings lên trên Apps**, đặt tên cài đặt riêng của app là **`WinDrift Settings`**, hỗ trợ `Ctrl+Enter` chạy quyền Administrator cho công cụ hệ thống (`.msc`/`.cpl` chạy qua `mmc.exe`/`control.exe`), bổ sung metadata `size`/`modified` cho `files::Hit` và dùng `search::score_file`.

### P6 — Alt+Tab Switcher & System Plumbing — **Hoàn thành**

- [x] **Alt+Tab Switcher**: Dùng `cx.motion.switcher_ring()` cho vòng chọn khi hiển thị live thumbnails (`crates/shell/src/surface.rs`), gọi `s.raise()` khi mở `What::Switcher` để hiện trên cửa sổ Admin, và **đặt mặc định `Switcher::default().by_click = true`** để di chuột qua thumbnail không tự nhảy khung chọn.
- [x] **Z-order `RaiseGuard` burst limiter** (`WINDOW = 500ms`, `MAX_BURST = 4`, `COOLDOWN = 1500ms`) kèm unit test `raise_guard_limits_reactive_bursts_and_recovers_after_cooldown`.
- [x] **Tray Host chống deadlock `TaskbarCreated` & `TaskbarButtonCreated`**: Đã khôi phục `should_post_taskbar_created` bỏ qua cửa sổ đã cache (`known_hwnds`), chính mình và cửa sổ elevated khi chưa elevated; chuyển `TaskbarButtonCreated` sang `PostMessageW` bất đồng bộ (chống treo `ctdozlite` khi khởi động).
- [x] **Xoay nút Start 90° trên cả surface tạo mới**: Đã gọi `s.page.turn(...)` trong cả nhánh `None =>` của `overlay.rs`.
- [x] **Tách tiến trình con (`util::run`)**: Giữ đường `ShellExecuteW` hiện tại (đã hỗ trợ `.msc`/`.cpl` admin qua `mmc.exe`/`control.exe`), tránh hồi quy hành vi focus/elevation của Smooth `v0.7.1`.

### P7 — Tài liệu & Dọn dẹp — **Hoàn thành**

- [x] Đồng bộ lại [README.md](file:///d:/Programing/Rust/WinDrift/README.md) (badges, bảng Tech Stack, Project Structure, Privacy table, cập nhật `en`/`vi`, bỏ các tham chiếu `Smooth`/`smooth.exe`/`%LOCALAPPDATA%\Smooth` cũ).
- [x] Đã thêm `/previous/` vào `.gitignore` và kiểm tra cả `previous/` lẫn `..\smooth` nguyên vẹn (read-only).

---

### 4.1. Danh sách bắt buộc kiểm tra khi merge upstream (Regression Checklist)

Mỗi lần merge/rebase từ upstream `fursonek/smooth`, **bắt buộc** rà soát lại đủ các điểm dưới đây để không bị mất bản vá cũ:

1. **Elevated `--key-hook` (phím `Win` / `Alt+Tab` / Focus trên app Admin)**:
   - `crates/platform/src/keys.rs`: `start_with_options(post, elevated, allow_uac, status)` phải hỗ trợ `allow_uac = true` kèm cờ `UAC_DECLINED` (không hardcode `false`, để khi task `\WinDriftKeyHook` chưa có hoặc trỏ sang exe cũ sẽ đăng ký lại 1 lần duy nhất).
   - `crates/shell/src/app.rs::take_keys()`: gọi `keys::start_with_options(..., !self.run.hands_off && g.elevated_keys, true, ...)` và gọi `keys::stop_elevated()` khi `!g.elevated_keys`.
   - `crates/shell/src/win.rs::focus(h)`: gọi `smooth_platform::keys::focus_window(h)` trước fallback `util::foreground` / `SetFocus`.
   - `crates/platform/src/wins.rs::activate(h)` & `minimize(h)`: chuyển tiếp qua `keys::activate_window(h)` và `keys::minimize_window(h)` khi cần vượt UIPI.
   - Đồng bộ `SetSwitching` & `sync_switching_from_key` giữa main và helper.
2. **Cửa sổ trong suốt / click-through (TaskbarHero)**:
   - `crates/platform/src/wins.rs::on_taskbar()`: **không** ẩn `WS_EX_LAYERED | WS_EX_TRANSPARENT` vào `Aside::ClickThrough` — chỉ `overlay_style()` mới loại trừ chúng khỏi phát hiện fullscreen game.
3. **Tray Host chống deadlock `TaskbarCreated` / `TaskbarButtonCreated` (`ctdozlite`)**:
   - `crates/platform/src/tray.rs`: dùng `should_post_taskbar_created` bỏ qua `known_hwnds` (từ `tray_cache.bin`), chính mình, và cửa sổ elevated khi chưa elevated; dùng `PostMessageW` bất đồng bộ thay `SendNotifyMessageW(HWND_BROADCAST, TaskbarButtonCreated, ...)`.
   - `tray::fallback_icon()` dùng `GetClassLongPtrW` + `ExtractIconExW` (tránh `WM_GETICON` đồng bộ trong `WM_COPYDATA`).
4. **Alt+Tab**:
   - `crates/core/src/config.rs`: `Switcher::default().by_click == true`, và `crates/shell/src/input.rs` **tuyệt đối không đổi `st.selected` khi hover** (kể cả nếu `config.toml` cũ có `by_click = false`) — hover chỉ cập nhật `st.pointed` để hiện nút `×` đóng cửa sổ và `s.glow = Some(16.0)`.
   - `crates/shell/src/surface.rs`: dùng `cx.motion.switcher_ring()` khi có live thumbnails.
   - `crates/shell/src/app.rs`: gọi `s.raise()` khi mở `What::Switcher` và giữ `RaiseGuard` giới hạn `ZOrder` bursts.
5. **Start Menu & Search**:
   - `crates/platform/src/apps.rs` (`App.shortcut`) & `crates/shell/src/search.rs` (`start_place`): chuột phải *Open file location* mở trực tiếp file `.lnk`.
   - `crates/shell/src/overlay.rs`: gọi `s.page.turn(...)` ở cả nhánh `Some` và `None` để nút Start xoay 90° ngay cả khi surface vừa tạo.
   - `StartStyle::Win11`: lưới Category Cards 4 cột + DirectComposition `Modal` (`ModalSpec`, `Place::ModalChrome`/`ModalBody`/`ModalScrim`, `category_open`/`category_close`, UIA 3-bit); `ICON_SIZE = 34.0` (bằng Grid/Category) và `WIN11_COLS = 8` cho Pinned.
   - Gộp nhóm Start Menu (`crates/platform/src/apps.rs`): khớp 100% `previous` — bỏ qua danh sách `SKIP` mặc định của Windows, chỉ gán `app.folder` khi thư mục con có `>= 2` file `.lnk` (matching `target` bỏ qua host dùng chung rồi mới tới `name`), và lưu `app.shortcut`.
   - Status island (`crates/shell/src/views/bar.rs`): thu gọn khoảng cách giữa Network / Battery / Sound / Clock / Date / Keyboard language (`side = 5.0` / `4.5`, outer gap `4.0`, symbol gap `6.0`); tùy chọn ẩn ngôn ngữ bàn phím đã có ở **Settings → Islands → Keyboard language → Never**.
   - Search menu: rộng bằng đúng Start menu (`rest(st, ctx).0`), cao hơn Start menu `48px` (clamped `ctx.h - 24.0` và neo vị trí khi `StartAt::Middle`), phân nhóm `SearchGroup`, Settings-first (exact match), `WinDrift Settings`, Jump Lists, `score_file` recency.
   - `crates/platform/src/util.rs`: `normalize_shell_target()` (`.cpl` → `control.exe`, `.msc` → `mmc.exe`).
6. **Home Panel & Thông báo**:
   - Ghi nhớ trạng thái mở rộng lịch trong `config.toml` (`home.calendar_expanded`).
   - Nút `Clear everything` / `Show everything` cố định phía trên danh sách cuộn; `LIST_EXPANDED = 250.0`.
   - `media::Cmd::Pause` rõ ràng khi bấm `×` thẻ nhạc; `App::chime` với `SOUND_COOLDOWN`; `NonRudeHWND` trên overlay; `restore_windows_banners()` đủ ở `guard.rs`, `install.rs`, `main.rs`.
7. **Tương thích `config.toml` cũ (`v0.6.2`)**:
   - Giữ migration `general.size`, `bar.pill_mode` (`AtRest::Icon`), `bar.pill_media`, `bar.hover_speed`, `search.apps_view`, `bar.locked` chỉ khóa island (vẫn kéo thả được icon app), kèm test `loads_v062_config_without_losing_settings`.
8. **Show Desktop Auto-Hide & Thứ tự App theo Virtual Desktop**:
   - `crates/platform/src/taskbar.rs::toggle_desktop()`: gọi `AllowSetForegroundWindow(ASFW_ANY)` trước khi gửi `SHOW_DESKTOP`.
   - `crates/shell/src/acts.rs::show_desktop()`: cập nhật `desktop_at = Some(Instant::now())` và hẹn `Tick::Look` (400ms) nếu `self.revealed.is_some()`.
   - `crates/shell/src/app.rs`: dùng `should_record_flash(...)` (cooldown 800ms sau `show_desktop`, bỏ qua cửa sổ đang active/foreground), luôn xóa cả `h` và `front` khỏi `st.attention` trong `activated()`, giữ unit test `flash_is_ignored_for_active_window_and_during_show_desktop`.
   - `crates/platform/src/desks.rs`: giữ `Desks::active_id(&self)` và `desks::current()`.
   - `crates/core/src/tasks.rs`: giữ `arrange_keeping(...)`, `sync_pins(...)`, và 2 unit test tương ứng (`sync_pins_reorders_pins_without_moving_unpinned_apps`, `arrange_keeping_retains_transiently_hidden_unpinned_apps`).
   - `crates/shell/src/state.rs`: giữ `desk_orders`, `active_desk`, `known_owner`.
   - `crates/shell/src/app.rs`: giữ `desks::watch` luôn bật trong `demand()`, dọn GUID đã đóng và hẹn `Tick::Windows` trong `Msg::Desks`, đọc đồng bộ `desks::current()` + hoán đổi `st.order` theo GUID desktop + giữ `win_order`/`opened`/`known_owner` bằng `wins::exists` + gọi `sync_pins` trước `arrange_keeping` trong `windows()`.
   - `.github/workflows/release.yml`: giữ `gh release edit "$TAG" --title "WinDrift ${TAG#v}" --notes-file out/notes.md` bên cạnh `gh release upload ... --clobber` trong nhánh release đã tồn tại.
9. **Bảo vệ tuổi thọ SSD/HDD & GPU rời (Hardware Longevity)**:
   - `crates/platform/src/tray.rs`: giữ `CacheSchedule` (`CACHE_SETTLE = 5s`, `CACHE_MIN_GAP = 30s`, `fnv1a_64`), chỉ gọi `mark_dirty` khi danh sách icon đổi, không ghi vô điều kiện trong `WM_TIMER`, và flush khi bẩn trong `WM_DESTROY`; giữ test `cache_schedule_skips_unchanged_and_debounces_bursts`.
   - `crates/core/src/downloads.rs` & `crates/platform/src/downloads.rs`: giữ `STALE_PARTIAL_SECS = 120`, `Tracker::needs_hints_for`, lọc `RECENT_SECS` cho cả file tạm trong `snapshot_dirs`, ưu tiên query SQLite read-only trực tiếp trước `copy_shared` fallback, cache `DbStamp` + `DB_POLL_MS = 3000`, dọn `dl_probe.db` khi startup, cùng 2 test `stale_partial_file_is_ignored_until_it_resumes` và `needs_hints_stops_once_metadata_is_resolved`.
   - `crates/shell/src/app.rs`: giữ chu kỳ lưu `screen_time` là `300_000` ms (5 phút).
   - `crates/platform/src/gpu.rs`: giữ `should_query_celsius(...)` không đánh thức dGPU phụ đang ngủ, kèm test `sleeping_secondary_gpu_is_not_queried_for_temperature`.
   - `crates/platform/src/stats.rs`: giữ `DISK_TTL = 15s` cache `disks_cache`/`disks_at` và xóa cache trong `rest()` / khi `!ask.disks`.

---

## 5. Quy trình so sánh & merge khi upstream Smooth cập nhật

1. `git fetch upstream --tags`
2. `git log --oneline 0b93af7..upstream/main`
3. `git diff --stat 0b93af7..upstream/main`
4. Tạo nhánh thử merge riêng, chạy đủ `cargo fmt --all --check`, `cargo clippy --workspace --all-targets`, `cargo test --workspace`, `cargo build --release -p smooth-shell`.
5. Cập nhật lại mốc commit upstream ở Mục 1.
