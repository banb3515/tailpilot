// 한국어 문구. 기본 언어다.
// 문구 안의 줄바꿈(\n)은 문단을 가른다. 한 문단에는 한 가지만, 길어야 두 문장을 쓴다. 화면에 보이는 이름은 낫표(「」)로 감싼다.
// 화면은 그 이름을 한 줄에 묶어 보여 준다(src/lib/prose.ts). 영어 사전과 문단 수·이름 수가 같아야 한다.

import type { Messages } from './en';

export const ko: Messages = {
  'app.name': 'TailPilot',

  'header.refresh': '새로 고침',
  'header.refreshing': '장치 찾는 중',
  'header.addDevice': '장치 추가',

  // Tailscale 상태 줄 (docs/ARCHITECTURE.md 10절)
  'tailscale.region': 'Tailscale',
  'tailscale.loading': 'Tailscale 확인 중',
  'tailscale.unavailable': 'Tailscale 상태 모름',
  'tailscale.running': 'Tailscale 연결됨',
  'tailscale.starting': 'Tailscale 연결 중…',
  'tailscale.starting.body': '오래 걸리면 Tailscale 앱을 열어 확인하세요.',
  'tailscale.stopped': 'Tailscale 연결이 꺼져 있습니다',
  'tailscale.needsLogin': 'Tailscale 로그인이 필요합니다',
  'tailscale.needsApproval': 'tailnet 관리자의 기기 승인을 기다리고 있습니다',
  'tailscale.needsApproval.body': '관리자가 관리 콘솔에서 이 기기를 승인하면 연결됩니다.',
  'tailscale.unreachable': 'Tailscale 이 실행 중이 아닙니다',
  'tailscale.notInstalled': 'Tailscale 이 설치되어 있지 않습니다',
  'tailscale.notInstalled.body': '설치하고 로그인하면 tailnet 의 장치를 자동으로 찾습니다.',
  'tailscale.accessDenied': '이 사용자는 Tailscale 상태만 읽을 수 있습니다',
  'tailscale.accessDenied.body':
    '이 사용자 계정으로는 연결과 계정 전환을 할 수 없습니다.\nTailscale 앱에서 하거나 관리자에게 요청하세요.',
  'tailscale.inUseOtherUser': '다른 Windows 사용자가 Tailscale 을 사용 중입니다',
  'tailscale.inUseOtherUser.body': '그 사용자가 Tailscale 에서 로그아웃하면 여기서 쓸 수 있습니다.',
  'tailscale.error': 'Tailscale 상태를 읽지 못했습니다',
  'tailscale.vpn.on': 'Tailscale VPN 이 켜진 것으로 보입니다',
  'tailscale.vpn.on.body': 'VPN 주소로 짐작한 결과입니다.\n이 기기에서는 Tailscale 앱의 상태를 직접 읽을 수 없습니다.',
  'tailscale.vpn.other': 'VPN 이 켜져 있지만 Tailscale 로 보이지 않습니다',
  'tailscale.vpn.other.body': 'Tailscale 모드 장치에 연결하려면 Tailscale VPN 이 켜져 있어야 합니다.',
  'tailscale.vpn.off': 'Tailscale VPN 이 꺼져 있습니다',
  'tailscale.vpn.off.body': 'Tailscale 모드 장치에 연결하려면 VPN 을 켜야 합니다.',
  'tailscale.vpn.unknown': '이 기기에서는 Tailscale 상태를 읽을 수 없습니다',
  'tailscale.vpn.notInstalled.body': 'Tailscale 모드 장치에 연결하려면 Tailscale 앱을 설치하고 로그인하세요.',
  'tailscale.action.connect': '연결',
  'tailscale.action.connecting': '연결 중…',
  'tailscale.action.requestConnect': '연결 요청',
  'tailscale.action.openApp': 'Tailscale 열기',
  'tailscale.action.login': 'Tailscale 에서 로그인',
  'tailscale.action.loginPage': '로그인 페이지 열기',
  'tailscale.action.adminConsole': '관리 콘솔 열기',
  'tailscale.action.download': 'Tailscale 내려받기',
  'tailscale.action.recheck': '다시 확인',
  'tailscale.failed.connect': 'Tailscale 에 연결하지 못했습니다.',
  'tailscale.failed.connectVpn': 'Tailscale VPN 이 켜지지 않았습니다.\nTailscale 앱을 열어 확인하세요.',
  'tailscale.failed.openApp': 'Tailscale 앱을 열지 못했습니다.',
  'tailscale.failed.switch': 'Tailscale 계정을 바꾸지 못했습니다.',
  'tailscale.detail.toggle': '자세히',
  'tailscale.account.menu': '계정 전환 (지금: {label})',
  'tailscale.account.choose': '계정 선택',
  'tailscale.account.switching': '계정을 바꾸는 중…',
  'tailscale.account.guide.toggle': '계정 전환 방법',
  'tailscale.account.guide': '계정은 Tailscale 앱에서 바꿉니다.',
  // 한 줄이 한 단계다. 번호 목록으로 보인다.
  'tailscale.account.guide.steps':
    '오른쪽 위의 아이콘을 누릅니다.\n현재 계정을 누릅니다.\n바꿀 계정이나 「Add another account」를 누릅니다.',

  'switchAccount.title': '계정 전환',
  'switchAccount.body': '계정을 바꾸면 열려 있는 원격 화면 연결이 끊깁니다.',
  'switchAccount.target': '바꿀 계정: {label}',
  'switchAccount.confirm': '계정 전환',

  // 이 기기의 TailRemote 호스트 (11절)
  'localHost.title': '이 기기',
  'localHost.notInstalled.macos': '이 Mac 에 TailRemote 가 설치되어 있지 않습니다',
  'localHost.notInstalled.windows': '이 PC 에 TailRemote 가 설치되어 있지 않습니다',
  'localHost.notInstalled.other': '이 기기에 TailRemote 가 설치되어 있지 않습니다',
  'localHost.download': 'TailRemote 다운로드',
  'localHost.stopped': 'TailRemote 가 실행 중이 아닙니다',
  'localHost.start': '시작',
  'localHost.startLabel': 'TailRemote 시작',
  'localHost.starting': 'TailRemote 시작 중…',
  'localHost.adminHint': 'Windows 에서 관리자 승인을 요청할 수 있습니다.',
  'localHost.running': '준비됨',
  'localHost.runningWithIssues': '실행 중',
  'localHost.runningUnchecked': '실행 중',
  'localHost.uncheckedHint': 'Tailscale 이 연결되면 준비 상태를 확인합니다.',
  'localHost.version': 'TailRemote {version}',
  'localHost.needsAttention': '설정 필요',
  'localHost.open': 'TailRemote 열기',
  'localHost.openFailed': 'TailRemote 를 열지 못했습니다.',
  'localHost.issue.screenRecording': '화면 기록 권한이 꺼져 있습니다. TailRemote 를 열고 「허용」을 누르세요.',
  'localHost.issue.accessibility': '손쉬운 사용 권한이 꺼져 있습니다. TailRemote 를 열고 「허용」을 누르세요.',
  'localHost.issue.tailscale': 'Tailscale 이 연결되지 않았거나 HTTPS 인증서가 꺼져 있습니다.',
  'localHost.issue.noDisplay': '디스플레이를 찾지 못했습니다.',
  'localHost.issue.other': 'TailRemote 가 문제를 알렸습니다. TailRemote 를 열어 확인하세요.',
  'localHost.startFailed': 'TailRemote 를 시작하지 못했습니다',
  'localHost.adminCancelled': '관리자 승인이 취소되었습니다.',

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
  // 모바일: 창 없이 남은 「연결 실패」 표시를 지운다 (7절 「열기 감시」)
  'menu.clearFailure': '연결 실패 표시 지우기',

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
  'remove.body': '「{name}」 장치를 저장된 목록에서 지웁니다.\n탐색에서 다시 발견되면 목록에 다시 나타납니다.',
  'remove.confirm': '삭제',

  'add.title': '장치 추가',
  'add.inputLabel': '장치 이름, 주소 또는 공유 URL',
  'add.inputPlaceholder': 'desk.tail1234.ts.net',
  'add.examplesLabel': '예',
  // 한 줄이 예 하나다.
  'add.examples': 'desk.tail1234.ts.net\n192.168.0.10\nhttp://192.168.0.10:7444/t/ABC123',
  'add.aliasLabel': '표시 이름 (선택)',
  'add.aliasPlaceholder': '예: 작업실 Mac',
  'add.submit': '추가',
  'add.submitting': '확인 중…',
  'add.emptyInput': '장치 이름이나 주소를 입력하세요.',

  // 첫 문단은 무슨 일이 있었는지, 둘째 문단은 할 일이다.
  'error.invalidAddress': '주소를 알아볼 수 없습니다.\n장치 이름, IP 주소 또는 공유 URL 을 입력하세요.',
  'error.invalidToken': '코드 형식이 올바르지 않습니다.\n공유 URL 의 코드 6자를 다시 확인하세요.',
  'error.unreachable': '장치가 응답하지 않습니다.\n장치가 켜져 있고 같은 네트워크나 tailnet 에 있는지 확인하세요.',
  'error.notTailRemote': '응답은 왔지만 TailRemote 호스트가 아닙니다.\n그 장치에서 TailRemote 가 실행 중인지 확인하세요.',
  'error.notFound': '장치를 찾을 수 없습니다.\n목록을 새로 고친 뒤 다시 시도하세요.',
  'error.internal': '문제가 생겼습니다.\n잠시 뒤 다시 시도하세요.',
  'error.withheld': '다른 화면으로 넘어가는 중이라 결과를 받지 못했습니다.\n잠시 뒤 다시 시도하세요.',
  'error.detail': '자세히: {message}',

  // 연결하지 못했을 때 목록 위에 띄우는 알림 (6절 「Viewer 상태」). 첫 문단이 알림의 제목이고, 둘째 문단은 할 일이다.
  'connectFailed.tailscaleOff':
    'Tailscale 이 연결돼 있지 않아 「{name}」 장치에 연결하지 못했습니다.\nTailscale 을 연결한 뒤 다시 시도하세요.',
  'connectFailed.nameNotFound':
    '「{name}」 장치의 주소를 찾지 못했습니다.\nTailscale 이 연결돼 있는지, 그 장치가 같은 tailnet 에 있는지 확인하세요.',
  'connectFailed.noAnswer': '「{name}」 장치가 응답하지 않습니다.\n장치가 켜져 있고 TailRemote 가 실행 중인지 확인하세요.',
  'connectFailed.notTailRemote':
    '「{name}」 장치의 주소에서 응답은 왔지만 TailRemote 가 아닙니다.\n그 장치에서 TailRemote 가 실행 중인지 확인하세요.',
  'connectFailed.pageFailed':
    '「{name}」 장치의 화면을 불러오지 못했습니다.\n잠시 뒤 다시 연결하세요. 계속되면 그 장치의 TailRemote 를 다시 시작해 보세요.',

  'empty.searching.title': '장치를 찾는 중입니다',
  'empty.searching.body': 'tailnet 과 같은 네트워크에서 TailRemote 호스트를 찾고 있습니다.',
  'empty.none.title': '연결할 수 있는 장치가 없습니다',
  'empty.none.body':
    'TailRemote 가 실행 중인 컴퓨터가 같은 tailnet 이나 같은 네트워크에 있는지 확인하세요.\n주소를 알면 직접 추가할 수 있습니다.',
  'empty.none.retry': '다시 찾기',

  'notice.notRunning.title': 'Tailscale 이 실행 중이 아닙니다',
  'notice.notRunning.body':
    'Tailscale 을 켜면 tailnet 의 장치를 자동으로 찾습니다.\n같은 네트워크의 장치는 주소로 직접 추가할 수 있습니다.',
  'notice.notInstalled.title': 'Tailscale 을 찾지 못했습니다',
  'notice.notInstalled.body':
    'Tailscale 을 설치하고 로그인하면 tailnet 의 장치를 자동으로 찾습니다.\n같은 네트워크의 장치는 주소로 직접 추가할 수 있습니다.',
  'notice.notInstalled.action': 'Tailscale 내려받기',
  'notice.unsupported.title': '이 기기에서는 Tailscale 장치 목록을 직접 읽을 수 없습니다',
  'notice.unsupported.body':
    'Tailscale 장치 하나를 전체 이름으로 추가하세요.\n예: desk.tail1234.ts.net\n나머지 장치는 그 장치를 통해 찾습니다.',
  'notice.providerError.title': 'Tailscale 장치 목록을 읽지 못했습니다',
  'notice.providerError.body': '저장된 장치와 같은 네트워크의 장치만 표시합니다.',
  'notice.refreshFailed.title': '장치를 찾지 못했습니다',
  'notice.https.title': 'Tailscale HTTPS 인증서가 꺼져 있습니다',
  'notice.https.body': 'Tailscale 모드 호스트에 연결하려면 관리 콘솔에서 HTTPS 인증서를 켜야 합니다.',
  'notice.https.action': 'DNS 설정 열기',
  'notice.mdnsError.title': '같은 네트워크 자동 검색을 쓸 수 없습니다',
  'notice.state': '상태: {detail}',

  // 권한과 설정 안내 (12절). OS 메뉴 이름은 조사로 확인한 것만 쓴다.
  'setup.title.firstRun': '시작하기 전에',
  'setup.title': '권한 및 설정',
  'setup.intro': 'TailPilot 에 필요한 준비와, 시스템 권한이 무엇을 위한 것인지 모았습니다.\n닫아도 앱은 그대로 쓸 수 있습니다.',
  // 처음 실행 안내에서만, 위 문구의 마지막 문단 뒤에 붙는다.
  'setup.reopenHint': '창 아래의 「권한 및 설정」에서 언제든 다시 볼 수 있습니다.',
  'setup.later': '나중에',
  'setup.done': '완료',
  'setup.recheck': '다시 확인',
  'setup.loading': '확인하는 중…',
  'setup.loadFailed': '설정 상태를 읽지 못했습니다.\n「다시 확인」을 눌러 보세요.',
  'setup.state.ok': '준비됨',
  'setup.state.needed': '필요',
  'setup.state.optional': '선택',
  'setup.state.denied': '허용 안 됨',
  'setup.state.unknown': '확인할 수 없음',
  'setup.unknownNote': '허용됐는지 앱에서는 알 수 없습니다.',
  'setup.path': '직접 찾아가기',
  'setup.openSettings': '설정 열기',
  'setup.openSettingsFailed': '설정 화면을 열지 못했습니다.\n시스템 설정에서 직접 찾아가 주세요.',

  'setup.tailscale.title': 'Tailscale 연결',
  'setup.tailscale.why': 'Tailscale 모드 호스트는 이 기기가 tailnet 에 연결돼 있어야 보입니다.',
  'setup.tailscale.how.desktop': 'Tailscale 앱에서 연결을 켜 주세요.',
  // 한 줄이 한 단계다. 번호 목록으로 보인다.
  'setup.tailscale.how.android':
    'Tailscale 앱을 엽니다.\n같은 계정으로 로그인합니다.\n연결을 켭니다. 상태 표시줄에 열쇠(VPN) 아이콘이 보이면 됩니다.',
  'setup.tailscale.openVpn': 'VPN 설정 열기',

  'setup.lan.title': '같은 네트워크에서 장치 찾기 (선택)',
  'setup.lan.why.macos':
    '같은 Wi-Fi·유선 네트워크의 TailRemote 호스트를 자동으로 찾습니다.\nTailscale 로 연결할 때는 필요 없습니다.',
  'setup.lan.why.windows':
    '같은 네트워크의 TailRemote 호스트를 자동으로 찾으려면 Windows 방화벽이 TailPilot 을 허용해야 합니다.\nTailscale 로 연결할 때는 필요 없습니다.',
  'setup.lan.why.other': '같은 네트워크의 TailRemote 호스트를 자동으로 찾습니다.\nTailscale 로 연결할 때는 필요 없습니다.',
  'setup.lan.when.macos': '「허용 요청」을 누르면 macOS 가 묻습니다. 「허용」을 선택하세요.',
  'setup.lan.when.windows': '「찾기 시작」을 누른 뒤 Windows 보안 창이 뜨면 「허용」(또는 「액세스 허용」)을 누르세요.',
  'setup.lan.denied.macos': '꺼져 있습니다. 아래 경로에서 TailPilot 을 켜 주세요.',
  'setup.lan.denied.windows': '차단돼 있습니다. 아래 경로에서 TailPilot 을 체크해 주세요.',
  'setup.lan.denied.other': '허용되지 않았습니다. 이 시스템의 네트워크 권한이나 방화벽 설정을 확인해 주세요.',
  'setup.lan.on': '같은 네트워크 검색이 켜져 있습니다.',
  'setup.lan.onUnknown':
    '검색을 켰지만 시스템이 허용했는지는 앱에서 알 수 없습니다.\n주변 장치가 보이지 않으면 시스템 설정을 확인해 주세요.',
  'setup.lan.off': '꺼 두었습니다. 같은 네트워크의 장치를 찾지 않습니다.',
  'setup.lan.request.macos': '허용 요청',
  'setup.lan.request.other': '찾기 시작',
  'setup.lan.turnOff': '검색 끄기',
  'setup.lan.changeFailed': '같은 네트워크 검색 설정을 바꾸지 못했습니다.',
  'setup.lan.settings.windows': '허용되는 앱 열기',
  'setup.lan.path.macos': '시스템 설정 > 개인정보 보호 및 보안 > 로컬 네트워크',
  'setup.lan.path.windows': 'Windows 보안 > 방화벽 및 네트워크 보호 > 방화벽에서 앱 허용 > 설정 변경',

  'setup.downloads.title': '파일 받기',
  'setup.downloads.why': '호스트에서 받은 파일을 다운로드 폴더에 저장합니다.',
  'setup.downloads.when': '처음 받을 때 macOS 가 물으면 「허용」을 선택하세요.',
  'setup.downloads.fix': '거부했다면 아래 경로에서 다운로드를 켭니다.',
  'setup.downloads.path': '시스템 설정 > 개인정보 보호 및 보안 > 파일 및 폴더 > TailPilot > 다운로드',

  'setup.paste.title': '붙여넣기',
  'setup.paste.why': '이 Mac 에서 복사한 글을 원격 화면에 붙여 넣을 때 클립보드를 읽습니다.',
  'setup.paste.when': 'TailPilot 이 클립보드를 읽을 때 macOS 가 물을 수 있습니다.',
  'setup.paste.fix': '붙여넣기가 안 되면 아래 경로에서 TailPilot 을 「허용」으로 바꿉니다.',
  'setup.paste.path': '시스템 설정 > 개인정보 보호 및 보안 > 다른 앱에서 붙여넣기',

  // 원격 화면 창을 여는 방식 (12절, 데스크톱)
  'setup.viewerWindow.title': '원격 화면 창',
  'setup.viewerWindow.fullscreen': '전체 화면으로 열기',
  'setup.viewerWindow.maximized': '최대화해서 열기',
  'setup.viewerWindow.window': '창으로 열기',
  'setup.viewerWindow.hint': '다음에 여는 창부터 적용됩니다.',
  'setup.viewerWindow.changeFailed': '원격 화면 창 설정을 바꾸지 못했습니다.',

  // 원격 화면을 보다가 앱을 벗어났을 때 작은 창으로 이어 보기 (12절, Android)
  'setup.pictureInPicture.title': '작은 창으로 계속 보기(PIP)',
  'setup.pictureInPicture.hint': '원격 화면을 보다가 홈으로 나가거나 다른 앱으로 넘어가면 작은 창으로 계속 보여 줍니다.',
  'setup.pictureInPicture.changeFailed': '작은 창 설정을 바꾸지 못했습니다.',

  // 키를 바꿔 보내기 (12절). Ctrl 과 Cmd 맞바꾸기는 데스크톱, 입력 소스 전환 키는 Windows 와 macOS 에서 보인다
  'setup.swapCtrlCmd.title': 'Ctrl 과 Cmd 맞바꾸기',
  'setup.swapCtrlCmd.hint':
    'Mac 과 Windows·Linux 사이를 조종할 때 쓰던 단축키를 그대로 씁니다. Mac 의 ⌘V 는 Ctrl+V 로, Windows 의 Ctrl+V 는 ⌘V 로 나갑니다.\n복사한 파일을 붙여넣기로 보내려면 켜져 있어야 합니다.\n다음에 여는 창부터 적용됩니다.',
  'setup.swapCtrlCmd.changeFailed': '단축키 설정을 바꾸지 못했습니다.',
  'setup.inputSourceKey.title': 'Caps Lock 으로 Mac 의 한/영 전환',
  'setup.inputSourceKey.hint':
    'Mac 을 조종할 때 Caps Lock 이나 한/영 키를 누르면 Mac 에 Control+Space 를 보냅니다.\n그 Mac 에 TailPilot 이 켜져 있으면 한/영이 바뀝니다. 켜져 있지 않으면 Mac 의 시스템 설정 > 키보드 > 키보드 단축키 > 입력 소스에서 「이전 입력 소스 선택」(⌃Space)을 켜야 합니다.\n다음에 여는 창부터 적용됩니다.',
  // Mac 에서는 같은 설정이 그 Mac 이 조종받을 때의 일이다. 바로 적용된다
  'setup.inputSourceKey.title.macos': '원격으로 조종받을 때 한/영 전환',
  'setup.inputSourceKey.hint.macos':
    '이 Mac 을 원격으로 조종하는 동안 Control+Space 로 한/영을 바꿉니다. macOS 의 입력 소스 단축키가 꺼져 있어도 됩니다.\nTailPilot 이 켜져 있어야 합니다.',
  'setup.inputSourceKey.changeFailed': '한/영 키 설정을 바꾸지 못했습니다.',

  // 홈 화면 위젯을 앱 안에서 놓기 (12절, Android)
  'setup.homeWidget.title': '홈 화면 위젯',
  'setup.homeWidget.hint':
    'Tailscale 연결 상태와 지금 연결할 수 있는 장치를 홈 화면에 보여 줍니다.\n위젯의 장치를 누르면 바로 연결합니다. 장치 이름은 홈 화면에 그대로 보입니다.',
  'setup.homeWidget.add': '홈 화면에 위젯 추가',
  'setup.homeWidget.unsupported':
    '이 홈 화면은 앱에서 위젯을 추가할 수 없습니다.\n홈 화면의 빈 곳을 길게 눌러 위젯 목록에서 TailPilot 을 고르세요.',
  'setup.homeWidget.addFailed': '위젯을 추가하지 못했습니다.',

  'setup.android.lanNote':
    'LAN / VPN 모드 호스트는 같은 Wi-Fi 에서 주소나 공유 URL 로 추가합니다.\n권한은 필요 없습니다. 모바일 데이터에서는 열리지 않습니다.',

  // 처음 보는 LAN 장치 확인 (13절)
  'lanConfirm.title': '처음 보는 장치에 연결',
  'lanConfirm.body':
    '「{name}」 장치는 같은 네트워크에서 스스로 알린 것만으로 목록에 나타났습니다.\n주소가 아는 장치의 것인지 확인하세요.',
  'lanConfirm.name': '이름',
  'lanConfirm.address': '주소',
  'lanConfirm.note': '연결에 성공하면 저장되고 다음부터는 묻지 않습니다.',
  'lanConfirm.confirm': '연결',

  'live.searching': '장치를 찾는 중입니다.',
  'live.done': '장치 {count}대를 찾았습니다. 연결 가능 {online}대.',
  'live.failed': '장치를 찾지 못했습니다.',
  'live.added': '{name} 장치를 추가했습니다.',
  'live.connecting': '{name}에 연결하는 중입니다.',
  'live.localHost.ready': '이 기기의 TailRemote 가 준비됐습니다.',
  'live.localHost.running': '이 기기의 TailRemote 가 실행 중입니다.',
  'live.localHost.attention': '이 기기의 TailRemote 가 실행 중이지만 확인할 것이 있습니다.',

  'toast.copied': '주소를 복사했습니다',
  'toast.copyFailed': '주소를 복사하지 못했습니다',
  'toast.dismiss': '알림 닫기',

  'footer.version': 'TailPilot {version}',
  'footer.tested': 'TailRemote {version} 기준 확인',
  'footer.setup': '권한 및 설정',

  'common.cancel': '취소',
  'common.close': '닫기',
  'common.retry': '다시 시도',

  'crash.title': '화면을 표시하지 못했습니다',
  'crash.body': '다시 불러오면 대부분 해결됩니다.\n계속되면 아래 내용을 알려 주세요.',
  'crash.reload': '다시 불러오기',
};
