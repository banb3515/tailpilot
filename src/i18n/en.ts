// 영어 문구. 키 목록의 기준이며, 다른 언어에 없는 키는 여기 값으로 대신한다.
// 문구 안의 줄바꿈(\n)은 문단을 가른다. 한 문단에는 한 가지만, 길어야 두 문장을 쓴다. 화면에 보이는 이름은 굽은 따옴표(“”)로 감싼다.
// 화면은 그 이름을 한 줄에 묶어 보여 준다(src/lib/prose.ts). 한국어 사전과 문단 수·이름 수가 같아야 한다.

export const en = {
  'app.name': 'TailPilot',

  'header.refresh': 'Refresh',
  'header.refreshing': 'Looking for devices',
  'header.addDevice': 'Add device',

  // Tailscale 상태 줄 (docs/ARCHITECTURE.md 10절)
  'tailscale.region': 'Tailscale',
  'tailscale.loading': 'Checking Tailscale',
  'tailscale.unavailable': 'Tailscale status unknown',
  'tailscale.running': 'Tailscale connected',
  'tailscale.starting': 'Connecting to Tailscale…',
  'tailscale.starting.body': 'If this takes long, open the Tailscale app and check there.',
  'tailscale.stopped': 'Tailscale is disconnected',
  'tailscale.needsLogin': 'Tailscale needs you to log in',
  'tailscale.needsApproval': 'Waiting for a tailnet admin to approve this device',
  'tailscale.needsApproval.body': 'It connects once an admin approves this device in the admin console.',
  'tailscale.unreachable': 'Tailscale is not running',
  'tailscale.notInstalled': 'Tailscale is not installed',
  'tailscale.notInstalled.body': 'Install it and log in to find the devices on your tailnet.',
  'tailscale.accessDenied': 'This user can only read the Tailscale state',
  'tailscale.accessDenied.body':
    'Connecting and switching accounts are not allowed for this user.\nUse the Tailscale app, or ask an administrator.',
  'tailscale.inUseOtherUser': 'Tailscale is in use by another Windows user',
  'tailscale.inUseOtherUser.body': 'It becomes available here after that user signs out of Tailscale.',
  'tailscale.error': 'The Tailscale state could not be read',
  'tailscale.vpn.on': 'Tailscale VPN appears to be on',
  'tailscale.vpn.on.body':
    'This is a guess from the VPN address.\nThis device cannot read the state of the Tailscale app.',
  'tailscale.vpn.other': 'A VPN is on, but it does not look like Tailscale',
  'tailscale.vpn.other.body': 'Tailscale-mode devices need the Tailscale VPN to be on.',
  'tailscale.vpn.off': 'Tailscale VPN is off',
  'tailscale.vpn.off.body': 'Turn the VPN on to reach Tailscale-mode devices.',
  'tailscale.vpn.unknown': 'This device cannot read the Tailscale state',
  'tailscale.vpn.notInstalled.body': 'Install the Tailscale app and log in to reach Tailscale-mode devices.',
  'tailscale.action.connect': 'Connect',
  'tailscale.action.connecting': 'Connecting…',
  'tailscale.action.requestConnect': 'Ask to connect',
  'tailscale.action.openApp': 'Open Tailscale',
  'tailscale.action.login': 'Log in with Tailscale',
  'tailscale.action.loginPage': 'Open login page',
  'tailscale.action.adminConsole': 'Open admin console',
  'tailscale.action.download': 'Get Tailscale',
  'tailscale.action.recheck': 'Check again',
  'tailscale.failed.connect': 'Could not connect Tailscale.',
  'tailscale.failed.connectVpn': 'Tailscale VPN did not turn on.\nOpen the Tailscale app to check.',
  'tailscale.failed.openApp': 'Could not open the Tailscale app.',
  'tailscale.failed.switch': 'Could not switch the Tailscale account.',
  'tailscale.detail.toggle': 'Details',
  'tailscale.account.menu': 'Switch account (current: {label})',
  'tailscale.account.choose': 'Choose account',
  'tailscale.account.switching': 'Switching accounts…',
  'tailscale.account.guide.toggle': 'How to switch accounts',
  'tailscale.account.guide': 'Accounts are switched in the Tailscale app.',
  // 한 줄이 한 단계다. 번호 목록으로 보인다.
  'tailscale.account.guide.steps':
    'Tap the icon in the upper right.\nTap the current account.\nTap the account you want, or “Add another account”.',

  'switchAccount.title': 'Switch account',
  'switchAccount.body': 'Switching accounts disconnects open viewers.',
  'switchAccount.target': 'Account to switch to: {label}',
  'switchAccount.confirm': 'Switch account',

  // 이 기기의 TailRemote 호스트 (11절)
  'localHost.title': 'This device',
  'localHost.notInstalled.macos': 'TailRemote isn’t installed on this Mac',
  'localHost.notInstalled.windows': 'TailRemote isn’t installed on this PC',
  'localHost.notInstalled.other': 'TailRemote isn’t installed on this device',
  'localHost.download': 'Download TailRemote',
  'localHost.stopped': 'TailRemote is not running',
  'localHost.start': 'Start',
  'localHost.startLabel': 'Start TailRemote',
  'localHost.starting': 'Starting TailRemote…',
  'localHost.adminHint': 'Windows may ask for administrator approval.',
  'localHost.running': 'Ready',
  'localHost.runningWithIssues': 'Running',
  'localHost.runningUnchecked': 'Running',
  'localHost.uncheckedHint': 'Readiness is checked once Tailscale is connected.',
  'localHost.version': 'TailRemote {version}',
  'localHost.needsAttention': 'Setup needed',
  'localHost.open': 'Open TailRemote',
  'localHost.openFailed': 'Could not open TailRemote.',
  'localHost.issue.screenRecording': 'Screen Recording is off. Open TailRemote and click “Grant”.',
  'localHost.issue.accessibility': 'Accessibility is off. Open TailRemote and click “Grant”.',
  'localHost.issue.tailscale': 'Tailscale isn’t connected, or HTTPS certificates are off.',
  'localHost.issue.noDisplay': 'No display detected.',
  'localHost.issue.other': 'TailRemote reported a problem. Open TailRemote to see it.',
  'localHost.startFailed': 'Couldn’t start TailRemote',
  'localHost.adminCancelled': 'Administrator approval was cancelled.',

  'group.online': 'Available',
  'group.needsPairing': 'Needs code',
  'group.probing': 'Checking',
  'group.offline': 'Offline',
  'group.count': '{count}',

  'device.connect': 'Connect',
  'device.showWindow': 'Show window',
  'device.connectTo': 'Connect to {name}',
  'device.showWindowOf': 'Show window for {name}',
  'device.menuOf': 'More actions for {name}',
  'device.os.macos': 'macOS',
  'device.os.windows': 'Windows',
  'device.os.linux': 'Linux',
  'device.checking': 'Checking',
  'device.offline': 'Offline',
  'device.lastSeen': 'Last seen {when}',
  'device.needsCode': 'Asks for a code',
  'device.needsCodeHint': 'The code is requested when you connect.',

  'path.direct': 'Direct',
  'path.relay': 'Relay',
  'path.relayRegion': 'Relayed through {region}',
  'path.lan': 'LAN',
  'path.latency': '{ms} ms',

  'viewer.connected': 'Connected',
  'viewer.connecting': 'Connecting',
  'viewer.auth': 'Waiting for code',
  'viewer.failed': 'Connection failed',
  'viewer.elsewhere': 'Viewing in another window',

  'menu.selectDisplay': 'Choose display…',
  'menu.rename': 'Rename…',
  'menu.copyAddress': 'Copy address',
  'menu.remove': 'Remove from list…',
  'menu.disconnect': 'Disconnect',
  // 모바일: 창 없이 남은 「연결 실패」 표시를 지운다 (7절 「열기 감시」)
  'menu.clearFailure': 'Clear connection failure',

  'displays.title': 'Choose display',
  'displays.loading': 'Loading displays…',
  'displays.empty': 'The host did not report any displays.',
  'displays.primary': 'Main',
  'displays.virtual': 'Virtual',
  'displays.refreshRate': '{hz} Hz',
  'displays.connectDefault': 'Connect to the default display',
  'displays.hostVersion': 'TailRemote {version}',
  'displays.connections': 'Active connections: {count}',

  'rename.title': 'Rename device',
  'rename.label': 'Display name',
  'rename.hint': 'Leave empty to use the name the device reports.',
  'rename.save': 'Save',

  'remove.title': 'Remove from list',
  'remove.body': '“{name}” will be removed from your saved devices.\nIt shows up again if discovery finds it.',
  'remove.confirm': 'Remove',

  'add.title': 'Add device',
  'add.inputLabel': 'Device name, address or share URL',
  'add.inputPlaceholder': 'desk.tail1234.ts.net',
  'add.examplesLabel': 'Examples',
  // 한 줄이 예 하나다.
  'add.examples': 'desk.tail1234.ts.net\n192.168.0.10\nhttp://192.168.0.10:7444/t/ABC123',
  'add.aliasLabel': 'Display name (optional)',
  'add.aliasPlaceholder': 'e.g. Studio Mac',
  'add.submit': 'Add',
  'add.submitting': 'Checking…',
  'add.emptyInput': 'Enter a device name or address.',

  // 첫 문단은 무슨 일이 있었는지, 둘째 문단은 할 일이다.
  'error.invalidAddress': 'That address could not be read.\nEnter a device name, an IP address or a share URL.',
  'error.invalidToken': 'The code is not valid.\nCheck the 6-character code in the share URL.',
  'error.unreachable': 'The device did not answer.\nCheck that it is on and on the same network or tailnet.',
  'error.notTailRemote': 'Something answered, but it is not a TailRemote host.\nCheck that TailRemote is running there.',
  'error.notFound': 'The device was not found.\nRefresh the list and try again.',
  'error.internal': 'Something went wrong.\nTry again in a moment.',
  'error.withheld': 'The app was switching screens, so the result did not arrive.\nTry again in a moment.',
  'error.detail': 'Details: {message}',

  // 연결하지 못했을 때 목록 위에 띄우는 알림 (6절 「Viewer 상태」). 첫 문단이 알림의 제목이고, 둘째 문단은 할 일이다.
  'connectFailed.tailscaleOff':
    'Tailscale is not connected, so “{name}” could not be reached.\nConnect Tailscale, then try again.',
  'connectFailed.nameNotFound':
    'The address of “{name}” could not be found.\nCheck that Tailscale is connected and that the device is on the same tailnet.',
  'connectFailed.noAnswer':
    '“{name}” did not answer.\nCheck that the device is on and that TailRemote is running on it.',
  'connectFailed.notTailRemote':
    'Something answered at the address of “{name}”, but it is not TailRemote.\nCheck that TailRemote is running on that device.',
  'connectFailed.pageFailed':
    'The screen of “{name}” could not be loaded.\nTry connecting again in a moment. If it keeps failing, restart TailRemote on that device.',

  'empty.searching.title': 'Looking for devices',
  'empty.searching.body': 'Searching your tailnet and local network for TailRemote hosts.',
  'empty.none.title': 'No devices to connect to',
  'empty.none.body':
    'Check that a computer running TailRemote is on the same tailnet or network.\nIf you know its address you can add it yourself.',
  'empty.none.retry': 'Search again',

  'notice.notRunning.title': 'Tailscale is not running',
  'notice.notRunning.body':
    'Turn Tailscale on to find the devices on your tailnet.\nDevices on the same network can be added by address.',
  'notice.notInstalled.title': 'Tailscale was not found',
  'notice.notInstalled.body':
    'Install Tailscale and sign in to find the devices on your tailnet.\nDevices on the same network can be added by address.',
  'notice.notInstalled.action': 'Get Tailscale',
  'notice.unsupported.title': 'This device cannot read the Tailscale device list',
  'notice.unsupported.body':
    'Add one Tailscale device by its full name.\nExample: desk.tail1234.ts.net\nThe rest are found through it.',
  'notice.providerError.title': 'The Tailscale device list could not be read',
  'notice.providerError.body': 'Only saved devices and devices on the same network are shown.',
  'notice.refreshFailed.title': 'Device discovery failed',
  'notice.https.title': 'Tailscale HTTPS certificates are off',
  'notice.https.body': 'Tailscale-mode hosts need HTTPS certificates enabled in the admin console.',
  'notice.https.action': 'Open DNS settings',
  'notice.mdnsError.title': 'Local network discovery is unavailable',
  'notice.state': 'State: {detail}',

  // 권한과 설정 안내 (12절). OS 메뉴 이름은 조사로 확인한 것만 쓴다.
  'setup.title.firstRun': 'Before you start',
  'setup.title': 'Permissions & setup',
  'setup.intro':
    'What TailPilot needs, and what each system permission is for.\nYou can close this and keep using the app.',
  // 처음 실행 안내에서만, 위 문구의 마지막 문단 뒤에 붙는다.
  'setup.reopenHint': 'You can open this again from “Permissions & setup” at the bottom of the window.',
  'setup.later': 'Later',
  'setup.done': 'Done',
  'setup.recheck': 'Check again',
  'setup.loading': 'Checking…',
  'setup.loadFailed': 'The setup state could not be read.\nTry “Check again”.',
  'setup.state.ok': 'Ready',
  'setup.state.needed': 'Needed',
  'setup.state.optional': 'Optional',
  'setup.state.denied': 'Not allowed',
  'setup.state.unknown': 'Can’t tell',
  'setup.unknownNote': 'TailPilot cannot tell whether this is allowed.',
  'setup.path': 'Where to find it',
  'setup.openSettings': 'Open Settings',
  'setup.openSettingsFailed': 'Could not open the settings page.\nFind it in the system settings yourself.',

  'setup.tailscale.title': 'Connect Tailscale',
  'setup.tailscale.why': 'Tailscale-mode hosts are visible only while this device is connected to your tailnet.',
  'setup.tailscale.how.desktop': 'Turn the connection on in the Tailscale app.',
  // 한 줄이 한 단계다. 번호 목록으로 보인다.
  'setup.tailscale.how.android':
    'Open the Tailscale app.\nSign in with the same account.\nTurn the connection on. A key (VPN) icon appears in the status bar.',
  'setup.tailscale.openVpn': 'Open VPN settings',

  'setup.lan.title': 'Find devices on this network (optional)',
  'setup.lan.why.macos':
    'Finds TailRemote hosts on the same Wi-Fi or Ethernet automatically.\nNot needed for Tailscale connections.',
  'setup.lan.why.windows':
    'To find TailRemote hosts on the same network automatically, Windows Firewall must allow TailPilot.\nNot needed for Tailscale connections.',
  'setup.lan.why.other': 'Finds TailRemote hosts on the same network automatically.\nNot needed for Tailscale connections.',
  'setup.lan.when.macos': 'Click “Ask to allow”, then choose “Allow” in the macOS prompt.',
  'setup.lan.when.windows':
    'Click “Start searching”. When the Windows Security prompt appears, choose “Allow” (or “Allow access”).',
  'setup.lan.denied.macos': 'Off. Turn on TailPilot at the path below.',
  'setup.lan.denied.windows': 'Blocked. Tick TailPilot at the path below.',
  'setup.lan.denied.other': 'Not allowed. Check the network permission or firewall settings of this system.',
  'setup.lan.on': 'Searching the same network is on.',
  'setup.lan.onUnknown':
    'Searching is on, but TailPilot cannot tell whether the system allowed it.\nIf nearby devices do not show up, check the system settings.',
  'setup.lan.off': 'Turned off. Devices on the same network are not searched for.',
  'setup.lan.request.macos': 'Ask to allow',
  'setup.lan.request.other': 'Start searching',
  'setup.lan.turnOff': 'Turn off searching',
  'setup.lan.changeFailed': 'Could not change the same-network search setting.',
  'setup.lan.settings.windows': 'Open allowed apps',
  'setup.lan.path.macos': 'System Settings > Privacy & Security > Local Network',
  'setup.lan.path.windows':
    'Windows Security > Firewall & network protection > Allow an app through firewall > Change settings',

  'setup.downloads.title': 'File downloads',
  'setup.downloads.why': 'Files you receive from a host are saved to your Downloads folder.',
  'setup.downloads.when': 'If macOS asks the first time, choose “Allow”.',
  'setup.downloads.fix': 'If you declined, turn on Downloads at the path below.',
  'setup.downloads.path': 'System Settings > Privacy & Security > Files & Folders > TailPilot > Downloads',

  'setup.paste.title': 'Paste',
  'setup.paste.why': 'TailPilot reads the clipboard when you paste text copied on this Mac into the remote screen.',
  'setup.paste.when': 'macOS may ask when TailPilot reads the clipboard.',
  'setup.paste.fix': 'If paste does nothing, set TailPilot to “Allow” at the path below.',
  'setup.paste.path': 'System Settings > Privacy & Security > Paste from Other Apps',

  // 원격 화면 창을 여는 방식 (12절, 데스크톱)
  'setup.viewerWindow.title': 'Remote screen window',
  'setup.viewerWindow.fullscreen': 'Open in fullscreen',
  'setup.viewerWindow.maximized': 'Open maximized',
  'setup.viewerWindow.window': 'Open in a window',
  'setup.viewerWindow.hint': 'Applies to windows you open from now on.',
  'setup.viewerWindow.changeFailed': 'Could not change the remote screen window setting.',

  // 원격 화면을 보다가 앱을 벗어났을 때 작은 창으로 이어 보기 (12절, Android)
  'setup.pictureInPicture.title': 'Keep watching in a small window (PiP)',
  'setup.pictureInPicture.hint':
    'When you leave the app during a remote session, the remote screen stays in a small window.',
  'setup.pictureInPicture.changeFailed': 'Could not change the picture-in-picture setting.',

  // 키를 바꿔 보내기 (12절). Ctrl 과 Cmd 맞바꾸기는 데스크톱, 입력 소스 전환 키는 Windows 와 macOS 에서 보인다
  'setup.swapCtrlCmd.title': 'Swap Ctrl and Cmd',
  'setup.swapCtrlCmd.hint':
    'Keep using your own shortcuts between a Mac and Windows or Linux. ⌘V on a Mac is sent as Ctrl+V, and Ctrl+V on Windows is sent as ⌘V.\nIt has to be on to send a copied file by pasting it.\nApplies to windows you open from now on.',
  'setup.swapCtrlCmd.changeFailed': 'Could not change the shortcut setting.',
  'setup.inputSourceKey.title': 'Switch the Mac’s input language with Caps Lock',
  'setup.inputSourceKey.hint':
    'While you control a Mac, Caps Lock or the Han/Eng key sends Control+Space to it.\nThe language switches while TailPilot is running on that Mac. Without it, turn on “Select the previous input source” (⌃Space) on the Mac, under System Settings > Keyboard > Keyboard Shortcuts > Input Sources.\nApplies to windows you open from now on.',
  // Mac 에서는 같은 설정이 그 Mac 이 조종받을 때의 일이다. 바로 적용된다
  'setup.inputSourceKey.title.macos': 'Switch input language while this Mac is controlled',
  'setup.inputSourceKey.hint.macos':
    'While this Mac is controlled remotely, Control+Space switches its input language, even if the input source shortcut in macOS is turned off.\nTailPilot has to be running.',
  'setup.inputSourceKey.changeFailed': 'Could not change the input language key setting.',

  // 홈 화면 위젯을 앱 안에서 놓기 (12절, Android)
  'setup.homeWidget.title': 'Home screen widget',
  'setup.homeWidget.hint':
    'Shows whether Tailscale is connected and the devices you can connect to right now on the Home screen.\nTap a device on the widget to connect. Device names are visible on the Home screen.',
  'setup.homeWidget.add': 'Add widget to Home screen',
  'setup.homeWidget.unsupported':
    'This Home screen cannot add widgets from an app.\nTouch and hold an empty spot on the Home screen and pick TailPilot from the widget list.',
  'setup.homeWidget.addFailed': 'Could not add the widget.',

  'setup.android.lanNote':
    'Add LAN / VPN-mode hosts by address or share URL while on the same Wi-Fi.\nNo permission is needed. They do not load over mobile data.',

  // 처음 보는 LAN 장치 확인 (13절)
  'lanConfirm.title': 'Connect to a new device?',
  'lanConfirm.body':
    '“{name}” is in the list only because it announced itself on this network.\nCheck that the address belongs to a device you know.',
  'lanConfirm.name': 'Name',
  'lanConfirm.address': 'Address',
  'lanConfirm.note': 'After a successful connection it is saved and you are not asked again.',
  'lanConfirm.confirm': 'Connect',

  'live.searching': 'Looking for devices.',
  'live.done': 'Devices found: {count}. Available: {online}.',
  'live.failed': 'Device discovery failed.',
  'live.added': 'Added {name}.',
  'live.connecting': 'Connecting to {name}.',
  'live.localHost.ready': 'TailRemote is ready on this device.',
  'live.localHost.running': 'TailRemote is running on this device.',
  'live.localHost.attention': 'TailRemote is running on this device, but something needs attention.',

  'toast.copied': 'Address copied',
  'toast.copyFailed': 'The address could not be copied',
  'toast.dismiss': 'Dismiss',

  'footer.version': 'TailPilot {version}',
  'footer.tested': 'Verified with TailRemote {version}',
  'footer.setup': 'Permissions & setup',

  'common.cancel': 'Cancel',
  'common.close': 'Close',
  'common.retry': 'Try again',

  'crash.title': 'The screen could not be shown',
  'crash.body': 'Reloading usually fixes this.\nIf it keeps happening, report the details below.',
  'crash.reload': 'Reload',
} as const;

export type MessageKey = keyof typeof en;
export type Messages = Record<MessageKey, string>;
