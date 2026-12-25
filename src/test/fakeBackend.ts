// 테스트가 셸 자리에 끼우는 가짜. 어떤 명령이 어떤 인자로 불렸는지 그대로 남긴다.

import { COMMANDS } from '../lib/backend';
import type { Backend, CommandArgs, CommandName, EventName, Unlisten } from '../lib/backend';
import { setBackend } from '../lib/api';
import type { DiscoveryReport } from '../lib/types';
import { TEST_APP_INFO, makeLocalHostStatus, makeReport, makeSetupStatus, makeTailscaleStatus } from './factories';

export interface FakeCall {
  command: CommandName;
  args: CommandArgs | undefined;
}

export type FakeHandler = (args: CommandArgs | undefined) => unknown;

type Listener = (payload: unknown) => void;

export class FakeBackend implements Backend {
  readonly calls: FakeCall[] = [];
  private readonly handlers = new Map<CommandName, FakeHandler>();
  private readonly listeners = new Map<EventName, Set<Listener>>();

  /** 명령의 응답을 정한다. 핸들러가 던지거나 거절하면 명령이 그대로 거절한다. */
  on(command: CommandName, handler: FakeHandler): this {
    this.handlers.set(command, handler);
    return this;
  }

  invoke<T>(command: CommandName, args?: CommandArgs): Promise<T> {
    this.calls.push({ command, args });
    const handler = this.handlers.get(command);
    if (!handler) return Promise.reject(new Error(`FakeBackend has no handler for ${command}`));
    try {
      return Promise.resolve(handler(args) as T);
    } catch (error: unknown) {
      return Promise.reject(error);
    }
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

  emit(event: EventName, payload: unknown): void {
    for (const listener of this.listeners.get(event) ?? []) listener(payload);
  }

  listenerCount(event: EventName): number {
    return this.listeners.get(event)?.size ?? 0;
  }

  callsTo(command: CommandName): FakeCall[] {
    return this.calls.filter((call) => call.command === command);
  }
}

export interface Deferred<T> {
  promise: Promise<T>;
  resolve: (value: T) => void;
  reject: (reason: unknown) => void;
}

export function createDeferred<T>(): Deferred<T> {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((onResolve, onReject) => {
    resolve = onResolve;
    reject = onReject;
  });
  return { promise, resolve, reject };
}

/**
 * 첫 화면이 뜨는 데 필요한 명령에 기본 응답을 채운 가짜 셸을 끼운다.
 * 기본 모습: Tailscale 은 연결됐고, 이 기기의 호스트는 준비됐고, 처음 실행 안내는 이미 봤다.
 */
export function installFakeBackend(report: DiscoveryReport = makeReport()): FakeBackend {
  const backend = new FakeBackend()
    .on(COMMANDS.appInfo, () => TEST_APP_INFO)
    .on(COMMANDS.getDevices, () => null)
    .on(COMMANDS.refreshDevices, () => report)
    .on(COMMANDS.listViewers, () => [])
    .on(COMMANDS.openViewer, () => undefined)
    .on(COMMANDS.closeViewer, () => undefined)
    .on(COMMANDS.openExternal, () => undefined)
    .on(COMMANDS.tailscaleStatus, () => makeTailscaleStatus())
    .on(COMMANDS.tailscaleOpenApp, () => undefined)
    .on(COMMANDS.localHostStatus, () => makeLocalHostStatus())
    .on(COMMANDS.localHostOpen, () => undefined)
    .on(COMMANDS.getSetupStatus, () => makeSetupStatus())
    .on(COMMANDS.markOnboardingSeen, () => undefined)
    .on(COMMANDS.openSettingsTarget, () => undefined)
    .on(COMMANDS.homeWidgetStatus, () => ({ canPin: true }));
  setBackend(backend);
  return backend;
}
