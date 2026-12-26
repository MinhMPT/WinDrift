# Fork Plan & Upstream Tracking

Tài liệu này theo dõi phiên bản **Smooth** chính thức làm mốc tham chiếu, toàn bộ chỉnh sửa local so với bản gốc, quy trình merge khi upstream ra bản mới, và các tính năng dự định làm tiếp.

---

## 1. Phiên bản chính thức tham chiếu (Upstream Baseline)

| Thông tin | Giá trị |
|---|---|
| Repo chính thức | `https://github.com/fursonek/smooth` |
| Tag chính thức | `v0.5.0` (commit `42bcc18`) |
| Commit gốc ngay trước bản local | `54532c4` — *Wait for the last update to settle before the next one* |
| Nhánh làm việc local | `main` |
| Commit local hiện tại | `e5517fb`, `a9bed72`, `28294fc` |
| Tổng thay đổi (`54532c4..HEAD`) | `34 files changed, 3452 insertions(+), 197 deletions(-)` *(gồm cả `docs/FORK_PLAN.md`)* |

> **Lưu ý git:** Hiện tại repo local chưa cấu hình remote `upstream`. Khi cần kéo bản mới từ repo chính thức, chạy lệnh ở [Mục 3](#3-quy-trình-so-sánh--merge-khi-bản-chính-thức-cập-nhật).

---

## 2. Tổng hợp chỉnh sửa so với bản chính thức (`54532c4..HEAD`)

### Theo nhóm tính năng

1. **Start menu kiểu Windows 11 25H2**
   - Thêm module phân loại ứng dụng và nhóm danh mục (`UtilitiesAndTools`, `Productivity`, `DeveloperTools`, `Games`, `Entertainment`, `Creativity`, `Accessibility`, `Other`).
   - Gom shortcut `.lnk` trong các thư mục con của `Start Menu\Programs` thành expandable folder tiles và hỗ trợ mở/reveal shortcut.
   - Thêm xếp hạng ứng dụng theo **frecency** (`AppUsage`, bán rã 7 ngày).
   - Cập nhật giao diện `Start`, thêm tùy chọn layout / All apps và menu 3 chế độ xem.
   - Tách thẻ **Category / thư mục con** nổi thành lớp `Modal` riêng trên DirectComposition (giữ nguyên nền Start và vị trí cuộn phía sau dưới scrim mờ), thêm spring `category_open()` / `category_close()` không overshoot phóng/thu mượt từ vị trí thẻ vừa bấm (`start_origin`), cross-fade + zoom nhẹ khi vào/ra thư mục con và khi đổi `View: Category / Grid / List`, tôn trọng chế độ giảm chuyển động / Calm của Windows, kèm hỗ trợ accessibility (`ModalChrome`, `ModalBody`, `ModalScrim`).
   - **File chính:** `crates/core/src/start.rs` *(mới)*, `crates/core/src/lib.rs`, `crates/core/src/store.rs`, `crates/motion/src/lib.rs`, `crates/platform/src/apps.rs`, `crates/shell/src/surface.rs`, `crates/shell/src/ui.rs`, `crates/shell/src/uia.rs`, `crates/shell/src/state.rs`, `crates/shell/src/views/mod.rs`, `crates/shell/src/views/start.rs`, `crates/shell/src/views/menu.rs`, `crates/shell/src/search.rs`.

2. **Tích hợp hạn mức AI Antigravity**
   - Hỗ trợ đọc quota từ `agy usage --json` (cache 120 giây) hoặc file JSON tùy chỉnh.
   - Tự phát hiện bản cài Antigravity trên máy và hỗ trợ cấu hình chế độ hiển thị nhóm quota (`AntigravityDisplay`).
   - **File chính:** `crates/core/src/usage.rs`, `crates/core/src/config.rs`, `crates/shell/src/jobs.rs`, `crates/shell/src/views/settings.rs`.

3. **Dock / Bar, Pill, Quick Settings & Tooltips**
   - Thêm helper sắp xếp island (`move_island`, `apply_order_preset`).
   - Tùy chọn nội dung hiển thị trên pill (gồm chế độ gọn/icon và ẩn/hiện media) và độ trễ hiện window preview khi hover app.
   - Hiển thị chấm/thanh chỉ báo nhiều cửa sổ đang mở dưới icon app (`window_dots`, tối đa 3 vạch).
   - Thêm tooltip cho các phần tử trạng thái trên bar và hiển thị `%` trên thanh trượt Quick Settings.
   - Thêm tùy chọn **Lock dock layout** (`bar.lock_layout`, mặc định `false`): chặn kéo thả sắp xếp các **island** trên bar khi bật khóa (vẫn cho phép kéo sắp xếp icon app trong nhóm Apps, click mở app, hover preview, kéo cửa sổ từ preview và menu chuột phải), thêm công tắc trong **Settings → Bar** (vô hiệu hóa preset và nút `←`/`→` kèm ghi chú & icon ổ khóa khi khóa) và mục bật/tắt nhanh trong `Menu::Bar`.
   - **File chính:** `crates/core/src/config.rs`, `crates/shell/src/input.rs`, `crates/shell/src/views/bar.rs`, `crates/shell/src/views/quick.rs`, `crates/shell/src/views/menu.rs`, `crates/shell/src/views/settings.rs`, `crates/shell/src/layout.rs`, `crates/shell/src/ui.rs`, `crates/shell/src/render.rs`, `crates/shell/src/surface.rs`, `crates/shell/src/overlay.rs`.

4. **Home panel**
   - Đưa tab **Notifications** lên đầu và làm mặc định.
   - Đặt nút *Clear everything* cố định phía trên danh sách cho **Notes** và **Stash**.
   - **File chính:** `crates/shell/src/views/home.rs`.

5. **Win+X menu, phím tắt & cửa sổ hệ thống**
   - Hỗ trợ `Win+X` với đủ 17 mục kiểu Windows 11 chia 3 nhóm.
   - Thêm `show_desktop()` (`Win+D`), `open_run_dialog()`, `terminal_exe()` (ưu tiên `wt.exe`, fallback `powershell.exe`).
   - Điều chỉnh `taskbar_style_eligible()` để không loại cửa sổ click-through (`WS_EX_LAYERED | WS_EX_TRANSPARENT`) khỏi taskbar/Alt+Tab.
   - Tránh chuyển cửa sổ lần nữa khi nhả phím `Alt` sau khi switcher đã đóng.
   - Sửa lỗi trùng lặp tray icon khi nhận `TaskbarCreated` lặp lại (cập nhật thay vì thêm mới).
   - **File chính:** `crates/platform/src/keys.rs`, `crates/platform/src/tray.rs`, `crates/platform/src/util.rs`, `crates/platform/src/wins.rs`, `crates/shell/src/views/menu.rs`, `crates/shell/src/input.rs`, `crates/shell/src/acts.rs`.

6. **Alt+Tab Switcher**
   - Thêm spring `switcher_ring()` phản hồi nhanh, không overshoot.
   - Thêm nút đóng cửa sổ ở phía trên mỗi tile mà không che thumbnail.
   - **File chính:** `crates/motion/src/lib.rs`, `crates/shell/src/views/switcher.rs`.

7. **Cấu hình, bản dịch & repo**
   - Thêm các cấu hình mới vào `crates/core/src/config.rs`, state/action tương ứng trong `state.rs`, `app.rs`, `acts.rs`, `settings.rs`.
   - Bổ sung chuỗi dịch trong `crates/core/src/pl.txt`.
   - Bỏ qua `/graphify-out/` trong `.gitignore`.

### Danh sách đầy đủ file thay đổi

| Crate / Khu vực | File | Mức độ conflict dự kiến |
|---|---|---|
| Repo | `.gitignore` | Thấp |
| `smooth-core` | `config.rs`, `pl.txt` | **Cao** |
| `smooth-core` | `start.rs` *(mới)*, `lib.rs`, `store.rs`, `usage.rs` | Trung bình (trừ `start.rs`) |
| `smooth-motion` | `lib.rs` | Thấp |
| `smooth-platform` | `apps.rs`, `keys.rs`, `tray.rs`, `util.rs`, `wins.rs` | Trung bình |
| `smooth-shell` | `acts.rs`, `app.rs`, `input.rs`, `jobs.rs`, `layout.rs`, `overlay.rs`, `render.rs`, `search.rs`, `state.rs`, `surface.rs`, `ui.rs`, `uia.rs` | **Cao** ở `acts.rs`, `app.rs`, `input.rs`, `surface.rs` |
| `smooth-shell/views` | `bar.rs`, `home.rs`, `menu.rs`, `mod.rs`, `quick.rs`, `settings.rs`, `start.rs`, `switcher.rs` | **Cao** ở `bar.rs`, `settings.rs`, `start.rs` |
| Tài liệu | `docs/FORK_PLAN.md` *(mới)* | Không |

---

## 3. Quy trình so sánh & merge khi bản chính thức cập nhật

1. **Thêm remote chính thức (chỉ làm 1 lần):**
   ```powershell
   git remote add upstream https://github.com/fursonek/smooth.git
   git fetch upstream --tags
   ```

2. **Xem upstream đã đổi gì kể từ mốc gốc `54532c4`:**
   ```powershell
   git fetch upstream --tags
   git log --oneline 54532c4..upstream/main
   git diff --stat 54532c4..upstream/main
   ```

3. **So sánh danh sách file trùng nhau giữa local và upstream:**
   ```powershell
   # File local đã sửa
   git diff --name-only 54532c4..HEAD
   # File upstream đã sửa (dễ xem phần giao nhau)
   git diff --name-only 54532c4..upstream/main
   ```

4. **Tạo nhánh thử merge/rebase để không ảnh hưởng `main`:**
   ```powershell
   git checkout -b merge/upstream-vX.Y.Z
   git merge upstream/vX.Y.Z
   # hoặc: git rebase --onto upstream/vX.Y.Z 54532c4
   ```

5. **Kiểm tra sau khi xử lý conflict:**
   ```powershell
   cargo fmt --all --check
   cargo clippy --workspace --all-targets
   cargo test --workspace
   cargo build --release -p smooth-shell
   ```

6. **Cập nhật lại tài liệu này:** đổi mốc `Commit gốc` ở Mục 1 sang commit/tag upstream mới vừa merge.

---

## 4. Dự định trong tương lai

### [ ] (Chỗ trống cho các ý tưởng tiếp theo)

- *Thêm mục mới tại đây khi phát sinh.*
