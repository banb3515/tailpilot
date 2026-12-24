import { describe, expect, it } from 'vitest';
import { translatorFor } from '../i18n/translate';
import { describeFailure } from './errorText';

const t = translatorFor('ko');

describe('describeFailure', () => {
  it('uses the wording of the error code for commands about devices', () => {
    expect(describeFailure(t, { code: 'notFound', message: 'unknown device' })).toBe(
      '장치를 찾을 수 없습니다. 목록을 새로 고친 뒤 다시 시도하세요.',
    );
  });

  it('says what could not be done when the same code means something else', () => {
    // Tailscale 앱이나 이 기기의 호스트가 없을 때도 셸은 `notFound` 로 거절한다.
    const text = describeFailure(t, { code: 'notFound', message: 'not installed' }, 'tailscale.failed.openApp');

    expect(text).toBe('Tailscale 앱을 열지 못했습니다.');
  });

  it('adds what the shell said only for an error of unknown cause', () => {
    expect(describeFailure(t, { code: 'internal', message: 'open failed' }, 'localHost.openFailed')).toBe(
      'TailRemote 를 열지 못했습니다. 자세히: open failed',
    );
    expect(describeFailure(t, { code: 'internal', message: '' }, 'localHost.openFailed')).toBe(
      'TailRemote 를 열지 못했습니다.',
    );
    expect(describeFailure(t, { code: 'internal', message: 'boom' })).toBe(
      '문제가 생겼습니다. 잠시 뒤 다시 시도하세요. 자세히: boom',
    );
  });
});
