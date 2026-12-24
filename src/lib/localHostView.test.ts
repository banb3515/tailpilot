import { describe, expect, it } from 'vitest';
import { translatorFor } from '../i18n/translate';
import {
  localHostCardPhase,
  localHostIssueText,
  localHostStatusKey,
  startFailureDetail,
  startedAnnouncementKey,
} from './localHostView';
import type { LocalHostStatus } from './types';
import { makeLocalHostStatus } from '../test/factories';

const t = translatorFor('ko');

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
    const unverified = makeLocalHostStatus({ phase: 'running', issues: [{ kind: 'tailscale', detail: null }] });

    expect(localHostCardPhase(unverified, false)).toBe('runningWithIssues');
    expect(localHostCardPhase(unverified, true)).toBe('runningWithIssues');
    expect(localHostCardPhase(makeLocalHostStatus({ phase: 'running', issues: [] }), false)).toBe('running');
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

  it('announces nothing when the host did not come up, because the alert on screen says so', () => {
    expect(startedAnnouncementKey(makeLocalHostStatus({ phase: 'stopped' }))).toBeNull();
    expect(startedAnnouncementKey(makeLocalHostStatus({ phase: 'starting' }))).toBeNull();
  });
});

describe('localHostIssueText', () => {
  it('shows what the host said for a problem this build has no wording for', () => {
    const drifted = { kind: 'firewall', detail: 'UDP is blocked' } as unknown as LocalHostStatus['issues'][number];

    expect(localHostIssueText(t, drifted)).toBe('UDP is blocked');
    expect(localHostIssueText(t, { kind: 'other', detail: null })).toBe(
      'TailRemote 가 문제를 알렸습니다. TailRemote 를 열어 확인하세요.',
    );
  });
});

describe('startFailureDetail', () => {
  it('translates the cancelled administrator approval and passes other text through', () => {
    expect(startFailureDetail(t, 'Error: Administrator approval was cancelled while starting the TailRemote service.')).toBe(
      '관리자 승인이 취소되었습니다.',
    );
    expect(startFailureDetail(t, 'Timed out waiting for TailRemote host')).toBe('Timed out waiting for TailRemote host');
    expect(startFailureDetail(t, null)).toBeNull();
  });
});
