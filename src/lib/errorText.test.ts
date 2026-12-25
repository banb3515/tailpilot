import { describe, expect, it } from 'vitest';
import { i18nFor } from '../i18n/translate';
import { describeFailure, errorDetail, errorMessage } from './errorText';
import type { CommandError } from './types';

const ko = i18nFor('ko');
const en = i18nFor('en');

/** 셸이 답을 싣지 않을 때 보내는 문구. 한국어로만 쓰여 있다. */
const WITHHELD: CommandError = { code: 'withheld', message: '화면이 바뀌어 결과를 전달하지 않습니다' };

describe('describeFailure', () => {
  it('uses the wording of the error code for commands about devices', () => {
    expect(describeFailure(ko, { code: 'notFound', message: 'unknown device' })).toBe(
      '장치를 찾을 수 없습니다.\n목록을 새로 고친 뒤 다시 시도하세요.',
    );
  });

  it('says what could not be done when the same code means something else', () => {
    // Tailscale 앱이나 이 기기의 호스트가 없을 때도 셸은 `notFound` 로 거절한다.
    const text = describeFailure(ko, { code: 'notFound', message: 'not installed' }, 'tailscale.failed.openApp');

    expect(text).toBe('Tailscale 앱을 열지 못했습니다.');
  });

  it('adds what the shell said, as a paragraph of its own, only for an error of unknown cause', () => {
    expect(describeFailure(ko, { code: 'internal', message: 'open failed' }, 'localHost.openFailed')).toBe(
      'TailRemote 를 열지 못했습니다.\n자세히: open failed',
    );
    expect(describeFailure(ko, { code: 'internal', message: '' }, 'localHost.openFailed')).toBe(
      'TailRemote 를 열지 못했습니다.',
    );
    expect(describeFailure(ko, { code: 'internal', message: 'boom' })).toBe(
      '문제가 생겼습니다.\n잠시 뒤 다시 시도하세요.\n자세히: boom',
    );
  });

  it('leaves out a detail the shell wrote in Korean when the screen is in English', () => {
    const failure: CommandError = { code: 'internal', message: '설정 화면을 열지 못했습니다: not permitted' };

    expect(describeFailure(en, failure, 'setup.openSettingsFailed')).toBe(
      'Could not open the settings page.\nFind it in the system settings yourself.',
    );
    expect(describeFailure(ko, failure, 'setup.openSettingsFailed')).toBe(
      '설정 화면을 열지 못했습니다.\n시스템 설정에서 직접 찾아가 주세요.\n자세히: 설정 화면을 열지 못했습니다: not permitted',
    );
    expect(describeFailure(en, { code: 'internal', message: 'tailscale up: killed' })).toBe(
      'Something went wrong.\nTry again in a moment.\nDetails: tailscale up: killed',
    );
  });
});

describe('a reply the shell withheld', () => {
  it('is explained with a sentence in the language of the screen', () => {
    expect(errorMessage(ko.t, WITHHELD)).toBe(
      '다른 화면으로 넘어가는 중이라 결과를 받지 못했습니다.\n잠시 뒤 다시 시도하세요.',
    );
    expect(errorMessage(en.t, WITHHELD)).toBe(
      'The app was switching screens, so the result did not arrive.\nTry again in a moment.',
    );
  });

  it('is not reported as "could not do X": the command may well have worked, only its reply did not arrive', () => {
    expect(describeFailure(ko, WITHHELD, 'tailscale.failed.connect')).toBe(
      '다른 화면으로 넘어가는 중이라 결과를 받지 못했습니다.\n잠시 뒤 다시 시도하세요.',
    );
    expect(describeFailure(en, WITHHELD, 'localHost.openFailed')).toBe(
      'The app was switching screens, so the result did not arrive.\nTry again in a moment.',
    );
  });

  it('never shows the text of the shell, in either language', () => {
    expect(errorDetail(ko, WITHHELD)).toBeNull();
    expect(errorDetail(en, WITHHELD)).toBeNull();
    expect(describeFailure(en, WITHHELD)).not.toContain(WITHHELD.message);
    expect(describeFailure(ko, WITHHELD)).not.toContain(WITHHELD.message);
  });
});
