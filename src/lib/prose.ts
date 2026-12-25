// 문구를 화면에 읽기 좋게 그리려고 나누는 순수 함수. 사전(src/i18n)의 문구는 꾸밈 표시가 없는 글자 그대로다.
// 규칙은 둘이다.
//   1. 문구 안의 줄바꿈은 문단을 가른다. 목록으로 그리는 자리에서는 한 줄이 한 항목이다.
//   2. 화면에 보이는 이름(한국어 「…」, 영어 “…”)과 닫는 괄호는 바로 뒤에 붙은 조사·문장부호와 함께 한 줄에 둔다.
//      낱말에 바로 붙은 짧은 괄호(「열쇠(VPN)」)도 그 낱말과 함께 두고, 붙임표로 이은 낱말(Wi-Fi)은 붙임표에서 가르지 않는다.
//      줄 끝에서 이름이 둘로 갈리거나 조사만 다음 줄 첫머리로 떨어지면 읽기 어렵다. 길어서 한 줄에 못 넣을 것은 묶지 않는다.

export interface ProsePiece {
  text: string;
  /** 참이면 이 조각 안에서는 줄을 바꾸지 않는다. */
  keepTogether: boolean;
}

/**
 * 한 줄에 묶는 조각의 최대 폭. 한글처럼 넓은 글자는 2, 나머지는 1 로 센다.
 * 가장 좁은 화면(폭 320)의 안내 상자에 한 줄로 들어가는 길이다. 「Add another account」를(25)까지 묶인다.
 */
export const KEEP_TOGETHER_MAX_UNITS = 26;

const WIDE_UNITS = 2;
const NARROW_UNITS = 1;
/** 넓은 글자: 한글 자모, CJK 기호(낫표 포함)부터 한글 음절까지, 호환용 한자, 전각 글자. */
const WIDE_PATTERN = /[\u1100-\u11FF\u2E80-\uD7A3\uF900-\uFAFF\uFF00-\uFFEF]/;

/**
 * 묶을 후보. 저마다 앞부분(`head`)과, 닫는 표시부터 거기에 붙은 글자까지(`tail`)로 나눠 잡는다.
 * 통째로는 길어서 못 묶어도 꼬리는 묶어, 조사가 다음 줄 첫머리로 떨어지지 않게 하려는 것이다.
 */
const KEEP_PATTERN = new RegExp(
  [
    // 「이름」조사
    '(?<koreanName>「[^「」\\n]*)(?<koreanTail>」\\S*)',
    // “name”.
    '(?<englishName>“[^“”\\n]*)(?<englishTail>”\\S*)',
    // 낱말(덧말)조사. 괄호 안에 빈칸이 있는 긴 설명은 낱말에 묶지 않는다.
    '(?<word>[^\\s()]+\\([^()\\s]*)(?<wordTail>\\)\\S*)',
    // …)조사. 뒤에 붙은 글자가 있을 때만 잡는다.
    '(?<bracketTail>[)\\]]\\S+)',
    // 붙임표로 이은 로마자 낱말(Wi-Fi, VPN-mode). 브라우저는 붙임표 뒤에서 줄을 바꿀 수 있다.
    '(?<hyphenated>[A-Za-z0-9]+(?:-[A-Za-z0-9]+)+)',
  ].join('|'),
  'g',
);

function displayUnits(text: string): number {
  let units = 0;
  for (const character of text) units += WIDE_PATTERN.test(character) ? WIDE_UNITS : NARROW_UNITS;
  return units;
}

function fitsOnOneLine(text: string): boolean {
  return displayUnits(text) <= KEEP_TOGETHER_MAX_UNITS;
}

/** 앞부분(`head`)과 닫는 표시부터의 꼬리(`tail`)를 조각으로 만든다. 길면 꼬리만 묶는다. */
function keptPieces(head: string, tail: string): ProsePiece[] {
  if (fitsOnOneLine(head + tail)) return [{ text: head + tail, keepTogether: true }];
  const pieces: ProsePiece[] = head ? [{ text: head, keepTogether: false }] : [];
  return [...pieces, { text: tail, keepTogether: fitsOnOneLine(tail) }];
}

/** 문구를 문단으로 나눈다. 빈 줄과 줄 앞뒤의 빈칸은 버린다. */
export function proseLines(text: string): string[] {
  return text
    .split('\n')
    .map((line) => line.trim())
    .filter((line) => line.length > 0);
}

/** 한 문단을, 줄을 바꿔도 되는 글자와 한 줄에 묶어 둘 조각으로 나눈다. 조각을 이으면 원래 글자 그대로다. */
export function prosePieces(line: string): ProsePiece[] {
  const pieces: ProsePiece[] = [];
  let cursor = 0;
  for (const match of line.matchAll(KEEP_PATTERN)) {
    const { koreanName, koreanTail, englishName, englishTail, word, wordTail, bracketTail, hyphenated } = match.groups ?? {};
    const head = koreanName ?? englishName ?? word ?? hyphenated ?? '';
    const tail = koreanTail ?? englishTail ?? wordTail ?? bracketTail ?? '';
    if (match.index > cursor) pieces.push({ text: line.slice(cursor, match.index), keepTogether: false });
    pieces.push(...keptPieces(head, tail));
    cursor = match.index + match[0].length;
  }
  if (cursor < line.length) pieces.push({ text: line.slice(cursor), keepTogether: false });
  return pieces;
}
