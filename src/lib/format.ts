// 장치·Viewer 값을 화면 문구의 재료로 바꾸는 순수 함수.

import type { Device, ViewerState } from './types';

export type NetworkPathKind = 'direct' | 'relay' | 'lan' | 'unknown';

export interface NetworkPathInfo {
  kind: NetworkPathKind;
  /** 릴레이일 때의 지역 코드. 모르면 `null`. */
  region: string | null;
}

const DIRECT_PATH = 'direct';
const RELAY_PATH = 'relay';
const RELAY_SEPARATOR = ':';

/** `networkPath` 는 'direct' 또는 'relay:<지역>' 이다. LAN 모드 호스트에는 값이 없다. */
export function networkPathInfo(device: Pick<Device, 'networkPath' | 'kind'>): NetworkPathInfo {
  const path = device.networkPath;
  if (path === DIRECT_PATH) return { kind: 'direct', region: null };
  if (path === RELAY_PATH || path?.startsWith(RELAY_PATH + RELAY_SEPARATOR)) {
    const region = path.slice(RELAY_PATH.length + RELAY_SEPARATOR.length);
    return { kind: 'relay', region: region || null };
  }
  if (device.kind === 'direct') return { kind: 'lan', region: null };
  return { kind: 'unknown', region: null };
}

export function formatResolution(width: number, height: number): string {
  return `${width}×${height}`;
}

/** "H265 · 2560×1440 · 60fps" 처럼 아는 값만 잇는다. 아는 값이 없으면 `null`. */
export function streamSummary(viewer: ViewerState): string | null {
  const parts: string[] = [];
  if (viewer.codec) parts.push(viewer.codec);
  if (viewer.width !== null && viewer.height !== null) {
    parts.push(formatResolution(viewer.width, viewer.height));
  }
  if (viewer.fps !== null) parts.push(`${Math.round(viewer.fps)}fps`);
  return parts.length > 0 ? parts.join(' · ') : null;
}

/** 남이 정한 이름을 확인 창의 문장에 넣을 때의 최대 글자 수. 직접 붙이는 별칭의 한도와 같다. */
export const DISPLAY_NAME_MAX_CHARS = 64;
const ELLIPSIS = '…';
/** 줄을 바꾸거나 화면에 보이지 않는 제어 문자(C0, C1, 줄·문단 구분). 빈칸 하나로 바꾼다. */
const CONTROL_CHARACTERS = /[\u0000-\u001F\u007F-\u009F\u2028\u2029]/g;
/** 글자의 읽는 방향을 바꾸는 문자. 이름 뒤에 오는 문장까지 뒤집어 보이게 할 수 있어서 뺀다. */
const DIRECTION_CHARACTERS = /[\u061C\u200E\u200F\u202A-\u202E\u2066-\u2069]/g;
const SPACE_RUNS = /\s+/g;

/**
 * 다른 기기가 스스로 정한 이름을 확인 창의 문장에 넣을 수 있게 다듬는다.
 * 방향을 바꾸는 문자와 제어 문자를 빼고, 한도보다 길면 잘라 말줄임표를 붙인다.
 * 줄이지 않으면 아주 긴 이름이 같이 확인해야 할 주소를 화면 밖으로 밀어낸다.
 */
export function shortName(name: string, maxChars: number = DISPLAY_NAME_MAX_CHARS): string {
  const plain = name.replace(DIRECTION_CHARACTERS, '').replace(CONTROL_CHARACTERS, ' ').replace(SPACE_RUNS, ' ').trim();
  // 문자열 길이가 아니라 글자(코드 포인트)로 센다. 그래야 이모지를 반으로 자르지 않는다.
  const characters = Array.from(plain);
  if (characters.length <= maxChars) return plain;
  return `${characters.slice(0, maxChars).join('')}${ELLIPSIS}`;
}

const SECOND_MS = 1000;
const RELATIVE_STEPS: ReadonlyArray<{ unit: Intl.RelativeTimeFormatUnit; ms: number; max: number }> = [
  { unit: 'minute', ms: 60 * SECOND_MS, max: 60 },
  { unit: 'hour', ms: 60 * 60 * SECOND_MS, max: 24 },
  { unit: 'day', ms: 24 * 60 * 60 * SECOND_MS, max: 30 },
  { unit: 'month', ms: 30 * 24 * 60 * 60 * SECOND_MS, max: 12 },
  { unit: 'year', ms: 365 * 24 * 60 * 60 * SECOND_MS, max: Number.POSITIVE_INFINITY },
];

/** RFC 3339 시각을 "3일 전" 같은 말로 바꾼다. 읽을 수 없는 값이면 `null`. */
export function formatRelativeTime(iso: string, locale: string, now: number): string | null {
  const then = Date.parse(iso);
  if (Number.isNaN(then)) return null;
  const elapsed = Math.max(0, now - then);
  const formatter = new Intl.RelativeTimeFormat(locale, { numeric: 'auto' });
  for (const step of RELATIVE_STEPS) {
    const amount = Math.max(1, Math.floor(elapsed / step.ms));
    if (amount < step.max) return formatter.format(-amount, step.unit);
  }
  return null;
}
