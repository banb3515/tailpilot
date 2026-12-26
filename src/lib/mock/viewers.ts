// 가짜 Viewer 창. 창은 실제로 열지 않고 `viewer://state` 로 나갈 상태만 흉내 낸다.
//
// 셸처럼 열기 전에 호스트가 답하는지 먼저 확인한다(docs/ARCHITECTURE.md 6절 「Viewer 상태」, 「열기의 답」).
// 확인하는 동안은 창 없는 `opening` 이고, 닿지 못하면 `open_viewer` 를 거절하지 않고 까닭(`reason`)을 실은 실패 기록을 남긴다.
//   - 오프라인으로 보이는 장치는 응답하지 않는다(`noAnswer`).
//   - Tailscale 이 연결돼 있지 않으면 tailnet 장치에 닿지 못한다(`tailscaleOff`). 목록에 연결 가능으로 보여도 그렇다.
//   - 그 밖의 실패는 호스트 목록으로 꾸밀 수 없어서 `fail=<확인 결과>` 로 고른다(`MOCK_CONNECT_FAILURES`).
// 확인 결과에서 알릴 까닭을 고르는 표는 셸의 것과 같다(`src-tauri/src/connect.rs` 의 `failure_reason`).
//
// 실패 기록은 창이 아니다. 그 장치를 다시 열면 새로 연결한다. 모바일(창이 하나)에서는 까닭 없는 `failed` 도 창이 아니라
// 포기한 열기가 남긴 표시이고(7절 「열기 감시」), `main` 이 호스트로 넘어갈 때 남아 있던 표시가 모두 지워진다.

import { commandError } from '../errors';
import type { DisplayInfo, FailureReason, TailscalePhase, TailscaleStatus, ViewerPhase, ViewerState } from '../types';
import { isFailedMark } from '../viewerRows';
import type { MockHost } from './fixtures';

/** 호스트가 답하는지 확인하는 데 걸리는 시간. */
const PREFLIGHT_DELAY_MS = 400;
/** 응답이 없는 호스트는 셸이 몇 번 더 두드려 본 뒤에야 포기한다. */
const NO_ANSWER_DELAY_MS = 1_500;
const CONNECTING_DELAY_MS = 300;
const CONNECTED_DELAY_MS = 600;
const DEFAULT_FPS = 60;
const VIEWER_TITLE_SUFFIX = 'TailRemote';

/**
 * `?fail=<이름>` 으로 고르는, 호스트를 확인한 결과. 모든 장치의 확인이 이렇게 끝난다.
 * Tailscale 이 꺼진 것(`tailscaleOff`)은 여기에 없다. 그것은 확인 결과가 아니라 Tailscale 상태(`ts=`)에서 나온다.
 */
export const MOCK_CONNECT_FAILURES = ['nameNotFound', 'noAnswer', 'notTailRemote', 'pageFailed'] as const;

export type MockConnectFailure = (typeof MOCK_CONNECT_FAILURES)[number];

export function isMockConnectFailure(value: string | null): value is MockConnectFailure {
  return value !== null && (MOCK_CONNECT_FAILURES as readonly string[]).includes(value);
}

/** 셸이 「연결돼 있지 않다」고 아는 Tailscale 단계. 모르는 상태(읽는 중, 오류)는 연결하지 못한 까닭으로 들지 않는다. */
const TAILSCALE_OFF_PHASES: readonly TailscalePhase[] = ['stopped', 'needsLogin', 'needsApproval', 'unreachable', 'notInstalled'];

function isTailscaleKnownOff(status: TailscaleStatus): boolean {
  // Android 는 VPN 이 켜졌는지와 그 모양으로만 안다. 그 정보를 얻지 못했으면 모르는 것이다.
  if (status.phase === 'unknown') {
    return status.vpnActive !== null && !(status.vpnActive && status.vpnLooksLikeTailscale === true);
  }
  return TAILSCALE_OFF_PHASES.includes(status.phase);
}

/** 호스트가 답하는지 확인한 결과. 답했으면 `null`. `forced` 가 있으면 어느 호스트든 그렇게 끝난다. */
function preflightOutcome(
  host: MockHost,
  tailscale: TailscaleStatus,
  forced: MockConnectFailure | null,
): MockConnectFailure | null {
  if (forced) return forced;
  // Tailscale 이 꺼져 있으면 tailnet 장치는 이름부터 찾지 못한다.
  if (host.device.kind === 'tailnet' && isTailscaleKnownOff(tailscale)) return 'nameNotFound';
  return host.device.status === 'offline' ? 'noAnswer' : null;
}

/** 확인 결과에서 목록 화면에 알릴 까닭을 고른다. 셸과 같은 표다. */
function failureReason(outcome: MockConnectFailure, host: MockHost, tailscale: TailscaleStatus): FailureReason {
  // 응답은 왔다. Tailscale 과 상관없는 실패다.
  if (outcome === 'notTailRemote') return outcome;
  const isTailnet = host.device.kind === 'tailnet';
  if (isTailnet && isTailscaleKnownOff(tailscale)) return 'tailscaleOff';
  // 같은 네트워크 장치의 이름은 tailnet 과 상관이 없다. 사용자에게는 응답이 없는 것과 같다.
  return outcome === 'nameNotFound' && !isTailnet ? 'noAnswer' : outcome;
}

function primaryDisplay(host: MockHost): DisplayInfo | null {
  return host.displays.find((display) => display.primary) ?? host.displays[0] ?? null;
}

function viewerTitle(host: MockHost, display: DisplayInfo | null, named: boolean): string {
  const parts = named && display ? [host.device.name, display.name] : [host.device.name];
  return [...parts, VIEWER_TITLE_SUFFIX].join(' · ');
}

function baseState(host: MockHost, phase: ViewerPhase, title: string | null): ViewerState {
  return { id: host.device.id, phase, title, codec: null, width: null, height: null, fps: null, reason: null };
}

/** 연결하지 못하고 남는 창 없는 실패 기록. 셸의 것과 같이 제목은 장치의 표시 이름이다. */
function failureRecord(host: MockHost, reason: FailureReason): ViewerState {
  return { ...baseState(host, 'failed', host.device.name), reason };
}

function connectedState(host: MockHost, display: DisplayInfo | null, title: string): ViewerState {
  return {
    ...baseState(host, 'connected', title),
    codec: host.device.os === 'macos' ? 'H265' : 'H264',
    width: display?.width ?? null,
    height: display?.height ?? null,
    fps: display ? (display.refreshRate ?? DEFAULT_FPS) : null,
  };
}

export class MockViewers {
  private readonly states = new Map<string, ViewerState>();
  /** 호스트가 답하는지 확인하는 중인 장치. 상태는 `opening` 이지만 아직 창도 호스트의 페이지도 없다. */
  private readonly checking = new Set<string>();
  /** 창을 닫거나 다시 열면 값이 바뀐다. 진행 중이던 옛 연결 흉내를 멈추는 데 쓴다. */
  private readonly generations = new Map<string, number>();

  constructor(
    private readonly emit: (state: ViewerState) => void,
    private readonly delay: (ms: number) => Promise<void>,
    /** 창이 하나뿐인 모바일인가. */
    private readonly isSingleWindow: boolean,
    /** 이 기기의 지금 Tailscale 상태. 닿지 못한 까닭을 고르는 데 쓴다. */
    private readonly readTailscale: () => TailscaleStatus,
    /** 있으면 모든 장치의 확인이 이 결과로 끝난다(`?fail=`). */
    private readonly forcedFailure: MockConnectFailure | null = null,
  ) {}

  seedConnected(host: MockHost): void {
    const display = primaryDisplay(host);
    this.states.set(host.device.id, connectedState(host, display, viewerTitle(host, display, false)));
  }

  /** 포기한 열기가 남긴 실패 기록. 셸은 호스트의 페이지가 끝내 뜨지 않은 것을 `pageFailed` 로 남긴다. */
  seedFailedOpen(host: MockHost): void {
    this.states.set(host.device.id, failureRecord(host, 'pageFailed'));
  }

  /** 호스트의 페이지가 화면을 차지했거나 차지하려는 중인가. 확인 중인 열기와 「연결 실패」 표시는 페이지가 아니다. */
  hasHostPage(): boolean {
    return [...this.states.values()].some((state) => !this.isWindowless(state));
  }

  list(): ViewerState[] {
    return [...this.states.values()];
  }

  connectedIds(): ReadonlySet<string> {
    const ids = new Set<string>();
    for (const state of this.states.values()) {
      if (state.phase === 'connected') ids.add(state.id);
    }
    return ids;
  }

  /**
   * 열기가 시작됐거나 실패 기록을 남기고 끝났을 때 답한다. 호스트에 닿지 못한 것으로는 거절하지 않는다.
   * 이미 창이 있고 모니터를 따로 고르지 않았으면 「앞으로 가져오기」라서 상태는 그대로다.
   * 남아 있는 「연결 실패」 표시는 창이 아니라서, 그 장치는 새로 열린다.
   */
  async open(host: MockHost, displayId: string | null): Promise<void> {
    const id = host.device.id;
    // 이미 확인하고 있는 장치를 한 번 더 열라는 것은 같은 열기다.
    if (this.checking.has(id)) return;
    const current = this.states.get(id);
    if (current && !isFailedMark(current, this.isSingleWindow) && !displayId) return;

    const display = displayId
      ? host.displays.find((candidate) => candidate.id === displayId)
      : primaryDisplay(host);
    if (displayId && !display) throw commandError('notFound', `unknown display: ${displayId}`);

    this.endOtherChecks(id);
    const generation = (this.generations.get(id) ?? 0) + 1;
    this.generations.set(id, generation);
    this.checking.add(id);
    this.publish(baseState(host, 'opening', host.device.name));

    const reason = await this.preflight(host);
    // 확인하는 사이에 닫았으면 그만둔 열기다. 남길 것이 없다.
    if (!this.isCurrent(id, generation)) return;
    this.checking.delete(id);
    if (reason) {
      this.publish(failureRecord(host, reason));
      return;
    }
    this.dropFailedMarks();
    const title = viewerTitle(host, display ?? null, displayId !== null);
    void this.advance(host, display ?? null, title, generation);
  }

  /** 창을 닫는다. 창이 없으면 그 장치의 확인 중인 열기를 그만두거나 실패 기록을 지운다. 남은 것이 없으니 `closed` 를 알린다. */
  async close(id: string): Promise<void> {
    this.forget(id);
  }

  /** 계정을 바꿔 tailnet 이 달라지면 열려 있던 창이 모두 끊긴다. */
  async closeAll(): Promise<void> {
    for (const id of [...this.states.keys()]) this.forget(id);
  }

  private forget(id: string): void {
    const current = this.states.get(id);
    if (!current) return;
    this.generations.set(id, (this.generations.get(id) ?? 0) + 1);
    this.states.delete(id);
    this.checking.delete(id);
    this.emit({ ...current, phase: 'closed', reason: null });
  }

  /** 모바일의 셸은 호스트를 한 번에 하나만 확인한다. 다른 장치를 열면 앞의 확인은 그만두고 `closed` 를 알린다. */
  private endOtherChecks(id: string): void {
    if (!this.isSingleWindow) return;
    for (const other of [...this.checking]) {
      if (other !== id) this.forget(other);
    }
  }

  /** 창도 호스트의 페이지도 없는 상태인가: 확인 중인 열기와 「연결 실패」 표시. */
  private isWindowless(state: ViewerState): boolean {
    return this.checking.has(state.id) || isFailedMark(state, this.isSingleWindow);
  }

  /** 셸은 응답이 없는 호스트를 더 오래 기다린다. Tailscale 은 닿지 못한 뒤에 읽으므로, 기다린 뒤의 상태로 까닭을 고른다. */
  private async preflight(host: MockHost): Promise<FailureReason | null> {
    const isSilent = this.forcedFailure === 'noAnswer' || (!this.forcedFailure && host.device.status === 'offline');
    await this.delay(isSilent ? NO_ANSWER_DELAY_MS : PREFLIGHT_DELAY_MS);
    const tailscale = this.readTailscale();
    const outcome = preflightOutcome(host, tailscale, this.forcedFailure);
    return outcome ? failureReason(outcome, host, tailscale) : null;
  }

  /**
   * 모바일의 셸은 `main` 을 호스트로 보내면서 남아 있던 표시를 말없이 지운다. 목록 화면은 다시 뜰 때 그것을 알게 된다.
   * 데스크톱에서는 장치마다 기록이 따로 남는다.
   */
  private dropFailedMarks(): void {
    if (!this.isSingleWindow) return;
    for (const state of [...this.states.values()]) {
      if (isFailedMark(state, this.isSingleWindow)) this.states.delete(state.id);
    }
  }

  private publish(state: ViewerState): void {
    this.states.set(state.id, state);
    this.emit(state);
  }

  private isCurrent(id: string, generation: number): boolean {
    return this.generations.get(id) === generation && this.states.has(id);
  }

  private async advance(
    host: MockHost,
    display: DisplayInfo | null,
    title: string,
    generation: number,
  ): Promise<void> {
    const id = host.device.id;
    await this.delay(CONNECTING_DELAY_MS);
    if (!this.isCurrent(id, generation)) return;

    if (host.device.status === 'needsPairing') {
      this.publish(baseState(host, 'auth', title));
      return;
    }
    this.publish(baseState(host, 'connecting', title));

    await this.delay(CONNECTED_DELAY_MS);
    if (!this.isCurrent(id, generation)) return;
    this.publish(connectedState(host, display, title));
  }
}
