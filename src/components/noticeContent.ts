// 알림 종류마다 무엇을 말하고 어떤 다음 행동을 권할지 정한 표.

import type { I18n, MessageKey } from '../i18n';
import { errorDetail, errorMessage } from '../lib/errorText';
import { TAILSCALE_DNS_ADMIN_URL, TAILSCALE_DOWNLOAD_URL } from '../lib/notices';
import type { Notice, NoticeKind } from '../lib/notices';
import { readableShellText } from '../lib/shellText';

export type NoticeTone = 'info' | 'warning' | 'danger';

export type NoticeAction =
  | { type: 'addDevice' }
  | { type: 'retry'; labelKey: MessageKey }
  | { type: 'link'; labelKey: MessageKey; url: string };

const RETRY: NoticeAction = { type: 'retry', labelKey: 'common.retry' };

interface NoticeSpec {
  tone: NoticeTone;
  titleKey: MessageKey;
  bodyKey: MessageKey | null;
  actions: NoticeAction[];
}

export interface NoticeText {
  tone: NoticeTone;
  title: string;
  body: string | null;
  /** 셸이 알려준 기술적인 설명. 작게 덧붙인다. */
  detail: string | null;
  actions: NoticeAction[];
}

const SPECS: Record<NoticeKind, NoticeSpec> = {
  refreshFailed: {
    tone: 'danger',
    titleKey: 'notice.refreshFailed.title',
    bodyKey: null,
    actions: [RETRY],
  },
  notRunning: {
    tone: 'warning',
    titleKey: 'notice.notRunning.title',
    bodyKey: 'notice.notRunning.body',
    actions: [{ type: 'addDevice' }],
  },
  notInstalled: {
    tone: 'warning',
    titleKey: 'notice.notInstalled.title',
    bodyKey: 'notice.notInstalled.body',
    actions: [
      { type: 'addDevice' },
      { type: 'link', labelKey: 'notice.notInstalled.action', url: TAILSCALE_DOWNLOAD_URL },
    ],
  },
  unsupported: {
    tone: 'info',
    titleKey: 'notice.unsupported.title',
    bodyKey: 'notice.unsupported.body',
    actions: [{ type: 'addDevice' }],
  },
  providerError: {
    tone: 'danger',
    titleKey: 'notice.providerError.title',
    bodyKey: 'notice.providerError.body',
    actions: [RETRY],
  },
  httpsOff: {
    tone: 'warning',
    titleKey: 'notice.https.title',
    bodyKey: 'notice.https.body',
    actions: [{ type: 'link', labelKey: 'notice.https.action', url: TAILSCALE_DNS_ADMIN_URL }],
  },
  mdnsError: {
    tone: 'info',
    titleKey: 'notice.mdnsError.title',
    bodyKey: null,
    actions: [],
  },
};

export function noticeText(i18n: I18n, notice: Notice): NoticeText {
  const { locale, t } = i18n;
  const spec = SPECS[notice.kind];
  const base = { tone: spec.tone, title: t(spec.titleKey), actions: spec.actions };
  if (notice.error) {
    return { ...base, body: errorMessage(t, notice.error), detail: errorDetail(i18n, notice.error) };
  }
  // 상태 설명은 Tailscale 이 준 값(`Stopped`)일 수도, 셸이 한국어로 쓴 문구일 수도 있다. 읽을 수 있는 것만 낸다.
  const detail = readableShellText(locale, notice.detail);
  return {
    ...base,
    body: spec.bodyKey ? t(spec.bodyKey) : null,
    detail: detail ? t('notice.state', { detail }) : null,
  };
}
