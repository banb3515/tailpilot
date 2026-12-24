// CommandError 를 사용자에게 보여 줄 문구로 바꾼다.

import type { MessageKey, Translate } from '../i18n';
import type { CommandError, CommandErrorCode } from './types';

const ERROR_KEYS: Record<CommandErrorCode, MessageKey> = {
  invalidAddress: 'error.invalidAddress',
  invalidToken: 'error.invalidToken',
  unreachable: 'error.unreachable',
  notTailRemote: 'error.notTailRemote',
  notFound: 'error.notFound',
  internal: 'error.internal',
};

/**
 * 실패를 사용자에게 알리는 함수.
 * `summaryKey` 를 주면 오류 코드의 일반 문구 대신 「무엇을 하지 못했는지」로 말한다.
 */
export type ReportError = (error: CommandError, summaryKey?: MessageKey) => void;

/** 오류 코드에 맞는 설명. 셸이 준 `message` 는 영어 기술 문구라서 그대로 보여 주지 않는다. */
export function errorMessage(t: Translate, error: CommandError): string {
  return t(ERROR_KEYS[error.code] ?? ERROR_KEYS.internal);
}

/** 원인을 알 수 없는 오류(`internal`)일 때만, 셸이 준 문구를 덧붙일 수 있게 돌려준다. */
export function errorDetail(t: Translate, error: CommandError): string | null {
  if (error.code !== 'internal' || !error.message) return null;
  return t('error.detail', { message: error.message });
}

/**
 * 알림 한 줄로 보여 줄 문장.
 * 오류 코드의 일반 문구는 장치를 다루는 명령에 맞춰져 있다(`notFound` 는 「장치를 찾을 수 없습니다」).
 * Tailscale 앱·이 기기의 호스트·OS 설정을 다루는 명령은 같은 코드가 다른 뜻이므로 `summaryKey` 로 무엇을 못 했는지를 말한다.
 * 원인을 모르는 오류는 셸이 준 문구를 같이 보여 준다. 그래야 무엇이 막혔는지 알 수 있다.
 */
export function describeFailure(t: Translate, error: CommandError, summaryKey?: MessageKey): string {
  const summary = summaryKey ? t(summaryKey) : errorMessage(t, error);
  const detail = errorDetail(t, error);
  return detail ? `${summary} ${detail}` : summary;
}
