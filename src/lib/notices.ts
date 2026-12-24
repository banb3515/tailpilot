// 탐색 상태에서 「지금 사용자에게 알릴 것」을 고르는 순수 함수.

import type { DiscoveryState } from './discoveryState';
import type { CommandError, ProviderState, TailscalePhase } from './types';

export const TAILSCALE_DNS_ADMIN_URL = 'https://login.tailscale.com/admin/dns';
export const TAILSCALE_DOWNLOAD_URL = 'https://tailscale.com/download';

export type NoticeKind =
  | 'refreshFailed'
  | 'notRunning'
  | 'notInstalled'
  | 'unsupported'
  | 'providerError'
  | 'httpsOff'
  | 'mdnsError';

export interface Notice {
  kind: NoticeKind;
  /** 셸이 알려준 상태 설명(예: BackendState). 없으면 `null`. */
  detail: string | null;
  /** `refreshFailed` 일 때의 명령 오류. */
  error: CommandError | null;
}

export type EmptyContent =
  | { kind: 'searching' }
  | { kind: 'none' }
  | { kind: 'notice'; notice: Notice };

export interface ScreenStatus {
  /** 목록 위에 얇게 보여 줄 알림. */
  banners: Notice[];
  /** 장치가 하나도 없을 때 목록 자리에 보여 줄 내용. 장치가 있으면 `null`. */
  empty: EmptyContent | null;
}

/** 장치가 없을 때 빈 화면의 주인공이 될 수 있는 알림. 나머지는 배너로만 나온다. */
const PRIMARY_KINDS: readonly NoticeKind[] = [
  'refreshFailed',
  'notRunning',
  'notInstalled',
  'unsupported',
  'providerError',
];

export interface NoticeOptions {
  /**
   * 첫 화면 위쪽의 Tailscale 상태 줄이 보여 주고 있는 단계(`tailscale_status`). 상태를 모르면 `null`.
   * 상태 줄이 버튼과 함께 이미 말해 주는 것은 목록 쪽에서 되풀이하지 않는다.
   */
  tailscalePhase?: TailscalePhase | null;
}

/** 상태 줄이 살아 있으면 언제나 그쪽이 맡는 알림. 꺼짐·로그인 필요·설치 안 됨을 상태 줄이 더 정확히 가른다. */
const ALWAYS_COVERED: readonly NoticeKind[] = ['notRunning', 'notInstalled'];

function isCoveredByStatusLine(kind: NoticeKind, phase: TailscalePhase | null | undefined): boolean {
  if (phase === null || phase === undefined) return false;
  if (ALWAYS_COVERED.includes(kind)) return true;
  // 상태를 읽지 못했다는 말은 상태 줄도 같이 하고 있을 때만 줄인다.
  return kind === 'providerError' && phase === 'error';
}

function notice(kind: NoticeKind, detail: string | null = null, error: CommandError | null = null): Notice {
  return { kind, detail, error };
}

function providerNotice(provider: ProviderState, hasTailnetDevice: boolean): Notice | null {
  switch (provider.state) {
    case 'ok':
      return null;
    case 'notRunning':
      return notice('notRunning', provider.detail || null);
    case 'notInstalled':
      return notice('notInstalled');
    case 'unsupported':
      // Tailscale 장치를 이미 하나 알고 있으면 그 장치로 나머지를 찾으므로 안내가 필요 없다.
      return hasTailnetDevice ? null : notice('unsupported');
    case 'error':
      return notice('providerError', provider.detail || null);
  }
}

export function deriveNotices(state: DiscoveryState, options: NoticeOptions = {}): Notice[] {
  const notices: Notice[] = [];
  if (state.error) notices.push(notice('refreshFailed', null, state.error));

  if (state.tailnet) {
    const hasTailnetDevice = state.devices.some((device) => device.kind === 'tailnet');
    // 셸이 이 빌드가 모르는 상태 값을 보내면 알림이 없다(`undefined`). 그때도 화면은 그대로 그린다.
    const fromProvider = providerNotice(state.tailnet.provider, hasTailnetDevice) ?? null;
    if (fromProvider && !isCoveredByStatusLine(fromProvider.kind, options.tailscalePhase)) notices.push(fromProvider);
    if (state.tailnet.httpsEnabled === false) notices.push(notice('httpsOff'));
  }

  if (state.mdns?.state === 'error') notices.push(notice('mdnsError', state.mdns.detail || null));
  return notices;
}

export function deriveScreenStatus(state: DiscoveryState, options: NoticeOptions = {}): ScreenStatus {
  const notices = deriveNotices(state, options);
  if (state.devices.length > 0) return { banners: notices, empty: null };

  if (!state.settled && !state.error) return { banners: notices, empty: { kind: 'searching' } };

  const primary = notices.find((candidate) => PRIMARY_KINDS.includes(candidate.kind));
  if (!primary) return { banners: notices, empty: { kind: 'none' } };
  return {
    banners: notices.filter((candidate) => candidate !== primary),
    empty: { kind: 'notice', notice: primary },
  };
}
