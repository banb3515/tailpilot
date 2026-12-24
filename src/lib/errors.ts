import type { CommandError, CommandErrorCode } from './types';

const KNOWN_CODES: readonly CommandErrorCode[] = [
  'invalidAddress',
  'invalidToken',
  'unreachable',
  'notTailRemote',
  'notFound',
  'internal',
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
