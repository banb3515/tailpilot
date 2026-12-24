import { describe, expect, it } from 'vitest';
import { DISPLAY_NAME_MAX_CHARS, formatRelativeTime, networkPathInfo, shortName, streamSummary } from './format';
import { makeViewer } from '../test/factories';

describe('networkPathInfo', () => {
  it('reads a direct Tailscale path', () => {
    expect(networkPathInfo({ networkPath: 'direct', kind: 'tailnet' })).toEqual({ kind: 'direct', region: null });
  });

  it('reads a relay path with its region', () => {
    expect(networkPathInfo({ networkPath: 'relay:tok', kind: 'tailnet' })).toEqual({ kind: 'relay', region: 'tok' });
  });

  it('reads a relay path without a region', () => {
    expect(networkPathInfo({ networkPath: 'relay', kind: 'tailnet' })).toEqual({ kind: 'relay', region: null });
    expect(networkPathInfo({ networkPath: 'relay:', kind: 'tailnet' })).toEqual({ kind: 'relay', region: null });
  });

  it('labels a LAN-mode host without a path as LAN', () => {
    expect(networkPathInfo({ networkPath: null, kind: 'direct' })).toEqual({ kind: 'lan', region: null });
  });

  it('reports unknown for a Tailscale host without a path', () => {
    expect(networkPathInfo({ networkPath: null, kind: 'tailnet' })).toEqual({ kind: 'unknown', region: null });
  });
});

describe('streamSummary', () => {
  it('joins codec, resolution and frame rate', () => {
    expect(streamSummary(makeViewer())).toBe('H265 · 2560×1440 · 60fps');
  });

  it('skips the values it does not know', () => {
    expect(streamSummary(makeViewer({ codec: null, fps: 59.94 }))).toBe('2560×1440 · 60fps');
    expect(streamSummary(makeViewer({ width: null, fps: null }))).toBe('H265');
  });

  it('returns null when nothing is known', () => {
    expect(streamSummary(makeViewer({ codec: null, width: null, height: null, fps: null }))).toBeNull();
  });
});

describe('formatRelativeTime', () => {
  const now = Date.parse('2026-01-10T12:00:00Z');

  it.each([
    ['2026-01-10T11:59:50Z', '1 minute ago'],
    ['2026-01-10T11:15:00Z', '45 minutes ago'],
    ['2026-01-10T07:00:00Z', '5 hours ago'],
    ['2026-01-07T12:00:00Z', '3 days ago'],
    ['2025-10-10T12:00:00Z', '3 months ago'],
    ['2023-01-10T12:00:00Z', '3 years ago'],
  ])('describes %s as %s', (iso, expected) => {
    expect(formatRelativeTime(iso, 'en', now)).toBe(expected);
  });

  it('speaks Korean', () => {
    expect(formatRelativeTime('2026-01-07T12:00:00Z', 'ko', now)).toBe('3일 전');
  });

  it('treats a time in the future as just now', () => {
    expect(formatRelativeTime('2026-01-10T12:05:00Z', 'en', now)).toBe('1 minute ago');
  });

  it('returns null for a value that is not a date', () => {
    expect(formatRelativeTime('not a date', 'en', now)).toBeNull();
  });
});

describe('shortName', () => {
  it('leaves an ordinary name as it is', () => {
    expect(shortName('Desk iMac')).toBe('Desk iMac');
    expect(shortName('거실 미니 PC')).toBe('거실 미니 PC');
  });

  it('cuts a name that is longer than the limit and marks the cut', () => {
    const long = '가'.repeat(DISPLAY_NAME_MAX_CHARS + 40);

    const shown = shortName(long);

    expect(Array.from(shown)).toHaveLength(DISPLAY_NAME_MAX_CHARS + 1);
    expect(shown.endsWith('…')).toBe(true);
    expect(shown.startsWith('가'.repeat(DISPLAY_NAME_MAX_CHARS))).toBe(true);
  });

  it('keeps a name of exactly the limit whole', () => {
    const exact = 'a'.repeat(DISPLAY_NAME_MAX_CHARS);

    expect(shortName(exact)).toBe(exact);
  });

  it('does not cut through the middle of an emoji', () => {
    const shown = shortName('😀'.repeat(DISPLAY_NAME_MAX_CHARS + 5));

    expect(shown).toBe(`${'😀'.repeat(DISPLAY_NAME_MAX_CHARS)}…`);
  });

  it('drops characters that change the reading direction or cannot be seen as text', () => {
    // 오른쪽에서 왼쪽으로 뒤집는 문자(U+202E)로 「evil」을 「live」처럼 보이게 하는 이름.
    expect(shortName('\u202Eevil\u202C PC')).toBe('evil PC');
    expect(shortName('\u2066a\u2069\u200Eb\u200Fc\u061C')).toBe('abc');
    expect(shortName('line1\nline2\ttab\u0000\u0085\u2028end')).toBe('line1 line2 tab end');
  });

  it('collapses runs of spaces and trims the ends', () => {
    expect(shortName('   Desk     iMac   ')).toBe('Desk iMac');
  });
});
