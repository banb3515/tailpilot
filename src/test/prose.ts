// 문단으로 나뉘어 그려진 문구(`Prose`)를 테스트에서 한 문장처럼 찾는 도우미.

import type { MatcherFunction } from '@testing-library/react';

const PROSE_CLASS = 'prose';

/** `Prose` 가 그린 덩어리의 글자. 문단(또는 목록의 한 줄) 사이를 빈칸 하나로 잇는다. */
export function proseText(block: Element): string {
  return Array.from(block.children, (child) => child.textContent ?? '').join(' ');
}

/** 요소 안의 문단을 모두 빈칸 하나로 이은 글자. 오류나 알림이 「그 문장만」 담고 있는지 볼 때 쓴다. */
export function paragraphsText(container: Element): string {
  return Array.from(container.querySelectorAll('p'), (paragraph) => paragraph.textContent ?? '').join(' ');
}

/**
 * `getByText(prose('첫 문단. 둘째 문단.'))` 처럼 쓴다. 문단 사이는 빈칸 하나로 이어서 견준다.
 * 문장 안의 이름을 한 줄에 묶느라 글자가 여러 조각으로 나뉘어 있어도 찾는다.
 */
export function prose(expected: string | RegExp): MatcherFunction {
  return (_content, element) => {
    if (!element?.classList.contains(PROSE_CLASS)) return false;
    const text = proseText(element);
    return typeof expected === 'string' ? text === expected : expected.test(text);
  };
}
