import { describe, expect, it } from 'vitest';
import { i18nFor } from '../i18n/translate';
import {
  localHostCardPhase,
  localHostIssueText,
  localHostStatusKey,
  showsUncheckedHint,
  startFailureDetail,
  startedAnnouncementKey,
} from './localHostView';
import type { LocalHostStatus } from './types';
import { makeLocalHostStatus } from '../test/factories';

const ko = i18nFor('ko');
const en = i18nFor('en');
const { t } = ko;

/** 떠 있는 것만 알고 준비 상태는 읽지 못한 호스트. 이 기기의 tailnet 이름을 모를 때 셸이 이렇게 보낸다. */
const unchecked = makeLocalHostStatus({ phase: 'running', readinessChecked: false });

describe('localHostCardPhase', () => {
  it('draws nothing before the state is known or where a host cannot exist', () => {
    expect(localHostCardPhase(null, false)).toBeNull();
    expect(localHostCardPhase(makeLocalHostStatus({ phase: 'unsupported' }), false)).toBeNull();
  });

  it('draws nothing for a phase this build does not know', () => {
    const drifted = makeLocalHostStatus({ phase: 'paused' as LocalHostStatus['phase'] });

    expect(localHostCardPhase(drifted, false)).toBeNull();
  });

  it('shows a stopped host as starting while the start command runs', () => {
    expect(localHostCardPhase(makeLocalHostStatus({ phase: 'stopped' }), true)).toBe('starting');
    expect(localHostCardPhase(makeLocalHostStatus({ phase: 'stopped' }), false)).toBe('stopped');
  });

  it('prefers a state read meanwhile over the pending start', () => {
    expect(localHostCardPhase(makeLocalHostStatus({ phase: 'running' }), true)).toBe('running');
    expect(localHostCardPhase(makeLocalHostStatus({ phase: 'needsAttention' }), true)).toBe('needsAttention');
  });

  it('tells a running host that came with a problem apart from a ready one', () => {
    // 포트는 답하지만 tailnet 주소로 준비 상태를 읽지 못하면 셸이 `running` 에 문제를 붙여 보낸다.
    const unverified = makeLocalHostStatus({
      phase: 'running',
      issues: [{ kind: 'tailscale', detail: null }],
      readinessChecked: false,
    });

    expect(localHostCardPhase(unverified, false)).toBe('runningWithIssues');
    expect(localHostCardPhase(unverified, true)).toBe('runningWithIssues');
    expect(localHostCardPhase(makeLocalHostStatus({ phase: 'running', issues: [] }), false)).toBe('running');
  });

  it('tells a running host whose readiness was never read apart from a ready one', () => {
    expect(localHostCardPhase(unchecked, false)).toBe('runningUnchecked');
    expect(localHostCardPhase(unchecked, true)).toBe('runningUnchecked');
    expect(localHostCardPhase(makeLocalHostStatus({ phase: 'running', readinessChecked: true }), false)).toBe('running');
  });

  it('reads the flag only for a running host', () => {
    // 떠 있지 않은 단계에서는 확인할 것이 없다. 값이 어긋나게 와도 단계를 바꾸지 않는다.
    expect(localHostCardPhase(makeLocalHostStatus({ phase: 'stopped', readinessChecked: false }), false)).toBe('stopped');
    expect(
      localHostCardPhase(makeLocalHostStatus({ phase: 'needsAttention', readinessChecked: false }), false),
    ).toBe('needsAttention');
  });

  it('demotes a running host only when the shell says outright that it did not check', () => {
    // 값이 빠져 온 상태(이 값을 모르는 셸)는 예전처럼 다룬다. 「확인하지 못했다」는 말은 `false` 뿐이다.
    const withoutFlag = { ...makeLocalHostStatus({ phase: 'running' }), readinessChecked: undefined };

    expect(localHostCardPhase(withoutFlag as unknown as LocalHostStatus, false)).toBe('running');
  });
});

describe('localHostStatusKey', () => {
  it.each([
    ['macos', '이 Mac 에 TailRemote 가 설치되어 있지 않습니다'],
    ['windows', '이 PC 에 TailRemote 가 설치되어 있지 않습니다'],
    ['linux', '이 기기에 TailRemote 가 설치되어 있지 않습니다'],
    [null, '이 기기에 TailRemote 가 설치되어 있지 않습니다'],
  ] as const)('names the device for %s', (platform, text) => {
    expect(t(localHostStatusKey('notInstalled', platform))).toBe(text);
  });

  it('uses the wording of the host for the other phases', () => {
    expect(t(localHostStatusKey('stopped', 'macos'))).toBe('TailRemote 가 실행 중이 아닙니다');
    expect(t(localHostStatusKey('starting', 'macos'))).toBe('TailRemote 시작 중…');
    expect(t(localHostStatusKey('running', 'macos'))).toBe('준비됨');
    expect(t(localHostStatusKey('needsAttention', 'macos'))).toBe('설정 필요');
  });

  it('does not say "ready" for a running host that came with a problem', () => {
    expect(t(localHostStatusKey('runningWithIssues', 'macos'))).toBe('실행 중');
  });

  it('says "running", not "ready", for a host whose readiness was not read', () => {
    expect(t(localHostStatusKey('runningUnchecked', 'macos'))).toBe('실행 중');
    expect(en.t(localHostStatusKey('runningUnchecked', 'macos'))).toBe('Running');
  });
});

describe('showsUncheckedHint', () => {
  it('explains the missing check only while Tailscale is known not to be connected', () => {
    expect(showsUncheckedHint('runningUnchecked', 'stopped')).toBe(true);
    expect(showsUncheckedHint('runningUnchecked', 'needsLogin')).toBe(true);
    expect(showsUncheckedHint('runningUnchecked', 'notInstalled')).toBe(true);
    expect(showsUncheckedHint('runningUnchecked', 'starting')).toBe(true);
  });

  it('says nothing about Tailscale while Tailscale is connected or its state is unknown', () => {
    // 연결돼 있는데도 아직 읽지 못한 것은 잠깐이다(앱을 막 켰거나 계정을 막 바꿨다). 틀린 까닭을 대지 않는다.
    expect(showsUncheckedHint('runningUnchecked', 'running')).toBe(false);
    expect(showsUncheckedHint('runningUnchecked', null)).toBe(false);
  });

  it('is only for the unchecked phase', () => {
    expect(showsUncheckedHint('running', 'stopped')).toBe(false);
    expect(showsUncheckedHint('runningWithIssues', 'stopped')).toBe(false);
    expect(showsUncheckedHint('stopped', 'stopped')).toBe(false);
  });
});

describe('startedAnnouncementKey', () => {
  it('announces ready only for a host without problems', () => {
    const withIssue = [{ kind: 'tailscale', detail: null }] as const;

    expect(startedAnnouncementKey(makeLocalHostStatus({ phase: 'running' }))).toBe('live.localHost.ready');
    expect(startedAnnouncementKey(makeLocalHostStatus({ phase: 'running', issues: [...withIssue] }))).toBe(
      'live.localHost.attention',
    );
    expect(startedAnnouncementKey(makeLocalHostStatus({ phase: 'needsAttention', issues: [...withIssue] }))).toBe(
      'live.localHost.attention',
    );
  });

  it('announces running, never ready, for a host whose readiness was not read', () => {
    const key = startedAnnouncementKey(unchecked);

    expect(key).toBe('live.localHost.running');
    expect(key && t(key)).toBe('이 기기의 TailRemote 가 실행 중입니다.');
    expect(key && en.t(key)).toBe('TailRemote is running on this device.');
  });

  it('announces nothing when the host did not come up, because the alert on screen says so', () => {
    expect(startedAnnouncementKey(makeLocalHostStatus({ phase: 'stopped' }))).toBeNull();
    expect(startedAnnouncementKey(makeLocalHostStatus({ phase: 'starting' }))).toBeNull();
  });
});

describe('localHostIssueText', () => {
  it('shows what the host said for a problem this build has no wording for', () => {
    const drifted = { kind: 'firewall', detail: 'UDP is blocked' } as unknown as LocalHostStatus['issues'][number];

    expect(localHostIssueText(ko, drifted)).toBe('UDP is blocked');
    expect(localHostIssueText(ko, { kind: 'other', detail: null })).toBe(
      'TailRemote 가 문제를 알렸습니다. TailRemote 를 열어 확인하세요.',
    );
  });

  it('uses the general wording when the shell described the problem in Korean and the screen is in English', () => {
    const fromShell = { kind: 'other', detail: '호스트가 HTTP 403 으로 답했습니다' } as const;

    expect(localHostIssueText(ko, fromShell)).toBe('호스트가 HTTP 403 으로 답했습니다');
    expect(localHostIssueText(en, fromShell)).toBe('TailRemote reported a problem. Open TailRemote to see it.');
  });
});

describe('startFailureDetail', () => {
  it('translates the cancelled administrator approval and passes other text through', () => {
    expect(startFailureDetail(ko, 'Error: Administrator approval was cancelled while starting the TailRemote service.')).toBe(
      '관리자 승인이 취소되었습니다.',
    );
    expect(startFailureDetail(ko, 'Timed out waiting for TailRemote host')).toBe('Timed out waiting for TailRemote host');
    expect(startFailureDetail(ko, null)).toBeNull();
  });

  it('leaves out a reason the shell wrote in Korean when the screen is in English', () => {
    expect(startFailureDetail(en, '실행 파일을 찾지 못했습니다')).toBeNull();
    expect(startFailureDetail(ko, '실행 파일을 찾지 못했습니다')).toBe('실행 파일을 찾지 못했습니다');
    expect(startFailureDetail(en, 'Timed out waiting for TailRemote host')).toBe('Timed out waiting for TailRemote host');
  });
});
