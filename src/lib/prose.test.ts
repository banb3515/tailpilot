import { describe, expect, it } from 'vitest';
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
    ];

    for (const sample of samples) expect(joined(sample)).toBe(sample);
  });

  it('keeps a Korean UI name on one line together with the particle attached to it', () => {
    expect(kept('창 아래의 「권한 및 설정」에서 언제든 다시 볼 수 있습니다.')).toEqual(['「권한 및 설정」에서']);
    expect(prosePieces('붙여넣기가 안 되면 TailPilot 을 「허용」으로 바꿉니다.')).toEqual([
      { text: '붙여넣기가 안 되면 TailPilot 을 ', keepTogether: false },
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
    expect(kept('LAN / VPN 모드 호스트는 같은 Wi-Fi 에서 주소나 공유 URL 로 추가합니다.')).toEqual(['Wi-Fi']);
    expect(kept('Add LAN / VPN-mode hosts while on the same Wi-Fi.')).toEqual(['VPN-mode', 'Wi-Fi']);
    expect(kept('Check the 6-character code.')).toEqual(['6-character']);
    // 줄표로 쓴 붙임표나 음수는 낱말이 아니다.
    expect(kept('a - b, -1')).toEqual([]);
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
