// 가짜 셸이 명령 인자를 꺼내는 작은 도우미. 형식이 틀리면 실제 셸처럼 오류로 거절한다.

import type { CommandArgs } from '../backend';
import { commandError } from '../errors';

export function stringArg(args: CommandArgs, key: string): string {
  const value = args[key];
  if (typeof value !== 'string') throw commandError('internal', `missing argument: ${key}`);
  return value;
}

export function booleanArg(args: CommandArgs, key: string): boolean {
  const value = args[key];
  if (typeof value !== 'boolean') throw commandError('internal', `bad argument: ${key}`);
  return value;
}

export function optionalStringArg(args: CommandArgs, key: string): string | null {
  const value = args[key];
  if (value === undefined || value === null) return null;
  if (typeof value !== 'string') throw commandError('internal', `bad argument: ${key}`);
  return value.trim() || null;
}
