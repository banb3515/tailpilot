// CommandError 를 사용자에게 보여 줄 문구로 바꾼다.

import type { I18n, MessageKey, Translate } from '../i18n';
import { isWithheld } from './errors';
import { readableShellText } from './shellText';
import type { CommandError, CommandErrorCode } from './types';

const ERROR_KEYS: Record<CommandErrorCode, MessageKey> = {
  invalidAddress: 'error.invalidAddress',
  invalidToken: 'error.invalidToken',
  unreachable: 'error.unreachable',
  notTailRemote: 'error.notTailRemote',
  notFound: 'error.notFound',
  internal: 'error.internal',
  withheld: 'error.withheld',
};

/**
 * 실패를 사용자에게 알리는 함수.
 * `summaryKey` 를 주면 오류 코드의 일반 문구 대신 「무엇을 하지 못했는지」로 말한다.
 */
export type ReportError = (error: CommandError, summaryKey?: MessageKey) => void;

/** 오류 코드에 맞는 설명. 셸이 준 `message` 는 기술 문구이고 한국어로만 쓰인 것도 있어서 그대로 보여 주지 않는다. */
export function errorMessage(t: Translate, error: CommandError): string {
  return t(ERROR_KEYS[error.code] ?? ERROR_KEYS.internal);
}

/**
 * 원인을 알 수 없는 오류(`internal`)일 때만, 셸이 준 문구를 덧붙일 수 있게 돌려준다.
 * 그 문구를 지금 화면 언어로 읽을 수 없으면(영어 화면에 한국어 문구) 덧붙이지 않는다.
 */
export function errorDetail({ locale, t }: I18n, error: CommandError): string | null {
  if (error.code !== 'internal') return null;
  const message = readableShellText(locale, error.message);
  return message ? t('error.detail', { message }) : null;
}

/**
 * 알림 한 줄로 보여 줄 문장.
 * 오류 코드의 일반 문구는 장치를 다루는 명령에 맞춰져 있다(`notFound` 는 「장치를 찾을 수 없습니다」).
 * Tailscale 앱·이 기기의 호스트·OS 설정을 다루는 명령은 같은 코드가 다른 뜻이므로 `summaryKey` 로 무엇을 못 했는지를 말한다.
 * 원인을 모르는 오류는 셸이 준 문구를 같이 보여 준다. 그래야 무엇이 막혔는지 알 수 있다. 그 문구는 문단을 따로 둔다.
 * 셸이 답을 싣지 않은 거절(`withheld`)은 「무엇을 하지 못했다」고 하지 않는다. 명령은 됐을 수도 있고, 답만 오지 않았다.
 */
export function describeFailure(i18n: I18n, error: CommandError, summaryKey?: MessageKey): string {
  const summary = summaryKey && !isWithheld(error) ? i18n.t(summaryKey) : errorMessage(i18n.t, error);
  const detail = errorDetail(i18n, error);
  return detail ? `${summary}\n${detail}` : summary;
}
