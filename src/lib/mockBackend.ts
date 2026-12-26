// Tauri 밖(브라우저의 `pnpm dev`)에서 셸을 대신하는 가짜 구현.
// 주소 표시줄의 `?mock=<시나리오>` 로 상태를 고른다. 목록은 mock/scenarios.ts 의 MOCK_SCENARIOS.
// 그 위에 한 가지씩 덮어쓸 수 있다(예: `?mock=default&ts=needsLogin&host=needsAttention`):
//   ts=<이름>         이 기기의 Tailscale 상태 (mock/tailscale.ts 의 MOCK_TAILSCALE_PRESETS)
//   host=<이름>       이 기기의 TailRemote 호스트 (mock/localHost.ts 의 MOCK_LOCAL_HOST_PRESETS)
//   setup=first|seen  처음 실행 안내를 본 적이 있는가
//   lan=ask|on|off    같은 네트워크 검색 설정
//   lanResult=ok|denied|unknown  검색을 켰을 때 OS 쪽에서 어떻게 끝나는가
//   fail=<이름>       어느 장치에 연결하든 호스트의 확인이 이렇게 끝난다 (mock/viewers.ts 의 MOCK_CONNECT_FAILURES)
//
// 추가 대화상자에서 실패를 보고 싶을 때 쓰는 입력:
//   호스트 이름이 `down` 으로 시작    → unreachable
//   호스트 이름이 `printer` 로 시작  → notTailRemote
//
// 연결하지 못했을 때 목록 위에 뜨는 알림을 보고 싶을 때(mock/viewers.ts):
//   오프라인으로 보이는 장치에 연결                  → 응답 없음(noAnswer)
//   Tailscale 이 꺼진 상태에서 tailnet 장치에 연결   → Tailscale 꺼짐(tailscaleOff). 예: `?mock=android&ts=vpnOff`
//   fail=nameNotFound 로 tailnet 장치에 연결         → 주소를 찾지 못함(nameNotFound). 같은 네트워크 장치는 응답 없음이 된다
//   fail=notTailRemote                              → TailRemote 가 아님(notTailRemote)
//   fail=pageFailed                                 → 화면을 불러오지 못함(pageFailed)
// 어느 것이든 줄이 먼저 「연결 중」을 보이고, `open_viewer` 는 거절하지 않는다.
//
// 셸이 답을 싣지 않는 거절(`withheld`)은 `?mock=android-opening` 에서 장치를 하나 연 뒤에 볼 수 있다.
// 호스트가 답한 뒤로는 Viewer 상태도 오지 않아서, 그 줄의 「연결 중」이 계속 남는다(화면을 새로 고치면 풀린다).
// 포기한 열기가 남긴 「연결 실패」 표시와 알림은 `?mock=android-failed` 로 시작하면 바로 볼 수 있다.

import { COMMANDS, EVENTS } from './backend';
import type { Backend, CommandArgs, CommandName, EventName, Unlisten } from './backend';
import { commandError } from './errors';
import { booleanArg, optionalStringArg, stringArg } from './mock/args';
import { finalReport, partialReport } from './mock/discovery';
import type { ReportContext } from './mock/discovery';
import { MOCK_SECOND_TAILNET_SUFFIX, secondAccountHosts } from './mock/fixtures';
import type { MockHost } from './mock/fixtures';
import { hostFromInput, withSavedSource, withoutMdns } from './mock/hosts';
import { MockLocalHost, isLocalHostPreset } from './mock/localHost';
import { parseMockInput } from './mock/parseInput';
import type { MockParsedInput } from './mock/parseInput';
import { DEFAULT_SCENARIO, MOCK_TAILNET_OK, buildScenario, isScenarioName } from './mock/scenarios';
import type { MockOverrides, MockScenario, MockScenarioName } from './mock/scenarios';
import { MockSetup, isLanMode, isLanOutcome } from './mock/setup';
import { MOCK_PRIMARY_ACCOUNT_ID, MockTailscale, isTailscalePreset } from './mock/tailscale';
import { MockViewers, isMockConnectFailure } from './mock/viewers';
import type { Device, DiscoveryReport, HostDetails, TailnetInfo, TailscaleStatus } from './types';

export { MOCK_SCENARIOS } from './mock/scenarios';
export type { MockOverrides, MockScenarioName } from './mock/scenarios';

export interface MockBackendOptions {
  /** 모든 지연에 곱하는 값. 테스트는 0 을 줘서 기다림을 없앤다. */
  timeScale?: number;
  now?: () => number;
  /** 시나리오 위에 한 가지씩 덮어쓰는 값. */
  overrides?: MockOverrides;
}

const MOCK_QUERY_KEY = 'mock';
const TAILSCALE_QUERY_KEY = 'ts';
const LOCAL_HOST_QUERY_KEY = 'host';
const SETUP_QUERY_KEY = 'setup';
const LAN_QUERY_KEY = 'lan';
const LAN_RESULT_QUERY_KEY = 'lanResult';
const CONNECT_FAILURE_QUERY_KEY = 'fail';
const SETUP_FIRST_RUN = 'first';
const SETUP_SEEN = 'seen';
const DISCOVERY_WAVES = 3;
const DISCOVERY_STEP_MS = 375; // 중간 결과 4번 × 375ms = 약 1.5초 뒤에 끝난다
const ADD_HOST_DELAY_MS = 700;
const HOST_DETAILS_DELAY_MS = 350;
const MOCK_HOST_VERSION = '2.4.0';
const UNREACHABLE_PREFIX = 'down';
const NOT_TAILREMOTE_PREFIX = 'printer';
/** 셸이 답을 싣지 않을 때 보내는 문구. 화면에는 나오지 않아야 한다. */
const REPLY_WITHHELD_MESSAGE = '화면이 바뀌어 결과를 전달하지 않습니다';
const EXTERNAL_URL_PATTERN = /^https?:\/\//i;

type Listener = (payload: unknown) => void;

class MockBackend implements Backend {
  private hosts: MockHost[];
  private tailnet: TailnetInfo;
  private readonly viewers: MockViewers;
  private readonly tailscale: MockTailscale;
  private readonly localHost: MockLocalHost;
  private readonly setup: MockSetup;
  /** 계정마다 보이는 장치. 계정을 바꿨다가 돌아오면 그 사이 바꾼 것(별칭, 추가)이 남아 있다. */
  private readonly hostsByAccount = new Map<string, MockHost[]>();
  private readonly listeners = new Map<EventName, Set<Listener>>();
  private lastReport: DiscoveryReport | null = null;
  private inFlight: Promise<DiscoveryReport> | null = null;

  constructor(
    private readonly scenario: MockScenario,
    private readonly timeScale: number,
    private readonly now: () => number,
  ) {
    this.hosts = scenario.hosts;
    this.tailnet = scenario.tailnet;
    const delay = (ms: number) => this.delay(ms);
    this.tailscale = new MockTailscale(scenario.tailscale, delay);
    this.localHost = new MockLocalHost(scenario.localHost, delay, () => this.tailscale.isConnected());
    this.setup = new MockSetup(scenario.appInfo.platform, scenario.setup);
    this.viewers = new MockViewers(
      (state) => this.emit(EVENTS.viewerState, state),
      delay,
      scenario.appInfo.mobile,
      () => this.tailscale.read(),
      scenario.connectFailure,
    );
    for (const host of this.hostsById(scenario.connectedViewerIds)) this.viewers.seedConnected(host);
    for (const host of this.hostsById(scenario.failedViewerIds)) this.viewers.seedFailedOpen(host);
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
        return this.launcherReply(async () => this.lastReport);
      case COMMANDS.refreshDevices:
        return this.launcherReply(() => this.refresh());
      case COMMANDS.addHost:
        return this.launcherReply(() => this.addHost(stringArg(args, 'input'), optionalStringArg(args, 'alias')));
      case COMMANDS.removeHost:
        return this.removeHost(stringArg(args, 'id'));
      case COMMANDS.renameHost:
        return this.renameHost(stringArg(args, 'id'), optionalStringArg(args, 'alias'));
      case COMMANDS.hostDetails:
        return this.launcherReply(() => this.hostDetails(stringArg(args, 'id')));
      case COMMANDS.openViewer:
        return this.viewers.open(this.findHost(stringArg(args, 'id')), optionalStringArg(args, 'displayId'));
      case COMMANDS.closeViewer:
        return this.viewers.close(stringArg(args, 'id'));
      case COMMANDS.listViewers:
        return this.viewers.list();
      case COMMANDS.openExternal:
        return this.openExternal(stringArg(args, 'url'));
      case COMMANDS.tailscaleStatus:
        return this.tailscale.read();
      case COMMANDS.tailscaleConnect:
        return this.connectTailscale();
      case COMMANDS.tailscaleSwitchAccount:
        return this.switchAccount(stringArg(args, 'id'));
      case COMMANDS.tailscaleOpenApp:
        return this.tailscale.openApp();
      case COMMANDS.localHostStatus:
        return this.localHost.read();
      case COMMANDS.localHostStart:
        return this.localHost.start();
      case COMMANDS.localHostOpen:
        return this.localHost.open();
      case COMMANDS.getSetupStatus:
        return this.setup.status(this.tailscale.read());
      case COMMANDS.setLanDiscovery:
        this.setup.setLanDiscovery(stringArg(args, 'mode'));
        return this.setup.status(this.tailscale.read());
      case COMMANDS.setViewerWindow:
        this.setup.setViewerWindow(stringArg(args, 'mode'));
        return this.setup.status(this.tailscale.read());
      case COMMANDS.setPictureInPicture:
        this.setup.setPictureInPicture(booleanArg(args, 'enabled'));
        return this.setup.status(this.tailscale.read());
      case COMMANDS.setSwapCtrlCmd:
        this.setup.setSwapCtrlCmd(booleanArg(args, 'enabled'));
        return this.setup.status(this.tailscale.read());
      case COMMANDS.setInputSourceKey:
        this.setup.setInputSourceKey(booleanArg(args, 'enabled'));
        return this.setup.status(this.tailscale.read());
      case COMMANDS.markOnboardingSeen:
        return this.setup.markSeen();
      case COMMANDS.openSettingsTarget:
        return this.setup.openSettings(stringArg(args, 'target'));
      case COMMANDS.homeWidgetStatus:
        return this.setup.homeWidgetStatus();
      case COMMANDS.addHomeWidget:
        return this.setup.addHomeWidget();
    }
  }

  private delay(ms: number): Promise<void> {
    return new Promise((resolve) => setTimeout(resolve, ms * this.timeScale));
  }

  /** 호스트의 페이지가 `main` 을 차지한(차지하는 중인) Android 를 흉내 내는 중인가. */
  private isHostPageShown(): boolean {
    return this.scenario.withholdsLauncherReplies && this.viewers.hasHostPage();
  }

  /**
   * 목록 화면으로 갈 답. 명령은 끝까지 돌리되, 끝났을 때 호스트의 페이지가 화면을 차지하고 있으면
   * 결과도 오류 내용도 싣지 않고 `withheld` 로 거절한다. 셸의 `launcher_reply` 와 같은 규칙이다.
   */
  private async launcherReply<T>(run: () => Promise<T>): Promise<T> {
    const settled = await run().then(
      (value) => ({ ok: true as const, value }),
      (error: unknown) => ({ ok: false as const, error }),
    );
    if (this.isHostPageShown()) throw commandError('withheld', REPLY_WITHHELD_MESSAGE);
    if (settled.ok) return settled.value;
    throw settled.error;
  }

  private emit(event: EventName, payload: unknown): void {
    // 목록 화면에 줄 것이 호스트의 페이지로 들어가지 않게, 그 페이지가 떠 있는(뜨는 중인) 동안에는 이벤트를 보내지 않는다.
    // Viewer 상태도 마찬가지라서, 연 뒤의 일은 목록 화면이 알지 못한다(6절 「Android 의 이벤트」).
    if (this.isHostPageShown()) return;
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

  private hostsById(ids: readonly string[]): MockHost[] {
    return this.hosts.filter((host) => ids.includes(host.device.id));
  }

  private findHost(id: string): MockHost {
    const host = this.hosts.find((candidate) => candidate.device.id === id);
    if (!host) throw commandError('notFound', `unknown device: ${id}`);
    return host;
  }

  private replaceHost(next: MockHost): void {
    this.hosts = this.hosts.map((host) => (host.device.id === next.device.id ? next : host));
  }

  /** 탐색이 지금 찾을 수 있는 장치. 같은 네트워크 검색이 돌지 않으면 그것으로만 알던 장치는 빠진다. */
  private discoverableHosts(): MockHost[] {
    return this.setup.isLanSearchWorking() ? this.hosts : this.hosts.flatMap(withoutMdns);
  }

  private reportContext(startedAt: number): ReportContext {
    return {
      tailnet: this.tailnet,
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
    const hosts = this.discoverableHosts();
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
    const parsed = parseMockInput(input, this.tailnet.suffix);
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
    // LAN / VPN 모드 주소를 직접 추가하면 같은 네트워크 검색도 켜진다.
    if (parsed.kind === 'direct') this.setup.setLanDiscovery('on');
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

  /** 연결되면 tailnet 의 장치가 보이기 시작한다. */
  private async connectTailscale(): Promise<TailscaleStatus> {
    const wasConnected = this.tailscale.isConnected();
    const status = await this.tailscale.connect();
    if (!wasConnected && this.tailscale.isConnected()) {
      this.hosts = this.scenario.hostsWhenConnected ?? this.hosts;
      this.tailnet = MOCK_TAILNET_OK;
    }
    return status;
  }

  /** 계정을 바꾸면 tailnet 이 달라진다. 열려 있던 Viewer 는 끊기고 장치 목록이 그 계정의 것으로 바뀐다. */
  private async switchAccount(id: string): Promise<TailscaleStatus> {
    const previous = this.tailscale.read().accounts.find((account) => account.current);
    const status = await this.tailscale.switchAccount(id);
    await this.viewers.closeAll();
    if (previous) this.hostsByAccount.set(previous.id, this.hosts);
    const isPrimary = id === MOCK_PRIMARY_ACCOUNT_ID;
    const fallback = isPrimary ? (this.scenario.hostsWhenConnected ?? this.scenario.hosts) : secondAccountHosts(this.now());
    this.hosts = this.hostsByAccount.get(id) ?? fallback;
    const suffix = isPrimary ? MOCK_TAILNET_OK.suffix : MOCK_SECOND_TAILNET_SUFFIX;
    this.tailnet = { ...MOCK_TAILNET_OK, suffix, selfName: `my-laptop.${suffix}` };
    return status;
  }
}

export function scenarioFromSearch(search: string): MockScenarioName {
  const requested = new URLSearchParams(search).get(MOCK_QUERY_KEY);
  return isScenarioName(requested) ? requested : DEFAULT_SCENARIO;
}

/** 주소 표시줄에서 덮어쓸 값을 읽는다. 모르는 값은 버리고 시나리오의 값을 쓴다. */
export function overridesFromSearch(search: string): MockOverrides {
  const params = new URLSearchParams(search);
  const tailscale = params.get(TAILSCALE_QUERY_KEY);
  const localHost = params.get(LOCAL_HOST_QUERY_KEY);
  const lanDiscovery = params.get(LAN_QUERY_KEY);
  const lanOutcome = params.get(LAN_RESULT_QUERY_KEY);
  const setup = params.get(SETUP_QUERY_KEY);
  const connectFailure = params.get(CONNECT_FAILURE_QUERY_KEY);
  return {
    ...(isTailscalePreset(tailscale) ? { tailscale } : {}),
    ...(isMockConnectFailure(connectFailure) ? { connectFailure } : {}),
    ...(isLocalHostPreset(localHost) ? { localHost } : {}),
    ...(isLanMode(lanDiscovery) ? { lanDiscovery } : {}),
    ...(isLanOutcome(lanOutcome) ? { lanOutcome } : {}),
    ...(setup === SETUP_FIRST_RUN || setup === SETUP_SEEN ? { onboardingSeen: setup === SETUP_SEEN } : {}),
  };
}

export function createMockBackend(
  scenario: MockScenarioName = DEFAULT_SCENARIO,
  options: MockBackendOptions = {},
): Backend {
  const now = options.now ?? Date.now;
  return new MockBackend(buildScenario(scenario, now(), options.overrides), options.timeScale ?? 1, now);
}

export function createMockBackendFromLocation(): Backend {
  const { search } = window.location;
  return createMockBackend(scenarioFromSearch(search), { overrides: overridesFromSearch(search) });
}
