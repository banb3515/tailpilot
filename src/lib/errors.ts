import type { CommandError, CommandErrorCode } from './types';

const KNOWN_CODES: readonly CommandErrorCode[] = [
  'invalidAddress',
  'invalidToken',
  'unreachable',
  'notTailRemote',
  'notFound',
  'internal',
  'withheld',
];

const UNKNOWN_ERROR_MESSAGE = 'Unknown error';

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

function isKnownCode(value: unknown): value is CommandErrorCode {
  return typeof value === 'string' && (KNOWN_CODES as readonly string[]).includes(value);
}

export function isCommandError(value: unknown): value is CommandError {
  return isRecord(value) && isKnownCode(value.code) && typeof value.message === 'string';
}

function describeUnknown(value: unknown): string {
  if (typeof value === 'string') return value || UNKNOWN_ERROR_MESSAGE;
  if (value instanceof Error) return value.message || value.name;
  if (isRecord(value)) {
    if (typeof value.message === 'string' && value.message) return value.message;
    if (typeof value.code === 'string' && value.code) return value.code;
    try {
      return JSON.stringify(value);
    } catch {
      // 순환 참조 같은 값은 문자열로 만들 수 없다. 아래 기본 문구로 넘긴다.
      return UNKNOWN_ERROR_MESSAGE;
    }
  }
  if (value === undefined || value === null) return UNKNOWN_ERROR_MESSAGE;
  return String(value);
}

/** 명령이 거절한 값을 CommandError 로 맞춘다. 모르는 모양은 전부 `internal` 이다. */
export function toCommandError(value: unknown): CommandError {
  if (isCommandError(value)) return { code: value.code, message: value.message };
  return { code: 'internal', message: describeUnknown(value) };
}

export function commandError(code: CommandErrorCode, message: string): CommandError {
  return { code, message };
}

/**
 * 셸이 답을 일부러 싣지 않은 거절인가. (docs/ARCHITECTURE.md 6절의 「Android 의 명령 답」)
 * Android 에서 `main` WebView 가 호스트 페이지로 넘어가는 동안 끝난 명령이 이렇게 온다. 명령이 실패한 것이 아니라
 * 답이 이 화면으로 오지 않은 것이다. 뒤에서 도는 읽기(탐색, 상태 읽기)는 알림도 상태 변화도 없이 버리고,
 * 사용자가 시킨 일은 오류 코드의 일반 문구로만 알린다. 셸이 준 문구는 보여 주지 않는다.
 * 셸이 포기한 열기를 거두고 목록 화면을 다시 부르는 짧은 동안에 온 `open_viewer` 도 이 코드로 거절된다(7절 「열기 감시」).
 * 그때는 열지 않은 것이고, 같은 일반 문구(잠시 뒤 다시 시도)로 알린다.
 */
export function isWithheld(error: CommandError): boolean {
  return error.code === 'withheld';
}
