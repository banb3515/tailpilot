// 이 기기의 TailRemote 호스트 상태를 화면 문구의 재료로 옮기는 순수 함수. (docs/ARCHITECTURE.md 11절)

import type { I18n, MessageKey } from '../i18n';
import { readableShellText } from './shellText';
import type {
  AppInfo,
  LocalHostIssue,
  LocalHostIssueKind,
  LocalHostPhase,
  LocalHostStatus,
  TailscalePhase,
} from './types';

/**
 * 화면에 그리는 단계. `unsupported`(Android 등)는 항목 자체를 보이지 않는다.
 * `runningWithIssues` 와 `runningUnchecked` 는 셸의 단계가 아니다. 떠 있기는 한데 「준비됨」이라고 할 수 없는
 * 호스트를 가르려고 여기서 만든다: 문제가 딸려 왔거나, 준비 상태를 읽지 못했거나.
 */
export type LocalHostCardPhase = Exclude<LocalHostPhase, 'unsupported'> | 'runningWithIssues' | 'runningUnchecked';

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
  if (phase !== 'running') return phase;
  // 포트는 답하지만 tailnet 주소로 준비 상태를 읽지 못하면 셸이 `running` 에 문제를 붙여 보낸다.
  // 그 문제를 버리고 「준비됨」이라고 하지 않는다.
  if (status.issues.length > 0) return 'runningWithIssues';
  // 이 기기의 tailnet 이름을 몰라 묻지도 못했으면 문제 없이 `running` 만 온다. 떠 있다는 것만 아는 상태다.
  // 「확인하지 못했다」는 말은 `false` 뿐이다. 값이 빠져 온 상태는 예전처럼 다룬다.
  if (status.readinessChecked === false) return 'runningUnchecked';
  return 'running';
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
  runningUnchecked: 'localHost.runningUnchecked',
  needsAttention: 'localHost.needsAttention',
};

/** 상태 한 줄의 문구. 설치 안내는 「이 Mac」, 「이 PC」처럼 플랫폼에 맞춰 부른다. */
export function localHostStatusKey(phase: LocalHostCardPhase, platform: AppInfo['platform'] | null): MessageKey {
  if (phase !== 'notInstalled') return STATUS_KEYS[phase];
  return (platform && NOT_INSTALLED_KEYS[platform]) ?? 'localHost.notInstalled.other';
}

/**
 * 준비 상태를 읽지 못한 까닭을 한 줄로 덧붙일지.
 * 셸은 Tailscale 이 알려 준 이 기기의 이름으로 준비 상태를 읽는다. 그래서 위쪽 상태 줄이 「Tailscale 이
 * 연결돼 있지 않다」고 말하는 동안에만 그 까닭을 댄다. 연결돼 있는데도 아직 읽지 못한 것은 잠깐이고
 * (앱을 막 켰거나 계정을 막 바꿨다), Tailscale 상태를 모를 때는 까닭도 모른다. 그때는 「실행 중」만 보인다.
 */
export function showsUncheckedHint(phase: LocalHostCardPhase, tailscalePhase: TailscalePhase | null): boolean {
  return phase === 'runningUnchecked' && tailscalePhase !== null && tailscalePhase !== 'running';
}

const ISSUE_KEYS: Record<Exclude<LocalHostIssueKind, 'other'>, MessageKey> = {
  screenRecording: 'localHost.issue.screenRecording',
  accessibility: 'localHost.issue.accessibility',
  tailscale: 'localHost.issue.tailscale',
  noDisplay: 'localHost.issue.noDisplay',
};

/**
 * 호스트가 알린 문제 한 줄. 종류를 모르면 호스트가 준 설명을 그대로 보여 준다.
 * 설명이 셸의 한국어 문구인데 화면이 영어면 일반 문구로 대신한다.
 */
export function localHostIssueText({ locale, t }: I18n, issue: LocalHostIssue): string {
  const key = issue.kind === 'other' ? undefined : ISSUE_KEYS[issue.kind];
  return key ? t(key) : (readableShellText(locale, issue.detail) ?? t('localHost.issue.other'));
}

/** 원본 호스트가 관리자 승인 창을 취소했을 때 내는 문구의 일부. 이 문구만 우리말로 바꿔 보여 준다. */
const ADMIN_CANCELLED_FINGERPRINT = 'administrator approval was cancelled';

/** 「시작」이 실패했을 때 덧붙일 설명. 보여 줄 수 있는 문구가 없으면 `null`. */
export function startFailureDetail({ locale, t }: I18n, detail: string | null): string | null {
  if (!detail) return null;
  if (detail.toLowerCase().includes(ADMIN_CANCELLED_FINGERPRINT)) return t('localHost.adminCancelled');
  return readableShellText(locale, detail);
}

/**
 * 「시작」을 눌러 호스트가 떴을 때 화면 읽기 프로그램에 들려줄 말.
 * 뜨지 못했으면 `null` 이다. 그때는 화면의 경고(`role="alert"`)가 알린다.
 * 「준비됐다」는 준비 상태를 실제로 읽었을 때만 말한다. 읽지 못했으면 「실행 중」이라고만 한다.
 */
export function startedAnnouncementKey(status: LocalHostStatus): MessageKey | null {
  const phase = localHostCardPhase(status, false);
  if (phase === 'running') return 'live.localHost.ready';
  if (phase === 'runningUnchecked') return 'live.localHost.running';
  if (phase === 'runningWithIssues' || phase === 'needsAttention') return 'live.localHost.attention';
  return null;
}
