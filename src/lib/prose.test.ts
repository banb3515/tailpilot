import { describe, expect, it } from 'vitest';
import { en } from '../i18n/en';
import { ko } from '../i18n/ko';
import { KEEP_TOGETHER_MAX_UNITS, proseLines, prosePieces } from './prose';

const kept = (text: string) => prosePieces(text).filter((piece) => piece.keepTogether).map((piece) => piece.text);
const joined = (text: string) => prosePieces(text).map((piece) => piece.text).join('');

describe('proseLines', () => {
  it('starts a new paragraph at every line break', () => {
    expect(proseLines('첫 문단입니다.\n둘째 문단입니다.')).toEqual(['첫 문단입니다.', '둘째 문단입니다.']);
  });

  it('keeps a message without a line break as one paragraph', () => {
    expect(proseLines('한 문단입니다. 두 문장입니다.')).toEqual(['한 문단입니다. 두 문장입니다.']);
  });

  it('drops empty lines and the spaces around a line', () => {
    expect(proseLines('\n  first  \n\n second\n')).toEqual(['first', 'second']);
    expect(proseLines('')).toEqual([]);
    expect(proseLines('  \n ')).toEqual([]);
  });
});

describe('prosePieces', () => {
  it('returns plain text as it is', () => {
    expect(prosePieces('Tailscale 앱에서 연결을 켜 주세요.')).toEqual([
      { text: 'Tailscale 앱에서 연결을 켜 주세요.', keepTogether: false },
    ]);
    expect(prosePieces('')).toEqual([]);
  });

  it('never changes the text, only where it may wrap', () => {
    const samples = [
      '창 아래의 「권한 및 설정」에서 언제든 다시 볼 수 있습니다.',
      '「찾기 시작」을 누른 뒤 Windows 보안 창이 뜨면 「허용」(또는 「액세스 허용」)을 누르세요.',
      'You can open this again from “Permissions & setup” at the bottom of the window.',
      'Tailscale 장치 하나를 전체 이름(예: desk.tail1234.ts.net)으로 추가하세요.',
      '닫는 」 만 있거나 「 여는 것만 있는 글',
      'Mac 의 ⌘V 는 Ctrl+V 로, Windows 의 Ctrl+V 는 ⌘V 로 나갑니다.',
      '꺼져 있으면 한/영은 바뀌지 않고 Control+Space 가 Mac 의 앱으로 갑니다.',
      `${'a'.repeat(KEEP_TOGETHER_MAX_UNITS)}-${'b'.repeat(KEEP_TOGETHER_MAX_UNITS)} 를 http://192.168.0.10:7444/t/ABC123 로 엽니다.`,
      'LAN / VPN 모드 호스트는 같은 Wi-Fi 에서 주소나 공유 URL 로 추가합니다.',
      '호스트(LAN / VPN)를 고르고 입력 / 출력 이 시스템, 목록 [LAN / VPN] 에서 엽니다.',
      'Windows / macOS / Linux / Android / Wi-Fi 로 엽니다. desk.tail1234.ts.net/t/ABC123 / LAN 으로 엽니다.',
      ` LAN / VPN  /  ${'a'.repeat(KEEP_TOGETHER_MAX_UNITS)} / b 를 / `,
    ];

    for (const sample of samples) expect(joined(sample)).toBe(sample);
  });

  it('never changes a message of either dictionary', () => {
    const lines = [...Object.values(ko), ...Object.values(en)].flatMap(proseLines);

    for (const line of lines) expect(joined(line)).toBe(line);
  });

  it('leaves no spaced slash of either dictionary where a line may break', () => {
    // 사전의 문구가 바뀌어도 줄이 「LAN /」 로 끝나거나 「/ VPN」 으로 시작하지 않게 지킨다.
    // 묶이지 않는 빗금(길어서 풀린 나열, 낱말이 아닌 것 옆의 빗금)이 사전에 들어오면 여기서 걸린다.
    const lines = [...Object.values(ko), ...Object.values(en)].flatMap(proseLines);
    const loose = (line: string) => prosePieces(line).filter((piece) => !piece.keepTogether);

    for (const line of lines) expect(loose(line).filter((piece) => piece.text.includes(' / '))).toEqual([]);
  });

  it('keeps a Korean UI name on one line together with the particle attached to it', () => {
    expect(kept('창 아래의 「권한 및 설정」에서 언제든 다시 볼 수 있습니다.')).toEqual(['「권한 및 설정」에서']);
    expect(prosePieces('붙여넣기가 안 되면 TailPilot 을 「허용」으로 바꿉니다.')).toEqual([
      { text: '붙여넣기가 안 되면 ', keepTogether: false },
      { text: 'TailPilot 을', keepTogether: true },
      { text: ' ', keepTogether: false },
      { text: '「허용」으로', keepTogether: true },
      { text: ' 바꿉니다.', keepTogether: false },
    ]);
  });

  it('keeps an English UI name on one line together with the punctuation after it', () => {
    expect(kept('You can open this again from “Permissions & setup” at the bottom.')).toEqual(['“Permissions & setup”']);
    expect(kept('Try “Check again”.')).toEqual(['“Check again”.']);
  });

  it('keeps every name of a sentence, also when a bracket sits between two of them', () => {
    expect(kept('「찾기 시작」을 누른 뒤 Windows 보안 창이 뜨면 「허용」(또는 「액세스 허용」)을 누르세요.')).toEqual([
      '「찾기 시작」을',
      '「허용」(또는',
      '「액세스 허용」)을',
    ]);
  });

  it('keeps a particle with the closing bracket it follows, so that it does not start a line', () => {
    expect(kept('Tailscale 장치 하나를 전체 이름(예: desk.tail1234.ts.net)으로 추가하세요.')).toEqual([')으로']);
    // 빈칸 뒤에서 시작한 괄호는 뒤에 아무것도 붙지 않으면 묶을 것이 없다.
    expect(kept('A key (VPN) icon appears in the status bar.')).toEqual([]);
  });

  it('keeps a short bracketed note with the word it is attached to', () => {
    // 낱말과 괄호 사이에서도 줄이 바뀔 수 있다. 「열쇠」와 「(VPN)」이 갈리면 읽기 어렵다.
    expect(kept('연결을 켭니다. 상태 표시줄에 열쇠(VPN) 아이콘이 보이면 됩니다.')).toEqual(['열쇠(VPN)']);
    expect(kept('상태 줄(Tailscale)에서 확인하세요.')).toEqual(['줄(Tailscale)에서']);
    // 괄호 안에 빈칸이 있는 긴 설명은 낱말에 묶지 않는다.
    expect(kept('전체 이름(예: desk.tail1234.ts.net)으로 추가하세요.')).toEqual([')으로']);
  });

  it('does not break a short hyphenated word at its hyphen', () => {
    // 「Wi-」 와 「Fi」 로 갈리면 낱말로 읽히지 않는다.
    expect(kept('같은 Wi-Fi·유선 네트워크의 TailRemote 호스트를 자동으로 찾습니다.')).toEqual(['Wi-Fi']);
    expect(kept('Add VPN-mode hosts while on the same Wi-Fi.')).toEqual(['VPN-mode', 'Wi-Fi']);
    expect(kept('Check the 6-character code.')).toEqual(['6-character']);
    // 줄표로 쓴 붙임표나 음수는 낱말이 아니다.
    expect(kept('a - b, -1')).toEqual([]);
  });

  it('does not break a slash-joined word at its slash, with or without a particle attached', () => {
    // 「한/」 과 「영은」 으로 갈리면 키 이름으로 읽히지 않는다. 브라우저는 빗금 뒤에서도 줄을 바꿀 수 있다.
    expect(kept('꺼져 있으면 한/영은 바뀌지 않습니다.')).toEqual(['한/영은']);
    expect(kept('한/영 키 설정을 바꾸지 못했습니다.')).toEqual(['한/영']);
    expect(kept('Caps Lock or the Han/Eng key sends it.')).toEqual(['Han/Eng']);
    expect(kept('Use a name and/or an address (LAN/VPN hosts only) here.')).toEqual(['and/or', 'LAN/VPN']);
  });

  it('leaves a slash alone when it does not join two words', () => {
    // 주소나 경로의 한 토막은 낱말이 아니다. 묶으면 긴 주소가 빗금에서 줄을 바꾸지 못한다.
    expect(kept('http://192.168.0.10:7444/t/ABC123')).toEqual([]);
    expect(kept('자세히: desk.tail1234.ts.net/t/ABC123 /usr/local/bin')).toEqual([]);
    // 빈칸이 한쪽에만 있거나 둘씩 있으면 낱말을 잇는 빗금으로 보지 않는다.
    expect(kept('LAN /VPN, LAN/ VPN, LAN  /  VPN, LAN /  VPN')).toEqual([]);
    // 빈칸이 아닌 공백(탭, 줄을 바꾸지 않는 빈칸)을 둔 빗금도 마찬가지다. 빈칸 하나씩일 때만 낱말을 잇는 빗금이다.
    expect(kept('LAN\t/\tVPN, LAN\u00a0/\u00a0VPN, LAN\t/ VPN')).toEqual([]);
    // 줄의 첫머리나 끝에 홀로 있는 빗금, 낱말이 아닌 것(괄호로 싼 말, 음수) 옆의 빗금도 마찬가지다.
    expect(kept('/ VPN 모드')).toEqual([]);
    expect(kept('LAN /')).toEqual([]);
    expect(kept('LAN / (VPN) or a / -1')).toEqual([]);
  });

  it('keeps two words joined by a slash with one space on each side on one line', () => {
    // 사전(setup.android.lanNote)의 첫머리다. 줄이 「LAN /」 로 끝나거나 「/ VPN」 으로 시작하면 한 낱말로 읽히지 않는다.
    expect(prosePieces('LAN / VPN 모드 호스트는 주소로 추가합니다.')).toEqual([
      { text: 'LAN / VPN', keepTogether: true },
      { text: ' 모드 호스트는 주소로 추가합니다.', keepTogether: false },
    ]);
    // 문장 가운데에서는 앞의 빈칸을 조각에 넣지 않는다. 그 빈칸에서는 줄을 바꿔도 된다.
    expect(prosePieces('같은 네트워크의 LAN / VPN 모드 호스트')).toEqual([
      { text: '같은 네트워크의 ', keepTogether: false },
      { text: 'LAN / VPN', keepTogether: true },
      { text: ' 모드 호스트', keepTogether: false },
    ]);
    expect(kept('입력 / 출력 장치와 1 / 2 쪽')).toEqual(['입력 / 출력', '1 / 2']);
    expect(kept('Choose on / off for each host.')).toEqual(['on / off']);
  });

  it('keeps the particle, the punctuation or the closing bracket after the second word with the pair', () => {
    expect(kept('LAN / VPN 을 켭니다.')).toEqual(['LAN / VPN 을']);
    expect(kept('한 / 영은 바뀌지 않습니다.')).toEqual(['한 / 영은']);
    expect(kept('Pick LAN / VPN, then retry. It is on / off.')).toEqual(['LAN / VPN,', 'on / off.']);
    // 여는 괄호는 조각에 넣지 않는다. 괄호 바로 뒤에서는 줄이 바뀌지 않는다.
    expect(prosePieces('호스트(LAN / VPN)를 추가합니다.')).toEqual([
      { text: '호스트(', keepTogether: false },
      { text: 'LAN / VPN)를', keepTogether: true },
      { text: ' 추가합니다.', keepTogether: false },
    ]);
    expect(kept('목록 [LAN / VPN] 에서 고릅니다.')).toEqual(['LAN / VPN] 에서']);
    // 한글 낱말은 조사를 붙여 쓴다. 띄어 쓴 한 글자와 쉼표 뒤의 글자는 다음 구절의 낱말이다.
    expect(prosePieces('입력 / 출력 이 시스템')).toEqual([
      { text: '입력 / 출력', keepTogether: true },
      { text: ' 이', keepTogether: false },
      { text: ' 시스템', keepTogether: false },
    ]);
    expect(kept('LAN / VPN, 이 기기는 아닙니다.')).toEqual(['LAN / VPN,']);
  });

  it('keeps a hyphenated or slash-joined word on either side of a spaced slash whole with the pair', () => {
    // 사전(setup.android.lanNote)의 영어 문장이다. 붙임표 규칙이 「VPN-mode」 만 먼저 가져가면 「LAN /」 이 풀린다.
    expect(kept('Add LAN / VPN-mode hosts while on the same Wi-Fi.')).toEqual(['LAN / VPN-mode', 'Wi-Fi']);
    expect(kept('같은 LAN / Wi-Fi 에서 엽니다.')).toEqual(['LAN / Wi-Fi 에서']);
    expect(kept('Wi-Fi / LAN 호스트와 TCP/IP / UDP 로 엽니다.')).toEqual(['Wi-Fi / LAN', 'TCP/IP / UDP 로']);
  });

  it('does not take a piece of an address next to a spaced slash for a word', () => {
    // 주소의 끝 토막(ABC123)은 낱말의 첫머리가 아니다. 뒤의 낱말과 조사는 전처럼 묶인다.
    expect(kept('desk.tail1234.ts.net/t/ABC123 / LAN 으로 엽니다.')).toEqual(['LAN 으로']);
    // 주소의 첫 토막(desk, http)은 거기서 낱말이 끝나지 않는다. 주소는 전처럼 조사와만 묶인다.
    expect(kept('LAN / desk.tail1234.ts.net 으로 엽니다.')).toEqual(['desk.tail1234.ts.net 으로']);
    expect(kept('LAN / http://192.168.0.10:7444/t/ABC123')).toEqual([]);
  });

  it('keeps a run of three or more words whole only while it fits on one line', () => {
    expect(kept('LAN / VPN / Wi-Fi 호스트를 추가합니다.')).toEqual(['LAN / VPN / Wi-Fi']);
    // 길면 나열이다. 한 조각으로 묶으면 좁은 화면에서 넘치고, 둘씩 묶으면 어느 둘을 묶을지 근거가 없다.
    // 낱말마다 빗금 규칙이 없을 때처럼 나눈다.
    const list = 'Windows / macOS / Linux / Android / Wi-Fi 로 엽니다.';

    expect(kept(list)).toEqual(['Wi-Fi 로']);
    expect(joined(list)).toBe(list);
    expect(prosePieces(list)).toEqual(prosePieces(list));
  });

  it('does not keep a spaced pair that is too long, and still keeps what the other rules keep', () => {
    // 빗금과 두 빈칸이 3 을 쓴다.
    const first = 'a'.repeat(KEEP_TOGETHER_MAX_UNITS / 2);
    const fitting = `${first} / ${'b'.repeat(KEEP_TOGETHER_MAX_UNITS / 2 - 3)}`;

    expect(kept(`${fitting} 호스트`)).toEqual([fitting]);
    expect(prosePieces(`${fitting}b 호스트`).every((piece) => !piece.keepTogether)).toBe(true);
    // 조사까지는 못 넣어도 두 낱말은 묶는다. 조사는 풀어 둔다.
    expect(prosePieces(`${fitting} 를 엽니다.`)).toEqual([
      { text: fitting, keepTogether: true },
      { text: ' 를', keepTogether: false },
      { text: ' 엽니다.', keepTogether: false },
    ]);
    // 두 낱말을 못 묶으면 뒤 낱말은 전처럼 붙임표와 조사로 묶인다.
    expect(kept(`${first} / ${'b'.repeat(8)}-cc 를 엽니다.`)).toEqual([`${'b'.repeat(8)}-cc 를`]);
  });

  it('keeps a word joined by a slash and a hyphen whole, so that the slash rule does not undo the hyphen rule', () => {
    // 빗금 규칙이 「LAN/Wi」 까지만 묶으면 뒤의 「-Fi」 가 풀려 「Wi-」 와 「Fi」 로 갈린다.
    expect(kept('Add hosts while on the same LAN/Wi-Fi.')).toEqual(['LAN/Wi-Fi']);
    expect(kept('같은 LAN/Wi-Fi·유선 네트워크의 LAN/VPN-mode 호스트')).toEqual(['LAN/Wi-Fi', 'LAN/VPN-mode']);
  });

  it('keeps a name whole when it holds a spaced particle, also when the name starts in the middle of a token', () => {
    expect(kept('「Mac 에서 열기」를 누르세요.')).toEqual(['「Mac 에서 열기」를']);
    // 조사 규칙이 여는 괄호부터 「Mac 에서」 까지를 먼저 잡으면 이름이 둘로 갈린다.
    expect(kept('단추(「Mac 에서 열기」)를 누르세요.')).toEqual(['「Mac 에서 열기」)를']);
    expect(kept('단추 (“Mac 에서 열기”)를 누르세요.')).toEqual(['“Mac 에서 열기”)를']);
  });

  it('keeps 「한/영」 whole in the hint of the input source key', () => {
    // 사전(setup.inputSourceKey.hint, .macos)의 문단 그대로다. 대화 상자 폭 418~430 에서 「한/」 과 「영은」 으로 갈리던 자리다.
    const whenPressed = 'Mac 을 조종할 때 Caps Lock 이나 한/영 키를 누르면 Mac 에 Control+Space 를 보냅니다.';
    const whatTheMacNeeds =
      '그 Mac 에 TailPilot 이 켜져 있으면 한/영이 바뀝니다. 켜져 있지 않으면 Mac 의 시스템 설정 > 키보드 > 키보드 단축키 > 입력 소스에서 「이전 입력 소스 선택」(⌃Space)을 켜야 합니다.';
    const onTheMac = '이 Mac 을 원격으로 조종하는 동안 Control+Space 로 한/영을 바꿉니다. macOS 의 입력 소스 단축키가 꺼져 있어도 됩니다.';

    expect(kept(whenPressed)).toEqual(['Mac 을', 'Lock 이나', '한/영', 'Mac 에', 'Control+Space 를']);
    expect(kept(whatTheMacNeeds)).toEqual(['Mac 에', 'TailPilot 이', '한/영이', 'Mac 의', '」(⌃Space)을']);
    expect(kept(onTheMac)).toEqual(['Mac 을', 'Control+Space 로', '한/영을', 'macOS 의']);
  });

  it('keeps a particle written after a space with the Latin word before it', () => {
    // 사전은 로마자 낱말과 조사 사이를 띄어 쓴다. 그 빈칸에서 줄이 바뀌면 조사만 다음 줄 첫머리로 떨어진다.
    expect(kept('꺼져 있습니다. 아래 경로에서 TailPilot 을 켜 주세요.')).toEqual(['TailPilot 을']);
    expect(kept('Tailscale 이 연결되면 tailnet 의 장치를 자동으로 찾습니다.')).toEqual(['Tailscale 이', 'tailnet 의']);
    expect(kept('이 Mac 에서 복사한 글을 tailnet 이나 같은 네트워크의 PC 에 붙여 넣습니다.')).toEqual([
      'Mac 에서',
      'tailnet 이나',
      'PC 에',
    ]);
    // 받침에 따라 바뀌는 짝도 같은 조사다.
    expect(kept('VPN 은 Tailscale 과 Wi-Fi 와 LAN 으로 PC 나 Mac 을 잇습니다.')).toEqual([
      'VPN 은',
      'Tailscale 과',
      'Wi-Fi 와',
      'LAN 으로',
      'PC 나',
      'Mac 을',
    ]);
  });

  it('keeps every spaced particle of the swap hint with its word, also after a key name and before a comma', () => {
    // 사전(setup.swapCtrlCmd.hint)의 문단 그대로다. 대화 상자 폭 580 에서 둘째 줄이 「로,」 로 시작했다.
    const hint =
      'Mac 과 Windows·Linux 사이를 조종할 때 쓰던 단축키를 그대로 씁니다. Mac 의 ⌘V 는 Ctrl+V 로, Windows 의 Ctrl+V 는 ⌘V 로 나갑니다.';

    expect(prosePieces(hint)).toEqual([
      { text: 'Mac 과', keepTogether: true },
      { text: ' Windows·Linux 사이를 조종할 때 쓰던 단축키를 그대로 씁니다. ', keepTogether: false },
      { text: 'Mac 의', keepTogether: true },
      { text: ' ', keepTogether: false },
      { text: '⌘V 는', keepTogether: true },
      { text: ' ', keepTogether: false },
      { text: 'Ctrl+V 로,', keepTogether: true },
      { text: ' ', keepTogether: false },
      { text: 'Windows 의', keepTogether: true },
      { text: ' ', keepTogether: false },
      { text: 'Ctrl+V 는', keepTogether: true },
      { text: ' ', keepTogether: false },
      { text: '⌘V 로', keepTogether: true },
      { text: ' 나갑니다.', keepTogether: false },
    ]);
  });

  it('keeps a hyphenated word and the particle after it as one piece', () => {
    // 붙임표 규칙과 조사 규칙이 겹쳐도 「Wi-Fi」 와 「에서」 로 나뉘지 않는다.
    expect(prosePieces('같은 Wi-Fi 를 씁니다.')).toEqual([
      { text: '같은 ', keepTogether: false },
      { text: 'Wi-Fi 를', keepTogether: true },
      { text: ' 씁니다.', keepTogether: false },
    ]);
    expect(kept('LAN / VPN 모드 호스트는 같은 Wi-Fi 에서 주소나 공유 URL 로 추가합니다.')).toEqual([
      'LAN / VPN',
      'Wi-Fi 에서',
      'URL 로',
    ]);
    expect(kept('TCP/IP 를 쓰는 포트 7444 로 엽니다.')).toEqual(['TCP/IP 를', '7444 로']);
  });

  it('keeps a particle written after a space with the closing bracket before it', () => {
    expect(kept('상태 표시줄의 열쇠(VPN) 를 확인하세요.')).toEqual(['열쇠(VPN) 를']);
    expect(kept('가상 사설망 (VPN) 을 켜고 목록 [LAN] 에서 고릅니다.')).toEqual(['(VPN) 을', '[LAN] 에서']);
  });

  it('does not take an ordinary word after a Latin word for a particle', () => {
    // 조사는 정해 둔 목록으로만 알아본다. 글자 수로 짐작하면 「한 대」, 「안」 같은 낱말까지 묶인다.
    expect(kept('Tailscale 앱을 열어 Windows 보안 창과 VPN 모드를 확인하세요.')).toEqual([]);
    expect(kept('이 Mac 한 대만 TailPilot 안 목록에 보입니다.')).toEqual([]);
    // 조사와 같은 글자로 시작할 뿐인 낱말이다.
    expect(kept('Tailscale 이름과 Windows 가상 모니터, Mac 의자, PC 로그인')).toEqual([]);
  });

  it('does not take a word that starts the next sentence, or one after a Korean word, for a particle', () => {
    // 사전(setup.lan.denied.other)의 문단 그대로다. 「이 시스템」의 「이」는 조사가 아니다.
    expect(kept('허용되지 않았습니다. 이 시스템의 네트워크 권한이나 방화벽 설정을 확인해 주세요.')).toEqual([]);
    // 마침표나 쉼표로 끝난 낱말 뒤에는 조사가 오지 않는다.
    expect(kept('켜 둔 곳은 사무실의 Mac. 이 기기는 아닙니다. 둘째는 PC, 이 기기는 셋째입니다.')).toEqual([]);
    // 한글 낱말은 조사를 붙여 쓴다. 띄어 쓴 한 글자는 다른 낱말이다.
    expect(kept('장치 이 대 가 보입니다.')).toEqual([]);
  });

  it('does not keep a word and its particle that are too long together', () => {
    // 「 를」 이 3 을 쓴다.
    const word = 'a'.repeat(KEEP_TOGETHER_MAX_UNITS - 3);

    expect(kept(`${word} 를 엽니다.`)).toEqual([`${word} 를`]);
    expect(prosePieces(`${word}a 를`).every((piece) => !piece.keepTogether)).toBe(true);
    expect(kept(`http://192.168.0.10:7444/t/ABC123 로 엽니다.`)).toEqual([]);
  });

  it('still keeps the word itself when only the particle makes it too long', () => {
    // 낱말(25)과 조사(3)를 함께는 못 묶어도, 붙임표에서 갈리지 않게 낱말은 묶는다.
    const hyphenated = `${'a'.repeat(12)}-${'b'.repeat(12)}`;

    expect(prosePieces(`${hyphenated} 를 씁니다.`)).toEqual([
      { text: hyphenated, keepTogether: true },
      { text: ' 를', keepTogether: false },
      { text: ' 씁니다.', keepTogether: false },
    ]);
  });

  it('does not keep a joined word that is too long, and leaves no empty piece behind', () => {
    const half = 'a'.repeat(KEEP_TOGETHER_MAX_UNITS / 2);

    expect(prosePieces(`${half}/${half}`)).toEqual([{ text: `${half}/${half}`, keepTogether: false }]);
    expect(prosePieces(`${half}-${half}`)).toEqual([{ text: `${half}-${half}`, keepTogether: false }]);
  });

  it('changes an English sentence only at a slash-joined word', () => {
    // 영어에는 띄어 쓴 조사가 없다. 키 이름이 같아도 묶이는 것이 없다.
    expect(kept('⌘V on a Mac is sent as Ctrl+V, and Ctrl+V on Windows is sent as ⌘V.')).toEqual([]);
    expect(kept('While you control a Mac, Caps Lock or the Han/Eng key sends Control+Space to it.')).toEqual(['Han/Eng']);
  });

  it('lets a long name wrap, and keeps only its closing mark with the particle', () => {
    const longName = '아주 길게 지은 장치 이름이라서 한 줄에 다 넣을 수 없는 이름';

    expect(prosePieces(`「${longName}」 장치를 지웁니다.`)).toEqual([
      { text: `「${longName}`, keepTogether: false },
      { text: '」', keepTogether: true },
      { text: ' 장치를 지웁니다.', keepTogether: false },
    ]);
    expect(kept(`「${longName}」에서 엽니다.`)).toEqual(['」에서']);
  });

  it('counts a Korean letter as two units and a Latin letter as one', () => {
    const korean = '가'.repeat((KEEP_TOGETHER_MAX_UNITS - 4) / 2);
    const latin = 'a'.repeat(KEEP_TOGETHER_MAX_UNITS - 2);

    // 낫표 둘이 4, 굽은 따옴표 둘이 2 를 쓴다.
    expect(kept(`「${korean}」`)).toEqual([`「${korean}」`]);
    expect(kept(`「${korean}가」`)).toEqual(['」']);
    expect(kept(`“${latin}”`)).toEqual([`“${latin}”`]);
    expect(kept(`“${latin}a”`)).toEqual(['”']);
  });

  it('does not keep a very long run after a closing mark', () => {
    const run = 'x'.repeat(KEEP_TOGETHER_MAX_UNITS);

    expect(kept(`(note)${run} end`)).toEqual([]);
  });

  it('ignores quotation marks that do not form a pair', () => {
    expect(kept('닫는 」 만 있거나 「 여는 것만 있는 글')).toEqual([]);
    expect(kept('a lone ” mark and a lone “ mark')).toEqual([]);
  });
});
