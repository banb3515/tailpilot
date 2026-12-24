// Tauri 밖(브라우저의 `pnpm dev`)에서 셸을 대신하는 가짜 구현.
// 주소 표시줄의 `?mock=<시나리오>` 로 상태를 고른다. 목록은 mock/scenarios.ts 의 MOCK_SCENARIOS.
//
// 추가 대화상자에서 실패를 보고 싶을 때 쓰는 입력:
//   호스트 이름이 `down` 으로 시작    → unreachable
//   호스트 이름이 `printer` 로 시작  → notTailRemote

import { COMMANDS, EVENTS } from './backend';
import type { Backend, CommandArgs, CommandName, EventName, Unlisten } from './backend';
import { commandError } from './errors';
import { finalReport, partialReport } from './mock/discovery';
import type { ReportContext } from './mock/discovery';
import { lanHost, tailnetHost } from './mock/fixtures';
import type { MockHost } from './mock/fixtures';
import { parseMockInput } from './mock/parseInput';
import type { MockParsedInput } from './mock/parseInput';
import { DEFAULT_SCENARIO, buildScenario, isScenarioName } from './mock/scenarios';
import type { MockScenario, MockScenarioName } from './mock/scenarios';
import { MockViewers } from './mock/viewers';
import type { Device, DeviceSource, DiscoveryReport, HostDetails } from './types';

export { MOCK_SCENARIOS } from './mock/scenarios';
export type { MockScenarioName } from './mock/scenarios';

export interface MockBackendOptions {
  /** 모든 지연에 곱하는 값. 테스트는 0 을 줘서 기다림을 없앤다. */
  timeScale?: number;
  now?: () => number;
}

const MOCK_QUERY_KEY = 'mock';
const DISCOVERY_WAVES = 3;
const DISCOVERY_STEP_MS = 375; // 중간 결과 4번 × 375ms = 약 1.5초 뒤에 끝난다
const ADD_HOST_DELAY_MS = 700;
const HOST_DETAILS_DELAY_MS = 350;
const MOCK_HOST_VERSION = '2.4.0';
const UNREACHABLE_PREFIX = 'down';
const NOT_TAILREMOTE_PREFIX = 'printer';
const EXTERNAL_URL_PATTERN = /^https?:\/\//i;

type Listener = (payload: unknown) => void;

function stringArg(args: CommandArgs, key: string): string {
  const value = args[key];
  if (typeof value !== 'string') throw commandError('internal', `missing argument: ${key}`);
  return value;
}

function optionalStringArg(args: CommandArgs, key: string): string | null {
  const value = args[key];
  if (value === undefined || value === null) return null;
  if (typeof value !== 'string') throw commandError('internal', `bad argument: ${key}`);
  return value.trim() || null;
}

/** 직접 추가한 새 장치. 탐색으로 찾은 것이 아니므로 출처는 `saved` 뿐이다. */
function hostFromInput(parsed: MockParsedInput, now: number): MockHost {
  const label = parsed.host.split('.')[0];
  const host =
    parsed.kind === 'tailnet'
      ? tailnetHost(label, label, now, { deviceType: 'desktop', latencyMs: 28, networkPath: 'direct' })
      : lanHost(parsed.host, parsed.host, now, {
          deviceType: 'desktop',
          latencyMs: 5,
          status: parsed.token ? 'online' : 'needsPairing',
        });
  return {
    ...host,
    device: {
      ...host.device,
      id: parsed.origin,
      origin: parsed.origin,
      hostLabel: parsed.hostLabel,
      sources: ['saved'],
      saved: true,
    },
  };
}

function withSavedSource(sources: readonly DeviceSource[]): DeviceSource[] {
  return sources.includes('saved') ? [...sources] : [...sources, 'saved'];
}

class MockBackend implements Backend {
  private hosts: MockHost[];
  private readonly viewers: MockViewers;
  private readonly listeners = new Map<EventName, Set<Listener>>();
  private lastReport: DiscoveryReport | null = null;
  private inFlight: Promise<DiscoveryReport> | null = null;

  constructor(
    private readonly scenario: MockScenario,
    private readonly timeScale: number,
    private readonly now: () => number,
  ) {
    this.hosts = scenario.hosts;
    this.viewers = new MockViewers(
      (state) => this.emit(EVENTS.viewerState, state),
      (ms) => this.delay(ms),
    );
    for (const id of scenario.connectedViewerIds) {
      const host = this.hosts.find((candidate) => candidate.device.id === id);
      if (host) this.viewers.seedConnected(host);
    }
  }

  invoke<T>(command: CommandName, args: CommandArgs = {}): Promise<T> {
    return this.dispatch(command, args) as Promise<T>;
  }

  listen<T>(event: EventName, handler: (payload: T) => void): Promise<Unlisten> {
    const listener = handler as Listener;
    const set = this.listeners.get(event) ?? new Set<Listener>();
    set.add(listener);
    this.listeners.set(event, set);
    return Promise.resolve(() => {
      set.delete(listener);
    });
  }

  private async dispatch(command: CommandName, args: CommandArgs): Promise<unknown> {
    switch (command) {
      case COMMANDS.appInfo:
        return this.scenario.appInfo;
      case COMMANDS.getDevices:
        return this.lastReport;
      case COMMANDS.refreshDevices:
        return this.refresh();
      case COMMANDS.addHost:
        return this.addHost(stringArg(args, 'input'), optionalStringArg(args, 'alias'));
      case COMMANDS.removeHost:
        return this.removeHost(stringArg(args, 'id'));
      case COMMANDS.renameHost:
        return this.renameHost(stringArg(args, 'id'), optionalStringArg(args, 'alias'));
      case COMMANDS.hostDetails:
        return this.hostDetails(stringArg(args, 'id'));
      case COMMANDS.openViewer:
        return this.viewers.open(this.findHost(stringArg(args, 'id')), optionalStringArg(args, 'displayId'));
      case COMMANDS.closeViewer:
        return this.viewers.close(stringArg(args, 'id'));
      case COMMANDS.listViewers:
        return this.viewers.list();
      case COMMANDS.openExternal:
        return this.openExternal(stringArg(args, 'url'));
    }
  }

  private delay(ms: number): Promise<void> {
    return new Promise((resolve) => setTimeout(resolve, ms * this.timeScale));
  }

  private emit(event: EventName, payload: unknown): void {
    for (const listener of this.listeners.get(event) ?? []) {
      try {
        listener(payload);
      } catch (error: unknown) {
        // 듣는 쪽 하나가 실패해도 나머지에는 전달한다. 오류는 삼키지 않고 전역 오류로 다시 던진다.
        queueMicrotask(() => {
          throw error;
        });
      }
    }
  }

  private findHost(id: string): MockHost {
    const host = this.hosts.find((candidate) => candidate.device.id === id);
    if (!host) throw commandError('notFound', `unknown device: ${id}`);
    return host;
  }

  private replaceHost(next: MockHost): void {
    this.hosts = this.hosts.map((host) => (host.device.id === next.device.id ? next : host));
  }

  private reportContext(startedAt: number): ReportContext {
    return {
      tailnet: this.scenario.tailnet,
      mdns: this.scenario.mdns,
      startedAt,
      viewingIds: this.viewers.connectedIds(),
    };
  }

  /** 진행 중인 탐색이 있으면 같은 결과를 기다린다. */
  private refresh(): Promise<DiscoveryReport> {
    if (!this.inFlight) {
      this.inFlight = this.runDiscovery().finally(() => {
        this.inFlight = null;
      });
    }
    return this.inFlight;
  }

  private async runDiscovery(): Promise<DiscoveryReport> {
    const startedAt = this.now();
    if (this.scenario.refreshError) {
      await this.delay(DISCOVERY_STEP_MS);
      throw this.scenario.refreshError;
    }
    const hosts = this.hosts;
    for (let revealed = 0; revealed <= DISCOVERY_WAVES; revealed += 1) {
      this.emit(
        EVENTS.discoveryUpdate,
        partialReport(hosts, revealed, DISCOVERY_WAVES, this.reportContext(startedAt)),
      );
      await this.delay(DISCOVERY_STEP_MS);
    }
    const report = finalReport(hosts, this.reportContext(startedAt));
    this.lastReport = report;
    this.emit(EVENTS.discoveryUpdate, report);
    return report;
  }

  private async addHost(input: string, alias: string | null): Promise<Device> {
    await this.delay(ADD_HOST_DELAY_MS);
    const parsed = parseMockInput(input, this.scenario.tailnet.suffix);
    if (parsed.host.startsWith(UNREACHABLE_PREFIX)) {
      throw commandError('unreachable', `no answer from ${parsed.origin}`);
    }
    if (parsed.host.startsWith(NOT_TAILREMOTE_PREFIX)) {
      throw commandError('notTailRemote', `${parsed.origin} answered, but it is not TailRemote`);
    }

    const known = this.hosts.find((host) => host.device.id === parsed.origin);
    const base = known ?? hostFromInput(parsed, this.now());
    const nextAlias = alias ?? base.device.alias;
    const saved: MockHost = {
      ...base,
      device: {
        ...base.device,
        alias: nextAlias,
        name: nextAlias ?? base.hostName,
        saved: true,
        sources: withSavedSource(base.device.sources),
      },
    };

    if (known) this.replaceHost(saved);
    else this.hosts = [...this.hosts, saved];
    this.unlockPeers(parsed);
    return saved.device;
  }

  /** Tailscale 장치를 하나 알게 되면 그 장치의 /api/peers 로 나머지가 보이기 시작한다. */
  private unlockPeers(parsed: MockParsedInput): void {
    if (parsed.kind !== 'tailnet') return;
    const knownIds = new Set(this.hosts.map((host) => host.device.id));
    const fresh = this.scenario.peersAfterAdd.filter((host) => !knownIds.has(host.device.id));
    if (fresh.length > 0) this.hosts = [...this.hosts, ...fresh];
  }

  private async removeHost(id: string): Promise<void> {
    const host = this.findHost(id);
    if (!host.device.saved) throw commandError('notFound', `not a saved device: ${id}`);
    const sources = host.device.sources.filter((source) => source !== 'saved');
    if (sources.length === 0) {
      this.hosts = this.hosts.filter((candidate) => candidate.device.id !== id);
      return;
    }
    this.replaceHost({
      ...host,
      device: { ...host.device, saved: false, sources, alias: null, name: host.hostName },
    });
  }

  /** 별칭은 저장소에 남으므로, 이름을 붙이면 저장된 장치가 된다. */
  private async renameHost(id: string, alias: string | null): Promise<void> {
    const host = this.findHost(id);
    const saved = host.device.saved || alias !== null;
    const sources = saved ? withSavedSource(host.device.sources) : host.device.sources;
    this.replaceHost({
      ...host,
      device: { ...host.device, alias, name: alias ?? host.hostName, saved, sources },
    });
  }

  private async hostDetails(id: string): Promise<HostDetails> {
    await this.delay(HOST_DETAILS_DELAY_MS);
    const host = this.findHost(id);
    if (host.device.status === 'offline') {
      throw commandError('unreachable', `no answer from ${host.device.origin}`);
    }
    if (host.device.status === 'needsPairing') {
      throw commandError('unreachable', `${host.device.origin} asked for pairing (401)`);
    }
    return {
      name: host.hostName,
      platform: host.device.os,
      version: MOCK_HOST_VERSION,
      displays: host.displays,
      connections: this.viewers.connectedIds().has(id) ? 1 : 0,
      sameDevice: false,
    };
  }

  private async openExternal(url: string): Promise<void> {
    if (!EXTERNAL_URL_PATTERN.test(url)) throw commandError('internal', `refusing to open: ${url}`);
    window.open(url, '_blank', 'noopener,noreferrer');
  }
}

export function scenarioFromSearch(search: string): MockScenarioName {
  const requested = new URLSearchParams(search).get(MOCK_QUERY_KEY);
  return isScenarioName(requested) ? requested : DEFAULT_SCENARIO;
}

export function createMockBackend(
  scenario: MockScenarioName = DEFAULT_SCENARIO,
  options: MockBackendOptions = {},
): Backend {
  const now = options.now ?? Date.now;
  return new MockBackend(buildScenario(scenario, now()), options.timeScale ?? 1, now);
}

export function createMockBackendFromLocation(): Backend {
  return createMockBackend(scenarioFromSearch(window.location.search));
}
