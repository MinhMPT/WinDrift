# Fork Plan & Upstream Tracking

Tài liệu này theo dõi phiên bản **Smooth** chính thức làm mốc tham chiếu, toàn bộ chỉnh sửa local so với bản gốc, quy trình merge khi upstream ra bản mới, và các tính năng dự định làm tiếp.

---

## 1. Phiên bản chính thức tham chiếu (Upstream Baseline)

| Thông tin | Giá trị |
|---|---|
| Repo chính thức (upstream) | `https://github.com/fursonek/smooth` |
| Repo fork (origin) | `https://github.com/MinhMPT/WinDrift` |
| Tag chính thức | `v0.6.0` (commit `f8599a8`) |
| Commit gốc ngay trước bản local | `f8599a8` — *Version 0.6.0* |
| Nhánh làm việc local | `main` *(đã merge `merge/upstream-v0.6.0` tại `b6e7f77`, tag `v0.6.0` tại `b6e7f77`, cập nhật `CHANGELOG.md` tại `51c7681`, `v0.6.1` tại `6e64d7a`, `v0.6.2` từ `564b2b8`)* |
| Các commit local trước merge (`54532c4..59a2ad1`) | `e5517fb`, `a9bed72`, `ae593f2`, `fc391a6`, `efec6ce`, `e0705b0`, `74c33fd`, `59a2ad1` |
| Tổng thay đổi gốc trước merge (`54532c4..59a2ad1`) | `70 files changed` |
| Tổng thay đổi từ upstream `v0.6.0` (`f8599a8..HEAD`) | `91 files changed, 9749 insertions(+), 8971 deletions(-)` *(chưa tính chỉnh sửa hiện tại trên `docs/FORK_PLAN.md`)* |

**Lịch sử commit local:**
- `e5517fb` — *Add Windows 11 25H2-style Start menu, Antigravity usage, and local tweaks*
- `a9bed72` — *Reveal Start .lnk shortcuts, show Quick slider %, add status tooltips*
- `ae593f2` — *Lock dock layout and animate Start category modal*
- `fc391a6` — *Rebrand to WinDrift, configure MinhMPT/WinDrift, switch to Vietnamese, refresh README and screenshots*
- `efec6ce` — *Play Windows notification sound for alerts*
- `e0705b0` — *Fix global shortcuts over elevated apps with split-privilege key hook helper*
- `74c33fd` — *Fix Alt+Tab switcher sync with elevated key hook helper*
- `59a2ad1` — *Format key hook files and add Tech Stack badges to README*
- `b6e7f77` — *Merge upstream Smooth v0.6.0 into WinDrift*: giữ ưu tiên toàn bộ tùy biến WinDrift (Start 25H2, Antigravity, Lock layout, Preview order, Jump List, Status menus, split-privilege `key_hook.rs` đồng bộ đủ cờ/phím v0.6.0, chỉ giữ 2 ngôn ngữ `en`/`vi` trên engine i18n/NLP/IME mới kèm tiếng Việt không dấu/viết tắt, bỏ Discord Smooth), tiếp nhận các tính năng/sửa lỗi v0.6.0 (ShowDesktop island, modeless Settings, Claude app limits, minimized Alt+Tab preview & căn giữa hàng cuối, Clipboard clear/row actions, Wi-Fi refresh, clickable media cover, live wallpaper input region, own events in pill, `SHA256SUMS` + attestation release workflow).
- `51c7681` — *Update CHANGELOG.md for WinDrift 0.6.0 release*
- `4a7f1d0` — *Fix notification double-chime and add WinDrift-only notifications option*: khôi phục `NonRudeHWND`, thêm `notify::windows_silenced()` chống kêu trùng với Windows Toast, và thêm tùy chọn `alerts.only_windrift` dùng COM `IQuietHoursSettings` kèm backup/khôi phục an toàn qua `quiet.txt`.
- `f7260db` — *Fix missing and unclickable elevated tray icons*: adopt icon sống từ `NIM_MODIFY` khi Explorer xác nhận kèm fallback icon cửa sổ/`.exe`, đồng thời chuyển tiếp `BroadcastTaskbarCreated` và `TrayNotify` qua `key_hook.rs` để vượt UIPI với ứng dụng Administrator.
- `9e1b0e6` — *Detach launched apps, persist tray icons, and add SignPath release signing*: tách tiến trình con sang `explorer.exe` qua COM `IShellWindows` → `IShellDispatch2::ShellExecute` (`util.rs`), lưu/khôi phục snapshot tray icon nguyên tử tại `tray_cache.bin` (`tray.rs`), và thêm bước ký SignPath Foundation có điều kiện trong `.github/workflows/release.yml` kèm Code Signing Policy (`SECURITY.md`, `README.md`).
- `a9c005f` — *Fix TaskbarCreated deadlock on startup and persist Start pinned apps expansion*: đổi broadcast `TaskbarCreated` sang `EnumWindows` + `PostMessageW` (helper chỉ gửi cho cửa sổ Administrator, bỏ qua icon đã khôi phục từ `tray_cache.bin`) và bỏ `SendMessageTimeoutW(WM_GETICON)` đồng bộ trong `fallback_icon` để hết treo `ctdozlite.exe`; lưu bền vững `search.start_pins_expanded` vào `config.toml` và đồng bộ giữa nút `Show all / Show less` trong Start menu với công tắc trong Settings → Start (bố cục Windows 11).
- `0a20f4a` — *Remove duplicate pinned apps toggle in settings*: xóa công tắc `Always show all pinned apps` bị lặp trong `settings.rs`.
- `fd8ac4f` — *Restore v0.6.0 Start button 90-degree rotation animation*: khôi phục `Page::turned` / `Page::turn()` trong `surface.rs` và gọi lại trên `Island::Apps` trong `overlay.rs` để logo 4 ô Start xoay 90° quanh tâm bằng spring `motion.panel()` khi mở/đóng Start menu giống bản gốc `v0.6.0`.
- `4acb3b7` — *Keep WinDrift above pinned-on-top windows while preserving auto-hide*: bắt `WM_WINDOWPOSCHANGED` (`Ev::ZOrder`, chặn tự kích hoạt bằng cờ `RAISING`), thêm `win::obscured()` duyệt `GW_HWNDPREV` bỏ qua cửa sổ ẩn/cloaked/rỗng của app khác, thêm `RaiseGuard` + `Tick::Raise` chống ping-pong CPU và gọi `raise()` khi mở `open` / `open_soft` / `open_menu` / `Change::Foreground` / `ACTIVATED` (vẫn giữ nguyên auto-hide `Hide::Always`/`Hide::Covered`, game fullscreen và menu chuột phải tray).
- `f029ca0` — *Track EVENT_OBJECT_REORDER and window bands to stay above TaskBarHero*: chuyển sang hook `EVENT_OBJECT_REORDER` toàn hệ thống trong `wins.rs`, lọc `win::obscured()` theo `GetWindowBand` (bỏ qua cửa sổ hệ thống `band=16` `ThumbnailDeviceHelperWnd`, cửa sổ `1×1`, không giao cắt, `Shell_TrayWnd`), nâng ngay không qua cooldown và duy trì `Tick::Raise` `100ms` khi có panel/menu đang mở (tự tắt hoàn toàn khi đóng để giữ 0% CPU lúc nhàn rỗi).
- `6e64d7a` *(tag `v0.6.1`)* — *Release v0.6.1: clipboard text transforms, notification replies, and swipe-to-dismiss*: bổ sung `crates/core/src/clip_fix.rs` (12 phép biến đổi chia 3 nhóm, nút **Biến đổi** + submenu chuột phải + `Ctrl+T`), mở rộng `toast.rs` & `notify.rs` (`scenario`, `<input type="text"|"selection">`, `<action>`, tra cứu `ToastActivatorCLSID` an toàn & `Cmd::Invoke` qua `INotificationActivationCallback` / `Launcher::LaunchUriAsync`), giao diện nút hành động/trả lời nhanh trên Pill (`What::Note(id)`) và Home → Thông báo (nới chiều cao danh sách `186px → 250px`), và kéo vuốt chuột trên Pill về phía mép dock (xuống ở Bottom / lên ở Top) để đóng thông báo.
- `564b2b8` *(phát hành trong `v0.6.2`)* — *Fix v0.6.1: remove SignPath, add download progress, upgrade Start search, and add calendar picker*: gỡ bỏ hoàn toàn SignPath, thêm theo dõi tiến trình tải xuống trình duyệt + panel `Downloads`, nâng cấp Start Search kiểu Windows 11 Search, và thêm bộ chọn nhanh tháng/năm trong Lịch (Home menu).

> **Lưu ý git:** Repo local đã cấu hình remote `upstream` (`https://github.com/fursonek/smooth.git`). Khi cần kéo bản mới từ repo chính thức, chạy bước 2 ở [Mục 3](#3-quy-trình-so-sánh--merge-khi-bản-chính-thức-cập-nhật).

---

## 2. Tổng hợp chỉnh sửa so với bản chính thức (`v0.6.0 / f8599a8..HEAD`)

### Theo nhóm tính năng

1. **Start menu kiểu Windows 11 25H2**
   - Thêm module phân loại ứng dụng theo 8 danh mục (`UtilitiesAndTools`, `Productivity`, `DeveloperTools`, `Games`, `Entertainment`, `Creativity`, `Accessibility`, `Other`).
   - Gom shortcut `.lnk` trong các thư mục con của `Start Menu\Programs` thành expandable folder tiles và hỗ trợ mở / reveal shortcut.
   - Thêm xếp hạng ứng dụng theo **frecency** (`AppUsage`, bán rã 7 ngày).
   - Cập nhật giao diện `Start`, thêm tùy chọn layout / All apps và menu 3 chế độ xem (`Category`, `Grid`, `List`).
   - Tách thẻ **Category / thư mục con** nổi thành lớp `Modal` riêng trên DirectComposition (giữ nguyên nền Start và vị trí cuộn phía sau dưới scrim mờ), thêm spring `category_open()` / `category_close()` không overshoot phóng/thu mượt từ vị trí thẻ vừa bấm (`start_origin`), cross-fade + zoom nhẹ khi vào/ra thư mục con và khi đổi `View: Category / Grid / List`, tôn trọng chế độ giảm chuyển động / Calm của Windows, kèm hỗ trợ accessibility (`ModalChrome`, `ModalBody`, `ModalScrim`).
   - Lưu bền vững `search.start_pins_expanded` vào `config.toml` (mặc định `false`), đồng bộ giữa nút `Show all / Show less` trong Start menu và công tắc **Always show all pinned apps** trong **Settings → Start and search** (chỉ hiện ở bố cục Windows 11).
   - **File chính:** `crates/core/src/start.rs` *(mới)*, `crates/core/src/lib.rs`, `crates/core/src/store.rs`, `crates/motion/src/lib.rs`, `crates/platform/src/apps.rs`, `crates/shell/src/surface.rs`, `crates/shell/src/ui.rs`, `crates/shell/src/uia.rs`, `crates/shell/src/state.rs`, `crates/shell/src/views/mod.rs`, `crates/shell/src/views/start.rs`, `crates/shell/src/views/menu.rs`, `crates/shell/src/search.rs`.

2. **Tích hợp hạn mức AI Antigravity**
   - Hỗ trợ đọc quota từ `agy usage --json` (cache 120 giây) hoặc file JSON tùy chỉnh.
   - Tự phát hiện bản cài Antigravity trên máy (App / CLI / Desktop IDE / VS Code) và hỗ trợ cấu hình chế độ hiển thị nhóm quota (`AntigravityDisplay`).
   - **File chính:** `crates/core/src/usage.rs`, `crates/core/src/config.rs`, `crates/shell/src/jobs.rs`, `crates/shell/src/views/settings.rs`.

3. **Dock / Bar, Pill, Quick Settings & Tooltips**
   - Thêm helper sắp xếp island (`move_island`, `apply_order_preset`).
   - Tùy chọn nội dung hiển thị trên pill (`PillMode`, gồm chế độ gọn/icon và ẩn/hiện media) và độ trễ hiện window preview khi hover app (`HoverSpeed`).
   - Hiển thị chấm/thanh chỉ báo nhiều cửa sổ đang mở dưới icon app (`window_dots`, tối đa 3 vạch).
   - Thêm tooltip cho các phần tử trạng thái trên bar và hiển thị `%` trên thanh trượt Quick Settings.
   - Thêm tùy chọn **Lock dock layout** (`bar.lock_layout`, mặc định `false`): chặn kéo thả sắp xếp các **island** trên bar khi bật khóa (vẫn cho phép kéo sắp xếp icon app trong nhóm Apps, click mở app, hover preview, kéo cửa sổ từ preview và menu chuột phải), thêm công tắc trong **Settings → Bar** (vô hiệu hóa preset và nút `←`/`→` kèm ghi chú & icon ổ khóa khi khóa) và mục bật/tắt nhanh trong `Menu::Bar`.
   - **File chính:** `crates/core/src/config.rs`, `crates/shell/src/input.rs`, `crates/shell/src/views/bar.rs`, `crates/shell/src/views/quick.rs`, `crates/shell/src/views/menu.rs`, `crates/shell/src/views/settings.rs`, `crates/shell/src/layout.rs`, `crates/shell/src/ui.rs`, `crates/shell/src/render.rs`, `crates/shell/src/surface.rs`, `crates/shell/src/overlay.rs`.

4. **Home panel**
   - Đưa tab **Notifications** lên đầu và làm mặc định.
   - Đặt nút *Clear everything* cố định phía trên danh sách cuộn cho **Notes** và **Stash**.
   - **File chính:** `crates/shell/src/views/home.rs`.

5. **Win+X menu, phím tắt & cửa sổ hệ thống**
   - Hỗ trợ `Win+X` với đủ 17 mục kiểu Windows 11 chia 3 nhóm.
   - Thêm `show_desktop()` (`Win+D`), `open_run_dialog()`, `terminal_exe()` (ưu tiên `wt.exe`, fallback `powershell.exe`).
   - Điều chỉnh `taskbar_style_eligible()` để không loại cửa sổ click-through (`WS_EX_LAYERED | WS_EX_TRANSPARENT`) khỏi taskbar/Alt+Tab.
   - Tránh chuyển cửa sổ lần nữa khi nhả phím `Alt` sau khi switcher đã đóng.
   - Sửa lỗi trùng lặp tray icon khi nhận `TaskbarCreated` lặp lại (cập nhật thay vì thêm mới).
   - Sửa lỗi thiếu & không click được tray icon của app Administrator / app mở trước WinDrift (như `TaskbarHero_AFK_Optimizer.exe`): adopt icon sống khi nhận `NIM_MODIFY` được Explorer xác nhận, trích xuất icon dự phòng từ cửa sổ hoặc `.exe` (`ExtractIconExW`), broadcast `TaskbarCreated` ở High integrity và chuyển tiếp click (`TrayNotify`) qua `key_hook.rs` để vượt UIPI.
   - Tách tiến trình con sang `explorer.exe`: `util::run` (cả `admin = true`/`false`) và `util::edit` ủy quyền qua COM `IShellWindows` → `IShellDispatch2::ShellExecute`, tự fallback về `ShellExecuteW` khi Explorer không chạy hoặc COM lỗi — tránh app con nằm lồng trong process tree của WinDrift.
   - Bảo toàn tray icon qua các lần tắt/bật lại WinDrift: lưu snapshot vào `%LOCALAPPDATA%\WinDrift\tray_cache.bin` (`store::write_atomic`, flush debounce theo `WM_TIMER` và đồng bộ khi `WM_DESTROY`); khi `tray::start()` khởi động sẽ xác thực `IsWindow(hwnd)` + `PID` + `exe` (loại bỏ PID chính WinDrift), khử trùng lặp rồi phát `Event::Icons` ngay trước `TaskbarCreated` để giữ cả icon của app không tự đăng ký lại (như `ctdozlite.exe`).
   - Chống deadlock `Not Responding` khi khởi động WinDrift với app Rust/GUI (như `ctdozlite.exe`): thay `SendNotifyMessageW(HWND_BROADCAST, TaskbarCreated)` bằng `EnumWindows` + `PostMessageW` (bỏ qua icon đã khôi phục từ cache và tránh bắn trùng — helper `key_hook.rs` chỉ gửi tới cửa sổ Administrator), và bỏ `SendMessageTimeoutW(WM_GETICON)` đồng bộ bên trong `WM_COPYDATA` (`fallback_icon` chỉ đọc `GetClassLongPtrW` + `ExtractIconExW`).
   - Giữ WinDrift (bar, Start, panel, menu, preview) luôn nổi trên các ứng dụng pin-on-top thông thường (`ZBID_DESKTOP` như TaskBarHero/Unity, PowerToys Always On Top, PiP...): hook `EVENT_OBJECT_REORDER` toàn hệ thống (`wins.rs`), lọc `win::obscured()` theo cùng `GetWindowBand` + giao cắt + bỏ qua cửa sổ `1×1`/`Shell_TrayWnd`, bảo vệ bar lúc nghỉ bằng `RaiseGuard`, nâng ngay và duy trì `Tick::Raise` `100ms` khi có panel/menu đang mở (hủy khi đóng để giữ 0% CPU nhàn rỗi), đồng thời giữ nguyên auto-hide (`Hide::Always`/`Hide::Covered`), fullscreen step-aside và menu của icon tray. *Phạm vi/giới hạn hệ điều hành:* xử lý tổng quát mọi app `ZBID_DESKTOP` (`band=1`, gồm pin tĩnh, re-assert khi mất focus, và vòng lặp timer/frame); các cửa sổ thuộc band hệ thống cao hơn (`ZBID_UIACCESS` / `band > 1` như *Task Manager — Always on top*, *On-Screen Keyboard*) và game Exclusive Fullscreen DirectX/Vulkan là giới hạn của kernel/compositor Windows khi chạy ở `uiAccess="false"`.
   - **File chính:** `crates/platform/src/key_hook.rs`, `crates/platform/src/keys.rs`, `crates/platform/src/tray.rs`, `crates/platform/src/util.rs`, `crates/platform/src/wins.rs`, `crates/shell/src/app.rs`, `crates/shell/src/win.rs`, `crates/shell/src/views/menu.rs`, `crates/shell/src/input.rs`, `crates/shell/src/acts.rs`.

6. **Alt+Tab Switcher**
   - Thêm spring `switcher_ring()` phản hồi nhanh, không overshoot.
   - Thêm nút đóng cửa sổ ở phía trên mỗi tile mà không che thumbnail.
   - Thêm hook `WH_MOUSE_LL` chỉ bật khi `What::Switcher` đang mở: click trái/phải ngoài khung sẽ tắt `SWITCHING`, gửi `Key::SwitchCancel` đóng switcher mà không nhảy app và cho cú click xuyên xuống cửa sổ bên dưới.
   - **File chính:** `crates/motion/src/lib.rs`, `crates/platform/src/keys.rs`, `crates/shell/src/app.rs`, `crates/shell/src/input.rs`, `crates/shell/src/overlay.rs`, `crates/shell/src/views/switcher.rs`.

7. **Đổi nhận diện sang WinDrift, cấu hình repo `MinhMPT/WinDrift` & Logo 4 ô mới**
   - Đổi `APP = "WinDrift"`, binary `windrift.exe`, data dir `%LOCALAPPDATA%\WinDrift` (hỗ trợ `WINDRIFT_HOME` / fallback `SMOOTH_HOME`).
   - Thiết kế logo 4 ô sắc nét kiểu Windows 11 với dải gradient chéo động theo theme/accent (`Painter::fill_linear_gradient` + `ui::paint_mark`), đồng bộ trên toàn bộ UI (Start trên dock, Settings, Welcome, Update, Pill chế độ Icon, Toast) và tái tạo `windrift.ico` đa kích thước (9 frame PNG supersample 4×: `16`–`256px`).
   - Gắn `(Color, bool)` vào `Drawn::Mark` để nút Start trên dock tự vẽ lại live khi đổi theme/accent, đồng thời giữ nguyên hiệu ứng xoay 90° quanh tâm của `v0.6.0` gốc khi mở/đóng Start menu cùng phóng to khi hover & nhún khi bấm.
   - Cập nhật metadata `build.rs`, `install.rs`, `release.rs` (`updates = false` mặc định), `update.rs`, `main.rs`, `README.md`, `CONTRIBUTING.md`, làm mới ảnh chụp `docs/images/dark.jpg` & `docs/images/light.jpg`, xóa `docs/images/banner.webp`, giữ nguyên crate nội bộ `smooth-*`, GPL-3.0, attribution `fursonek/smooth` & tuyên bố miễn trừ thương hiệu Microsoft.
   - **File chính:** `.github/workflows/ci.yml`, `.github/workflows/release.yml`, `CONTRIBUTING.md`, `Cargo.toml`, `README.md`, `crates/compose/src/painter.rs`, `crates/core/src/lib.rs`, `crates/core/src/release.rs`, `crates/platform/src/util.rs`, `crates/shell/Cargo.toml`, `crates/shell/build.rs`, `crates/shell/res/windrift.ico`, `crates/shell/res/windrift.manifest`, `crates/shell/src/install.rs`, `crates/shell/src/main.rs`, `crates/shell/src/overlay.rs`, `crates/shell/src/surface.rs`, `crates/shell/src/ui.rs`, `crates/shell/src/update.rs`, `crates/shell/src/views/bar.rs`, `crates/shell/src/views/settings.rs`, `crates/shell/src/views/welcome.rs`, `crates/shell/src/views/widgets.rs`, `docs/images/banner.webp`, `docs/images/dark.jpg`, `docs/images/light.jpg`.

8. **Chuyển ngôn ngữ phụ sang tiếng Việt (chỉ giữ `en` + `vi` trên engine i18n/NLP/IME v0.6.0)**
   - Xóa bản dịch tiếng Ba Lan cũ (`crates/core/src/pl.txt`) và 14 ngôn ngữ khác của v0.6.0; giữ duy nhất `crates/core/src/lang/en.txt` và `crates/core/src/lang/vi.txt` (bao gồm đầy đủ từ khóa tiếng Việt không dấu/viết tắt cho `quickadd` và `timer`, luôn bật `vi` trong `i18n::words()` kể cả khi UI tiếng Anh).
   - Cập nhật logic ngôn ngữ và xử lý chuỗi tiếng Việt trong `i18n.rs`, `codes.rs`, `edit.rs`, `quickadd.rs`, `search.rs`, `start.rs`, `stash.rs`, `tests/garbage.rs` cùng các view/shell tương ứng.
   - **File chính:** `crates/core/src/lang/vi.txt`, `crates/core/src/i18n.rs`, `crates/core/src/codes.rs`, `crates/core/src/edit.rs`, `crates/core/src/quickadd.rs`, `crates/core/src/search.rs`, `crates/core/src/start.rs`, `crates/core/src/stash.rs`, `crates/core/tests/garbage.rs`, `crates/shell/src/views/clips.rs`, `crates/shell/src/views/bar.rs`, `crates/shell/src/views/home.rs`, `crates/shell/src/views/menu.rs`, `crates/shell/src/views/quick.rs`, `crates/shell/src/views/settings.rs`, `crates/shell/src/views/start.rs`, `crates/shell/src/views/switcher.rs`, `crates/shell/src/views/welcome.rs`, `crates/shell/src/views/widgets.rs`.

9. **Sửa lỗi nút *Clear everything* của Notification tự khôi phục thông báo**
   - Thêm `Filter` lưu tập `dismissed` IDs, gọi `ClearNotifications()` kèm fallback `RemoveNotification(id)` từng cái, xóa sạch `last`/`looked` và đồng bộ `seen` để poll sau không khôi phục thông báo đã xóa nhưng vẫn nhận thông báo mới.
   - **File chính:** `crates/platform/src/notify.rs`.

10. **Tùy chọn sắp xếp cửa sổ trong Preview khi hover app trên dock**
    - Thêm `PreviewOrder { Recent, Opened }` trong `Bar` config, ghi nhận thứ tự mở đầu tiên theo `HWND` (`State.opened` / `sync_opened` / `preview_windows`), áp dụng cho `What::Windows` preview và thêm cài đặt **Preview window order** trong **Settings → Bar**.
    - **File chính:** `crates/core/src/config.rs`, `crates/core/src/lang/vi.txt`, `crates/shell/src/state.rs`, `crates/shell/src/views/bar.rs`, `crates/shell/src/views/settings.rs`.

11. **Menu chuột phải dock giống taskbar Windows mặc định (Jump List & Status icons)**
    - Thêm module thuần Rust đọc `.customDestinations-ms` và `.automaticDestinations-ms` (CFBF/OLE + `.lnk`), hiển thị tối đa 6 mục Recent/Pinned + 4 Tasks trong `Menu::App`.
    - Thêm menu chuột phải riêng cho `StatusBattery`, `StatusNetwork`, `StatusClock` mở thẳng trang `ms-settings:`.
    - **File chính:** `crates/platform/src/jumplist.rs` *(mới)*, `crates/platform/src/lib.rs`, `crates/shell/src/state.rs`, `crates/shell/src/views/bar.rs`, `crates/shell/src/views/menu.rs`, `crates/core/src/lang/vi.txt`.

12. **Âm thanh thông báo & kiểm soát banner Windows**
    - Thêm `toast::silent(xml)` nhận diện cờ `<audio silent="true"/>` từ payload thông báo Windows và trường `Note.silent`.
    - Thêm cấu hình `alerts.sound: bool` (mặc định `true`), công tắc **Play sound** trong **Settings → Notifications** và chuỗi tiếng Việt tương ứng.
    - Thêm `notify::play_sound()` dùng Win32 `PlaySoundW` bất đồng bộ: ưu tiên alias `Notification.Default` theo Windows Sound Scheme, fallback về `%SystemRoot%\Media\Windows Notify System Generic.wav`.
    - Khôi phục `SetPropW(h, w!("NonRudeHWND"), ...)` trên cả 2 cửa sổ `show` và `input` trong `win.rs` để Windows ngừng nhận nhầm WinDrift là app fullscreen và tự bật/tắt *Do Not Disturb* chập chờn.
    - Thêm `notify::windows_silenced()` kiểm tra đồng thời `windows_banners_suppressed()`, `WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED`, `NOC_GLOBAL_SETTING_ALLOW_NOTIFICATION_SOUND`, và `SHQueryUserNotificationState`; `App::toast(n, from_windows)` / `App::chime(silent, windows_played)` bỏ qua tiếng chuông của WinDrift khi Windows Toast đã tự phát tiếng gốc (vẫn luôn phát cho Tray Balloon, AI limits, T3 Code agents, và cập nhật phiên bản).
    - Thêm tùy chọn `alerts.only_windrift: bool` (mặc định `false`, công tắc **Only show WinDrift notifications / Chỉ hiện thông báo từ WinDrift** trong **Settings → Notifications**): dùng COM `IQuietHoursSettings` chuyển profile DND sang `Microsoft.QuietHoursProfile.AlarmsOnly` khi WinDrift chạy (ẩn toàn bộ banner và tiếng mặc định Windows bất kể DND, giữ `UserNotificationListener` hoạt động bình thường); lưu profile gốc vào `quiet.txt` bằng `write_atomic` và tự khôi phục khi tắt công tắc, thoát app, crash (`guard.rs`), gỡ cài đặt (`install.rs`), startup/panic recovery hoặc chạy `--restore` (`main.rs`). Bỏ qua trong chế độ `--try` / `hands_off`.
    - Thêm `SOUND_COOLDOWN` (`1s`), `should_play_sound(...)` và `App::chime(...)`: không phát cho phản hồi thao tác nhỏ (`say()`) và giữ nguyên `MessageBeep` của `timer_done()`; im lặng khi tắt `alerts.sound`, bật *Do not disturb*/chạy *Focus timer*, chơi game toàn màn hình, app bị mute, thông báo trùng/screenshot, `<audio silent="true"/>`, hoặc khi Windows đã tự phát tiếng.
    - **File chính:** `crates/core/src/toast.rs`, `crates/core/src/config.rs`, `crates/core/src/lang/vi.txt`, `crates/platform/src/notify.rs`, `crates/shell/src/app.rs`, `crates/shell/src/guard.rs`, `crates/shell/src/install.rs`, `crates/shell/src/main.rs`, `crates/shell/src/render.rs`, `crates/shell/src/views/home.rs`, `crates/shell/src/views/settings.rs`, `crates/shell/src/win.rs`.

13. **Phím tắt toàn cục hoạt động trên ứng dụng Administrator (Split-Privilege Helper)**
    - Giữ tiến trình WinDrift chính ở mức quyền thường `asInvoker` (Medium integrity) để bảo toàn OLE drag-and-drop, WinRT API, autostart và mở app con không bị leo thang quyền.
    - Thêm module `key_hook.rs` chạy tiến trình phụ phân quyền `windrift.exe --key-hook` ở High integrity, giao tiếp qua 2 named pipe một chiều (`-cmd` và `-evt`) có bảo mật SID người dùng hiện tại.
    - Đăng ký tác vụ Task Scheduler khóa chặt quyền (`WinDriftKeyHook`, `TASK_RUNLEVEL_HIGHEST`, chỉ `GRGX` cho SID người dùng hiện tại) để sau 1 lần cấp quyền UAC sẽ tự khởi chạy im lặng không hỏi lại.
    - Thêm tùy chọn `general.elevated_keys: bool` (mặc định `true`), công tắc **Work in administrator apps** cùng trạng thái/nút **Enable** (`Act::ElevateKeys`) trong **Settings → Shortcuts**.
    - Tách thông điệp `MainToHelper::SetSwitching(bool)` khỏi `SetFlags` để tránh ghi đè trạng thái `SWITCHING` khi đồng bộ cờ phím tắt với helper, đồng thời gọi `s.raise()` khi mở `What::Switcher` để Alt+Tab hiển thị phía trên cửa sổ quyền Administrator (`74c33fd`).
    - Bổ sung `MainToHelper::BroadcastTaskbarCreated` và `MainToHelper::TrayNotify` để phát lại `TaskbarCreated` ở High integrity (lúc tray khởi động, lúc Explorer restart, và lúc helper vừa kết nối xong) và chuyển tiếp sự kiện click vào tray icon của ứng dụng quyền Administrator khi UIPI chặn `SendNotifyMessageW` từ Medium integrity.
    - **File chính:** `Cargo.toml`, `crates/core/src/config.rs`, `crates/core/src/lang/vi.txt`, `crates/platform/src/key_hook.rs` *(mới)*, `crates/platform/src/keys.rs`, `crates/platform/src/lib.rs`, `crates/platform/src/wins.rs`, `crates/shell/src/acts.rs`, `crates/shell/src/app.rs`, `crates/shell/src/clips.rs`, `crates/shell/src/input.rs`, `crates/shell/src/install.rs`, `crates/shell/src/jobs.rs`, `crates/shell/src/main.rs`, `crates/shell/src/state.rs`, `crates/shell/src/views/settings.rs`, `crates/shell/src/win.rs`.

14. **Cấu hình, build & repo**
    - Bổ sung Windows feature cần thiết trong `Cargo.toml`, bỏ qua `/graphify-out/` trong `.gitignore`, cập nhật CI/release workflows cho tên binary `windrift.exe`.
    - Đã dọn dẹp hoàn toàn cấu hình ký số **SignPath Foundation** khỏi `.github/workflows/release.yml`, `SECURITY.md`, `README.md`, `CHANGELOG.md` (giữ `SHA256SUMS.txt` và `actions/attest@v4`, nâng cấp `release.yml` hỗ trợ cập nhật/ghi đè release khi push lại cùng tag sửa lỗi).
    - Xóa `.github/announce.py` và `docs/images/discord.webp` không còn dùng từ upstream.
    - **File chính:** `Cargo.toml`, `Cargo.lock`, `.gitignore`, `.github/announce.py` *(xóa)*, `.github/workflows/ci.yml`, `.github/workflows/release.yml`, `CHANGELOG.md`, `SECURITY.md` *(mới)*, `README.md`.

15. **Biến đổi văn bản nhanh trong Clipboard (`Win+V`)** *(v0.6.1)*
    - Bổ sung module thuần Rust `crates/core/src/clip_fix.rs` với 12 phép biến đổi chia 3 nhóm: Định dạng JSON / Thu gọn JSON (giữ nguyên thứ tự key và định dạng số, báo lỗi dòng/cột rõ ràng), Base64 encode/decode (hỗ trợ URL-safe và bỏ qua whitespace), URL encode/decode, Trim khoảng trắng thừa, CHỮ HOA, chữ thường, Viết Hoa Đầu Từ, Sắp xếp dòng theo tiếng Việt không dấu, và Xóa dòng trùng.
    - Nguyên tắc an toàn: không bao giờ ghi đè làm hỏng bản gốc khi dữ liệu không hợp lệ (trả lỗi rõ ràng `en`/`vi`, giữ nguyên lịch sử và tạo mục mới lên đầu khi thành công).
    - Giao diện: nút **Biến đổi** và phím tắt `Ctrl+T` trong Clipboard, cùng submenu chuột phải `Menu::StashTransform`.
    - **File chính:** `crates/core/src/clip_fix.rs` *(mới)*, `crates/core/src/lib.rs`, `crates/core/src/lang/vi.txt`, `crates/shell/src/acts.rs`, `crates/shell/src/clips.rs`, `crates/shell/src/views/clips.rs`, `crates/shell/src/views/menu.rs`.

16. **Trả lời tin nhắn nhanh, nút hành động, giữ cố định `scenario` & vuốt đóng trên thông báo** *(v0.6.1)*
    - **Core:** mở rộng parser XML đọc thuộc tính `scenario` (`incomingCall` | `alarm` | `reminder`) và `<actions>` gồm `<input type="text">`, `<input type="selection">` (tối đa 32 lựa chọn), và các `<action>` kèm `activationType` (`foreground` / `background` / `protocol` / `system` `dismiss` / `system:dismiss`) và `hint-inputId` (tối đa 5 input, 5 nút, bỏ `placement="contextMenu"`).
    - **Platform:** tra cứu `ToastActivatorCLSID` theo thứ tự registry `CustomActivator` → `shell:AppsFolder\<AUMID>` (`PKEY_AppUserModel_ToastActivatorCLSID`) → `AppxManifest.xml` (chỉ tin đăng ký từ Windows, không tin XML toast), thêm lệnh `Cmd::Invoke` gọi `INotificationActivationCallback::Activate` kèm `NOTIFICATION_USER_INPUT_DATA` (hoặc `Launcher::LaunchUriAsync` cho `protocol`).
    - **UI (Pill & Home panel):** hiển thị tối đa 2 nút hành động gọn trực tiếp trên Pill (hoặc `⋯` mở panel nổi `What::Note(id)`), dropdown `Menu::NoteSelect`, nút *Dismiss* theo `system:dismiss`, và khung trả lời mở rộng ngay trong thẻ tại Home → Thông báo (tự nới chiều cao danh sách từ `186px` lên `250px`).
    - **Giữ cố định & vuốt đóng:** thông báo `incomingCall` / `alarm` / `reminder` được giữ cố định trên Pill cho tới khi người dùng bấm xử lý hoặc đóng (vẫn tôn trọng DND, Focus timer và game fullscreen), kèm thao tác kéo vuốt chuột trên Pill về phía mép dock (xuống ở Bottom / lên ở Top) để đóng nhanh.
    - **File chính:** `Cargo.toml`, `Cargo.lock`, `crates/core/src/toast.rs`, `crates/core/src/lang/vi.txt`, `crates/platform/examples/probe.rs`, `crates/platform/src/notify.rs`, `crates/shell/src/acts.rs`, `crates/shell/src/app.rs`, `crates/shell/src/input.rs`, `crates/shell/src/overlay.rs`, `crates/shell/src/render.rs`, `crates/shell/src/state.rs`, `crates/shell/src/views/bar.rs`, `crates/shell/src/views/home.rs`, `crates/shell/src/views/menu.rs`, `crates/shell/src/views/mod.rs`.

17. **Tự động hiển thị tiến trình tải xuống từ mọi trình duyệt** *(v0.6.2)*
    - **Core (`crates/core/src/downloads.rs`):** tracker thuần Rust theo dõi file tạm trình duyệt (`.crdownload`, `.part`, `.opdownload`, `.download`, `.partial`, `.tmp` khi tăng kích thước/khớp DB), xử lý `Unconfirmed <digits>.crdownload`, cặp placeholder 0 byte của Firefox, tốc độ trung bình động (EMA), phát hiện hoàn tất/hủy, `dismiss`/`clear_completed`.
    - **Platform (`crates/platform/src/downloads.rs`):** theo dõi `FOLDERID_Downloads` + thư mục bổ sung bằng `FindFirstChangeNotificationW` (`INFINITE` khi rảnh để giữ 0% CPU, `500ms` khi đang tải), đọc read-only bản sao an toàn của Chromium `History` / Firefox `places.sqlite` (cờ share read/write/delete, giới hạn 64 MB) qua `winsqlite3` để lấy tổng dung lượng & `%`.
    - **UI & cài đặt:** hiển thị `Pill::Download` trên mọi `PillMode` (luôn ưu tiên cao hơn `Pill::Media`), bấm Pill mở panel nổi `What::Downloads` (hoặc mở trực tiếp file khi 1 file vừa tải xong), kèm tab **Tải xuống** trong Home menu (`Thông báo | Bộ nhớ tạm | Tải xuống | Việc cần làm`, bật/tắt bằng `home.downloads`) & công tắc `alerts.downloads` + ô `alerts.downloads_dir` trong **Settings → Notifications**. Đã sửa lỗi lệch múi giờ UTC vs `local_now()` trong bộ theo dõi tải xuống.

18. **Cải thiện tìm kiếm Start kiểu Windows 11 Search** *(v0.6.2)*
    - **Core & Platform:** thêm `SearchTab` (`All`/`Settings`/`Apps`/`Documents`/`Web`), `SearchGroup`, `score_file` (ưu tiên trùng tên gốc + ngày sửa + tiếng Việt không dấu), metadata `size`/`modified` cho `files::Hit`, và cache `files::quick_local` (`Desktop`/`Downloads`/`Documents`, TTL 30s) kết hợp Windows Search Indexer.
    - **Shell & UI:** mở rộng `PAGES` lên 65+ mục Windows Settings / Control Panel / công cụ hệ thống kèm từ khóa tiếng Anh & tiếng Việt không dấu; mục **Settings / Cài đặt** mở trực tiếp **Windows Settings (`ms-settings:`)** và luôn ưu tiên lên trên **Ứng dụng** (cài đặt riêng của ứng dụng đổi tên thành **WinDrift Settings**); sửa triệt để lỗi chạy `.cpl`/`.msc` (như `ncpa.cpl`, `devmgmt.msc`) qua `control.exe` / `mmc.exe` (`util::normalize_shell_target` + `page_action`); hỗ trợ gõ đường dẫn/`%VAR%`, `ms-settings:`/`shell:` URI, lệnh Run cổ điển (`dxdiag`, `winver`, `cmd`, `powershell`...), `Ctrl+Enter` chạy quyền Administrator cho công cụ hệ thống; tăng chiều cao cửa sổ tìm kiếm lên `620px`, làm nổi bật hàng *Khớp nhất*, và pane chi tiết bên phải có mục **Mở nhanh** (lối tắt cài đặt con hoặc Jump List của ứng dụng).

19. **Bộ chọn ngày/tháng/năm nâng cao trong Lịch (Home menu)** *(v0.6.2)*
    - Tách riêng nút chevron thu gọn/mở rộng chế độ **Tuần ↔ Tháng** (`Act::Month`).
    - Bấm tiêu đề **Tháng Năm** chuyển cấp `Days → Months (4×3) → Years (4×3)` kèm `<`/`>` nhảy từng tháng/tuần, năm hoặc 12 năm; chọn tháng tự mở lưới cả tháng để chọn đúng ngày ngay, nút **Hôm nay** quay về đúng ngày hiện tại.

20. **Nút `×` tạm dừng và ẩn tạm thời nhạc/video đang phát** *(v0.6.2)*
    - Thêm `Cmd::Pause` rõ ràng trong `crates/platform/src/media.rs` (không bao giờ tự phát lại nếu đang tạm dừng) và nút `×` trên góc phải thẻ nhạc trong Home menu (`Act::MediaDismiss`).
    - Khi bấm `×`: gửi lệnh tạm dừng và ẩn thẻ nhạc khỏi cả Pill lẫn Home menu (dừng luôn hiệu ứng sóng nhạc); tự động hiện lại khi quay lại đúng cửa sổ/tab trình duyệt đang phát (khớp app + tiêu đề bài/video), bấm phát lại, chuyển bài hoặc có nguồn phát mới.

### Danh sách đầy đủ file thay đổi

| Crate / Khu vực | File | Mức độ conflict dự kiến |
|---|---|---|
| Repo & CI | `.github/announce.py` *(xóa)*, `.github/workflows/ci.yml`, `.github/workflows/release.yml`, `.gitignore`, `CHANGELOG.md`, `CONTRIBUTING.md`, `Cargo.lock`, `Cargo.toml`, `README.md`, `SECURITY.md` *(mới)* | Trung bình ở `Cargo.toml`, `README.md` |
| `smooth-compose` | `painter.rs` | Thấp |
| `smooth-core` | `config.rs`, `lang/vi.txt`, `i18n.rs` *(đã xóa `pl.txt` và 13 ngôn ngữ khác: `cs`, `de`, `es`, `fr`, `hu`, `it`, `ja`, `ko`, `pt`, `ru`, `tr`, `zh-cn`, `zh-tw`)* | **Cao** |
| `smooth-core` | `clip_fix.rs` *(mới)*, `codes.rs`, `edit.rs`, `lib.rs`, `quickadd.rs`, `release.rs`, `search.rs`, `start.rs` *(mới)*, `stash.rs`, `store.rs`, `toast.rs`, `usage.rs`, `tests/garbage.rs` | Trung bình (trừ `clip_fix.rs`, `start.rs`) |
| `smooth-motion` | `lib.rs` | Thấp |
| `smooth-platform` | `apps.rs`, `jumplist.rs` *(mới)*, `key_hook.rs` *(mới)*, `keys.rs`, `lib.rs`, `notify.rs`, `tray.rs`, `util.rs`, `wins.rs`, `examples/probe.rs` | **Cao** ở `keys.rs`, `notify.rs`, `tray.rs` (thấp ở file mới) |
| `smooth-shell` (build & res) | `Cargo.toml`, `build.rs`, `res/smooth.ico` *(xóa)*, `res/windrift.ico` *(mới)*, `res/windrift.manifest` *(đổi tên từ `smooth.manifest`)* | Trung bình |
| `smooth-shell` | `acts.rs`, `app.rs`, `clips.rs`, `guard.rs`, `input.rs`, `install.rs`, `jobs.rs`, `layout.rs`, `main.rs`, `overlay.rs`, `render.rs`, `search.rs`, `state.rs`, `surface.rs`, `ui.rs`, `uia.rs`, `update.rs`, `win.rs` | **Cao** ở `acts.rs`, `app.rs`, `input.rs`, `surface.rs` |
| `smooth-shell/views` | `bar.rs`, `clips.rs`, `home.rs`, `menu.rs`, `mod.rs`, `quick.rs`, `settings.rs`, `start.rs`, `switcher.rs`, `welcome.rs`, `widgets.rs` | **Cao** ở `bar.rs`, `home.rs`, `menu.rs`, `settings.rs`, `start.rs` |
| Tài liệu & ảnh | `docs/images/banner.webp` *(xóa)*, `docs/images/discord.webp` *(xóa)*, `docs/images/dark.jpg`, `docs/images/light.jpg`, `docs/FORK_PLAN.md` *(tạo lại / cập nhật)* | Thấp |

---

## 3. Quy trình so sánh & merge khi bản chính thức cập nhật

1. **Thêm remote chính thức (chỉ làm 1 lần):**
   ```powershell
   git remote add upstream https://github.com/fursonek/smooth.git
   git fetch upstream --tags
   ```

2. **Xem upstream đã đổi gì kể từ mốc gốc `f8599a8`:**
   ```powershell
   git fetch upstream --tags
   git log --oneline f8599a8..upstream/main
   git diff --stat f8599a8..upstream/main
   ```

3. **So sánh danh sách file trùng nhau giữa local và upstream:**
   ```powershell
   # File local đã sửa
   git diff --name-only f8599a8..HEAD
   # File upstream đã sửa (dễ xem phần giao nhau)
   git diff --name-only f8599a8..upstream/main
   ```

4. **Tạo nhánh thử merge/rebase để không ảnh hưởng `main`:**
   ```powershell
   git checkout -b merge/upstream-vX.Y.Z
   git merge upstream/vX.Y.Z
   # hoặc: git rebase --onto upstream/vX.Y.Z f8599a8
   ```

5. **Kiểm tra sau khi xử lý conflict:**
   ```powershell
   cargo fmt --all --check
   cargo clippy --workspace --all-targets
   cargo test --workspace
   cargo build --release -p smooth-shell
   ```

6. **Cập nhật lại tài liệu này:** đổi mốc `Commit gốc` ở Mục 1 sang commit/tag upstream mới vừa merge và cập nhật lại số liệu diff.

---

## 4. Dự định trong tương lai

### [ ] (Chỗ trống cho các ý tưởng tiếp theo)

- *Thêm mục mới tại đây khi phát sinh.*
