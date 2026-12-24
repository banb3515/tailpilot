// 이 기기의 TailRemote 호스트 상태를 화면 문구의 재료로 옮기는 순수 함수. (docs/ARCHITECTURE.md 11절)

import type { MessageKey, Translate } from '../i18n';
import type { AppInfo, LocalHostIssue, LocalHostIssueKind, LocalHostPhase, LocalHostStatus } from './types';

/**
 * 화면에 그리는 단계. `unsupported`(Android 등)는 항목 자체를 보이지 않는다.
 * `runningWithIssues` 는 셸의 단계가 아니다. 떠 있기는 한데 문제가 딸려 온 호스트를 「준비됨」과 가르려고 여기서 만든다.
 */
export type LocalHostCardPhase = Exclude<LocalHostPhase, 'unsupported'> | 'runningWithIssues';

const SHELL_PHASES: readonly Exclude<LocalHostPhase, 'unsupported'>[] = [
  'notInstalled',
  'stopped',
  'starting',
  'running',
  'needsAttention',
];

/**
 * 지금 그릴 단계. 그리지 않을 때는 `null` 이다(상태를 아직 모름, 지원하지 않음, 이 빌드가 모르는 단계).
 * 「시작」을 기다리는 동안에는 「시작 중」으로 보이되, 그 사이 주기마다 읽은 상태가 먼저 준비됐다고 하면 그것을 따른다.
 */
export function localHostCardPhase(status: LocalHostStatus | null, isStarting: boolean): LocalHostCardPhase | null {
  if (!status) return null;
  const phase = SHELL_PHASES.find((known) => known === status.phase);
  if (!phase) return null;
  if (isStarting && phase === 'stopped') return 'starting';
  // 포트는 답하지만 tailnet 주소로 준비 상태를 읽지 못하면 셸이 `running` 에 문제를 붙여 보낸다.
  // 그 문제를 버리고 「준비됨」이라고 하지 않는다.
  if (phase === 'running' && status.issues.length > 0) return 'runningWithIssues';
  return phase;
}

const NOT_INSTALLED_KEYS: Partial<Record<AppInfo['platform'], MessageKey>> = {
  macos: 'localHost.notInstalled.macos',
  windows: 'localHost.notInstalled.windows',
};

const STATUS_KEYS: Record<Exclude<LocalHostCardPhase, 'notInstalled'>, MessageKey> = {
  stopped: 'localHost.stopped',
  starting: 'localHost.starting',
  running: 'localHost.running',
  runningWithIssues: 'localHost.runningWithIssues',
  needsAttention: 'localHost.needsAttention',
};

/** 상태 한 줄의 문구. 설치 안내는 「이 Mac」, 「이 PC」처럼 플랫폼에 맞춰 부른다. */
export function localHostStatusKey(phase: LocalHostCardPhase, platform: AppInfo['platform'] | null): MessageKey {
  if (phase !== 'notInstalled') return STATUS_KEYS[phase];
  return (platform && NOT_INSTALLED_KEYS[platform]) ?? 'localHost.notInstalled.other';
}

const ISSUE_KEYS: Record<Exclude<LocalHostIssueKind, 'other'>, MessageKey> = {
  screenRecording: 'localHost.issue.screenRecording',
  accessibility: 'localHost.issue.accessibility',
  tailscale: 'localHost.issue.tailscale',
  noDisplay: 'localHost.issue.noDisplay',
};

/** 호스트가 알린 문제 한 줄. 종류를 모르면 호스트가 준 설명을 그대로 보여 준다. */
export function localHostIssueText(t: Translate, issue: LocalHostIssue): string {
  const key = issue.kind === 'other' ? undefined : ISSUE_KEYS[issue.kind];
  return key ? t(key) : issue.detail || t('localHost.issue.other');
}

/** 원본 호스트가 관리자 승인 창을 취소했을 때 내는 문구의 일부. 이 문구만 우리말로 바꿔 보여 준다. */
const ADMIN_CANCELLED_FINGERPRINT = 'administrator approval was cancelled';

/** 「시작」이 실패했을 때 덧붙일 설명. 호스트가 준 문구가 없으면 `null`. */
export function startFailureDetail(t: Translate, detail: string | null): string | null {
  if (!detail) return null;
  return detail.toLowerCase().includes(ADMIN_CANCELLED_FINGERPRINT) ? t('localHost.adminCancelled') : detail;
}

/**
 * 「시작」을 눌러 호스트가 떴을 때 화면 읽기 프로그램에 들려줄 말.
 * 뜨지 못했으면 `null` 이다. 그때는 화면의 경고(`role="alert"`)가 알린다.
 */
export function startedAnnouncementKey(status: LocalHostStatus): MessageKey | null {
  const phase = localHostCardPhase(status, false);
  if (phase === 'running') return 'live.localHost.ready';
  if (phase === 'runningWithIssues' || phase === 'needsAttention') return 'live.localHost.attention';
  return null;
}
