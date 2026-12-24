import { useEffect, useState } from 'react';
import { DEVICE_ROW_SELECTOR } from '../components/DeviceRow';
import type { Device } from '../lib/types';

export interface RevealDevice {
  /** 잠깐 강조해서 보여 줄 장치의 id. */
  highlightedId: string | null;
  /** 이 장치의 줄이 화면에 나타나면 그곳으로 스크롤하고 포커스를 준다. */
  revealDevice: (id: string) => void;
}

const HIGHLIGHT_DURATION_MS = 1_800;

function findRow(id: string): HTMLElement | undefined {
  return Array.from(document.querySelectorAll<HTMLElement>(DEVICE_ROW_SELECTOR)).find(
    (row) => row.dataset.deviceId === id,
  );
}

/**
 * 방금 추가한 장치로 데려간다.
 * 줄은 다음 렌더에야 생기므로 효과에서 처리한다. 같은 렌더에서 닫히는 대화상자는
 * 정리 단계에서 포커스를 되돌려 놓고, 그 뒤에 이 효과가 포커스를 새 줄로 옮긴다.
 */
export function useRevealDevice(devices: readonly Device[]): RevealDevice {
  const [pendingId, setPendingId] = useState<string | null>(null);
  const [highlightedId, setHighlightedId] = useState<string | null>(null);

  useEffect(() => {
    if (!pendingId) return;
    const row = findRow(pendingId);
    if (!row) return;
    // 부드럽게 움직일지는 CSS(scroll-behavior)가 정한다. 움직임 줄이기 설정을 거기서 따른다.
    if (typeof row.scrollIntoView === 'function') row.scrollIntoView({ block: 'center' });
    row.focus({ preventScroll: true });
    setHighlightedId(pendingId);
    setPendingId(null);
  }, [pendingId, devices]);

  useEffect(() => {
    if (!highlightedId) return;
    const timer = setTimeout(() => setHighlightedId(null), HIGHLIGHT_DURATION_MS);
    return () => clearTimeout(timer);
  }, [highlightedId]);

  return { highlightedId, revealDevice: setPendingId };
}
