# Fork Plan & Upstream Tracking

Tài liệu này theo dõi phiên bản **Smooth** chính thức làm mốc tham chiếu cho **WinDrift**, kiến trúc sau đợt đại tu `0.7.0`, và **danh sách kiểm tra (TODO) đối chiếu từng chi tiết với bản cũ `v0.6.2`** để đảm bảo toàn bộ thao tác, trải nghiệm và file cấu hình cũ tương thích 100%.

---

## 1. Phiên bản tham chiếu & Quy tắc Read-Only

| Thông tin | Giá trị |
|---|---|
| Repo chính thức (upstream) | `https://github.com/fursonek/smooth` |
| Repo fork (origin) | `https://github.com/MinhMPT/WinDrift` |
| Tag upstream tham chiếu | `v0.7.1` (commit `0b93af7`) — thư mục `..\smooth` (**strictly read-only**) |
| Mốc WinDrift cũ tham chiếu | `v0.6.2` (commit `eb0a292` trong lịch sử git) |
| Phiên bản WinDrift hiện tại | `0.7.2` (nhánh `main`, tag `v0.7.2` — trỏ thẳng file gốc `Pictures\Screenshots`, chuẩn hóa nút đóng cửa sổ & xác nhận `End task`, Island phát nhạc cục bộ riêng `Island::Music`, trên nền `v0.7.1` và các bản vá `v0.7.0`) |

> **Quy tắc bắt buộc:** Thư mục `D:\Programing\Rust\smooth` là **read-only** đối với agent — tuyệt đối không chỉnh sửa.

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
11. **Phát hành `v0.7.1` — Trình phát nhạc Mini nội bộ & Đại tu Menu Copy**:
    - **Trình phát nhạc Mini nội bộ (Zero external crates)**: `crates/core/src/player.rs` (`Queue`, `ScrubGate`, lọc đuôi nhạc, duyệt thư mục 1 cấp), `crates/platform/src/player.rs` (nạp động lười `mfplat.dll`/`mfreadwrite.dll` qua `LoadLibraryExW`, WASAPI Shared event-driven `IAudioClient`, fade ramp 8 ms, tự giải phóng khi pause `20s`, phục hồi khi đổi thiết bị đầu ra, metadata & cover `≤128×128`), tích hợp nút mở trên bảng Home / thẻ Media / `Menu::Bar` và kéo-thả file/thư mục nhạc lên Pill hoặc Home/Player.
    - **Đại tu Menu Copy (`What::Clips`) & Giữ sạch Win+V**: thu gọn bằng đúng bảng Home (`456px`) dạng 1 cột (lưới `Pictures` 3 cột), di chuột chỉ bóng mờ kiểu Alt+Tab (gỡ `point_clip()` ở cả hover và wheel), nhấp lần 1 chọn / nhấp lần 2 dán (`Act::ClipSelect`), giữ nguyên thứ tự theo lượt dùng (bỏ `keep()` trong `paste()`/`copy_item()`), thêm mũi tên lên/xuống trên từng mục (`Stash::move_item`, `Act::StashMove`, `Alt+↑`/`Alt+↓`, `Menu::Stash`), và ghi tạm qua `clipboard::write_transient` (`ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory = 0`, `CanUploadToCloudClipboard = 0`) để không chèn trùng vào lịch sử Win+V của Windows.
12. **Phát hành `v0.7.2` — Hoàn thiện Mục 7 (Screenshot file gốc, Đóng cửa sổ an toàn & `Island::Music`)**:
    - **Trỏ thẳng screenshot tới file gốc `Pictures\Screenshots`**: `util::screenshots_dir()` (`FOLDERID_Screenshots` hỗ trợ chuyển hướng OneDrive), `jobs::find_matching_screenshot` đối chiếu kích thước & hash RGB bỏ qua alpha (chờ ngắn `[0, 80, 160, 250] ms` trên luồng nền), không ghi bản sao vào `stash/` khi khớp bản gốc; `clips::remove_if_in_stash` tuyệt đối không xóa file ngoài `stash/` nhưng vẫn dọn cache RAM `preview:`/`big:`; thêm fallback `image::load` trong `icons::load` và kiểm tra file tồn tại khi `draw_on`/`take_out`.
    - **Chuẩn hóa đóng cửa sổ an toàn & xác nhận `End task`**: `wins::close` cấp `AllowSetForegroundWindow(pid)` trước `WM_SYSCOMMAND`/`SC_CLOSE`, `App::close_window` bỏ xóa lạc quan khỏi `st.wins`/Alt+Tab để hộp thoại *"Save changes?"* luôn giữ được cửa sổ, và `Menu::EndApp` xác nhận trước khi `TerminateProcess` trong menu chuột phải App.
    - **Island phát nhạc cục bộ riêng (`Island::Music`)**: icon nốt nhạc tĩnh gọn trên thanh bar (mặc định tắt, chỉ chuột trái mở/đóng, chặn lăn chuột, đổi màu accent + chấm nhỏ khi đang phát); popup độc lập `views/music.rs` (`380×480`) tách biệt khỏi SMTC (`st.local_cover`, `st.local_library`, `st.local_index`), quét lười 1 cấp `home.player_folder` khi mở popup, thanh kéo tua `Slide::LocalSeek` + `Mute`/`Slide::LocalVolume`, tự dừng ở bài cuối không lặp.

---

## 3. Tính năng tiếp nhận trực tiếp từ Smooth 0.7.0 / 0.7.1

- Thanh dock dọc cạnh trái/phải, bố cục 3 vùng (trái / giữa / phải), dải kính liền (strip of glass), cấu hình riêng theo từng màn hình.
- Island Virtual Desktops, GPU, vòng pin Bluetooth, cảm ứng toàn diện, badge & tiến độ taskbar, Thùng rác, Peek cửa sổ, kéo thả file lên app.
- Start Pinned Folders (`start.rs`), `Menu::System` (`Win+X` 17 mục), `jumps.rs` (thay thế `jumplist.rs`), Alt+Tab đóng bằng `×` / `Ctrl+W`, `What::Note` corner card, `banner.rs`.
- Vault DPAPI (`vault.rs`), `secrets.rs`, `ocr.rs`, `qr.rs`, lịch âm Việt Nam (`calendars.rs`), Stopwatch, thời tiết 7 ngày, lời bài hát & mini-player, Everything search (`everything.rs`), `habits.rs`.
- Tìm kiếm Settings & hot-reload `config.toml`, hỗ trợ Copilot/OpenCode/Orca/DeepSeek/OpenRouter/multi-Claude, build ARM64 trong CI/Release.

---

## 4. Chi tiết hoàn thiện & Tương thích ngược `v0.6.2`

Phần này ghi lại toàn bộ chi tiết về **tương thích `config.toml`**, **logic code**, **thao tác UX** và **tài liệu** đã hoàn thiện từ mốc `v0.6.2` (commit `eb0a292`) lên bản `0.7.0`.

### P0 — Tương thích ngược 100% file `config.toml` từ `v0.6.2` — **Hoàn thành (`5609440`)**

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
- [x] Đã hoàn tất đối chiếu từ mốc `v0.6.2` (không còn phụ thuộc thư mục tham chiếu cục bộ cũ) và kiểm tra `..\smooth` nguyên vẹn (read-only).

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
   - Gộp nhóm Start Menu (`crates/platform/src/apps.rs`): giữ chuẩn WinDrift `v0.6.2` — bỏ qua danh sách `SKIP` mặc định của Windows, chỉ gán `app.folder` khi thư mục con có `>= 2` file `.lnk` (matching `target` bỏ qua host dùng chung rồi mới tới `name`), và lưu `app.shortcut`.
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
10. **Trình phát nhạc Mini nội bộ (`v0.7.1`)**:
    - `crates/platform/src/player.rs`: tuyệt đối **không** gọi tĩnh `MFStartup`/`MFShutdown`/`MFCreateMediaType`/`MFCreateSourceReaderFromURL` — giữ nạp động lười qua `LoadLibraryExW` (`mfplat.dll`/`mfreadwrite.dll`) bên trong worker thread; giữ `Controller::new` không spawn thread; giữ event-driven WASAPI (`AUDCLNT_STREAMFLAGS_EVENTCALLBACK`, không polling, không `timeBeginPeriod(1)`), fade ramp `8 ms`, `IDLE_RELEASE = 20s`, và không ghi vị trí phát nhạc ra SSD.
    - `crates/core/src/player.rs`: giữ `LOCAL_PLAYER_APP`, `collect_audio_paths` (1 cấp), `Queue`, `ScrubGate`, `should_release_idle`.
    - `crates/shell/src/views/settings.rs`: giữ `home.player_volume` và `home.player_muted` trong danh sách `stays` của test `every_setting_is_on_one_page_or_stays_when_all_start_over`.
11. **Menu Copy (`What::Clips`) & Win+V sạch (`v0.7.1`)**:
    - `crates/shell/src/views/clips.rs`: giữ chiều rộng `super::home::W` (`456px`), bố cục 1 cột (lưới ảnh `COLS = 3`), `s.glow = Some(radius)`, `Act::ClipSelect`, nút mũi tên lên/xuống (`ARROWS = 26.0`) trên từng dòng, và test `clipboard_menu_matches_home_panel_width`.
    - `crates/shell/src/input.rs`: **không** gọi lại `point_clip()` khi di chuột hoặc cuộn wheel.
    - `crates/shell/src/clips.rs` & `crates/core/src/stash.rs`: giữ `Stash::move_item`/`can_move` (không vượt biên `Kept`/`Recent`), **không** gọi `self.keep(k)` trong `paste()`/`copy_item()`, và giữ `clipboard::write_transient(...)` trong `put()`.
12. **Screenshot trỏ thẳng file gốc & An toàn xóa (`v0.7.2`)**:
    - `crates/platform/src/util.rs`: giữ `screenshots_dir()` ưu tiên `FOLDERID_Screenshots`.
    - `crates/shell/src/jobs.rs`: giữ `rgb_hash` (bỏ qua alpha) và `find_matching_screenshot` (tối đa 5 ứng viên `.png` mới nhất trong `15s`), kèm test `matches_recent_original_screenshot_without_copying_to_stash`.
    - `crates/shell/src/clips.rs`: giữ `remove_if_in_stash` (chỉ xóa trong `stash/`, luôn dọn RAM cache `preview:`/`big:` cho mọi đường dẫn) và kiểm tra file tồn tại ở `draw_on`/`take_out`, kèm test `forget_pictures_never_deletes_external_screenshot_files`.
    - `crates/shell/src/icons.rs`: giữ fallback `image::load(p, 256)` cho `"preview:"`.
13. **Đóng cửa sổ an toàn & xác nhận `End task` (`v0.7.2`)**:
    - `crates/platform/src/wins.rs`: `close(h)` gọi `AllowSetForegroundWindow(pid)` trước `WM_SYSCOMMAND`/`SC_CLOSE` (không gọi `TerminateProcess`).
    - `crates/shell/src/input.rs`: `close_window(h)` **không** xóa lạc quan khỏi `st.wins`/`switch_all` — chờ `Tick::Windows`/`Msg::Windows`.
    - `crates/shell/src/views/menu.rs` & `state.rs`: giữ `Menu::EndApp` xác nhận trước `Act::EndTask`.
14. **Island phát nhạc cục bộ riêng `Island::Music` (`v0.7.2`)**:
    - `crates/core/src/config.rs`: `Island::Music` mặc định **tắt** (không nằm trong `Bar::default()`), giữ `home.player_folder` trong `stays` của `views/settings.rs`, kèm test `music_island_is_off_by_default_and_persists_player_folder`.
    - `crates/shell/src/views/bar.rs` & `input.rs`: icon tĩnh `g::MUSIC` gọn `H × H`, chặn lăn chuột trên `Island::Music`, hỗ trợ kéo-thả `Load::Audio`.
    - `crates/shell/src/views/music.rs`: tách biệt hoàn toàn khỏi SMTC (`st.local_track`/`local_cover`/`local_library`/`local_index`), quét lười 1 cấp chỉ khi mở popup, dừng ở bài cuối không lặp.

---

## 5. Quy trình so sánh & merge khi upstream Smooth cập nhật

1. `git fetch upstream --tags`
2. `git log --oneline 0b93af7..upstream/main`
3. `git diff --stat 0b93af7..upstream/main`
4. Tạo nhánh thử merge riêng, chạy đủ `cargo fmt --all --check`, `cargo clippy --workspace --all-targets`, `cargo test --workspace`, `cargo build --release -p smooth-shell`.
5. Cập nhật lại mốc commit upstream ở Mục 1.

---

## 6. Trình phát nhạc Mini nội bộ (Local Mini Music Player) — **Hoàn thành (`v0.7.1`)**

Thiết kế và triển khai theo hướng **zero external crates** (dùng trực tiếp API có sẵn của Windows 11) để đáp ứng đủ cả 4 tiêu chí: **không phình dung lượng**, **không phình RAM**, **chi phí = 0 khi không dùng**, và **không ảnh hưởng xấu tới phần cứng**.

### 6.1. Phạm vi tính năng (Strict Scope)

- [x] Mở / kéo-thả file nhạc cục bộ (hoặc thư mục chứa nhạc, quét 1 cấp) — hỗ trợ sẵn các định dạng Windows 11 Media Foundation (MP3, WAV, FLAC, M4A/AAC, WMA, OGG/Opus, ALAC, AIFF/AIF) từ header Home, thẻ Media, menu chuột phải Dock (`Play local music…`), hoặc kéo-thả trực tiếp lên Pill / Home / Player.
- [x] Phát / Tạm dừng (Play / Pause) và đóng hẳn (`×` khôi phục lại SMTC nếu có).
- [x] Chuyển bài trước / sau (Prev / Next trong hàng đợi trong bộ nhớ, tự chuyển bài kế khi hết bài).
- [x] Tua nhanh / kéo thanh tiến trình phát nhạc (Seek / Scrub, gộp lệnh khi đang kéo).
- [x] Chỉnh âm lượng riêng (Volume slider) & Tắt tiếng (Mute), lưu debounced trong `config.toml` (`home.player_volume`, `home.player_muted`).

### 6.2. Kiến trúc kỹ thuật đã triển khai (Zero external crates, Zero-cost when idle)

- **Backend ([crates/platform/src/player.rs](file:///d:/Programing/Rust/WinDrift/crates/platform/src/player.rs))**:
  - Giải mã streaming bằng Windows Media Foundation `IMFSourceReader` (`mfplat.dll` + `mfreadwrite.dll`, nạp động lười qua `LoadLibraryExW(..., LOAD_LIBRARY_SEARCH_SYSTEM32)` + `GetProcAddress` chỉ khi thực sự phát nhạc; **0 import tĩnh** trong bảng PE import của `windrift.exe`).
  - Xuất âm thanh qua WASAPI Shared Mode (`IAudioClient` + `IAudioRenderClient`, `AUDCLNT_STREAMFLAGS_EVENTCALLBACK`, đệm `80 ms`, chờ sự kiện bằng `WaitForMultipleObjects`, không dùng polling loop và không gọi `timeBeginPeriod(1)`).
  - Soft fade ramp tuyến tính `8 ms` trực tiếp trên PCM khi Play/Resume, Pause, Seek, Mute và đổi Volume chống tiếng nổ lách tách loa; tự mở lại endpoint mới đúng tại `position` khi gặp `AUDCLNT_E_DEVICE_INVALIDATED`.
  - Đọc metadata (`PKEY_Title`, `PKEY_Music_Artist`/`PKEY_Author`, `PKEY_Media_Duration`, fallback `MF_PD_DURATION` và tên file) cùng ảnh bìa giới hạn `≤128×128` (`IShellItemImageFactory`) theo yêu cầu cho đúng bài đang phát — không quét nền thư mục nhạc, không tạo DB.
  - **Vòng đời tài nguyên nghiêm ngặt**:
    - Chưa phát: **0 thread, 0 DLL Media Foundation được nạp, 0 handle âm thanh, 0 KB RAM**.
    - Dừng hẳn hoặc tạm dừng quá `20s`: đóng `IAudioClient` + `IMFSourceReader`, gọi `MFShutdown()` và thoát thread để CPU / USB DAC / tai nghe Bluetooth ngủ sâu; giữ `(path, position, duration, metadata)` trong RAM để tiếp tục đúng chỗ.
- **Pure logic & Unit Tests ([crates/core/src/player.rs](file:///d:/Programing/Rust/WinDrift/crates/core/src/player.rs))**:
  - `Queue`, `LOCAL_PLAYER_APP`, `is_audio_file`, `has_audio_input`, `collect_audio_paths` (1 cấp), `ScrubGate`, `should_release_idle` — 100% pure Rust, đủ unit tests.
- **Tích hợp UI (`crates/shell`)**:
  - Tái sử dụng trực tiếp thẻ nhạc `views/home.rs::media`, `What::Player`, thanh tiến trình kéo thả, sóng nhạc Pill; thêm `pick::audio()` (`IFileOpenDialog` + `FOS_ALLOWMULTISELECT`), `drop::Load::Audio`, nút `g::MUSIC` ở header Home, nút `g::FOLDER` trên thẻ Media, và `Play local music…` trong `Menu::Bar`.
  - Chỉ lưu `home.player_volume` / `home.player_muted` (debounced); **tuyệt đối không ghi vị trí phát nhạc ra SSD**.

### 6.3. Kết quả kiểm chứng thực tế (`v0.7.1`)

| Tiêu chí | Kết quả đo thực tế | Đánh giá |
|---|---|---|
| Dung lượng binary | `4,024,320` → **`4,062,720` bytes** (**`+38,400` bytes / `+37.5 KB`**, `+0.95%`), **0 crate ngoài** | Đạt |
| Import tĩnh PE | Không có `mfplat.dll`, không có `mfreadwrite.dll`, không có `vcruntime140` | Đạt |
| RAM / tài nguyên khi không dùng | `0` thread `local-audio`, `0` DLL MF nạp, `0` handle âm thanh | Đạt |
| Kiểm thử tự động | `cargo fmt --all --check` sạch, `clippy --all-targets -- -D warnings` sạch, `cargo test --workspace --locked` **821 passed, 0 failed** | Đạt |
| Ảnh hưởng phần cứng | `0 byte` ghi SSD khi phát/tua, quét thư mục 1 cấp, event-driven WASAPI, tự thả thiết bị sau `20s` pause | Đạt |

### 6.4. Lộ trình triển khai (Phase A → D) — **Đã hoàn tất**

- [x] **Phase A — Pure core (`crates/core/src/player.rs`)**: `Queue`, lọc đuôi nhạc, duyệt thư mục 1 cấp, `ScrubGate`, `should_release_idle` + unit tests.
- [x] **Phase B — Platform backend (`crates/platform/src/player.rs`)**: nạp động lười `IMFSourceReader` + WASAPI event-driven `IAudioClient` + soft fade `8 ms` + tự giải phóng sau `20s` pause + metadata/cover `≤128×128` + unit tests.
- [x] **Phase C — Tích hợp UI (`crates/shell`)**: nối vào `state.rs`, `app.rs`, `acts.rs`, `input.rs`, `drop.rs`, `pick.rs`, `jobs.rs`, `views/home.rs`, `views/bar.rs`, `views/menu.rs`, và i18n `vi.txt`.
- [x] **Phase D — Kiểm chứng thực tế**: đo dung lượng (`+37.5 KB`), xác nhận PE import không chứa `mfplat.dll` / `mfreadwrite.dll` / `vcruntime140`, pass toàn bộ `fmt` / `clippy` / `test` (`821 passed`).

---

## 7. Danh sách TODO sửa lỗi & tối ưu (`v0.7.2` — **Hoàn thành**)

- [x] **Trỏ thẳng ảnh chụp màn hình tới file gốc trong `Pictures\Screenshots` (không nhân bản vào `stash/`)** — **Hoàn thành (`v0.7.2`)**:
  - `crates/platform/src/util.rs::screenshots_dir()`: dùng `SHGetKnownFolderPath(&FOLDERID_Screenshots, KF_FLAG_DEFAULT, None)` (hỗ trợ OneDrive redirect), fallback `FOLDERID_Pictures\Screenshots` → `%USERPROFILE%\Pictures\Screenshots`.
  - `crates/shell/src/jobs.rs`: thêm `rgb_hash` (bỏ qua kênh alpha để khớp `CF_DIB` ↔ PNG) và `find_matching_screenshot` (top 5 `.png` mới nhất trong `15s`, thử lại `[0, 80, 160, 250] ms` trên luồng nền `"clipboard"`). Nếu khớp → trả `StashKind::Image(đường_dẫn_gốc)` không ghi bản sao vào `stash/`; nếu không → fallback lưu `stash/` như cũ.
  - `crates/shell/src/clips.rs`: tách `remove_if_in_stash` để **tuyệt đối không bao giờ xóa file gốc** ngoài `stash/` khi xóa/clear/hết hạn, nhưng luôn giải phóng cache RAM `preview:`/`big:`; kiểm tra tồn tại file ở `draw_on`/`take_out`.
  - `crates/shell/src/icons.rs`: thêm fallback `image::load(p, 256)` cho `"preview:"` để ảnh screenshot vừa lưu luôn hiện thumbnail ngay lập tức.
  - Unit tests: `matches_recent_original_screenshot_without_copying_to_stash`, `forget_pictures_never_deletes_external_screenshot_files`.
- [x] **Kiểm tra & chuẩn hóa hành vi nút đóng ứng dụng trong Alt+Tab và hover preview theo đúng mặc định Windows (tránh mất dữ liệu chưa lưu)** — **Hoàn thành (`v0.7.2`)**:
  - `crates/platform/src/wins.rs::close`: cấp `AllowSetForegroundWindow(pid)` trước khi gửi `PostMessageW(hwnd, WM_SYSCOMMAND, SC_CLOSE, 0)` để hộp thoại *"Save changes?"* từ app thu nhỏ/ẩn nổi lên bình thường; không gọi `TerminateProcess`.
  - `crates/shell/src/input.rs::close_window`: gỡ xóa lạc quan (`wins.retain` + `unlist`) khỏi Alt+Tab — chỉ gỡ khi Windows xác nhận cửa sổ đã thực sự đóng qua `Tick::Windows` (`150 ms`) / `Msg::Windows`.
  - `crates/shell/src/views/menu.rs` & `state.rs`: thêm `Menu::EndApp` xác nhận trước `Act::EndTask` (`"End {}?"` / `"What is not saved in it is lost"`).
- [x] **Thêm Island phát nhạc cục bộ riêng (`Island::Music` — icon tĩnh trên bar, popup kiểu Media card + danh sách + volume)** — **Hoàn thành (`v0.7.2`)**:
  - `crates/core/src/config.rs` & `views/settings.rs`: thêm `Island::Music` (`"music"`, **mặc định tắt**, bật và kéo vị trí tại *Settings → Islands*) và `home.player_folder` (nằm trong `stays`).
  - `crates/shell/src/views/bar.rs` & `input.rs`: icon `g::MUSIC` tĩnh gọn `H × H` (đổi màu accent + chấm nhỏ khi đang phát), chỉ chuột trái mở/đóng popup, chặn lăn chuột trên icon, nhận kéo-thả `Load::Audio`.
  - `crates/shell/src/views/music.rs` (`380×480`): tách biệt hoàn toàn khỏi SMTC (`local_track`, `local_cover`, `local_library`, `local_index`); gồm thẻ điều khiển (`Local Music` badge, ảnh bìa/icon, 3 nút tròn `Prev`/`Play-Pause`/`Next`, thanh kéo tua `Slide::LocalSeek`), danh sách cuộn `Local · N` (quét lười 1 cấp chỉ khi mở popup hoặc đổi thư mục qua `pick::folder()`), và thanh đáy `Mute` + `Slide::LocalVolume` + `%`.
  - Hàng đợi `Queue` dừng hẳn ở bài cuối (không tự lặp), giữ nguyên cơ chế `0` thread / `0` DLL MF khi rảnh, tự thả sau `20s` pause, `0 byte` ghi SSD khi phát/tua.
  - Unit tests: `music_island_is_off_by_default_and_persists_player_folder`, `queue_navigates_within_bounds` (kiểm tra dừng ở bài cuối), `music_popup_size_fits_standard_and_narrow_screens`, `music_popup_renders_empty_and_library_states`.

### Kết quả kiểm chứng phát hành (`v0.7.2`)

| Tiêu chí | Kết quả đo thực tế | Đánh giá |
|---|---|---|
| Dung lượng binary | `4,062,720` → **`4,085,248` bytes** (**`+22,528` bytes / `+22.0 KB`** so với `v0.7.1`), **0 crate ngoài** | Đạt |
| SHA-256 | `8c5fa9f7fc5de932b12dac8dd927b07b0c8a2c90f36d3f1ff00e694bd32ff055` | Đạt |
| Import tĩnh PE | Không có `mfplat.dll`, không có `mfreadwrite.dll`, không có `vcruntime140` | Đạt |
| Kiểm thử tự động | `cargo fmt --all --check` sạch, `clippy --all-targets -- -D warnings` sạch, `cargo test --workspace --locked` **826 passed, 0 failed** (8 ignored) | Đạt |
