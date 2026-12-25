// 장치 줄에 보일 Viewer 상태와 줄의 주 버튼이 하는 일을 정하는 순수 함수.
//
// 모바일은 `main` WebView 하나가 목록 화면과 호스트의 페이지를 오간다(docs/ARCHITECTURE.md 7절 「열기」, 「열기 감시」).
// 그래서 데스크톱과 두 가지가 다르다.
//   - 「연결」을 누른 뒤 호스트의 페이지가 뜨거나 셸이 포기할 때까지, 셸은 목록 화면에 아무것도 알려 주지 않는다.
//     그동안의 「연결 중」은 목록 화면이 스스로 보인다.
//   - `failed` 는 열려 있는 창이 아니라 포기한 열기가 남긴 표시다. 뒤에 남은 창이 없다.

import type { ViewerState } from './types';

/** 줄의 주 버튼이 하는 일. `connecting` 은 누른 연결을 기다리는 중이라 다시 누를 수 없다. */
export type RowAction = 'connect' | 'connecting' | 'showWindow';

export interface RowContext {
  /** 창이 하나뿐인 모바일인가. */
  isMobile: boolean;
  /** 이 줄의 장치가 「연결」을 누른 뒤 호스트의 페이지를 기다리는 중인가. 모바일에서만 참이 된다. */
  isPending: boolean;
}

/** 목록 화면이 스스로 지어 보이는 「연결 중」. 셸이 알려 준 상태가 아니다. */
function pendingViewer(id: string): ViewerState {
  return { id, phase: 'opening', title: null, codec: null, width: null, height: null, fps: null };
}

/**
 * 그 장치의 줄에 보일 Viewer 상태. 없으면 `null`.
 * 기다리는 장치(`pendingId`)는 셸이 알려 준 것 대신 「연결 중」을 보인다. 앞서 실패해 남아 있던 표시가 있어도 그렇다.
 */
export function rowViewer(
  viewers: ReadonlyMap<string, ViewerState>,
  pendingId: string | null,
  deviceId: string,
): ViewerState | null {
  if (deviceId === pendingId) return pendingViewer(deviceId);
  return viewers.get(deviceId) ?? null;
}

/**
 * 창 없이 남아 있는 「연결 실패」 표시인가.
 * 데스크톱의 `failed` 는 실패를 보여 주는 창이 떠 있는 것이라 해당하지 않는다.
 */
export function isFailedMark(viewer: ViewerState | null, isMobile: boolean): boolean {
  return isMobile && viewer?.phase === 'failed';
}

export function rowAction(viewer: ViewerState | null, { isMobile, isPending }: RowContext): RowAction {
  if (isPending) return 'connecting';
  // 실패 표시뿐이면 앞으로 가져올 창이 없다. 누르면 새로 연결한다.
  if (viewer === null || isFailedMark(viewer, isMobile)) return 'connect';
  return 'showWindow';
}
