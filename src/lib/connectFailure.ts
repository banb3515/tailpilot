// 연결하지 못한 까닭을 목록 위의 알림으로 옮기는 순수 함수. (docs/ARCHITECTURE.md 6절 「Viewer 상태」)
//
// 셸은 호스트에 닿지 못한 것을 `open_viewer` 의 거절이 아니라 창 없는 실패 기록(`failed` 와 `reason`)으로 알린다.
// 알림은 그 기록에서 나온다. 기록이 사라지면(닫기, 그 장치에 다시 연결, 연결 성공) 알림도 사라진다.

import type { MessageKey, Translate } from '../i18n';
import { shortName } from './format';
import { proseLines } from './prose';
import { summarizeTailscale, tailscaleActions } from './tailscaleView';
import type { TailscaleAction, TailscaleViewContext } from './tailscaleView';
import type { Device, FailureReason, TailscaleStatus, ViewerState } from './types';
import { isFailureRecord } from './viewerRows';

/** 알림 하나로 보일 「연결하지 못함」. */
export interface ConnectFailure {
  /** 연결하지 못한 장치의 id. 기록을 닫을 때 쓴다. */
  deviceId: string;
  reason: FailureReason;
  /** 알림의 문장에 넣을 장치 이름. */
  name: string;
  /** 목록에 있는 그 장치. 탐색에서 빠졌거나 목록을 아직 받지 못했으면 `null`. */
  device: Device | null;
}

/** 알림의 글. 제목은 무슨 일이 있었는지, 본문은 할 일이다. */
export interface ConnectFailureText {
  title: string;
  body: string;
}

/** 알림에 낼 행동. 「닫기」는 늘 있어서 여기에 넣지 않는다. */
export interface ConnectFailureActions {
  /** Tailscale 이 연결돼 있지 않아서 못 했을 때, 지금 Tailscale 상태에서 할 수 있는 일. 상태 줄과 같은 버튼이다. */
  tailscale: TailscaleAction[];
  /** 「다시 시도」로 다시 연결할 장치. 낼 수 없으면 `null`. */
  retryDevice: Device | null;
}

export interface ConnectFailureActionContext {
  /** 이 기기의 Tailscale 상태(`useTailscale`). 모르면 `null`. */
  status: TailscaleStatus | null;
  context: TailscaleViewContext;
}

const MESSAGE_KEYS: Record<FailureReason, MessageKey> = {
  tailscaleOff: 'connectFailed.tailscaleOff',
  nameNotFound: 'connectFailed.nameNotFound',
  noAnswer: 'connectFailed.noAnswer',
  notTailRemote: 'connectFailed.notTailRemote',
  pageFailed: 'connectFailed.pageFailed',
};

const SCHEME_PATTERN = /^https?:\/\//;
/** 다 읽은 뒤의 상태를 볼 때의 조건. 읽는 중도 아니고, 오래 기다린 것도 아니다. */
const SETTLED: TailscaleViewContext = { isLoading: false, isStartingLong: false };

/**
 * 문장에 넣을 장치 이름. 기록에 실린 제목, 없으면 목록의 이름, 그것도 없으면 주소다.
 * 이름은 그 장치가 스스로 정한 것일 수 있어서, 문단을 가르는 줄바꿈 같은 글자를 빼고 길이를 줄여서 넣는다.
 */
function failureName(record: ViewerState, device: Device | null): string {
  const title = record.title?.trim();
  return shortName(title || device?.name || record.id.replace(SCHEME_PATTERN, ''));
}

/**
 * 알림으로 보일 실패 기록 하나. 없으면 `null`.
 * 여럿이면 셸이 가장 나중에 알려 온 것을 고른다(`viewers` 는 알려 온 순서대로다. `applyViewerState`).
 * 목록 화면이 다시 연결을 보내고 기다리는 장치(`pendingId`)의 기록은 건너뛴다. 그 줄도 그동안 「연결 중」을 보인다.
 */
export function latestConnectFailure(
  viewers: ReadonlyMap<string, ViewerState>,
  devices: readonly Device[],
  pendingId: string | null,
): ConnectFailure | null {
  const records = [...viewers.values()].filter(isFailureRecord).filter((record) => record.id !== pendingId);
  if (records.length === 0) return null;
  const record = records[records.length - 1];
  const device = devices.find((candidate) => candidate.id === record.id) ?? null;
  return { deviceId: record.id, reason: record.reason, name: failureName(record, device), device };
}

/** 실패 하나의 이름표. 장치와 까닭이 같으면 같은 실패로 본다. 셸이 같은 것을 한 번 더 알려 와도 새 실패가 아니다. */
export function connectFailureKey({ deviceId, reason }: Pick<ConnectFailure, 'deviceId' | 'reason'>): string {
  return `${reason} ${deviceId}`;
}

/**
 * 지금 남아 있는 실패 기록들의 이름표. 알림에 뜬 실패가 방금 생긴 것인지, 나중 것이 사라져서 다시 드러난 것인지 가리는 데 쓴다.
 * 목록 화면이 기다리는 장치(`pendingId`)의 기록은 `latestConnectFailure` 처럼 없는 것으로 친다.
 */
export function connectFailureKeys(viewers: ReadonlyMap<string, ViewerState>, pendingId: string | null): string[] {
  return [...viewers.values()]
    .filter(isFailureRecord)
    .filter((record) => record.id !== pendingId)
    .map((record) => connectFailureKey({ deviceId: record.id, reason: record.reason }));
}

/** 알림의 제목과 본문. 사전 문구의 첫 문단이 제목이고 나머지가 본문이다. 이 빌드가 모르는 까닭은 「불러오지 못했다」로 말한다. */
export function connectFailureText(t: Translate, failure: ConnectFailure): ConnectFailureText {
  const key = MESSAGE_KEYS[failure.reason] ?? MESSAGE_KEYS.pageFailed;
  const [title = '', ...body] = proseLines(t(key, { name: failure.name }));
  return { title, body: body.join('\n') };
}

/** Tailscale 이 연결돼 있는가(Android 에서는 그렇게 보이는가). 상태 줄이 「연결됨」으로 보이는 때와 같다. */
export function isTailscaleConnected(status: TailscaleStatus | null): boolean {
  return status !== null && summarizeTailscale(status, SETTLED).tone === 'ok';
}

/**
 * Tailscale 이 연결돼 있지 않아서 연결하지 못한 장치들의 id. Tailscale 이 연결되면 이 기록들은 까닭이 사라진 것이다.
 * 목록 화면이 다시 연결을 보내고 기다리는 장치(`pendingId`)는 뺀다. 그 기록을 닫으면 방금 보낸 연결까지 그만두게 된다.
 */
export function tailscaleFailureIds(viewers: ReadonlyMap<string, ViewerState>, pendingId: string | null): string[] {
  return [...viewers.values()]
    .filter((viewer) => isFailureRecord(viewer) && viewer.reason === 'tailscaleOff' && viewer.id !== pendingId)
    .map((viewer) => viewer.id);
}

/**
 * 알림에 낼 행동.
 * Tailscale 이 연결돼 있지 않아서 못 했으면 지금 상태에서 할 수 있는 Tailscale 쪽의 일을 내고, 그 밖에는 「다시 시도」를 낸다.
 * Tailscale 쪽에 낼 것이 없으면(그사이 연결됐거나 아직 상태를 모른다) 그때도 「다시 시도」를 낸다. 목록에 없는 장치는 다시 연결할 수 없다.
 */
export function connectFailureActions(
  failure: ConnectFailure,
  { status, context }: ConnectFailureActionContext,
): ConnectFailureActions {
  const isTailscaleOff = failure.reason === 'tailscaleOff';
  const tailscale = isTailscaleOff && !isTailscaleConnected(status) ? tailscaleActions(status, context) : [];
  return { tailscale, retryDevice: tailscale.length === 0 ? failure.device : null };
}
