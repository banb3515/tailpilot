// 가짜 Viewer 창. 창은 실제로 열지 않고 `viewer://state` 로 나갈 상태만 흉내 낸다.

import { commandError } from '../errors';
import type { DisplayInfo, ViewerPhase, ViewerState } from '../types';
import type { MockHost } from './fixtures';

const CONNECTING_DELAY_MS = 300;
const CONNECTED_DELAY_MS = 600;
const DEFAULT_FPS = 60;
const VIEWER_TITLE_SUFFIX = 'TailRemote';

function primaryDisplay(host: MockHost): DisplayInfo | null {
  return host.displays.find((display) => display.primary) ?? host.displays[0] ?? null;
}

function viewerTitle(host: MockHost, display: DisplayInfo | null, named: boolean): string {
  const parts = named && display ? [host.device.name, display.name] : [host.device.name];
  return [...parts, VIEWER_TITLE_SUFFIX].join(' · ');
}

function baseState(host: MockHost, phase: ViewerPhase, title: string): ViewerState {
  return { id: host.device.id, phase, title, codec: null, width: null, height: null, fps: null };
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
  /** 창을 닫거나 다시 열면 값이 바뀐다. 진행 중이던 옛 연결 흉내를 멈추는 데 쓴다. */
  private readonly generations = new Map<string, number>();

  constructor(
    private readonly emit: (state: ViewerState) => void,
    private readonly delay: (ms: number) => Promise<void>,
  ) {}

  seedConnected(host: MockHost): void {
    const display = primaryDisplay(host);
    this.states.set(host.device.id, connectedState(host, display, viewerTitle(host, display, false)));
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

  /** 이미 창이 있고 모니터를 따로 고르지 않았으면 「앞으로 가져오기」라서 상태는 그대로다. */
  async open(host: MockHost, displayId: string | null): Promise<void> {
    const id = host.device.id;
    if (this.states.has(id) && !displayId) return;

    const display = displayId
      ? host.displays.find((candidate) => candidate.id === displayId)
      : primaryDisplay(host);
    if (displayId && !display) throw commandError('notFound', `unknown display: ${displayId}`);

    const generation = (this.generations.get(id) ?? 0) + 1;
    this.generations.set(id, generation);
    const title = viewerTitle(host, display ?? null, displayId !== null);
    this.publish(baseState(host, 'opening', title));
    void this.advance(host, display ?? null, title, generation);
  }

  async close(id: string): Promise<void> {
    const current = this.states.get(id);
    if (!current) return;
    this.generations.set(id, (this.generations.get(id) ?? 0) + 1);
    this.states.delete(id);
    this.emit({ ...current, phase: 'closed' });
  }

  /** 계정을 바꿔 tailnet 이 달라지면 열려 있던 창이 모두 끊긴다. */
  async closeAll(): Promise<void> {
    for (const id of [...this.states.keys()]) await this.close(id);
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
    this.publish(
      host.device.status === 'offline'
        ? baseState(host, 'failed', title)
        : connectedState(host, display, title),
    );
  }
}
