/**
 * Android 의 뒤로 가기를 화면에 떠 있는 것(대화상자, 열린 메뉴)이 먼저 받게 한다.
 *
 * 목록 화면이 떠 있을 때 뒤로 가기가 눌리면 Android 쪽(`MainActivity` 의 `LauncherBack`)이
 * `window.__TAILPILOT_BACK__()` 를 불러 화면이 받았는지 묻는다. 참이면 거기서 끝나고,
 * 거짓이면 시스템이 평소대로 처리한다(앱에서 나간다).
 *
 * 브라우저 기록(`history.pushState`)으로는 만들 수 없다. Android 쪽이 목록 화면의 기록을 늘 비운다.
 * 데스크톱에서는 이 함수를 부르는 곳이 없어서 아무 일도 하지 않는다.
 */

/** Android 쪽이 부르는 전역 함수의 이름. `LauncherBack.kt` 의 값과 같아야 한다. */
export const BACK_HOOK_NAME = '__TAILPILOT_BACK__';

declare global {
  interface Window {
    /** 뒤로 가기를 화면이 받았으면 참. */
    __TAILPILOT_BACK__?: () => boolean;
  }
}

type BackHandler = () => void;

/** 같은 함수를 두 번 등록해도 서로 구분되게 등록마다 새로 만든다. */
type Registration = { handler: BackHandler };

/** 나중에 등록한 것이 위에 있다. */
let registrations: readonly Registration[] = [];

/**
 * 떠 있는 동안 뒤로 가기를 받을 함수를 등록한다. 가장 나중에 등록한 것만 불린다.
 * 돌려주는 함수를 부르면 등록이 풀린다.
 */
export function registerBackHandler(handler: BackHandler): () => void {
  const registration: Registration = { handler };
  registrations = [...registrations, registration];
  return () => {
    registrations = registrations.filter((other) => other !== registration);
  };
}

function handleBack(): boolean {
  const top = registrations[registrations.length - 1];
  if (!top) return false;
  top.handler();
  return true;
}

window[BACK_HOOK_NAME] = handleBack;
