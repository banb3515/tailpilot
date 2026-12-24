// 한국어 문구. 기본 언어다.

import type { Messages } from './en';

export const ko: Messages = {
  'app.name': 'TailPilot',

  'header.refresh': '새로 고침',
  'header.refreshing': '장치 찾는 중',
  'header.addDevice': '장치 추가',

  'tailscale.checking': 'Tailscale 확인 중',
  'tailscale.unknown': 'Tailscale 상태 모름',
  'tailscale.connected': 'Tailscale 연결됨',
  'tailscale.notRunning': 'Tailscale 꺼짐',
  'tailscale.notInstalled': 'Tailscale 없음',
  'tailscale.unsupported': 'Tailscale 목록 미지원',
  'tailscale.error': 'Tailscale 오류',

  'group.online': '연결 가능',
  'group.needsPairing': '인증 필요',
  'group.probing': '확인 중',
  'group.offline': '오프라인',
  'group.count': '{count}대',

  'device.connect': '연결',
  'device.showWindow': '창 보기',
  'device.connectTo': '{name} 연결',
  'device.showWindowOf': '{name} 창 보기',
  'device.menuOf': '{name} 더 보기',
  'device.os.macos': 'macOS',
  'device.os.windows': 'Windows',
  'device.os.linux': 'Linux',
  'device.checking': '확인 중',
  'device.offline': '오프라인',
  'device.lastSeen': '마지막 접속 {when}',
  'device.needsCode': '코드 필요',
  'device.needsCodeHint': '연결하면 코드를 묻습니다.',

  'path.direct': '직접 연결',
  'path.relay': '릴레이',
  'path.relayRegion': '릴레이 지역: {region}',
  'path.lan': 'LAN',
  'path.latency': '{ms}ms',

  'viewer.connected': '연결됨',
  'viewer.connecting': '연결 중',
  'viewer.auth': '코드 입력 대기',
  'viewer.failed': '연결 실패',
  'viewer.elsewhere': '다른 창에서 보는 중',

  'menu.selectDisplay': '모니터 선택…',
  'menu.rename': '이름 바꾸기…',
  'menu.copyAddress': '주소 복사',
  'menu.remove': '목록에서 삭제…',
  'menu.disconnect': '연결 끊기',

  'displays.title': '모니터 선택',
  'displays.loading': '모니터 목록을 불러오는 중…',
  'displays.empty': '호스트가 모니터 정보를 알려주지 않았습니다.',
  'displays.primary': '주 모니터',
  'displays.virtual': '가상',
  'displays.refreshRate': '{hz}Hz',
  'displays.connectDefault': '기본 모니터로 연결',
  'displays.hostVersion': 'TailRemote {version}',
  'displays.connections': '연결 {count}개',

  'rename.title': '이름 바꾸기',
  'rename.label': '표시 이름',
  'rename.hint': '비워 두면 장치가 알려준 이름을 씁니다.',
  'rename.save': '저장',

  'remove.title': '목록에서 삭제',
  'remove.body': '「{name}」 장치를 저장된 목록에서 지웁니다. 탐색에서 다시 발견되면 목록에 다시 나타납니다.',
  'remove.confirm': '삭제',

  'add.title': '장치 추가',
  'add.inputLabel': '장치 이름, 주소 또는 공유 URL',
  'add.inputPlaceholder': 'desk.tail1234.ts.net',
  'add.examples': '예: desk.tail1234.ts.net · 192.168.0.10 · http://192.168.0.10:7444/t/ABC123',
  'add.aliasLabel': '표시 이름 (선택)',
  'add.aliasPlaceholder': '예: 작업실 Mac',
  'add.submit': '추가',
  'add.submitting': '확인 중…',
  'add.emptyInput': '장치 이름이나 주소를 입력하세요.',

  'error.invalidAddress': '주소를 알아볼 수 없습니다. 장치 이름, IP 주소 또는 공유 URL 을 입력하세요.',
  'error.invalidToken': '코드 형식이 올바르지 않습니다. 공유 URL 의 코드 6자를 다시 확인하세요.',
  'error.unreachable': '장치가 응답하지 않습니다. 장치가 켜져 있고 같은 네트워크나 tailnet 에 있는지 확인하세요.',
  'error.notTailRemote': '응답은 왔지만 TailRemote 호스트가 아닙니다. 그 장치에서 TailRemote 가 실행 중인지 확인하세요.',
  'error.notFound': '장치를 찾을 수 없습니다. 목록을 새로 고친 뒤 다시 시도하세요.',
  'error.internal': '문제가 생겼습니다. 잠시 뒤 다시 시도하세요.',
  'error.detail': '자세히: {message}',

  'empty.searching.title': '장치를 찾는 중입니다',
  'empty.searching.body': 'tailnet 과 같은 네트워크에서 TailRemote 호스트를 찾고 있습니다.',
  'empty.none.title': '연결할 수 있는 장치가 없습니다',
  'empty.none.body':
    'TailRemote 가 실행 중인 컴퓨터가 같은 tailnet 이나 같은 네트워크에 있는지 확인하세요. 주소를 알면 직접 추가할 수 있습니다.',
  'empty.none.retry': '다시 찾기',

  'notice.notRunning.title': 'Tailscale 이 실행 중이 아닙니다',
  'notice.notRunning.body':
    'Tailscale 을 켜면 tailnet 의 장치를 자동으로 찾습니다. 같은 네트워크의 장치는 주소로 직접 추가할 수 있습니다.',
  'notice.notInstalled.title': 'Tailscale 을 찾지 못했습니다',
  'notice.notInstalled.body':
    'Tailscale 을 설치하고 로그인하면 tailnet 의 장치를 자동으로 찾습니다. 같은 네트워크의 장치는 주소로 직접 추가할 수 있습니다.',
  'notice.notInstalled.action': 'Tailscale 내려받기',
  'notice.unsupported.title': '이 기기에서는 Tailscale 장치 목록을 직접 읽을 수 없습니다',
  'notice.unsupported.body':
    'Tailscale 장치 하나를 전체 이름(예: desk.tail1234.ts.net)으로 추가하세요. 나머지 장치는 그 장치를 통해 찾습니다.',
  'notice.providerError.title': 'Tailscale 장치 목록을 읽지 못했습니다',
  'notice.providerError.body': '저장된 장치와 같은 네트워크의 장치만 표시합니다.',
  'notice.refreshFailed.title': '장치를 찾지 못했습니다',
  'notice.https.title': 'Tailscale HTTPS 인증서가 꺼져 있습니다',
  'notice.https.body': 'Tailscale 모드 호스트에 연결하려면 관리 콘솔에서 HTTPS 인증서를 켜야 합니다.',
  'notice.https.action': 'DNS 설정 열기',
  'notice.mdnsError.title': '같은 네트워크 자동 검색을 쓸 수 없습니다',
  'notice.state': '상태: {detail}',

  'live.searching': '장치를 찾는 중입니다.',
  'live.done': '장치 {count}대를 찾았습니다. 연결 가능 {online}대.',
  'live.failed': '장치를 찾지 못했습니다.',
  'live.added': '{name} 장치를 추가했습니다.',

  'toast.copied': '주소를 복사했습니다',
  'toast.copyFailed': '주소를 복사하지 못했습니다',
  'toast.dismiss': '알림 닫기',

  'footer.version': 'TailPilot {version}',
  'footer.tested': 'TailRemote {version} 기준 확인',

  'common.cancel': '취소',
  'common.close': '닫기',
  'common.retry': '다시 시도',

  'crash.title': '화면을 표시하지 못했습니다',
  'crash.body': '다시 불러오면 대부분 해결됩니다. 계속되면 아래 내용을 알려 주세요.',
  'crash.reload': '다시 불러오기',
};
