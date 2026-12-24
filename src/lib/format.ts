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
