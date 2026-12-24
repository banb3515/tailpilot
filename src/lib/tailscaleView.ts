// Tailscale 상태를 「무엇을 말하고 어떤 버튼을 낼지」로 옮기는 순수 함수.
// 첫 화면의 상태 줄과 설정 안내가 같은 결과를 쓴다. (docs/ARCHITECTURE.md 10절)

import type { MessageKey } from '../i18n';
import { TAILSCALE_MACHINES_ADMIN_URL, isHttpsUrl } from './links';
import type { TailscalePhase, TailscaleStatus } from './types';

export type TailscaleTone = 'ok' | 'muted' | 'warning' | 'danger';
export type TailscaleGlyph = 'check' | 'spinner' | 'pause' | 'lock' | 'cross' | 'alert' | 'info' | 'help';

export interface TailscaleSummary {
  tone: TailscaleTone;
  /** 색만으로 구분하지 않도록 상태마다 다른 모양을 쓴다. */
  glyph: TailscaleGlyph;
  titleKey: MessageKey;
  bodyKey: MessageKey | null;
}

/** 버튼이 부르는 일. 전부 사용자가 눌렀을 때만 실행한다. */
export type TailscaleCommand = 'connect' | 'openApp' | 'recheck';

export type TailscaleAction =
  | { type: 'command'; command: TailscaleCommand; labelKey: MessageKey }
  | { type: 'link'; labelKey: MessageKey; url: string };

export interface TailscaleViewContext {
  /** 상태를 아직 한 번도 받지 못했고 읽는 중이다. */
  isLoading: boolean;
  /** `starting` 이 오래 이어지고 있다. 그때부터 「Tailscale 열기」를 권한다. */
  isStartingLong: boolean;
}

const LOADING: TailscaleSummary = { tone: 'muted', glyph: 'spinner', titleKey: 'tailscale.loading', bodyKey: null };
/** 상태를 읽지 못했거나, 셸이 이 빌드가 모르는 단계를 보냈을 때. */
const UNAVAILABLE: TailscaleSummary = { tone: 'muted', glyph: 'help', titleKey: 'tailscale.unavailable', bodyKey: null };

const SUMMARIES: Record<Exclude<TailscalePhase, 'unknown'>, TailscaleSummary> = {
  running: { tone: 'ok', glyph: 'check', titleKey: 'tailscale.running', bodyKey: null },
  starting: { tone: 'muted', glyph: 'spinner', titleKey: 'tailscale.starting', bodyKey: null },
  stopped: { tone: 'warning', glyph: 'pause', titleKey: 'tailscale.stopped', bodyKey: null },
  needsLogin: { tone: 'warning', glyph: 'lock', titleKey: 'tailscale.needsLogin', bodyKey: null },
  needsApproval: {
    tone: 'warning',
    glyph: 'info',
    titleKey: 'tailscale.needsApproval',
    bodyKey: 'tailscale.needsApproval.body',
  },
  unreachable: { tone: 'warning', glyph: 'pause', titleKey: 'tailscale.unreachable', bodyKey: null },
  notInstalled: {
    tone: 'warning',
    glyph: 'cross',
    titleKey: 'tailscale.notInstalled',
    bodyKey: 'tailscale.notInstalled.body',
  },
  accessDenied: {
    tone: 'warning',
    glyph: 'lock',
    titleKey: 'tailscale.accessDenied',
    bodyKey: 'tailscale.accessDenied.body',
  },
  inUseOtherUser: {
    tone: 'warning',
    glyph: 'info',
    titleKey: 'tailscale.inUseOtherUser',
    bodyKey: 'tailscale.inUseOtherUser.body',
  },
  error: { tone: 'danger', glyph: 'alert', titleKey: 'tailscale.error', bodyKey: null },
};

const STARTING_LONG: TailscaleSummary = { ...SUMMARIES.starting, bodyKey: 'tailscale.starting.body' };

function looksConnectedByVpn(status: TailscaleStatus): boolean {
  return status.vpnActive === true && status.vpnLooksLikeTailscale === true;
}

/**
 * Android 에서 Tailscale 앱이 설치돼 있지 않은가.
 * 그 기기의 단계는 늘 `unknown` 이라 `notInstalled` 가 오지 않는다. 설치 여부는 `installed` 로만 안다.
 * VPN 정보를 아직 얻지 못했거나(아무것도 모름), Tailscale 로 보이는 VPN 이 켜져 있으면 없다고 하지 않는다.
 */
export function isTailscaleAppMissing(status: TailscaleStatus): boolean {
  if (status.phase !== 'unknown' || status.installed) return false;
  return status.vpnActive !== null && !looksConnectedByVpn(status);
}

/** Android: 다른 앱의 상태는 읽을 수 없어서 VPN 이 켜졌는지와 그 모양으로만 말한다. 짐작임을 문구에 밝힌다. */
function vpnSummary(status: TailscaleStatus): TailscaleSummary {
  if (status.vpnActive === null) {
    return { tone: 'muted', glyph: 'help', titleKey: 'tailscale.vpn.unknown', bodyKey: null };
  }
  if (looksConnectedByVpn(status)) {
    return { tone: 'ok', glyph: 'check', titleKey: 'tailscale.vpn.on', bodyKey: 'tailscale.vpn.on.body' };
  }
  if (isTailscaleAppMissing(status)) {
    // 앱이 없는데 「VPN 을 켜라」고 하면 할 수 있는 일이 없다. 설치부터 안내한다.
    return { ...SUMMARIES.notInstalled, bodyKey: 'tailscale.vpn.notInstalled.body' };
  }
  if (!status.vpnActive) {
    return { tone: 'warning', glyph: 'pause', titleKey: 'tailscale.vpn.off', bodyKey: 'tailscale.vpn.off.body' };
  }
  return { tone: 'warning', glyph: 'info', titleKey: 'tailscale.vpn.other', bodyKey: 'tailscale.vpn.other.body' };
}

export function summarizeTailscale(status: TailscaleStatus | null, context: TailscaleViewContext): TailscaleSummary {
  if (!status) return context.isLoading ? LOADING : UNAVAILABLE;
  if (status.phase === 'unknown') return vpnSummary(status);
  if (status.phase === 'starting' && context.isStartingLong) return STARTING_LONG;
  // 형식으로는 항상 있는 키지만, 셸이 이 빌드가 모르는 단계를 보내면 없다.
  return SUMMARIES[status.phase] ?? UNAVAILABLE;
}

const CONNECT: TailscaleAction = { type: 'command', command: 'connect', labelKey: 'tailscale.action.connect' };
const REQUEST_CONNECT: TailscaleAction = {
  type: 'command',
  command: 'connect',
  labelKey: 'tailscale.action.requestConnect',
};
const RECHECK: TailscaleAction = { type: 'command', command: 'recheck', labelKey: 'tailscale.action.recheck' };
const ADMIN_CONSOLE: TailscaleAction = {
  type: 'link',
  labelKey: 'tailscale.action.adminConsole',
  url: TAILSCALE_MACHINES_ADMIN_URL,
};

function openApp(status: TailscaleStatus, labelKey: MessageKey = 'tailscale.action.openApp'): TailscaleAction[] {
  return status.canOpenApp ? [{ type: 'command', command: 'openApp', labelKey }] : [];
}

function link(labelKey: MessageKey, url: string | null): TailscaleAction[] {
  return isHttpsUrl(url) ? [{ type: 'link', labelKey, url }] : [];
}

/**
 * 지금 상태에서 낼 버튼과 링크. 첫 번째가 주된 행동이다.
 * `needsLogin`, `needsApproval`, `starting` 에서는 연결을 시도하지 않고 Tailscale 앱이나 관리 콘솔로 보낸다.
 */
export function tailscaleActions(status: TailscaleStatus | null, context: TailscaleViewContext): TailscaleAction[] {
  if (!status) return context.isLoading ? [] : [RECHECK];
  switch (status.phase) {
    case 'running':
      return [];
    case 'starting':
      return context.isStartingLong ? openApp(status) : [];
    case 'stopped':
      return status.canConnect ? [CONNECT] : openApp(status);
    case 'needsLogin':
      return [...openApp(status, 'tailscale.action.login'), ...link('tailscale.action.loginPage', status.authUrl)];
    case 'needsApproval':
      return [ADMIN_CONSOLE];
    case 'unreachable':
    case 'accessDenied':
    case 'inUseOtherUser':
      return openApp(status);
    case 'notInstalled':
      return link('tailscale.action.download', status.downloadUrl);
    case 'unknown':
      if (isTailscaleAppMissing(status)) return link('tailscale.action.download', status.downloadUrl);
      return [...(status.canConnect ? [REQUEST_CONNECT] : []), ...openApp(status)];
    case 'error':
    default:
      return [RECHECK];
  }
}

/** 계정 메뉴를 낼 수 있는가. 전환 권한이 있고 고를 계정이 둘 이상일 때만이다. */
export function canShowAccountMenu(status: TailscaleStatus | null): status is TailscaleStatus {
  return status !== null && status.canSwitch && status.accounts.length > 1;
}

/** 지금 쓰는 계정의 표시 이름. 없으면 `null`. */
export function currentAccountLabel(status: TailscaleStatus): string | null {
  return status.accounts.find((account) => account.current)?.label ?? null;
}

/**
 * 사용자가 시킨 「연결」이 끝난 뒤의 상태에서, 따로 알려야 할 실패가 있으면 그 문구의 키를 돌려준다.
 * 셸은 연결에 실패해도 오류 대신 상태를 돌려준다. 로그인·승인이 필요해졌다면 상태 줄이 그렇게 말해 주지만,
 * 여전히 「연결」을 누를 수 있는 채(꺼져 있음)로 돌아오면 화면이 누르기 전과 같아서 아무 일도 없던 것처럼 보인다.
 */
export function connectFailureKey(after: TailscaleStatus): MessageKey | null {
  if (!after.canConnect) return null;
  // Android 는 Tailscale 앱에 연결을 부탁할 뿐이다. 켜지지 않았으면 그 앱에서 확인하게 한다.
  return after.phase === 'unknown' ? 'tailscale.failed.connectVpn' : 'tailscale.failed.connect';
}

/**
 * 계정 전환이 끝난 뒤의 상태에서, 따로 알려야 할 실패가 있으면 그 문구의 키를 돌려준다.
 * 고른 계정이 지금 계정이 아니면 전환이 되지 않은 것이다. 바뀌었는데 꺼진 채로 남았으면 이어서 한 연결이 실패한 것이다.
 */
export function switchFailureKey(after: TailscaleStatus, accountId: string): MessageKey | null {
  const isSwitched = after.accounts.some((account) => account.id === accountId && account.current);
  return isSwitched ? connectFailureKey(after) : 'tailscale.failed.switch';
}
