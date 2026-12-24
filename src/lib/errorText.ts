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

/** 오류 코드에 맞는 설명. 셸이 준 `message` 는 영어 기술 문구라서 그대로 보여 주지 않는다. */
export function errorMessage(t: Translate, error: CommandError): string {
  return t(ERROR_KEYS[error.code] ?? ERROR_KEYS.internal);
}

/** 원인을 알 수 없는 오류(`internal`)일 때만, 셸이 준 문구를 덧붙일 수 있게 돌려준다. */
export function errorDetail(t: Translate, error: CommandError): string | null {
  if (error.code !== 'internal' || !error.message) return null;
  return t('error.detail', { message: error.message });
}
