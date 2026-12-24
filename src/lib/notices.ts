// 탐색 상태에서 「지금 사용자에게 알릴 것」을 고르는 순수 함수.

import type { DiscoveryState } from './discoveryState';
import type { CommandError, ProviderState } from './types';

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

export function deriveNotices(state: DiscoveryState): Notice[] {
  const notices: Notice[] = [];
  if (state.error) notices.push(notice('refreshFailed', null, state.error));

  if (state.tailnet) {
    const hasTailnetDevice = state.devices.some((device) => device.kind === 'tailnet');
    const fromProvider = providerNotice(state.tailnet.provider, hasTailnetDevice);
    if (fromProvider) notices.push(fromProvider);
    if (state.tailnet.httpsEnabled === false) notices.push(notice('httpsOff'));
  }

  if (state.mdns?.state === 'error') notices.push(notice('mdnsError', state.mdns.detail || null));
  return notices;
}

export function deriveScreenStatus(state: DiscoveryState): ScreenStatus {
  const notices = deriveNotices(state);
  if (state.devices.length > 0) return { banners: notices, empty: null };

  if (!state.settled && !state.error) return { banners: notices, empty: { kind: 'searching' } };

  const primary = notices.find((candidate) => PRIMARY_KINDS.includes(candidate.kind));
  if (!primary) return { banners: notices, empty: { kind: 'none' } };
  return {
    banners: notices.filter((candidate) => candidate !== primary),
    empty: { kind: 'notice', notice: primary },
  };
}
