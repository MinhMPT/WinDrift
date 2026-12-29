# Changes

What is under a version here becomes the text of its release, and what the program shows before it updates. So it is written for
those who use WinDrift: what they will notice, in plain words.

## 0.6.2

### New

- Automatic browser download progress in the pill and a new **Downloads** floating panel + **Home → Downloads** tab (`Notifications | Stash | Downloads | To do`, configurable in **Settings → Home panel**): detects active and completed downloads from Chromium browsers, Firefox, Opera, Cốc Cốc, and others without browser extensions, reads total size/`%` when available (with speed fallback), prioritizes download status over playing media on the pill, and pops out on completion with direct open/reveal actions.
- Windows 11-style Start Search: filter tabs (**All / Settings / Apps / Documents / Web**, cycle with `Tab`), **Settings** (`Cài đặt`) now opens Windows Settings (`ms-settings:`) and always ranks ahead of **Apps** when matching (WinDrift's own settings remain under **WinDrift Settings**), taller `620px` search window, prominent **Best match** row, scrollable grouped results, richer right-hand details pane with **Quick access** shortcuts (related Settings/Control Panel sub-pages and Windows Jump List items for apps), direct path/env/URI & Run command execution (`%LOCALAPPDATA%`, `ncpa.cpl`, `devmgmt.msc`, `dxdiag`, `winver`, etc.), `Run as administrator` (`Ctrl+Enter`) for system tools, 65+ Windows Settings / Control Panel / system tools with English and accentless Vietnamese keywords, frecency ranking for apps, and cached quick search for `Desktop`/`Downloads`/`Documents`.
- Temporary dismiss button (`×`) on the Home media card: pauses playback and hides the track from both the pill and Home menu until you return to the playing app/browser tab, resume playback, or switch tracks/sources.
- Improved Calendar picker in **Home → Calendar**: separate **Week / Month** toggle button, clickable title switching between **Days → 12 Months → 12 Years**, and **Today** reset.

### Better

- Removed SignPath code signing workflow and policy references, and updated the release workflow to create or update tag releases cleanly.

### Fixed

- Fixed a UTC vs. local timezone mismatch in download tracking that could cause browser DB progress metadata and completed files to be missed in non-UTC timezones (e.g. UTC+7).
- Fixed Control Panel `.cpl` and MMC `.msc` search/quick-access items (such as `ncpa.cpl` and `devmgmt.msc`) failing with "no app associated" by launching them through `control.exe` and `mmc.exe`.

## 0.6.1

### New

- Quick text transforms in Clipboard (`Win+V`): format or minify JSON (preserving key order and raw number formatting, with line/column errors), Base64 encode/decode (supporting URL-safe and ignoring whitespace), URL encode/decode, trim whitespace, UPPERCASE, lowercase, Title Case, Vietnamese accent-insensitive sort lines, and remove duplicate lines. Available from the preview **Transform** button, the right-click menu, or `Ctrl+T`. Original entries are kept in history, invalid inputs never overwrite data, and unchanged results show a subtle notice.
- Quick reply and action buttons in notifications: notifications can show inline actions and dropdown choices (`<input type="text">`, `<input type="selection">`, up to 5 inputs/actions and 32 options) directly on the pill (up to 2 compact buttons or `⋯` opening a floating reply panel) and inside Home → Notifications (expanding the card and list height automatically).
- Important notifications (`incomingCall`, `alarm`, `reminder`) stay pinned on the pill until you act on them or dismiss them, without being overwritten by regular alerts or treated as login codes, while still respecting Do Not Disturb, Focus timer, and full-screen games.
- Swipe a notification toast on the pill toward the dock edge (down for Bottom, up for Top) with the mouse to dismiss it quickly, even when dock layout is locked.
- Optional **Only show WinDrift notifications** setting (`alerts.only_windrift`) to suppress native Windows banners and sounds while WinDrift is running and restore them cleanly on exit.

### Better

- Apps launched from WinDrift now detach cleanly through Explorer so they do not stay nested under WinDrift's process tree.
- Tray icons persist across WinDrift restarts and elevated apps register and receive clicks reliably.
- Start menu pinned expansion (`Show all / Show less`) persists in `config.toml` and stays synced with Settings.

### Fixed

- Fixed notification double-chime when Windows already played its own sound, and restored `NonRudeHWND` so Windows stops mistaking WinDrift for a full-screen app.
- Fixed startup `TaskbarCreated` deadlock with GUI apps such as `ctdozlite.exe`.
- Restored the Start button 90-degree rotation animation when opening and closing Start, and removed a duplicate pinned apps toggle in Settings.
- Kept WinDrift above regular pinned-on-top windows (such as TaskBarHero) while preserving auto-hide and full-screen step-aside.

## 0.6.0

### New

- WinDrift speaks English and Vietnamese on the new v0.6.0 language engine. It follows the language of Windows, or the one you choose
  under Settings → General.
- "Dentist tomorrow 3pm", "Nha si ngay mai luc 15:30" and timers like "hengio 10" or "hen gio 1 gio 30 phut" work in both languages,
  including accentless Vietnamese even when the interface is in English without a Vietnamese keyboard layout.
- A button in the corner shows the desktop, and a second click brings your windows back. Turn on "Show desktop" under Settings → Bar →
  Islands. It can be dragged along the bar like the others, and respects "Lock dock layout".
- Win and Alt+Tab can open WinDrift in full-screen games too, releasing the cursor when switching out of a game. They follow what you
  chose under Settings → Shortcuts.
- Win+N opens the notifications, Win+Ctrl+V the volume of each app, and Ctrl+Esc opens Start.
- The clipboard list has a button that clears everything you did not keep, and buttons to copy, keep and delete on the chosen row.
- The limits of Claude can come from the Claude app, without Claude Code, alongside Antigravity limits. Choose it under Settings → AI
  limits.
- A click on the cover or the title of a song opens its player.
- Alt+Tab shows a picture of minimized windows and centers a short last row.
- Your own events count down in the pill, not only those from calendar links.
- The list of Wi-Fi networks has a button to look again.
- Every download comes with a SHA-256 checksum and a proof that it was built from the public code.

### Better

- Keeps all WinDrift customizations with full priority: Windows 11 25H2-style Start menu (Category, Grid and List views with a smooth
  category modal), Antigravity AI limits, Lock dock layout, Jump Lists and status icon menus, the 17-item Win+X menu, Windows
  notification sound chime without double-ringing, split-privilege global shortcuts for administrator apps, and Alt+Tab hover highlight
  that never shifts keyboard selection until you click.
- The settings stay open next to other windows, so you can look something up while you change them.
- Login codes from notifications are not written to the disk, unless you keep one. Those that older versions kept there are removed.
- Notifications are read only while something shows them, and only when there are new ones.
- The bars of the player follow the music, also when it is quiet or plays on another output.
- Live wallpapers keep moving while a panel is open.
- Panels leave the disks and the power settings alone until something shows them, so they open faster.
- Search finds names with more accents without typing them, and knows more kinds of web addresses.
- Chinese, Japanese and Korean text is drawn inside the field while you compose it.
- Removing WinDrift leaves nothing behind that it added elsewhere, including the elevated shortcut helper task.

### Fixed

- Vietnamese 4-digit codes that look like a year (such as "Mã xác minh là 2024", "Mã: 2024" and "Ma xac thuc la 2025") are found.
- Screenshot detection (Win+Shift+S) forwards properly from the elevated shortcut helper in deaf mode, and focusing windows keeps
  synchronous foreground activation alongside the helper.
- Clearing notifications no longer queries Windows twice or risks hiding brand-new notifications that arrive right after clearing.
- Explorer restart rebroadcasting only runs once WinDrift owns the tray window, so background icons come back cleanly.
- The Start menu of Windows should no longer open together with ours. That happened with games like Counter-Strike 2, on a busy PC, and
  next to PowerToys.
- Start opens only when Win was pressed alone, not after a longer shortcut.
- The taskbar of Windows hides also when WinDrift starts before it, and reserved bar space keeps windows ending where it begins.
- The bar stays while the menu of an icon in the background is open. Their menus open next to them, and a double click reaches them.
- WinDrift joins WPA3 and older WPA networks, and keeps a saved network when joining fails.
- The brightness of a laptop screen is right on battery, and quick settings notice the charger and waking up.
- Previews of windows come back after the graphics driver was reset.
- A window closed in Alt+Tab no longer leaves a gap, and "Draw on it" opens the picture in newer versions of the Snipping Tool.
- Space on a button no longer types a space into the search field as well.
- The pill names only programs that really use the microphone.
- The limits of Codex come from the newest session of the account you use.
- Events that repeat once a quarter, every two weeks or on extra dates show on the right days.
- The calculator reads 5,000 as five thousand, a price is no longer taken for a time, and telephone numbers are not taken for codes.
- A copy of more than 500 files is kept whole, "Run as administrator" keeps shortcut arguments, and Steam games appear in Start once.

WinDrift 0.6.0 is derived from Smooth v0.6.0 (f8599a8). Thank you to the Smooth contributors for the upstream 0.6.0 release.

## 0.5.0

### New

- Icons of programs in the background can be pinned to the bar. Choose "Pin icons" in quick settings, or go to Settings → Bar → Tray
  icons.
- With a bar on every screen, each can show only the apps that have a window there. It is "Open apps" under Settings → Bar.
- Panels can float beside the bar, so nothing on it moves when they open. Turn on "Floating panels" under Settings → Bar.
- The preview of a player has buttons for previous, pause and next, and they reach that player and no other.
- The volume of each app is one click away: the arrow next to the volume in quick settings.
- The size of the app icons on the bar can be chosen, from 16 to 32 pixels.
- A middle click can close an app instead of opening a new window. There is a switch for it under Settings → Bar.
- The disk island can show how busy the disk is instead of the free space.
- The accent can be the one of Windows. That also follows programs with moving wallpapers when they set it.
- The brightness of a screen that shows HDR can be changed.

### Better

- Search finds files on all disks when Windows is set to index them.
- New programs show up in Start within seconds, and uninstalled ones leave it.
- A click on a notification opens what it is about when the program says where that is.
- The bar steps aside for more games, not only those from Steam.
- Another tab or another page of the settings changes only what is new, and the rest no longer blinks. Changing a colour or a size no
  longer takes you back to the top of the page.
- Icons in the notification area are sharp.
- A picture of the wallpaper stands in for the glass on Windows 10, and the icons there are no longer empty boxes. Smooth is still made
  for Windows 11.

### Fixed

- SourceTree and other programs that show their progress on the taskbar no longer crash at their start.
- Menus of icons in the background stay open, and the bar no longer covers their last entries.
- Pinned profiles of Chrome and Brave have their own icon, open, and keep their windows to themselves.
- The bar comes back over maximized windows that draw their own title bar.
- Programs that dim the screen or draw on it no longer make the bar go away.
- Alt+Tab goes to the previous window even when the pointer lies over another one.
- Turning off the bar on other screens no longer crashes Smooth when the settings are open on one of them.
- A laptop beside a bigger screen has its brightness back, and a screen that cannot be dimmed no longer dims another one.
- Events made in other time zones show at the right time. Events on weekdays stay away from the weekend, and those that give their length
  have one.
- "timer 1.5h" runs for an hour and a half, not for fifteen hours.
- A screenshot flies into the pill once, not twice.
- The preview of a colour stays in sight while you pick it.

Most of this was made by people who joined in since the last version. Thank you @yanexx01, @W4L0KI, @marotherwise, @ardakrt, @till-tus,
@AetherLapse, @usopp-sama, @VitorAf0nso, @desmonub, @juminai, @MihCWats, @samu-el, @Kukzze, @yrCodem, @uqruu8, @arex6240,
@Jnyananjan, @dlndaii, @n3vzery, @electr0x0 and everyone who wrote down what went wrong!

## 0.4.1

### Fixed

- Maximized windows end where the bar begins. The space for the bar was not kept before, so it covered their edge.
- Pinned programs like Steam and Proton VPN have their icon back, and open with a click.
- Icons of programs in the background stay in the list. Some of them, Proton VPN for one, were gone after a moment.
- Windows of programs that run as administrator come back when you click them on the bar.
- Pins keep the order they have on the Windows taskbar, also when some of the programs are open already.
- Smooth no longer closes right after its start on some versions of Windows when there are a few notifications.
- The bar no longer waits for the Windows taskbar to answer. That could make it hang, most of all on older versions of Windows 11.
- Events that repeat every month show all their dates, and "the second Tuesday" or "the last working day" are understood.

### Better

- Win+B goes to the icons of programs in the background. The arrow keys move between them, and Shift+F10 or the menu key opens their
  menu.

Most of this comes from people who found the cause or sent the fix. Thank you @sakazux, @sh-ayu, @pyrosensei, @pabloescobar-reborn,
@sivasaiboggu and @MortezaFp!

## 0.4.0

### New

- Win+V opens what you copied: texts, links, colours, files, and pictures large enough to see. Type to search, and Enter puts it
  right where you were typing. What you need often can be kept for good.
- A screenshot flies into the pill and waits there for a few seconds. Drag it into a chat or a folder, or point at it for a closer
  look and draw on it. It goes away by itself and stays in the list. If you would rather not see it, there is a switch under
  *Settings → Notifications*.
- Everything in the list can be dragged out into any program.

### Better

- The bar no longer comes out over a game or a video in full screen when the pointer gets to the edge of the screen.

## 0.3.1

### Better

- A program started from Start, from search or from the bar has the keyboard at once. Before, you often had to click into it first,
  most of all with browsers.

## 0.3.0

### New

- The menu of an app in Start and in search opens the location of its file, and uninstalls it after a question. Apps from the Store
  also have a way to their settings there.
- The menu of an app on the bar opens the location of its file too.

### Better

- Menus over a panel are frosted, so that the text under them no longer shines through.

## 0.2.0

The first version to download, and the first that can replace itself with the next one.

### New

- Smooth looks for new versions. The pill says when there is one, a click shows what is new, and one more click brings it. If the
  new version does not start, the old one takes its place again.
- Windows can be moved by dragging their preview out of the bar, also to another screen.
- The agents of T3 Code can speak up in the pill when they need an answer. It is off until you switch it on under Notifications.
- Apps found by searching can be pinned to Start.

### Better

- Alt+Tab lays windows out wider than tall, so two or three of them are next to each other.
- A bar that hides comes back faster, and spreads out from where the pointer is.
- AI limits take less room: small rings on the bar, everything else after a click.
