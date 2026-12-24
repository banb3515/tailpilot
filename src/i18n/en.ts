// 영어 문구. 키 목록의 기준이며, 다른 언어에 없는 키는 여기 값으로 대신한다.

export const en = {
  'app.name': 'TailPilot',

  'header.refresh': 'Refresh',
  'header.refreshing': 'Looking for devices',
  'header.addDevice': 'Add device',

  'tailscale.checking': 'Checking Tailscale',
  'tailscale.unknown': 'Tailscale status unknown',
  'tailscale.connected': 'Tailscale connected',
  'tailscale.notRunning': 'Tailscale is off',
  'tailscale.notInstalled': 'Tailscale not found',
  'tailscale.unsupported': 'Tailscale list unavailable',
  'tailscale.error': 'Tailscale error',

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
  'remove.body': '“{name}” will be removed from your saved devices. It shows up again if discovery finds it.',
  'remove.confirm': 'Remove',

  'add.title': 'Add device',
  'add.inputLabel': 'Device name, address or share URL',
  'add.inputPlaceholder': 'desk.tail1234.ts.net',
  'add.examples': 'Examples: desk.tail1234.ts.net · 192.168.0.10 · http://192.168.0.10:7444/t/ABC123',
  'add.aliasLabel': 'Display name (optional)',
  'add.aliasPlaceholder': 'e.g. Studio Mac',
  'add.submit': 'Add',
  'add.submitting': 'Checking…',
  'add.emptyInput': 'Enter a device name or address.',

  'error.invalidAddress': 'That address could not be read. Enter a device name, an IP address or a share URL.',
  'error.invalidToken': 'The code is not valid. Check the 6-character code in the share URL.',
  'error.unreachable': 'The device did not answer. Check that it is on and on the same network or tailnet.',
  'error.notTailRemote': 'Something answered, but it is not a TailRemote host. Check that TailRemote is running there.',
  'error.notFound': 'The device was not found. Refresh the list and try again.',
  'error.internal': 'Something went wrong. Try again in a moment.',
  'error.detail': 'Details: {message}',

  'empty.searching.title': 'Looking for devices',
  'empty.searching.body': 'Searching your tailnet and local network for TailRemote hosts.',
  'empty.none.title': 'No devices to connect to',
  'empty.none.body':
    'Check that a computer running TailRemote is on the same tailnet or network. If you know its address you can add it yourself.',
  'empty.none.retry': 'Search again',

  'notice.notRunning.title': 'Tailscale is not running',
  'notice.notRunning.body':
    'Turn Tailscale on to find the devices on your tailnet. Devices on the same network can be added by address.',
  'notice.notInstalled.title': 'Tailscale was not found',
  'notice.notInstalled.body':
    'Install Tailscale and sign in to find the devices on your tailnet. Devices on the same network can be added by address.',
  'notice.notInstalled.action': 'Get Tailscale',
  'notice.unsupported.title': 'This device cannot read the Tailscale device list',
  'notice.unsupported.body':
    'Add one Tailscale device by its full name (for example desk.tail1234.ts.net). The rest are found through it.',
  'notice.providerError.title': 'The Tailscale device list could not be read',
  'notice.providerError.body': 'Only saved devices and devices on the same network are shown.',
  'notice.refreshFailed.title': 'Device discovery failed',
  'notice.https.title': 'Tailscale HTTPS certificates are off',
  'notice.https.body': 'Tailscale-mode hosts need HTTPS certificates enabled in the admin console.',
  'notice.https.action': 'Open DNS settings',
  'notice.mdnsError.title': 'Local network discovery is unavailable',
  'notice.state': 'State: {detail}',

  'live.searching': 'Looking for devices.',
  'live.done': 'Devices found: {count}. Available: {online}.',
  'live.failed': 'Device discovery failed.',
  'live.added': 'Added {name}.',

  'toast.copied': 'Address copied',
  'toast.copyFailed': 'The address could not be copied',
  'toast.dismiss': 'Dismiss',

  'footer.version': 'TailPilot {version}',
  'footer.tested': 'Verified with TailRemote {version}',

  'common.cancel': 'Cancel',
  'common.close': 'Close',
  'common.retry': 'Try again',

  'crash.title': 'The screen could not be shown',
  'crash.body': 'Reloading usually fixes this. If it keeps happening, report the details below.',
  'crash.reload': 'Reload',
} as const;

export type MessageKey = keyof typeof en;
export type Messages = Record<MessageKey, string>;
