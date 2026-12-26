// 장치 줄에 보일 Viewer 상태와 줄의 주 버튼이 하는 일을 정하는 순수 함수.
//
// 셸이 알려 주는 상태에는 창이 없는 것이 둘 있다(docs/ARCHITECTURE.md 6절 「Viewer 상태」).
//   - `opening`: 셸이 호스트가 답하는지 확인하고 있거나, 호스트의 페이지가 보이지 않는 곳에서 뜨고 있다.
//     앞으로 가져올 창이 아직 없다.
//   - 까닭(`reason`)이 실린 `failed`: 연결하지 못하고 남은 실패 기록이다. 어느 플랫폼에서든 뒤에 남은 창이 없다.
//
// 모바일은 `main` WebView 하나가 목록 화면과 호스트의 페이지를 오간다(7절 「열기」, 「열기 감시」).
// 그래서 데스크톱과 두 가지가 다르다.
//   - 「연결」을 누른 뒤 셸이 확인 중이라고 알려 올 때까지, 그리고 호스트로 넘어간 뒤로는 셸이 목록 화면에 아무것도
//     알려 주지 않는다. 그동안의 「연결 중」은 목록 화면이 스스로 보인다.
//   - `failed` 는 까닭이 없어도 열려 있는 창이 아니라 포기한 열기가 남긴 표시다. 뒤에 남은 창이 없다.

import type { FailureReason, ViewerState } from './types';

/** 줄의 주 버튼이 하는 일. `connecting` 은 누른 연결을 기다리는 중이라 다시 누를 수 없다. */
export type RowAction = 'connect' | 'connecting' | 'showWindow';

export interface RowContext {
  /** 창이 하나뿐인 모바일인가. */
  isMobile: boolean;
  /** 이 줄이 목록 화면이 스스로 지은 「연결 중」을 보이는 중인가(`ownPendingId`). 모바일에서만 참이 된다. */
  isPending: boolean;
}

type ViewerMap = ReadonlyMap<string, ViewerState>;

/** 목록 화면이 스스로 지어 보이는 「연결 중」. 셸이 알려 준 상태가 아니다. */
function pendingViewer(id: string): ViewerState {
  return { id, phase: 'opening', title: null, codec: null, width: null, height: null, fps: null };
}

/**
 * 목록 화면이 스스로 「연결 중」을 지어 보일 장치의 id. 없으면 `null`.
 *
 * 기다리는 장치(`pendingId`)라도, 셸이 그 장치를 확인하는 중(`opening`)이라고 알려 왔으면 지어 보일 것이 없다.
 * 그 줄은 셸이 알려 준 상태를 그대로 보이고, 메뉴의 「연결 끊기」로 그 확인을 그만둘 수 있다.
 */
export function ownPendingId(viewers: ViewerMap, pendingId: string | null): string | null {
  if (pendingId === null) return null;
  return viewers.get(pendingId)?.phase === 'opening' ? null : pendingId;
}

/**
 * 그 장치의 줄에 보일 Viewer 상태. 없으면 `null`.
 * 스스로 「연결 중」을 보일 장치(`pendingId`)는 셸이 알려 준 것 대신 그것을 보인다. 앞서 실패해 남아 있던 표시가 있어도 그렇다.
 */
export function rowViewer(viewers: ViewerMap, pendingId: string | null, deviceId: string): ViewerState | null {
  if (deviceId === pendingId) return pendingViewer(deviceId);
  return viewers.get(deviceId) ?? null;
}

/** 연결하지 못하고 남은 창 없는 실패 기록. `failed` 에 연결하지 못한 까닭(`reason`)이 실려 있다. */
export type FailureRecord = ViewerState & { reason: FailureReason };

export function isFailureRecord(viewer: ViewerState | null | undefined): viewer is FailureRecord {
  return viewer?.phase === 'failed' && (viewer.reason ?? null) !== null;
}

/**
 * 창 없이 남아 있는 「연결 실패」 표시인가.
 * 모바일의 `failed` 는 늘 그렇다. 데스크톱에서는 까닭이 실린 실패 기록만 그렇고,
 * 까닭이 없는 `failed` 는 실패를 보여 주는 창이 아직 떠 있는 것이라 해당하지 않는다.
 */
export function isFailedMark(viewer: ViewerState | null, isMobile: boolean): boolean {
  return viewer?.phase === 'failed' && (isMobile || isFailureRecord(viewer));
}

/**
 * 열려 있거나 열리는 중인 Viewer 인가. 창 없이 남은 「연결 실패」 표시는 아니다.
 * 그 표시뿐인 장치에 다시 연결하는 것은 새 연결이고, 계정을 바꿔도 끊길 것이 없다.
 */
export function isLiveViewer(viewer: ViewerState | null | undefined, isMobile: boolean): boolean {
  return viewer !== null && viewer !== undefined && !isFailedMark(viewer, isMobile);
}

export function rowAction(viewer: ViewerState | null, { isMobile, isPending }: RowContext): RowAction {
  // 셸이 호스트를 확인하거나 페이지를 보이지 않는 곳에서 띄우는 동안에도 앞으로 가져올 창이 없다. 끝나기를 기다린다.
  if (isPending || viewer?.phase === 'opening') return 'connecting';
  // 실패 표시뿐이면 앞으로 가져올 창이 없다. 누르면 새로 연결한다.
  if (viewer === null || isFailedMark(viewer, isMobile)) return 'connect';
  return 'showWindow';
}
