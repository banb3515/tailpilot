// 탐색 결과를 화면 상태로 옮기는 순수 리듀서.

import { mergePartial } from './deviceList';
import type { DeviceEdit } from './deviceList';
import { isWithheld } from './errors';
import type { CommandError, Device, DiscoveryReport, ProviderState, TailnetInfo } from './types';

/** 화면에서 먼저 반영한 수정. 그 뒤에 시작한 탐색 결과가 오면 필요 없어진다. */
export interface LocalEdit {
  /** 수정한 시각(unix ms). `DiscoveryReport.startedAt` 과 비교한다. */
  at: number;
  apply: DeviceEdit;
}

export interface DiscoveryState {
  /** 화면에 보일 장치. 묶기와 정렬은 그릴 때 한다. */
  devices: Device[];
  tailnet: TailnetInfo | null;
  mdns: ProviderState | null;
  /** 끝난 탐색 결과를 한 번이라도 받았는가. 받기 전에는 「찾는 중」을 보여 준다. */
  settled: boolean;
  /** 지금 반영된 결과를 낸 탐색의 시작 시각. */
  startedAt: number;
  /** 마지막으로 반영한 「끝난」 결과의 시작 시각. */
  completedStartedAt: number;
  refreshing: boolean;
  error: CommandError | null;
  edits: LocalEdit[];
}

export type DiscoveryAction =
  /**
   * `isLatest` 는 방금 기다린 `refresh_devices` 의 답일 때 참이다. 탐색은 한 번에 하나만 돌므로 그 답보다 새로운 결과는 없다.
   * 이벤트(`discovery://update`)나 `get_devices` 로 온 것은 순서가 뒤바뀔 수 있어서 시작 시각으로 가린다.
   */
  | { type: 'report'; report: DiscoveryReport; isLatest?: boolean }
  | { type: 'refreshStarted' }
  | { type: 'refreshSettled' }
  /** 탐색이나 마지막 결과 읽기가 거절됐다. 셸이 답을 싣지 않은 것(`withheld`)은 실패가 아니라서 아무것도 바꾸지 않는다. */
  | { type: 'failed'; error: CommandError }
  | { type: 'edit'; edit: LocalEdit };

const NEVER = -1;

export const INITIAL_DISCOVERY_STATE: DiscoveryState = {
  devices: [],
  tailnet: null,
  mdns: null,
  settled: false,
  startedAt: NEVER,
  completedStartedAt: NEVER,
  refreshing: false,
  error: null,
  edits: [],
};

function isOutdated(state: DiscoveryState, report: DiscoveryReport, isLatest: boolean): boolean {
  // 시작 시각은 셸의 벽시계 값이다. 시계가 뒤로 맞춰지면 새 탐색의 시각이 더 작아지므로,
  // 방금 기다린 답은 시각이 작아도 받는다. 버리면 시계가 따라잡을 때까지 목록이 멈춘다.
  if (!isLatest && report.startedAt < state.startedAt) return true;
  // 같은 탐색의 끝난 결과를 이미 반영했다면 뒤늦은 중간 결과와 중복 결과는 버린다.
  return report.startedAt === state.completedStartedAt;
}

function applyReport(state: DiscoveryState, report: DiscoveryReport, isLatest: boolean): DiscoveryState {
  if (isOutdated(state, report, isLatest)) return state;

  const base = report.complete ? report.devices : mergePartial(state.devices, report.devices);
  const pendingEdits = state.edits.filter((edit) => edit.at > report.startedAt);
  const devices = pendingEdits.reduce<Device[]>((list, edit) => edit.apply(list), [...base]);

  // 탐색 초반에는 Tailscale 상태를 아직 모를 수 있다. 끝난 결과가 있으면 그 값을 유지해 깜빡임을 막는다.
  const keepProviders = !report.complete && state.settled;

  return {
    ...state,
    devices,
    tailnet: keepProviders ? state.tailnet : report.tailnet,
    mdns: keepProviders ? state.mdns : report.mdns,
    settled: state.settled || report.complete,
    startedAt: report.startedAt,
    completedStartedAt: report.complete ? report.startedAt : state.completedStartedAt,
    error: report.complete ? null : state.error,
    edits: report.complete ? pendingEdits : state.edits,
  };
}

export function discoveryReducer(state: DiscoveryState, action: DiscoveryAction): DiscoveryState {
  switch (action.type) {
    case 'report':
      return applyReport(state, action.report, action.isLatest === true);
    case 'refreshStarted':
      return { ...state, refreshing: true };
    case 'refreshSettled':
      return { ...state, refreshing: false };
    case 'failed':
      // 화면이 호스트 페이지로 넘어가는 동안 끝난 탐색이다. 결과는 셸에 남아 있고, 목록 화면이 돌아오면 다시 읽는다.
      // 같은 객체를 돌려주므로 화면도 다시 그리지 않는다. 이미 보이던 실패도 그대로다.
      if (isWithheld(action.error)) return state;
      return { ...state, error: action.error };
    case 'edit':
      return {
        ...state,
        devices: action.edit.apply(state.devices),
        edits: [...state.edits, action.edit],
      };
  }
}
