import { describe, expect, it } from 'vitest';
import { readableShellText } from './shellText';

describe('readableShellText', () => {
  it('shows text the shell wrote in Korean only on the Korean screen', () => {
    const fromShell = 'Tailscale 이 제한 시간 안에 응답하지 않았습니다';

    expect(readableShellText('ko', fromShell)).toBe(fromShell);
    expect(readableShellText('en', fromShell)).toBeNull();
  });

  it('hides a Korean sentence that wraps an English reason, because half of it cannot be read', () => {
    expect(readableShellText('en', 'TailRemote 를 열지 못했습니다: Unable to find application')).toBeNull();
  });

  it('shows what the host, Tailscale or the system said in English on every screen', () => {
    const fromHost = 'Timed out waiting for TailRemote host on 127.0.0.1:17581.';

    expect(readableShellText('ko', fromHost)).toBe(fromHost);
    expect(readableShellText('en', fromHost)).toBe(fromHost);
  });

  it('recognises Hangul written as separate jamo', () => {
    expect(readableShellText('en', 'ㅇㅋ')).toBeNull();
    expect(readableShellText('en', '\u1112\u1161\u11AB')).toBeNull();
  });

  it('has nothing to show for an empty or missing text', () => {
    expect(readableShellText('ko', '')).toBeNull();
    expect(readableShellText('en', null)).toBeNull();
    expect(readableShellText('en', undefined)).toBeNull();
  });
});
