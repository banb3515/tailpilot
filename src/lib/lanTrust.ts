// 처음 보는 LAN 장치인지 가리는 순수 함수. (docs/ARCHITECTURE.md 13절)

import type { Device } from './types';

const MDNS_SOURCE = 'mdns';

/**
 * 같은 네트워크 검색으로만 발견됐고 저장된 적 없는 장치인가.
 * 이런 장치는 그 네트워크의 누군가가 스스로 알린 것일 뿐이라, 처음 연결하기 전에 주소를 보여 주고 확인을 받는다.
 */
export function needsLanConfirmation(device: Pick<Device, 'saved' | 'sources'>): boolean {
  return !device.saved && device.sources.length === 1 && device.sources[0] === MDNS_SOURCE;
}
