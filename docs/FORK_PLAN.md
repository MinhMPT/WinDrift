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
| Phiên bản WinDrift hiện tại | `0.7.0` (nhánh `main`, commit `f0d260f`) |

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

### P0 — Tương thích ngược 100% file `config.toml` từ `v0.6.2` (`previous`)

- [ ] **`bar.pill_mode` (`PillMode { Dynamic, Greeting, Icon }`) & `bar.pill_media` (`bool`)**:
  - Migrate tự động trong `crates/core/src/config.rs::load`: đọc `bar.pill_mode` → map sang `pill.at_rest` (hoặc khôi phục chế độ `PillMode::Icon` chỉ hiện icon WinDrift gradient), và đọc `bar.pill_media` → gán sang `pill.music` khi `[pill] music` chưa có trong file cũ.
- [ ] **`bar.hover_speed` (`HoverSpeed { Windows, Instant, Relaxed }`)**:
  - Hiện đã bị mất trong `0.7.0`. Cần khôi phục hoặc migrate vào độ trễ hover preview ở `crates/shell/src/input.rs` / `app.rs`.
- [ ] **`bar.lock_layout` vs `bar.locked` (khác biệt hành vi)**:
  - `#[serde(alias = "lock_layout")]` đã đọc được file cũ, nhưng `bar.locked` của Smooth `0.7.1` khóa luôn cả kéo thả **icon app**. Bản cũ (`previous`) chỉ khóa kéo sắp xếp **island** và **vẫn cho phép kéo sắp xếp icon app**.
  - Trong **Settings → Bar**, khi bật khóa cần disable preset và nút `←`/`→` kèm icon ổ khóa + dòng giải thích giống `previous/crates/shell/src/views/settings.rs:263-265`.
- [ ] **`search.start_style` (`StartStyle { Smooth, Win11 }`) & `search.apps_view` (`StartAppsView { Category, Grid, List }`)**:
  - Hiện mất cả hai trường. Cần khôi phục `StartStyle` (hoặc migrate `search.apps_view` → `search.apps_as` khi `apps_as` chưa tồn tại trong `config.toml` cũ).
- [ ] **`general.size` (`Size`), `general.week_starts_monday` (`bool`), `bar.start_pins` (`Option<Vec<String>>`), `ai.accounts` (`BTreeMap<String, Seat>`)**:
  - Kiểm chứng `general.week_starts_monday` (đã có migration sang `general.week`), `bar.start_pins` (`StartPins` dùng `#[serde(untagged)]`), `general.size` và `ai.accounts` không gây mất cấu hình hoặc lỗi parse khi nạp file cũ.
- [ ] **Unit test migration đầy đủ**: Thêm test `loads_v062_config_without_losing_settings` nạp nguyên mẫu `config.toml` của `v0.6.2` và khẳng định mọi tùy chọn cũ đều được bảo toàn.

### P1 — Home Panel, Trình phát nhạc (`×`) & Lịch 3 cấp

- [ ] **Nút `Clear everything` cố định phía trên danh sách cuộn** cho cả **Notifications** (`Tab::Notes`) và **Stash** (`Tab::Stash`, chung hàng với `Show everything`), giống `previous/crates/shell/src/views/home.rs:190-200` (hiện tại `0.7.0` đặt `Clear everything` của Notes ở đáy và Stash thiếu hàng nút cố định phía trên).
- [ ] **Nới chiều cao danh sách Home (`186px → 250px`)** khi mở khung trả lời inline cho thông báo trong `Tab::Notes` (`LIST_EXPANDED = 250.0`, tham chiếu `previous/crates/shell/src/views/home.rs:13-14`).
- [ ] **Nút `×` trên thẻ Media (`Act::MediaDismiss`)**:
  - Thêm `media::Cmd::Pause` rõ ràng trong `crates/platform/src/media.rs` (gọi `TryPauseAsync` nếu `IsPauseEnabled`, fallback `TryTogglePlayPauseAsync` chỉ khi `playing == true`, **tuyệt đối không tự phát lại nếu đang pause**).
  - Khi bấm `×`: gửi `Cmd::Pause`, dừng hiệu ứng sóng nhạc, ẩn thẻ nhạc ở cả Pill lẫn Home.
  - Tự động hiện lại khi: chuyển bài/nguồn mới, bấm phát lại sau `600ms`, hoặc quay lại đúng cửa sổ/tab trình duyệt đang phát (khớp `app` + `title` sau `1200ms` grace period như `previous/crates/shell/src/app.rs:998-1071`).
- [ ] **Lịch 3 cấp (`Days → Months → Years`)**: Khi chọn một tháng ở cấp `Months`, tự động bật `st.month = true` để mở lưới đầy đủ cả tháng giúp chọn đúng ngày ngay (giữ nguyên lịch âm `second_calendar` và Clock Calendar độc lập).

### P2 — Thông báo, Âm thanh & Chế độ `only_windrift`

- [ ] **Hệ thống chuông `App::chime(silent, windows_played)` & `SOUND_COOLDOWN` (`1s`)** (`previous/crates/shell/src/app.rs:2126, 2589`):
  - Kiểm tra đầy đủ `should_play_sound(enabled, quiet, game, silent, windows_played, last_sound, now)`.
  - Không kêu cho `say()` (phản hồi thao tác nhỏ); vẫn phát chuông cho Tray Balloon, AI limits, T3 Code/Copilot/OpenCode agents, cập nhật phiên bản, và thông báo Windows khi `windows_silenced()`.
- [ ] **Khôi phục `only_windrift` (`restore_windows_banners`) ở mọi điểm thoát**:
  - Bổ sung vào `crates/shell/src/install.rs` (khi gỡ cài đặt) và `crates/shell/src/main.rs` (startup recovery + panic handler; `--restore` đã đi qua `guard::give_back()`).
- [ ] **Pill Toast interactive UI parity**:
  - Khi thông báo có `> 2` actions hoặc có input/selection, hiển thị nút gọn + nút `⋯` (`g::MORE`) mở `What::NoteReply(id)` (giống `previous/crates/shell/src/views/bar.rs:926-939`).
  - Bấm trực tiếp vào thân Pill toast khi có input/action nên mở `What::NoteReply(id)` thay vì chỉ focus app.
- [ ] **CLSID activator fallback**: Đối chiếu `crates/platform/src/apps.rs::listener()` có đủ 3 bước của `previous` (`HKCU/HKLM CustomActivator` → `shell:AppsFolder\<AUMID>` `PKEY_AppUserModel_ToastActivatorCLSID` → `AppxManifest.xml`) hay không và bổ sung phần thiếu.

### P3 — Dock / Bar, Pill, Quick Settings & Menu chuột phải Status

- [ ] **Tách riêng vùng chuột phải Status icons (`StatusNetwork`, `StatusBattery`, `StatusClock`)**:
  - Hiện tại `0.7.0` gộp toàn bộ cụm Quick Settings thành 1 `chunk_alt`, nên trên laptop có pin thì chuột phải vào Wi-Fi/Network bị mở nhầm `Menu::StatusBattery`! Cần tách spot chuột phải riêng cho từng icon Network / Battery / Clock như `previous/crates/shell/src/views/bar.rs:359-373`.
- [ ] **Vạch/chấm chỉ báo nhiều cửa sổ (`window_dots`, tối đa 3 vạch)** dưới icon app đang mở trên dock (`previous/crates/shell/src/views/bar.rs:518-592`).
- [ ] **`PillMode::Icon` (chỉ hiện icon WinDrift gradient gọn)** và **`HoverSpeed` (`Windows` / `Instant` / `Relaxed`)** cho tốc độ hiện window preview khi hover app.
- [ ] **Quick Settings `%` trên thanh trượt**: Kiểm tra mặc định của `quick.percent` trong `config.rs` (bản cũ luôn hiển thị `%` trên thanh trượt Quick Settings).
- [ ] **Tooltips cho các phần tử trạng thái trên Bar** & kiểm tra hiển thị/đồng bộ khi bật/tắt `bar.locked` trong Settings → Bar.

### P4 — Start Menu 25H2, Category Modal & Frecency

- [ ] **Tùy chọn `StartStyle { Smooth, Win11 }` & menu chuyển nhanh `View: Category / Grid / List`** ngay trong Start menu (không phải mở Settings mới đổi được chế độ xem).
- [ ] **Category & Subfolder Modal trên DirectComposition**: Khôi phục lớp `Modal` (`ModalChrome`, `ModalBody`, `ModalScrim`), spring `category_open()` / `category_close()` trong `crates/motion/src/lib.rs`, phóng/thu từ `start_origin` dưới nền scrim mờ mà giữ nguyên vị trí cuộn của Start phía sau, kèm UIA accessibility.
- [ ] **Thu gọn thư mục con `.lnk` (`start_cat::collapse_folders`)** thành expandable folder tiles và hành động *Open file location* reveal trực tiếp file `.lnk`.
- [ ] **Xếp hạng Frecency (`AppUsage`, bán rã 7 ngày)** trong `crates/core/src/store.rs` để xếp hạng app dùng nhiều trong Category/Recommendations (hiện tại `views/start.rs` đang truyền `|_| 0.0`).
- [ ] **Đồng bộ `pins_height` với `search.start_pins_expanded`** trong `crates/shell/src/views/start.rs` để tránh khoảng trắng thừa khi thu gọn 2 hàng pin.

### P5 — Tìm kiếm Start kiểu Windows 11 Search

- [ ] **Giao diện phân nhóm kết quả (`SearchGroup` / `SearchSection`)**: Làm nổi bật mục **Khớp nhất (`Best match`)**, chia nhóm *Cài đặt / Ứng dụng / Tài liệu / Thư mục / Lệnh / Cửa sổ mở / Web*, tăng chiều cao khung tìm kiếm lên `620px`.
- [ ] **Pane chi tiết bên phải có mục `Mở nhanh` (`Quick access`)**: Hiển thị lối tắt cài đặt con (sub-settings) cho kết quả Settings, và Jump List (từ `jumps.rs`) cho kết quả App.
- [ ] **Ưu tiên Windows `Settings` (`ms-settings:`) lên trên Apps** & đặt tên cài đặt riêng của app là **`WinDrift Settings`** (`previous/crates/shell/src/search.rs:569-606`), hỗ trợ `Ctrl+Enter` chạy quyền Administrator cho công cụ hệ thống (`cmd`, `powershell`, `regedit`, `.msc`...), bổ sung metadata `size`/`modified` cho `files::Hit` và dùng `search::score_file`.

### P6 — Alt+Tab Switcher & System Plumbing

- [ ] **Alt+Tab Switcher**: Khôi phục spring `switcher_ring()` không overshoot (`crates/motion/src/lib.rs`), kiểm tra vị trí nút `×` đóng cửa sổ không che thumbnail, kiểm tra click ra ngoài đóng switcher không nhảy app và nhả `Alt` sau khi đóng không chuyển cửa sổ lần nữa, gọi `s.raise()` khi mở `What::Switcher` trên cửa sổ Admin.
- [ ] **Z-order `RaiseGuard` burst limiter** (`WINDOW = 500ms`, `MAX_BURST = 4`) chống ping-pong CPU khi gặp app pin-on-top cứng đầu (`previous/crates/shell/src/app.rs:105-115`).
- [ ] **Tách tiến trình con (`util::run`)**: Đánh giá `admin = true` (đi qua `shell_execute_via_explorer(..., "runas")` như `previous` hay giữ `ShellExecuteW` với foreground `owner`), và đối chiếu `tray.rs` debounce `WM_TIMER` flush `tray_cache.bin` + `WM_DESTROY` save + `NIM_MODIFY` adopt khi Explorer xác nhận.
- [ ] **`taskbar_style_eligible()`**: Xác minh cửa sổ click-through (`WS_EX_LAYERED | WS_EX_TRANSPARENT`) hoạt động nhất quán với `previous` và `Aside::ClickThrough` của Smooth `0.7.1`.

### P7 — Tài liệu & Dọn dẹp

- [ ] Đồng bộ lại [README.md](file:///d:/Programing/Rust/WinDrift/README.md) (bổ sung bảng Tech Stack, badges, cấu trúc dự án, Privacy table, bỏ các đoạn còn sót văn phong Smooth thuần ở phần dưới file).
- [ ] Kiểm tra [CONTRIBUTING.md](file:///d:/Programing/Rust/WinDrift/CONTRIBUTING.md) và `.gitignore` (cân nhắc thêm `/previous/` vào `.gitignore` nếu muốn giữ `git status` luôn sạch).

---

## 5. Quy trình so sánh & merge khi upstream Smooth cập nhật

1. `git fetch upstream --tags`
2. `git log --oneline 0b93af7..upstream/main`
3. `git diff --stat 0b93af7..upstream/main`
4. Tạo nhánh thử merge riêng, chạy đủ `cargo fmt --all --check`, `cargo clippy --workspace --all-targets`, `cargo test --workspace`, `cargo build --release -p smooth-shell`.
5. Cập nhật lại mốc commit upstream ở Mục 1.
