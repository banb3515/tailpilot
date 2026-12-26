// 가짜 「권한과 설정」 상태. OS 설정은 열지 않고, 권한 창이 어떻게 끝났는지는 시나리오가 정한다.

import { commandError } from '../errors';
import { hasViewerWindows } from '../setupContent';
import type {
  AppInfo,
  HomeWidgetStatus,
  LanDiscovery,
  SettingsTarget,
  SetupItem,
  SetupItemId,
  SetupState,
  SetupStatus,
  TailscaleStatus,
  ViewerWindowMode,
} from '../types';

/** 같은 네트워크 검색을 켰을 때 OS 쪽에서 어떻게 끝나는가. `?lanResult=<이름>` 으로 고른다. */
export const MOCK_LAN_OUTCOMES = ['ok', 'denied', 'unknown'] as const;
export type MockLanOutcome = (typeof MOCK_LAN_OUTCOMES)[number];

export const MOCK_LAN_MODES: readonly LanDiscovery[] = ['ask', 'on', 'off'];

export function isLanOutcome(value: string | null): value is MockLanOutcome {
  return value !== null && (MOCK_LAN_OUTCOMES as readonly string[]).includes(value);
}

export function isLanMode(value: string | null): value is LanDiscovery {
  return value !== null && (MOCK_LAN_MODES as readonly string[]).includes(value);
}

const VIEWER_WINDOW_MODES: readonly ViewerWindowMode[] = ['fullscreen', 'maximized', 'window'];

/** 고른 적이 없을 때의 값. 셸과 같이 데스크톱은 최대화한 창이다. 모바일의 값은 쓰이지 않는다. */
function defaultViewerWindow(platform: AppInfo['platform']): ViewerWindowMode {
  return hasViewerWindows(platform) ? 'maximized' : 'window';
}

/** 고른 적이 없을 때의 값. 셸의 기본값과 같다. */
const DEFAULT_PICTURE_IN_PICTURE = true;
const DEFAULT_SWAP_CTRL_CMD = true;
const DEFAULT_INPUT_SOURCE_KEY = true;

function isViewerWindowMode(value: string): value is ViewerWindowMode {
  return (VIEWER_WINDOW_MODES as readonly string[]).includes(value);
}

export interface MockSetupOptions {
  onboardingSeen: boolean;
  lanDiscovery: LanDiscovery;
  lanOutcome: MockLanOutcome;
}

const SETTINGS_TARGETS: readonly SettingsTarget[] = [
  'localNetwork',
  'filesAndFolders',
  'paste',
  'firewallApps',
  'appDetails',
  'vpn',
];

/** 플랫폼마다 보여 줄 항목과 순서. docs/ARCHITECTURE.md 12절의 표와 같다. */
const ITEMS_BY_PLATFORM: Record<AppInfo['platform'], readonly SetupItemId[]> = {
  macos: ['tailscale', 'lanDiscovery', 'downloads', 'paste'],
  windows: ['tailscale', 'lanDiscovery'],
  linux: ['tailscale', 'lanDiscovery'],
  android: ['tailscale'],
  ios: ['tailscale'],
};

function tailscaleState(tailscale: TailscaleStatus): SetupState {
  if (tailscale.phase === 'running') return 'ok';
  if (tailscale.phase !== 'unknown') return 'needed';
  // Android: VPN 모양으로만 짐작한다. 켜져 있고 Tailscale 로 보일 때만 준비됐다고 한다.
  if (tailscale.vpnActive === null) return 'unknown';
  return tailscale.vpnActive && tailscale.vpnLooksLikeTailscale ? 'ok' : 'needed';
}

export class MockSetup {
  private onboardingSeen: boolean;
  private lanDiscovery: LanDiscovery;
  private viewerWindow: ViewerWindowMode;
  private pictureInPicture = DEFAULT_PICTURE_IN_PICTURE;
  private swapCtrlCmd = DEFAULT_SWAP_CTRL_CMD;
  private inputSourceKey = DEFAULT_INPUT_SOURCE_KEY;

  constructor(
    private readonly platform: AppInfo['platform'],
    private readonly options: MockSetupOptions,
  ) {
    this.onboardingSeen = options.onboardingSeen;
    this.lanDiscovery = options.lanDiscovery;
    this.viewerWindow = defaultViewerWindow(platform);
  }

  status(tailscale: TailscaleStatus): SetupStatus {
    return {
      platform: this.platform,
      onboardingSeen: this.onboardingSeen,
      lanDiscovery: this.lanDiscovery,
      viewerWindow: this.viewerWindow,
      pictureInPicture: this.pictureInPicture,
      swapCtrlCmd: this.swapCtrlCmd,
      inputSourceKey: this.inputSourceKey,
      items: ITEMS_BY_PLATFORM[this.platform].map((id) => this.item(id, tailscale)),
    };
  }

  /** 셸처럼 인자를 믿지 않고 확인한다. */
  setLanDiscovery(mode: string): void {
    if (!isLanMode(mode)) throw commandError('internal', `bad argument: mode=${mode}`);
    this.lanDiscovery = mode;
  }

  /** 값만 적어 둔다. 브라우저에는 원격 화면 창이 없으므로 여는 방식이 달라지는 것은 없다. */
  setViewerWindow(mode: string): void {
    if (!isViewerWindowMode(mode)) throw commandError('internal', `bad argument: mode=${mode}`);
    this.viewerWindow = mode;
  }

  /** 값만 적어 둔다. 브라우저에는 작은 창으로 넘어갈 원격 화면이 없다. */
  setPictureInPicture(enabled: boolean): void {
    this.pictureInPicture = enabled;
  }

  /** 값만 적어 둔다. 브라우저에는 키를 보낼 원격 화면이 없다. */
  setSwapCtrlCmd(enabled: boolean): void {
    this.swapCtrlCmd = enabled;
  }

  /** 값만 적어 둔다. 브라우저에는 키를 보낼 원격 화면이 없다. */
  setInputSourceKey(enabled: boolean): void {
    this.inputSourceKey = enabled;
  }

  markSeen(): void {
    this.onboardingSeen = true;
  }

  /** 홈 화면 위젯은 Android 에만 있다. 가짜 Android 의 홈 화면은 앱의 요청으로 위젯을 놓아 준다. */
  homeWidgetStatus(): HomeWidgetStatus {
    return { canPin: this.platform === 'android' };
  }

  /** 브라우저에는 홈 화면이 없으므로 놓이는 것은 없다. 셸처럼, 놓을 수 없는 플랫폼에서는 `notFound` 로 거절한다. */
  addHomeWidget(): void {
    if (!this.homeWidgetStatus().canPin) throw commandError('notFound', 'this platform has no home screen widget');
  }

  /** 주소는 고정 목록에서만 고른다. 브라우저에서는 OS 설정을 열 수 없으므로 목록에 있는지만 본다. */
  openSettings(target: string): void {
    if (!(SETTINGS_TARGETS as readonly string[]).includes(target)) {
      throw commandError('internal', `unknown settings target: ${target}`);
    }
  }

  /** 같은 네트워크 검색이 실제로 장치를 찾고 있는가. 켜져 있고 OS 가 허용했을 때만이다. */
  isLanSearchWorking(): boolean {
    return this.lanDiscovery === 'on' && this.options.lanOutcome === 'ok';
  }

  private item(id: SetupItemId, tailscale: TailscaleStatus): SetupItem {
    if (id === 'tailscale') return { id, state: tailscaleState(tailscale) };
    if (id === 'lanDiscovery') return { id, state: this.lanState() };
    // 파일 받기와 붙여넣기는 OS 가 허용 여부를 알려 주지 않는다.
    return { id, state: 'unknown' };
  }

  private lanState(): SetupState {
    if (this.lanDiscovery !== 'on') return 'optional';
    return this.options.lanOutcome;
  }
}
