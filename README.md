<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="96" height="96" alt="TailPilot icon" />

# TailPilot

**A client app for TailRemote hosts**

See the computers on your tailnet in one list and open their remote screen in an app window instead of a browser tab.

[![CI](https://github.com/banb3515/tailpilot/actions/workflows/ci.yml/badge.svg)](https://github.com/banb3515/tailpilot/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/banb3515/tailpilot?include_prereleases&label=release)](https://github.com/banb3515/tailpilot/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
[![Platforms](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Android-lightgrey)](#supported-platforms)

**English** · [한국어](README.ko.md)

[Download](https://github.com/banb3515/tailpilot/releases) · [Install](#install) · [Usage](#usage) · [How it works](#how-it-works) · [FAQ](#faq) · [Build from source](#build-from-source)

<img src="docs/screenshots/launcher-light-en.png" width="820" alt="TailPilot launcher: Tailscale status line, the list of devices you can connect to, and the state of TailRemote on this device" />

</div>

> [!IMPORTANT]
> - TailPilot is an **unofficial** project. It is not affiliated with or endorsed by [TailRemote](https://github.com/LewisOrton/tailremote) or [Tailscale](https://tailscale.com).
> - The computer you want to control must have **TailRemote installed and running**. TailPilot is only the connecting side (the client).
> - Computers on your tailnet that run TailRemote appear in the list **automatically** (on Android you add one device first).
> - The remote screen itself is TailRemote's own viewer. Each host serves that page, and TailPilot opens it unchanged in an app window.

## Screenshots

All screenshots were taken in a desktop browser with the development mock data, in version 0.1.1. The remote-control screen belongs to TailRemote, so it is not shown here.

| Dark theme | Account switch |
| --- | --- |
| <img src="docs/screenshots/launcher-dark-en.png" width="380" alt="Launcher in the dark theme" /> | <img src="docs/screenshots/account-menu-en.png" width="380" alt="Tailscale account menu" /> |

| First-run guide | Android |
| --- | --- |
| <img src="docs/screenshots/setup-guide-en.png" width="380" alt="Permission and setup guide shown on first run" /> | <img src="docs/screenshots/launcher-android-en.png" width="200" alt="Launcher on Android" /> |

| Settings (Windows) |
| --- |
| <img src="docs/screenshots/settings-windows-en.png" width="380" alt="Permissions and setup on Windows, with the switches for swapping Ctrl and Cmd and for switching the Mac's input language with Caps Lock" /> |

## Features

- **Device list.** Finds the computers connected through Tailscale that run TailRemote and groups them as Available, Needs code, Checking and Offline, with latency and network path (direct, relay, LAN).
- **Same-network search (optional).** On desktop, TailPilot can also find TailRemote hosts on the same Wi-Fi or Ethernet. It only runs after you turn it on.
- **Add by address.** Enter a device name, `desk.tail1234.ts.net`, `192.168.0.10` or a share URL (`http://192.168.0.10:7444/t/ABC123`). You can give a device a display name.
- **Tailscale status line.** Shows whether Tailscale on this device is connected and offers the one thing you can do next, such as Connect when it is off or Open Tailscale when Tailscale is not running. On desktop you can also switch Tailscale accounts here. On Android the state is a guess based on whether a VPN is on, and connecting is a request to the Tailscale app.
- **Start TailRemote on this computer.** If the TailRemote host installed on this computer is not running, you can start it from the launcher, and TailPilot shows the problems the host reports, such as a missing Screen Recording permission on macOS (macOS, Windows). TailPilot can confirm that TailRemote is ready only while Tailscale is connected; otherwise it just says Running.
- **First-run guide.** Before the system asks for a permission, TailPilot explains what it is for and where to change it, per OS. You can reopen it from "Permissions & setup".
- **Viewer windows.** On desktop each device (or each display you pick) gets its own window. Clipboard, fullscreen and file downloads are connected to the OS, and the list shows the connection state with codec, resolution and fps. New windows open maximized; under "Permissions & setup" you can choose between fullscreen, maximized and a window. If the page of a remote screen dies or never loads, the list marks that device as Connection failed within about 20 seconds.
- **Your own shortcuts between a Mac and Windows.** ⌘V pressed on a Mac reaches a remote Windows or Linux computer as Ctrl+V, and Ctrl+V pressed on Windows reaches a remote Mac as ⌘V ("Swap Ctrl and Cmd" under "Permissions & setup", on by default). The swapping is done by TailRemote's own viewer; TailPilot turns it on. Confirmed with copy and paste between a Mac and a Windows PC, in both directions.
- **Caps Lock for the Mac's input language.** When you control a Mac from Windows, Caps Lock or the Han/Eng key switches the Mac's input language, whatever its shortcut settings are, while TailPilot is running on that Mac too (on by default on both sides). The switching itself was tested on a Mac; the whole way from a Windows PC has not been confirmed yet.
- **Sending files.** TailRemote's viewer takes a copied file through this computer's own paste shortcut (⌘V on a Mac, Ctrl+V on Windows), and takes files and folders dropped on the remote screen. On desktop TailPilot leaves both paths open to it, and lets you paste folders as well. Pasting copied files and folders between a Mac and a real Windows PC works in both directions, Korean file names from a Mac included; dropping files has not been confirmed yet.
- **A way out of fullscreen on Windows.** Ctrl+Alt+Enter turns fullscreen on and off for a remote screen window, a hint shows that shortcut for a few seconds whenever a window enters fullscreen, the tray menu has "Exit full screen", and a window whose page fails leaves fullscreen by itself. The shortcut works on a real PC; the hint, the tray menu entry and the failing page have not been checked there.
- **Stays running in the background.** Closing the last window does not quit TailPilot. On macOS it stays in the Dock, and clicking the Dock icon brings back the remote screen you were using, or the launcher if no window is open; on Windows it stays as an icon in the notification area (tray). Quit with ⌘Q or the Dock menu on macOS, and with Quit in the tray menu on Windows.
- **Quick connect without the launcher.** The devices you can connect to right now are listed in the Dock menu on macOS (right-click the Dock icon), in the tray menu and the taskbar Jump List on Windows, and in the app icon's long-press menu and the home screen widget on Android. Choosing one opens its remote screen directly.
- **Picture-in-picture on Android.** When you leave the app during a remote session, the remote screen stays in a small window. You can turn this off under "Permissions & setup".
- **Home screen widget on Android.** Shows whether Tailscale is connected and the devices you can connect to right now. Tap a device to open its remote screen. Each device carries an icon for its OS (macOS, Windows, Linux), and the layout adapts to the size you give the widget. When Tailscale is off, the widget's Connect button asks the Tailscale app to turn it on.
- **Light and dark theme.** Follows the system setting.
- **Korean and English.** Korean when the system language is Korean, English otherwise.
- **Upstream compatibility tracking.** A daily GitHub Actions workflow checks whether a new TailRemote release changed anything TailPilot relies on.

## Supported platforms

| | macOS | Windows | Android |
| --- | --- | --- | --- |
| Target | macOS 13 or later, Apple silicon | Windows 11 (x64) | Android 7.0 or later, arm64 |
| Package | `.dmg` | Installer (`.exe`) | `.apk` |
| Finds Tailscale devices | Yes | Yes | Through one saved Tailscale device |
| Same-network search | Yes (optional) | Yes (optional) | No |
| Connect Tailscale | Yes | Yes | Asks the Tailscale app |
| Switch Tailscale account | Yes | Yes | No (use the Tailscale app) |
| Start TailRemote on this device | Yes | Yes | No (there is no Android host) |
| Viewer | One window per device | One window per device | One screen, shared with the list |
| Fullscreen | Window fullscreen (off by default) | Window fullscreen (off by default) | Hides the system bars |
| Fullscreen shortcut | No (use the title bar at the top edge) | Ctrl+Alt+Enter | No |
| Swap Ctrl and Cmd | Yes (on by default) | Yes (on by default) | No |
| Caps Lock for a remote Mac's input language | No | Yes (on by default) | No |
| Sending files | Paste, drag and drop (drop not yet confirmed) | Paste, drag and drop (drop not yet confirmed) | No |
| File downloads | Downloads folder | Downloads folder | System download manager |
| After the last window closes | Stays in the Dock | Stays in the tray | Not applicable |
| Quick connect menu | Dock menu | Tray menu, taskbar Jump List | App icon long-press (up to 4 devices), home screen widget (up to 10) |
| Picture-in-picture | No | No | Yes (Android 8.0 or later) |
| Home screen widget | No | No | Yes (adding it from inside the app needs Android 8.0 or later) |

There is no Linux or iOS app. The controlled side (the TailRemote host) can be macOS, Windows or Linux.

### Project status

This is an early version (0.1.1). The code is covered by automated tests (Rust, TypeScript, Kotlin), but only part of it has been checked on real devices so far. For 0.1.1, that is one Android phone, one Mac and one Windows 11 PC, all with test builds; the lists below say what was tried on each.

- **macOS**: an app built from this repository and installed starts and finds devices. In test builds, a viewer window opened in fullscreen, left it for a normal window and entered it again, the app stayed in the Dock after its last window closed, and a device picked from the Dock menu opened its viewer on its own. Opening the `.dmg` by hand has not been checked. For 0.1.1, a real remote screen window of a test build was measured on a Mac against a stand-in page that uses the key and paste rules of TailRemote v2.4.0, without a real host: the swap setting was in place before the page's first script ran; ⌘V with one or two copied files gave the page a paste event carrying the files inside the 80 ms the viewer waits, in 75 of 75 presses (1 to 67 ms), in a window and in fullscreen; ⌘W, ⌘Q, ⌘H and ⌘M went to the page and did not act on TailPilot; a healthy fullscreen window left alone for 50 seconds stayed fullscreen and connected; and a page that stopped answering was marked Connection failed and taken out of fullscreen about 17 seconds later. In another test build, against stand-in hosts, 32 connections that failed in different ways never put a remote screen window on the screen and showed their reason in the list, and the window of a healthy host appeared within 0.1 seconds and took keys without a click. With an installed test build and a real Windows PC as the host, the remote screen, ⌘C and ⌘V, and pasting files and folders copied in Finder work. A remote screen opens maximized without a visible jump. Not checked on a Mac: a real drag from Finder.
- **Android**: checked on a Galaxy phone (Android 17) against a real TailRemote host over Tailscale: finding devices through one saved device, the remote screen with a live picture, Back, picture-in-picture on Home and Recents, and connecting through an app shortcut. Failed connections were checked on that phone with screen recordings, against a stand-in host that was off, broke off the page, sent nothing or never answered (given up after 20 seconds): the browser's error page was never on screen. Connecting with Tailscale off shows the reason in the list. File downloads and fullscreen were checked on an emulator (Android 16) only. Closing the picture-in-picture window by hand and Android 7 to 11 have not been checked. The home screen widget was checked on that phone in dark mode with two devices: several sizes from 2×1 up to the unfolded screen, the OS icons, the look with Tailscale off, refreshing without the app running, checking again by itself when Tailscale turns on, and tapping a device to open its remote screen. Light mode, more than two devices, long names and large text were checked with rendered images only, and the re-check after a reboot has not been tried.
- **Windows**: the app compiles and passes its unit tests on GitHub Actions. 0.1.0 was installed on a real Windows 11 PC, where the device list appeared but the page of the remote screen crashed when connecting to a Mac host. A test build of 0.1.1 installed on that PC shows the remote screen of a Mac in a maximized window, enters and leaves fullscreen with Ctrl+Alt+Enter, and shows a notice instead of an error page when Tailscale is off. The hint for that shortcut, "Exit full screen" in the tray menu, closing a window whose page has died, the tray icon and the taskbar Jump List have not been confirmed on a real PC.
- **Keys and files**: from a Mac to a real Windows PC, copying and pasting with ⌘C and ⌘V and pasting copied files and folders work, and Korean file names arrive intact. From Windows to a Mac, copying and pasting with Ctrl+C and Ctrl+V and pasting copied files and folders work too. Caps Lock from a real Windows PC and drag and drop on any OS have not been confirmed yet.
- **Buttons that change the system** (Tailscale Connect and account switch, TailRemote Start) have only been exercised against fakes in the automated tests.
- **Text layout**: the line-wrapping fix for the paragraphs of the guide and the settings was measured in desktop Chrome only.

If you run into a problem, please open an [issue](https://github.com/banb3515/tailpilot/issues).

## Requirements

- **The computer you control**: a [TailRemote](https://github.com/LewisOrton/tailremote) host, installed and running. What TailPilot relies on was checked against the source of TailRemote v2.5.0 (`testedTag` in [`upstream/contract.json`](upstream/contract.json)).
- **A way to reach it** (one of):
  - **Tailscale**: both devices are on the same tailnet, and the tailnet has MagicDNS and HTTPS certificates enabled. The address is `https://<full MagicDNS name>:7443`.
  - **LAN / VPN**: turn on LAN / VPN mode in TailRemote. The address is `http://<IP>:7444`, and the first connection needs the code shown by the host. This is unencrypted HTTP, so use it only on networks you trust.
- **The device running TailPilot**: the Tailscale app, if you connect through Tailscale. Without it you can still connect to devices you add yourself and devices found on the same network.

## Install

Download from the [releases page](https://github.com/banb3515/tailpilot/releases).

The packages are not notarized by Apple or code-signed for Windows, and the Android APK does not come from the Play Store, so the OS blocks them the first time. Open them as described below. First make sure the file came from this repository's releases.

### macOS

1. Open the `.dmg` and drag TailPilot to the Applications folder.
2. Open TailPilot. macOS warns that the app is from an unknown developer and does not open it. Close the warning.
3. Choose Apple menu > **System Settings** > **Privacy & Security**, go to **Security** and click **Open Anyway**. The button is available for about an hour after you try to open the app.
4. Enter your login password. From then on the app opens normally.

The labels follow Apple's guide [Open a Mac app from an unknown developer](https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unknown-developer-mh40616/mac).

If **Open Anyway** never appears and the app does not open at all, you can remove the quarantine mark that the download put on the file. This is not a procedure Apple documents.

```sh
xattr -dr com.apple.quarantine /Applications/TailPilot.app
```

There is no build for Intel Macs.

### Windows

1. Run the installer (`.exe`).
2. Microsoft Defender SmartScreen shows a **Windows protected your PC** warning because the app is unsigned. Click **More info**, then **Run anyway**.

On a PC where **Smart App Control** is on, unsigned apps can be blocked. Microsoft states that [there is no way to bypass this protection for individual apps](https://support.microsoft.com/en-us/topic/what-is-smart-app-control-285ea03d-fa88-4d56-882e-6698afdb7003). In that case the only way to use TailPilot is to turn it off in **Windows Security** > **App & browser control** > **Smart App Control settings**, which also removes that protection for every other app. Do so only if you accept that.

### Android

The APK is for arm64 devices. If no APK is attached to the release, [build it from source](#android-apk).

1. **Galaxy**: turn off **Settings** > **Security and privacy** > **Auto Blocker** for the moment. While it is on, apps from outside the Play Store and Galaxy Store cannot be installed. The menu location can differ slightly between One UI versions.
2. Open the APK file. If the app you opened it with (a browser or a file manager) is not allowed to install apps, follow the prompt to Settings and allow it. On a Galaxy the setting is under **Settings** > **Security and privacy** > **More security settings** > **Install unknown apps**.
3. Play Protect may recommend scanning the app or show a warning. Read it and continue the installation.
4. When the installation is done, turn **Auto Blocker** back on.

The APK is signed with the debug key of the computer that built it. An APK built on another computer cannot be installed over an existing one. In that case uninstall the app first, which also removes the saved device list.

The app requests two Android permissions, `INTERNET` and `ACCESS_NETWORK_STATE`. Both are granted at install time without a prompt. The home screen widget needs no other permission.

## Usage

1. Start TailRemote on the computer you want to control. To connect through Tailscale, both devices must be logged in to the same tailnet.
2. Open TailPilot. The "Before you start" guide appears once on first run. You can close it and keep using the app.
3. Click **Connect** on a device in the list to open its remote screen. The list refreshes every 10 seconds while the window is visible.
4. If a device is missing, click **Add device** and enter its name, address or share URL.
5. The `⋯` menu of a device offers Choose display, Rename, Copy address, Remove from list and Disconnect.

Good to know:

- **A device shown as "Asks for a code"** is a LAN / VPN-mode host. TailRemote's page asks for the code when you connect. If you added the device with a share URL that contains the code, that code is used for the first connection. After that the cookie set by the host remembers it.
- **On Android** the Tailscale device list cannot be read directly. Add one Tailscale device by its full name (for example `desk.tail1234.ts.net`), and the rest are found through it (TailRemote v2.4.0 or later).
- **A new device found only by same-network search** asks for a confirmation with its name and address before the first connection.
- Desktop shortcuts: Refresh `⌘R` / `Ctrl+R`, Add device `⌘N` / `Ctrl+N`.
- On Android, Back returns from the remote screen to the list, and on the list it closes an open dialog or menu first.
- **When a connection fails.** Clicking **Connect** shows Connecting on that row while TailPilot first checks that the computer you want to control answers. If it does not, TailPilot does not go to the remote screen. A notice stays at the top of the list with the cause (Tailscale not connected, address not found, no answer, not TailRemote, or the screen could not be loaded) and what to do. It usually appears within a few seconds, and within about 10 at most. **Try again** in the notice reconnects and **Close** removes it. The row is marked Connection failed, and Clear connection failure in the `⋯` menu removes the mark too. If the computer answers but its remote screen page never arrives, TailPilot gives up after 20 seconds at the latest and the list shows the same kind of notice. On Android a "Connecting to …" screen covers the app until the remote screen is up or the list is back, and **Cancel** or Back stops the attempt. This is built to keep the web engine's own error page (such as "Webpage not available") out of sight.
- **Maximized and fullscreen windows.** A remote screen opens in a maximized window: it fills the screen and keeps the title bar and the menu bar (the taskbar on Windows). To open remote screens in fullscreen or in a normal window instead, choose "Open in fullscreen" or "Open in a window" under "Permissions & setup". To leave fullscreen on a Mac, use the remote screen's own fullscreen control, or move the pointer to the top edge and click the green button.
- **Leaving fullscreen on Windows.** Press Ctrl+Alt+Enter; the same keys enter fullscreen again. The shortcut is shown at the top of the screen for about four seconds whenever a window enters fullscreen, and it is not sent to the remote computer. On keyboards with an AltGr key (German, French and others), press it with the left Alt key. If the page is dead, the shortcut is gone with it: TailPilot closes that window within about 20 seconds, and before that you can press the Windows key and choose "Exit full screen" from the menu of the TailPilot tray icon. The shortcut has been confirmed on a real PC; what happens with a dead page has not.
- **A remote screen that died.** On desktop, TailPilot asks every open remote screen window every 5 seconds whether its page is still there. When three questions in a row go unanswered (15 to 20 seconds), what happens depends on the system. On a Mac the row of that device shows Connection failed and Show window, and a fullscreen window goes back to a normal window. The window is not closed, and the row returns to its last state if the page answers again. On Windows the web engine draws its own error page in a dead window, so TailPilot closes the window and the list shows a notice. The Mac behaviour was seen in a test build with a stand-in page that stopped answering; not yet with a real remote screen, and not on Windows.
- **Connecting without the launcher.** Right-click the TailPilot icon in the Dock (macOS), or the tray icon or the taskbar button (Windows), and pick a device. Up to 10 available devices are listed. Devices that ask for a code, and devices found only by same-network search that you have not connected to yet, are not listed there; connect to them once from the launcher. On Android, long-press the app icon; up to four devices are listed (Android 7.1 or later).
- **Back to the launcher on macOS.** While a remote screen is open, clicking the Dock icon returns to the window you used last and does not open the launcher. To open the launcher, right-click the Dock icon and choose "Open TailPilot".
- **Closing the window does not quit the app.** Quit with ⌘Q or the Dock menu on macOS, and with Quit in the tray menu on Windows. While a remote screen has the keyboard, ⌘Q is sent to the remote computer instead (see Known limits). On Windows the taskbar button only exists while a window is open; with every window closed, use the tray icon, or pin TailPilot to the taskbar to keep its Jump List.
- **Shortcuts between a Mac and Windows.** With "Swap Ctrl and Cmd" on (the default), ⌘ shortcuts pressed on a Mac reach a remote Windows or Linux computer as Ctrl shortcuts, and Ctrl shortcuts pressed on Windows reach a remote Mac as ⌘ shortcuts. Mac to Mac and Windows to Windows stay as they are. To change it for one window only, use "Swap Ctrl / Cmd" in the panel of the remote screen itself; the window goes back to the setting the next time it is opened.
- **Switching a Mac's input language from Windows.** With "Switch the Mac's input language with Caps Lock" on (the default), Caps Lock or the Han/Eng key pressed on the remote screen of a Mac sends Control+Space to it. Keep TailPilot running on that Mac: while the Mac is controlled, it takes Control+Space and switches to the input source used before ("Switch input language while this Mac is controlled" there, on by default). Without TailPilot on the Mac, "Select the previous input source" (⌃Space) has to be turned on there, under System Settings > Keyboard > Keyboard Shortcuts > Input Sources. The whole way from a Windows PC has not been confirmed yet.
- **Sending files.** Copy a file or a folder on this computer, click the remote screen and press this computer's own paste shortcut (⌘V on a Mac, Ctrl+V on Windows). A short note at the top of the screen appears while it is sent and when it is done. Drag large files and large folders onto the remote screen window instead; there you can keep using the remote screen, and TailRemote's viewer shows progress and lets you cancel. Pasting files and folders has been confirmed from a Mac to a Windows PC and back; dropping them onto the window has not.
- **Picture-in-picture on Android.** Leaving the app during a remote session (Home, Recents) keeps the remote screen in a small window, and opening the app again brings it back to full size. Closing the small window is meant to end the connection. Turn it on or off with "Keep watching in a small window (PiP)" under "Permissions & setup" (on by default, Android 8.0 or later).
- **Home screen widget on Android.** Under "Permissions & setup", press "Add widget to Home screen" and confirm on the Home screen (Android 8.0 or later). You can also touch and hold an empty spot on the Home screen and pick "Quick connect" under TailPilot in the widget list. Tap a device to open its remote screen; up to 10 devices are listed, by the same rules as the app icon's menu. The arrow at the top right checks the devices again without opening the app, and the widget re-checks by itself every 30 minutes. When the list is old or could not be checked again, the time of the last check appears next to the arrow. While the widget shows Tailscale as off, it is also meant to re-check when Tailscale comes up, including after a reboot; that has not been run on a phone. The widget can be made smaller and shows less as it shrinks.

### Known limits

- **Key settings apply to new windows.** "Swap Ctrl and Cmd" and the Caps Lock setting are read when a remote screen window is opened. A window that is already open keeps its behaviour, even after a reload. On a Mac that is being controlled, "Switch input language while this Mac is controlled" takes effect at once.
- **The swap exchanges the two keys as a whole.** It is not a table of shortcuts. From Windows to a Mac every Ctrl combination is sent as a ⌘ combination, so Ctrl+Q arrives as ⌘Q (quit) and Ctrl+Space as ⌘Space (Spotlight, unless you changed it). To send a real Control+C to a terminal on the Mac, turn "Swap Ctrl / Cmd" off for a moment in the panel of the remote screen.
- **⌘W, ⌘Q, ⌘H and ⌘M on a Mac.** While the remote screen has the keyboard, these keys go to the remote computer and do not close, quit, hide or minimize TailPilot. TailRemote's viewer takes them, with the swap on or off (measured on a Mac with a stand-in page). With the swap on they are meant to arrive as Ctrl+W, Ctrl+Q, Ctrl+H and Ctrl+M; that has not been confirmed on a remote computer. To quit or hide TailPilot itself, use the Dock menu, or click the launcher window first.
- **The swap needs TailRemote 2.3.0 or later** on the computer you control. With an older host nothing changes.
- **The Caps Lock setting is on by default, even if you do not type Korean.** While it is on, Caps Lock cannot be sent to a Mac from Windows (type capitals with Shift), and the Caps Lock light on your PC still changes. If TailPilot is not running on the Mac and the ⌃Space shortcut is off there, Control+Space goes to the app in front. Turn the setting off to send Caps Lock as it is.
- **Control+Space on a Mac that is being controlled.** TailPilot takes it only while someone is connected and macOS does not use it itself, so an editor on that Mac does not get Control+Space (code completion, for example) during that time. Turn the setting off on the Mac to keep it.
- **A switch to Korean sometimes does not take.** The menu bar shows Korean but Latin letters still come out. In our test this happened in 20 of 240 switches made in quick succession, and never when switching back to English. Press the key twice more, or click into the field again.
- **Pasting a file or a folder** between a Mac and Windows or Linux needs **Swap Ctrl and Cmd** turned on; with it off the file reaches the other computer's clipboard, but the paste shortcut arrives as a different key (⌘V becomes Win+V). While it is sent, all keyboard and mouse input waits and is delivered afterwards, and it is cancelled if the remote screen window loses focus. Keep the window in front until the file arrives. The viewer also waits only 80 ms for the file after the key press; on the Mac we measured, the first paste in a newly opened window took up to 67 ms and later ones 1 to 18 ms. If a copied file does not arrive, press the shortcut again. These are limits of TailRemote's viewer. A folder is sent again each time you paste it, even if nothing in it changed. On a Mac, hidden files (names that start with a dot) and symbolic links inside a folder are left out, and the same goes for a drop.
- **A drop the viewer does not take.** A web link dragged from another app onto the remote screen window may open in your default browser. The window stays on the page of its host.
- **Files cannot be sent from Android.**
- **Ctrl+Alt+Enter belongs to TailPilot on Windows.** It cannot be sent to a program on the remote computer through TailPilot. macOS has no such shortcut; move the pointer to the top edge for the title bar.
- **A page that is slow to answer.** On a Mac, a live remote screen whose page does not answer for 15 to 20 seconds is shown as Connection failed and taken out of fullscreen. The row comes back by itself; fullscreen you have to enter again. On Windows that window is closed, and you have to connect again.
- **The widget does not see Tailscale going down.** Android does not tell it, so after you turn Tailscale off outside the widget it keeps showing Tailscale as connected, with the previous list, until the next update (up to 30 minutes) or until you tap the refresh arrow. Switching from another VPN to Tailscale is also picked up at the next update.
- **After "Force stop"**, Android greys the widget out until TailPilot is opened once.

## Permissions

"Permissions & setup" in the app shows the same items with their current state. Where the system does not tell an app whether something is allowed, TailPilot says "Can't tell" instead of guessing.

### macOS

| Item | What it is for | When the system asks | Where to change it later |
| --- | --- | --- | --- |
| Connect Tailscale | Tailscale-mode hosts are visible only while this device is connected to your tailnet | It does not ask. Turn the connection on in the Tailscale app | The Tailscale app |
| Find devices on this network (optional) | Finds hosts on the same Wi-Fi or Ethernet automatically. Not needed for Tailscale connections | When you click "Ask to allow" in the guide. Choose Allow | System Settings > Privacy & Security > Local Network |
| File downloads | Files you receive from a host are saved to your Downloads folder | It may ask the first time you receive a file | System Settings > Privacy & Security > Files & Folders > TailPilot > Downloads |
| Paste | TailPilot reads the clipboard when you paste text copied on this Mac into the remote screen | It may ask when TailPilot reads the clipboard | System Settings > Privacy & Security > Paste from Other Apps |

### Windows

| Item | What it is for | When the system asks | Where to change it later |
| --- | --- | --- | --- |
| Connect Tailscale | Tailscale-mode hosts are visible only while this device is connected to your tailnet | It does not ask. Turn the connection on in the Tailscale app | The Tailscale app |
| Find devices on this network (optional) | To find hosts on the same network automatically, Windows Firewall must allow TailPilot. Not needed for Tailscale connections | After you click "Start searching" in the guide. When the Windows Security prompt appears, choose Allow (or Allow access) | Windows Security > Firewall & network protection > Allow an app through firewall > Change settings |

When you start TailRemote on this computer from TailPilot, Windows may ask for administrator approval. The request comes from TailRemote.

### Android

- **Tailscale**: open the Tailscale app, sign in with the same account and turn the connection on. A key (VPN) icon appears in the status bar. "Open VPN settings" in the guide opens the system VPN settings.
- **LAN / VPN-mode hosts** are added by address or share URL while on the same Wi-Fi. No permission is needed. They do not load over mobile data.
- Accounts are switched inside the Tailscale app.

### Settings

"Permissions & setup" also holds the app's settings. Each one is shown only on the platforms where it does something, and none of them is part of the first-run guide.

| Setting | Shown on | Default | What it does |
| --- | --- | --- | --- |
| Remote screen window | macOS, Windows | "Open maximized" | How a new remote screen window opens |
| Swap Ctrl and Cmd | macOS, Windows | On | Sends ⌘ shortcuts as Ctrl shortcuts, and Ctrl shortcuts as ⌘ shortcuts, between a Mac and Windows or Linux |
| Switch the Mac's input language with Caps Lock | Windows | On | Caps Lock or the Han/Eng key sends Control+Space to a remote Mac |
| Switch input language while this Mac is controlled | macOS | On | While this Mac is controlled, Control+Space switches its input language, even if the macOS shortcut is off |
| Keep watching in a small window (PiP) | Android | On | Keeps the remote screen in a small window when you leave the app |
| Home screen widget | Android | — | A button that asks the Home screen to add the widget |

The first three apply to remote screen windows you open afterwards. Same-network search is turned on from the "Find devices on this network" item in the tables above.

## How it works

TailRemote's remote screen (the viewer) is a web page that every host serves itself, matching its own version. TailPilot opens that page as the top-level document of an app window and injects a small script ([`shim/viewer-shim.js`](shim/viewer-shim.js)) that connects clipboard, fullscreen and connection state to the native side. On Windows two smaller scripts follow it: [`shim/fullscreen-shortcut.js`](shim/fullscreen-shortcut.js) for the fullscreen shortcut and, while that setting is on, [`shim/key-remap.js`](shim/key-remap.js) for the Caps Lock key. The device list is TailPilot's own: it sends `GET /api/device` to the devices reported by Tailscale and to the ones found on the same network, to check that they are TailRemote hosts.

```mermaid
flowchart LR
  subgraph app["TailPilot (this device)"]
    ui["Launcher<br/>device list"]
    shell["App shell<br/>Tauri"]
    core["tailpilot-core<br/>discovery, store"]
    viewer["Viewer window<br/>host page + shim"]
    ui -->|"commands"| shell
    shell --> core
    shell -->|"injects shim"| viewer
  end
  tailscale["Tailscale CLI"]
  host["TailRemote host<br/>the computer you control"]
  core -->|"reads status"| tailscale
  core -->|"is this TailRemote?"| host
  host -->|"viewer page, screen stream"| viewer
  viewer -->|"keyboard, mouse"| host
```

**Why wrap instead of fork.** There is no version negotiation between TailRemote's viewer and its host, so a copy of the viewer bundled into the app breaks the moment a host updates. A host also rejects requests from pages served by another origin and forbids embedding in an iframe, which leaves opening the host's own page as the one approach that does not break. That way the viewer changes together with the host and there is nothing to keep in sync, and this repository contains no TailRemote code at all. What TailPilot does rely on is a small "contract" of ports, API paths and page element ids, listed in [`upstream/contract.json`](upstream/contract.json) and checked automatically against every new upstream release.

The formats between modules and the per-platform behaviour are specified in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) (Korean), and the upstream facts in [upstream/CONTRACT.md](upstream/CONTRACT.md) (Korean).

## Security and privacy

- **What is stored.** Two files in the app data folder. `hosts.json` holds the devices you saved (address, display name, the name reported by the host, OS and device type, time of the last connection). `settings.json` holds whether you have seen the guide, whether same-network search is on, how remote screen windows open, whether picture-in-picture is on and the two key settings. The quick-connect menus keep device names and addresses outside the app as well: in the Jump List storage of your Windows profile, and in the launcher's shortcut storage on Android. The home screen widget on Android keeps the names, addresses and OS of the devices it shows, and the time of the last check, in the app's data. Cookies and storage left by the remote-screen page are kept by the app's WebView. The app also writes a small diagnostic log (warnings and errors, about 40 KB at most) to the system's log folder: `~/Library/Logs/app.tailpilot` on macOS, `%LOCALAPPDATA%\app.tailpilot\logs` on Windows. It is never sent anywhere.
- **Pairing codes are not stored.** A code in a share URL is kept in memory, used for the next connection only and then dropped. After that the cookie the host sets in the WebView remembers the pairing.
- **Reading versus changing.** To show the state, TailPilot periodically reads the status and the account list through the Tailscale CLI on this device. Commands that connect Tailscale or switch the account, and starting TailRemote or opening its window, run only when you click a button. TailPilot never logs in, logs out or turns Tailscale off. While TailPilot runs without a window it repeats the same device check about once a minute to keep the quick-connect menu current. On Windows, if the Tailscale tray app is not running, that check runs the Tailscale CLI about once a minute for as long as TailPilot stays in the tray.
- **TailRemote on this device.** Whether it is running is checked by a request to a port inside this device. TailPilot does not read TailRemote's secret file, its share address or its pairing code.
- **Outgoing traffic.** There is no TailPilot server and no usage data is collected. The only requests the app makes on its own are checks sent to TailRemote hosts (is this a host, its displays, its list of other devices), same-network search when you turned it on, and the check of the port inside this device. On Windows, while the Caps Lock setting is on, each remote screen window also asks its own host once for its status (`GET /api/status`, a request the viewer makes too) to learn whether the host is a Mac; until the host answers, it asks again at most every 2 seconds while you use the remote screen. Help links open in your default browser when you click them.
- **What the remote-screen page may do.** The page served by a host can ask the app for five things only: report its state, read and write the clipboard, toggle fullscreen and exit. It cannot call the commands for the device list, the settings or Tailscale. On desktop, reading and writing the clipboard are allowed only while that window is in front. Connect only to hosts you trust.
- **Files you send.** The page of a host receives only the files you paste or drop on its window, as it would in a browser. TailRemote's viewer uploads them; only a pasted folder is uploaded by TailPilot, inside that page and to the same host. TailPilot does not look at the contents of files. Pasting or dropping a folder sends the files inside it to the remote computer.
- **Home screen widget on Android.** With a widget placed, device names are visible on the Home screen (it cannot be put on the lock screen). While a widget is placed, TailPilot sends the same check requests as the app (to your saved hosts and the devices found through them) every 30 minutes, when you tap refresh and when a VPN comes up, even while the app is not open. Pairing codes are never stored in the widget or passed through it.
- **LAN / VPN mode** uses unencrypted HTTP, as designed by TailRemote. Files you send travel unencrypted too. Use it only on networks you trust.
- **File downloads on Android** are handed to the system download manager, together with the cookie that a LAN / VPN-mode host requires.
- **Backups on Android.** The app's data is left out of cloud backup and device-to-device transfer, because the cookie that remembers a pairing is part of it. The saved device list therefore does not move to a new phone.

## FAQ

**Is TailPilot all I need?**
No. The computer you control needs TailRemote. TailPilot does not replace TailRemote and does not include it.

**A device does not show up.**
Check that TailRemote is running on that computer, that both devices are on the same tailnet, and that HTTPS certificates are enabled for the tailnet. On Android, add one Tailscale device by its full name first; the others appear after that. If you know the address, use **Add device**.

**Do I have to update TailPilot when TailRemote updates?**
Usually not. The remote screen is served by the host, so it changes with the host. TailPilot needs a change only when something it relies on changed, and a daily GitHub Actions workflow checks for that and files an issue in this repository.

**Can I switch Tailscale accounts on Android?**
Not in TailPilot. On Android another app cannot read Tailscale's state or accounts, so you switch inside the Tailscale app.

**Can I start TailRemote on another computer remotely?**
No. Start only starts TailRemote on the computer TailPilot is running on.

**I closed the window but TailPilot is still running. How do I quit?**
That is intended, so the quick-connect menu keeps working. On macOS press ⌘Q or choose Quit from the Dock menu; on Windows right-click the tray icon and choose Quit. ⌘Q quits TailPilot while the launcher has the keyboard; while a remote screen has it, ⌘Q is sent to the remote computer, so use the Dock menu.

**A device is missing from the Dock, tray or Jump List menu.**
The menu lists devices that are available right now and is refreshed about once a minute while the launcher is closed. On macOS, opening the Dock menu also starts a refresh, so open it again a few seconds later.

**After updating, ⌘ and Ctrl shortcuts act differently on the remote computer.**
"Swap Ctrl and Cmd" is new in 0.1.1 and on by default, so that ⌘V on a Mac pastes on Windows and Ctrl+V on Windows pastes on a Mac. To get the earlier behaviour back, turn it off under "Permissions & setup" and open the remote screen again.

**Caps Lock no longer reaches my Mac from Windows.**
"Switch the Mac's input language with Caps Lock" is on by default on Windows and sends Control+Space instead. Turn it off under "Permissions & setup" and open the remote screen again.

**On Windows the remote screen stopped with "This page is having a problem".**
0.1.0 forced H.265 video on, and on a Windows 11 PC the page crashed (`STATUS_ACCESS_VIOLATION`) when connecting to a Mac host. 0.1.1 leaves the codec to Edge's defaults, and a test build with that change showed the remote screen on the same PC. If it still happens, open the same address in Edge on that PC and please report whether Edge crashes too.

**The widget says Tailscale is connected, but I turned it off.**
Android does not tell the widget when a VPN goes down. Tap the refresh arrow, or wait for the next update (up to 30 minutes).

**Is there an auto-update?**
No. Get new versions from the [releases page](https://github.com/banb3515/tailpilot/releases).

**Why are the packages unsigned?**
They are distributed without paid developer certificates. If you would rather not trust a downloaded file, build the app from source.

## Build from source

You need Node 22, pnpm 10, Rust (stable, 1.92 or later) and the [Tauri v2 prerequisites](https://tauri.app/start/prerequisites/) for your platform.

```sh
pnpm install          # install dependencies
pnpm tauri dev        # run the app in development mode
pnpm dev              # launcher only, in a browser (mock data, http://localhost:1420)
pnpm tauri build      # build a package for this computer
```

`pnpm dev` never touches a real Tailscale or host. Append `?mock=<scenario>` to the address to pick a state (for example `?mock=first-run`, `?mock=android`, `?mock=tailscale-off`). The scenarios are listed in [`src/lib/mock/scenarios.ts`](src/lib/mock/scenarios.ts).

| Platform | Command | Output |
| --- | --- | --- |
| macOS (Apple silicon) | `pnpm tauri build` | `target/release/bundle/dmg/*.dmg`, `target/release/bundle/macos/TailPilot.app` |
| Windows 11 (x64) | `pnpm tauri build --bundles nsis` | `target/release/bundle/nsis/*.exe` |
| Android (arm64) | `pnpm tauri android build --apk --target aarch64` | `src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk` |

The **Build** workflow on GitHub Actions ([`.github/workflows/build.yml`](.github/workflows/build.yml)) uses the same commands. It builds macOS and Windows when run manually or when a `v*` tag is pushed, and on a tag it attaches both, plus the third-party license file, to a draft release. Android is built only on a manual run with `android` enabled, and is not attached to the release.

### Android APK

You also need the Android SDK (platform 36), NDK 27, JDK 21 or later and the Rust target.

```sh
rustup target add aarch64-linux-android
export NDK_HOME="$ANDROID_HOME/ndk/<your NDK version>"
pnpm tauri android build --apk --target aarch64
```

The Android project is checked in at [`src-tauri/gen/android`](src-tauri/gen/android), so there is no need to run `tauri android init` again. Release builds are also signed with that computer's debug key. The native library is linked with an alignment that also loads on devices with a 16 KB page size ([`src-tauri/build.rs`](src-tauri/build.rs)).

### Sharing a file you built yourself

Rust leaves the absolute path of the build folder inside the binary. If you build under your home folder, that path contains your account name. If you plan to give the file to someone else, have the paths rewritten before you build (zsh, bash).

```sh
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=~"$'\x1f'"--remap-path-prefix=$PWD=tailpilot"
pnpm tauri build      # for Android: pnpm tauri android build --apk --target aarch64
```

- Run it from the repository root. Put the `$HOME` rule first and the build folder rule last: rustc uses the last rule that matches.
- `RUSTFLAGS` splits its value on spaces, so it cannot be used when the path contains a space.
- Check with `strings -a <binary> | grep -c -F "$HOME"`, which should print `0`. The binary is `TailPilot.app/Contents/MacOS/tailpilot` on macOS and, on Android, `lib/arm64-v8a/libtailpilot_lib.so` from the unzipped APK.
- The first build with this variable recompiles every crate once.

Files built by GitHub Actions contain only the build server's paths.

### Tests

```sh
pnpm test                         # launcher, shim and scripts (vitest)
pnpm exec tsc --noEmit            # type check
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked   # core and app shell
```

The app shell needs a `dist/` folder to compile. If it is missing, run `pnpm build` once. The Kotlin unit tests run after one APK build, from `src-tauri/gen/android`, with `./gradlew :app:testArm64DebugUnitTest`.

### Upstream contract check

```sh
git clone --depth 1 --branch v2.5.0 https://github.com/LewisOrton/tailremote.git ../tailremote
pnpm check:upstream ../tailremote
```

Exit code `0` means everything passed, `1` that upstream moved away from the contract, `2` that the check could not run. The script only reads the upstream files. What to do when the check fails or upstream ships a new release is described in [upstream/CONTRACT.md](upstream/CONTRACT.md) (Korean).

### Repository layout

| Path | Role |
| --- | --- |
| `crates/tailpilot-core/` | Address parsing, device discovery, store, Tailscale and local host handling (Rust, no Tauri dependency) |
| `src-tauri/` | App shell: commands, viewer windows, permissions (Rust, Tauri v2) |
| `src-tauri/gen/android/` | Android project (Kotlin, Gradle) |
| `src/` | Launcher UI (React + TypeScript) |
| `shim/viewer-shim.js` | The script injected into the viewer served by a host |
| `shim/fullscreen-shortcut.js` | Fullscreen shortcut and its hint, appended after the shim on Windows and Linux |
| `shim/key-remap.js` | Caps Lock key for a remote Mac, appended after the shim on Windows while the setting is on |
| `upstream/` | Upstream contract (`contract.json`) and its description (`CONTRACT.md`) |
| `licenses/` | The third-party license texts shipped in every package (`THIRD_PARTY_LICENSES.txt`) and the inputs that generate them |
| `scripts/` | Upstream contract checker and the third-party license file generator (Node) |
| `.github/workflows/` | Tests (`ci.yml`), builds (`build.yml`), upstream release watch (`upstream-watch.yml`) |
| `docs/` | Architecture document and screenshots |

## Contributing

Issues and pull requests are welcome. Please read [CONTRIBUTING.md](CONTRIBUTING.md) first. Most problems inside the remote screen belong to TailRemote, so check whether the same thing happens when you open the host in a browser.

## License and credits

TailPilot's code is released under the [MIT License](LICENSE).

- **[TailRemote](https://github.com/LewisOrton/tailremote)** is distributed under AGPL-3.0. Neither this repository nor TailPilot's packages contain TailRemote source code or binaries. The remote screen is served at run time by the user's own host.
- **[ethan-trackit/tailremote-viewer](https://github.com/ethan-trackit/tailremote-viewer)** (MIT): the WebKit workarounds, the clipboard handling and the key injection in the injected script are rewritten after the approach of this project. Details and the full license text are in [shim/NOTICE.md](shim/NOTICE.md) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
- **[Tailscale](https://tailscale.com)**: TailPilot only runs the CLI of the Tailscale you installed. It contains no Tailscale code.
- Built with **[Tauri](https://tauri.app)** and **[React](https://react.dev)**. The packages contain these and other open-source Rust, npm and Android libraries. Most are under MIT or Apache-2.0, the rest under other permissive licenses or MPL-2.0 (five unmodified components), and none under GPL, AGPL or LGPL. Their copyright notices and full license texts are collected in [licenses/THIRD_PARTY_LICENSES.txt](licenses/THIRD_PARTY_LICENSES.txt), and the same file is inside every package. The summary by license and the place of that file in each package are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) (Korean).

TailRemote and Tailscale are names and trademarks of their respective owners. TailPilot uses those names only to say which hosts it connects to, never in its own name or icon.
