// 설정 안내의 항목마다 어떤 문구·버튼·경로를 보여 줄지 정한 표. (docs/ARCHITECTURE.md 12절)
// 문구는 i18n 사전에 있다. OS 메뉴 이름은 조사로 확인한 것만 쓰고, 확인하지 못한 경로는 비워 둔다.

import type { MessageKey } from '../i18n';
import type { LanDiscovery, SettingsTarget, SetupItem, SetupItemId, SetupState, SetupStatus } from './types';

/** 문구가 갈리는 플랫폼 묶음. 표에 없는 플랫폼은 OS 이름이 들어가지 않는 문구를 쓴다. */
export type SetupFlavor = 'macos' | 'windows' | 'android' | 'other';

export function setupFlavor(platform: SetupStatus['platform']): SetupFlavor {
  if (platform === 'macos' || platform === 'windows' || platform === 'android') return platform;
  return 'other';
}

/**
 * 장치마다 창을 따로 여는 플랫폼인가. 원격 화면 창을 여는 방식은 여기서만 고를 수 있다.
 * 모바일은 WebView 하나가 목록과 원격 화면을 오가므로 고를 것이 없다.
 */
export function hasViewerWindows(platform: SetupStatus['platform']): boolean {
  return platform === 'macos' || platform === 'windows' || platform === 'linux';
}

/**
 * 원격 화면을 작은 창(PIP)으로 이어 볼 수 있는 플랫폼인가. Android 뿐이다.
 * 데스크톱은 원격 화면이 제 창을 갖고 있어서 앱을 벗어나도 그대로 보인다.
 */
export function hasPictureInPicture(platform: SetupStatus['platform']): boolean {
  return platform === 'android';
}

/**
 * Ctrl 과 Cmd 맞바꾸기를 고를 수 있는 플랫폼인가. 데스크톱이다.
 * 바꾸는 일은 호스트가 내려준 페이지가 하는데, 그 페이지는 Android 와 터치 화면에서는 두 키를 바꾸지 않는다.
 */
export function hasCtrlCmdSwap(platform: SetupStatus['platform']): boolean {
  return platform === 'macos' || platform === 'windows' || platform === 'linux';
}

/**
 * Mac 의 입력 소스 전환 키를 고를 수 있는 플랫폼인가. 그 키를 보내는 Windows 와, 받아서 바꾸는 Mac 이다.
 * Mac 에서 Windows 를 조종할 때는 오른쪽 Option 이 이미 한/영으로 듣는다.
 */
export function hasInputSourceKey(platform: SetupStatus['platform']): boolean {
  return platform === 'windows' || platform === 'macos';
}

export interface SettingCopy {
  titleKey: MessageKey;
  hintKey: MessageKey;
}

/** 입력 소스 전환 키의 이름과 설명. 같은 설정이지만 Mac 에서는 그 Mac 이 조종받을 때의 일이다. */
export function inputSourceKeyCopy(platform: SetupStatus['platform']): SettingCopy {
  return platform === 'macos'
    ? { titleKey: 'setup.inputSourceKey.title.macos', hintKey: 'setup.inputSourceKey.hint.macos' }
    : { titleKey: 'setup.inputSourceKey.title', hintKey: 'setup.inputSourceKey.hint' };
}

/**
 * 홈 화면 위젯이 있는 플랫폼인가. Android 뿐이다.
 * 데스크톱에서는 Dock 메뉴와 트레이 메뉴, 점프 목록이 같은 「바로 연결」 목록을 보여 준다.
 */
export function hasHomeWidget(platform: SetupStatus['platform']): boolean {
  return platform === 'android';
}

export interface SettingsLink {
  target: SettingsTarget;
  labelKey: MessageKey;
}

export interface SetupItemCopy {
  titleKey: MessageKey;
  /** 무엇을 위한 것인가. */
  whyKey: MessageKey;
  /** OS 가 언제 묻고 그때 무엇을 고르는가. 묻지 않는 항목은 `null`. */
  whenKey: MessageKey | null;
  /** 거부했거나 동작하지 않을 때 할 일. 아래의 경로와 같이 보인다. 문구가 여러 줄이면 한 줄이 한 단계다. */
  fixKey: MessageKey | null;
  /** 거부된 것을 앱이 알았을 때의 설명. */
  deniedKey: MessageKey | null;
  /** OS 설정의 해당 화면을 여는 버튼(`open_settings_target`). */
  settings: SettingsLink | null;
  /** OS 설정에서 손으로 찾아가는 경로. */
  pathKey: MessageKey | null;
}

const OPEN_SETTINGS: MessageKey = 'setup.openSettings';

const TAILSCALE_DESKTOP: SetupItemCopy = {
  titleKey: 'setup.tailscale.title',
  whyKey: 'setup.tailscale.why',
  whenKey: null,
  fixKey: 'setup.tailscale.how.desktop',
  deniedKey: null,
  settings: null,
  pathKey: null,
};

const TAILSCALE_ANDROID: SetupItemCopy = {
  ...TAILSCALE_DESKTOP,
  fixKey: 'setup.tailscale.how.android',
  settings: { target: 'vpn', labelKey: 'setup.tailscale.openVpn' },
};

const LAN_MACOS: SetupItemCopy = {
  titleKey: 'setup.lan.title',
  whyKey: 'setup.lan.why.macos',
  whenKey: 'setup.lan.when.macos',
  fixKey: null,
  deniedKey: 'setup.lan.denied.macos',
  settings: { target: 'localNetwork', labelKey: OPEN_SETTINGS },
  pathKey: 'setup.lan.path.macos',
};

const LAN_WINDOWS: SetupItemCopy = {
  titleKey: 'setup.lan.title',
  whyKey: 'setup.lan.why.windows',
  whenKey: 'setup.lan.when.windows',
  fixKey: null,
  deniedKey: 'setup.lan.denied.windows',
  settings: { target: 'firewallApps', labelKey: 'setup.lan.settings.windows' },
  pathKey: 'setup.lan.path.windows',
};

const LAN_OTHER: SetupItemCopy = {
  titleKey: 'setup.lan.title',
  whyKey: 'setup.lan.why.other',
  whenKey: null,
  fixKey: null,
  deniedKey: 'setup.lan.denied.other',
  settings: null,
  pathKey: null,
};

const DOWNLOADS_MACOS: SetupItemCopy = {
  titleKey: 'setup.downloads.title',
  whyKey: 'setup.downloads.why',
  whenKey: 'setup.downloads.when',
  fixKey: 'setup.downloads.fix',
  deniedKey: null,
  settings: { target: 'filesAndFolders', labelKey: OPEN_SETTINGS },
  pathKey: 'setup.downloads.path',
};

const PASTE_MACOS: SetupItemCopy = {
  titleKey: 'setup.paste.title',
  whyKey: 'setup.paste.why',
  whenKey: 'setup.paste.when',
  fixKey: 'setup.paste.fix',
  deniedKey: null,
  settings: { target: 'paste', labelKey: OPEN_SETTINGS },
  pathKey: 'setup.paste.path',
};

const COPY: Record<SetupFlavor, Partial<Record<SetupItemId, SetupItemCopy>>> = {
  macos: { tailscale: TAILSCALE_DESKTOP, lanDiscovery: LAN_MACOS, downloads: DOWNLOADS_MACOS, paste: PASTE_MACOS },
  windows: { tailscale: TAILSCALE_DESKTOP, lanDiscovery: LAN_WINDOWS },
  android: { tailscale: TAILSCALE_ANDROID },
  other: { tailscale: TAILSCALE_DESKTOP, lanDiscovery: LAN_OTHER },
};

/** 이 플랫폼에서 그 항목을 설명할 문구. 이 빌드가 모르는 조합이면 `null` 이고, 그 항목은 그리지 않는다. */
export function setupItemCopy(id: SetupItemId, flavor: SetupFlavor): SetupItemCopy | null {
  return COPY[flavor]?.[id] ?? null;
}

/** 같은 네트워크 검색을 켜는 버튼의 이름. macOS 에서는 누르면 OS 가 묻기 때문에 「허용 요청」이다. */
export function lanRequestLabel(flavor: SetupFlavor): MessageKey {
  return flavor === 'macos' ? 'setup.lan.request.macos' : 'setup.lan.request.other';
}

/** 같은 네트워크 검색 항목에서 지금 상태를 설명하는 한 줄. 아직 켠 적이 없으면 `null`(묻는 시점 안내가 대신 보인다). */
export function lanNoteKey(mode: LanDiscovery, state: SetupState, copy: SetupItemCopy): MessageKey | null {
  if (mode === 'off') return 'setup.lan.off';
  if (mode !== 'on') return null;
  if (state === 'denied') return copy.deniedKey ?? 'setup.lan.denied.other';
  // 허용됐는지 알 수 없으면 그렇다고 말한다. 추측해서 「허용됨」이라고 하지 않는다.
  return state === 'ok' ? 'setup.lan.on' : 'setup.lan.onUnknown';
}

/** 권한 항목(파일 받기, 붙여넣기)에서 상태에 따라 덧붙이는 한 줄. */
export function permissionNoteKey(item: SetupItem): MessageKey | null {
  return item.state === 'unknown' ? 'setup.unknownNote' : null;
}
