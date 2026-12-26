// 문구를 화면에 읽기 좋게 그리려고 나누는 순수 함수. 사전(src/i18n)의 문구는 꾸밈 표시가 없는 글자 그대로다.
// 규칙은 둘이다.
//   1. 문구 안의 줄바꿈은 문단을 가른다. 목록으로 그리는 자리에서는 한 줄이 한 항목이다.
//   2. 화면에 보이는 이름(한국어 「…」, 영어 “…”)과 닫는 괄호는 바로 뒤에 붙은 조사·문장부호와 함께 한 줄에 둔다.
//      낱말에 바로 붙은 짧은 괄호(「열쇠(VPN)」)도 그 낱말과 함께 두고, 붙임표나 빗금으로 이은 낱말(Wi-Fi, 한/영)은 이은 자리에서 가르지 않는다.
//      로마자·숫자·닫는 괄호로 끝난 낱말 뒤에 빈칸을 두고 쓴 조사(「Mac 의」, 「Ctrl+V 로,」)도 그 낱말과 함께 둔다.
//      빈칸을 하나씩 두고 빗금으로 이은 낱말(「LAN / VPN」)도 함께 둔다. 줄이 「LAN /」 로 끝나거나 「/ VPN」 으로 시작하지 않는다.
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
 * 앞 낱말과 빈칸을 두고 쓰는 조사. 사전(src/i18n/ko.ts)은 로마자·숫자로 끝난 낱말 뒤의 조사를 띄어 쓴다(「Mac 의」).
 * 사전에 나온 조사와, 앞 낱말의 받침에 따라 바뀌는 그 짝이다.
 * 글자 수로 짐작하지 않는다. 「모드」, 「한」, 「안」 처럼 짧아도 여기에 없는 낱말은 묶지 않는다.
 */
const SPACED_PARTICLES = ['이', '가', '은', '는', '을', '를', '과', '와', '로', '으로', '이나', '나', '의', '에', '에서'];

/**
 * 조사를 띄어 쓰는 낱말의 끝 글자: 로마자, 숫자, 닫는 괄호.
 * 한글 낱말은 조사를 붙여 쓰고, 마침표·쉼표 뒤의 글자(「…않았습니다. 이 시스템」의 「이」)는 다음 구절의 낱말이다.
 */
const SPACED_WORD_END = '[A-Za-z0-9)\\]]';
const SPACED_WORD_END_PATTERN = new RegExp(`${SPACED_WORD_END}$`);

/** 조사에 붙어 구절을 닫는 문장부호(「Ctrl+V 로,」). */
const PARTICLE_PUNCTUATION = '[.,:;!?]*';

/** 빈칸을 두고 쓴 조사와 거기에 붙은 문장부호. 조사 뒤가 빈칸이나 줄 끝일 때만 조사다. */
const SPACED_PARTICLE = ` (?:${SPACED_PARTICLES.join('|')})${PARTICLE_PUNCTUATION}(?=\\s|$)`;

/** 빗금으로 이은 낱말의 한 토막: 로마자, 숫자, 한글. 토막 안의 붙임표(LAN/Wi-Fi)도 토막에 넣어, 빗금 규칙이 붙임표 낱말을 가르지 않게 한다. */
const SLASHED_PART = '[A-Za-z0-9\\uAC00-\\uD7A3]+(?:-[A-Za-z0-9\\uAC00-\\uD7A3]+)*';

/** 낱말 하나. 붙임표나 빗금으로 이은 것(Wi-Fi, TCP/IP)도 한 낱말이다. */
const JOINED_WORD = `${SLASHED_PART}(?:/${SLASHED_PART})*`;

/** 낱말이 시작할 수 있는 자리의 바로 앞 글자: 빈칸, 여는 괄호. */
const WORD_LEAD = '[\\s(\\[]';
const WORD_LEAD_PATTERN = new RegExp(WORD_LEAD);

/** 낱말 사이에 빈칸을 하나씩 두고 쓴 빗금(「LAN / VPN」). */
const SPACED_SLASH = ' / ';

/**
 * 빈칸을 두고 빗금으로 이은 낱말(LAN / VPN, LAN / VPN-mode, LAN / VPN / Wi-Fi)과 끝 낱말에 붙은 것.
 * 양쪽이 모두 낱말이어야 한다. 첫 낱말은 낱말의 첫머리(줄의 처음, 빈칸이나 여는 괄호 뒤)에서 시작하고,
 * 끝 낱말은 빈칸이나 줄 끝, 문장부호(「LAN / VPN,」), 닫는 괄호와 거기에 붙은 글자(「LAN / VPN)를」)로 끝난다.
 * 주소나 경로의 한 토막(…/t/ABC123 / LAN, LAN / desk.tail1234.ts.net)은 낱말이 아니다.
 * 첫머리의 빈칸·여는 괄호(`slashLead`)는 자리를 알아보려고 같이 잡을 뿐이고 조각에는 넣지 않는다.
 */
const SPACED_SLASH_RULE =
  `(?<slashLead>^|${WORD_LEAD})(?<slashRun>${JOINED_WORD}(?:${SPACED_SLASH}${JOINED_WORD})+)` +
  `(?<slashTail>[)\\]][^\\s「“]*|${PARTICLE_PUNCTUATION})(?=\\s|$)(?<slashParticle>${SPACED_PARTICLE})?`;

/**
 * 묶을 후보. 저마다 앞부분(`head`)과, 닫는 표시부터 거기에 붙은 글자까지(`tail`)로 나눠 잡는다.
 * 통째로는 길어서 못 묶어도 꼬리는 묶어, 조사가 다음 줄 첫머리로 떨어지지 않게 하려는 것이다.
 * 같은 자리에서는 앞에 적은 후보가 먼저다. 띄어 쓴 조사는 붙임표·빗금 낱말과 괄호보다 앞에 두어 「Wi-Fi 에서」가 한 조각이 되게 한다.
 * 빈칸을 둔 빗금은 맨 앞에 두어, 줄의 처음에서 붙임표·빗금 낱말(「Wi-Fi / LAN」의 「Wi-Fi」)이 먼저 잡혀 가지 않게 한다.
 */
const KEEP_PATTERN = new RegExp(
  [
    SPACED_SLASH_RULE,
    // 「이름」조사
    '(?<koreanName>「[^「」\\n]*)(?<koreanTail>」\\S*)',
    // “name”.
    '(?<englishName>“[^“”\\n]*)(?<englishTail>”\\S*)',
    // 낱말 조사(Mac 의, Ctrl+V 로,).
    // 이름을 여는 표시(「, “)는 낱말에 넣지 않는다. 여는 괄호 바로 뒤처럼 낱말 중간에서 시작한 이름도 위의 이름 후보가 통째로 잡는다.
    `(?<spacedWord>[^\\s「“]*${SPACED_WORD_END})(?<spacedParticle>${SPACED_PARTICLE})`,
    // 낱말(덧말)조사. 괄호 안에 빈칸이 있는 긴 설명은 낱말에 묶지 않는다.
    '(?<word>[^\\s()]+\\([^()\\s]*)(?<wordTail>\\)\\S*)',
    // …)조사. 뒤에 붙은 글자가 있을 때만 잡는다.
    '(?<bracketTail>[)\\]]\\S+)',
    // 붙임표로 이은 로마자 낱말(Wi-Fi, VPN-mode). 브라우저는 붙임표 뒤에서 줄을 바꿀 수 있다.
    '(?<hyphenated>[A-Za-z0-9]+(?:-[A-Za-z0-9]+)+)',
    // 빗금으로 이은 낱말(한/영, and/or)과 거기에 붙은 조사(한/영은). 브라우저는 빗금 뒤에서도 줄을 바꿀 수 있다.
    `(?<slashed>${SLASHED_PART}(?:/${SLASHED_PART})+)`,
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
  // 붙임표·빗금으로 이은 낱말에는 꼬리가 없다. 빈 조각을 남기지 않는다.
  return tail ? [...pieces, { text: tail, keepTogether: fitsOnOneLine(tail) }] : pieces;
}

/** 낱말과 띄어 쓴 조사를 조각으로 만든다. 함께 못 묶으면 조사는 풀어 두고, 낱말은 조사가 없을 때처럼 나눈다. */
function spacedPieces(word: string, particle: string): ProsePiece[] {
  if (fitsOnOneLine(word + particle)) return [{ text: word + particle, keepTogether: true }];
  return [...prosePieces(word), { text: particle, keepTogether: false }];
}

/**
 * 한 줄에 못 넣는 묶음(긴 나열)을 빗금 규칙이 없을 때처럼 낱말마다 따로 나눈다.
 * 낱말 하나에는 빈칸을 둔 빗금이 없어서 이 규칙으로 되돌아오지 않는다.
 */
function listedPieces(text: string): ProsePiece[] {
  return text
    .split(SPACED_SLASH)
    .flatMap((word, index) =>
      index === 0 ? prosePieces(word) : [{ text: SPACED_SLASH, keepTogether: false }, ...prosePieces(word)],
    );
}

/**
 * 빈칸을 두고 빗금으로 이은 낱말과 끝 낱말에 붙은 글자(`run`), 그 뒤에 띄어 쓴 조사를 조각으로 만든다.
 * 낱말이 몇 개든 통째로 한 줄에 들어갈 때만 한 조각으로 묶는다. 조사까지는 못 넣으면 조사만 풀어 둔다.
 */
function spacedSlashPieces(run: string, particle: string): ProsePiece[] {
  if (!fitsOnOneLine(run)) return listedPieces(run + particle);
  // 한글로 끝난 낱말 뒤에 띄어 쓴 글자(「입력 / 출력 이 시스템」의 「이」)는 조사가 아니다.
  const takesParticle = particle !== '' && SPACED_WORD_END_PATTERN.test(run) && fitsOnOneLine(run + particle);
  if (takesParticle) return [{ text: run + particle, keepTogether: true }];
  const kept = { text: run, keepTogether: true };
  return particle ? [kept, { text: particle, keepTogether: false }] : [kept];
}

/** 잡힌 후보 하나를 조각으로 만든다. */
function matchPieces(groups: Record<string, string | undefined>): ProsePiece[] {
  const { koreanName, koreanTail, englishName, englishTail, word, wordTail, bracketTail, hyphenated, slashed } = groups;
  const { spacedWord, spacedParticle, slashRun, slashTail, slashParticle } = groups;
  if (slashRun !== undefined) return spacedSlashPieces(slashRun + (slashTail ?? ''), slashParticle ?? '');
  if (spacedWord !== undefined && spacedParticle !== undefined) return spacedPieces(spacedWord, spacedParticle);
  const head = koreanName ?? englishName ?? word ?? hyphenated ?? slashed ?? '';
  const tail = koreanTail ?? englishTail ?? wordTail ?? bracketTail ?? '';
  return keptPieces(head, tail);
}

/** 낱말의 첫머리인가. 주소나 경로의 한 토막(…:7444/t/ABC123)은 빗금으로 이은 낱말이 아니다. */
function startsWord(line: string, index: number): boolean {
  return index === 0 || WORD_LEAD_PATTERN.test(line[index - 1]);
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
    const groups = match.groups ?? {};
    // 낱말 중간에서 잡힌 빗금 토막은 묶지 않고 앞뒤 글자와 함께 둔다.
    if (groups.slashed !== undefined && !startsWord(line, match.index)) continue;
    // 빈칸을 둔 빗금은 첫 낱말 앞의 빈칸·여는 괄호까지 잡힌다. 그 글자는 앞의 풀린 글자에 둔다.
    const start = match.index + (groups.slashLead?.length ?? 0);
    if (start > cursor) pieces.push({ text: line.slice(cursor, start), keepTogether: false });
    pieces.push(...matchPieces(groups));
    cursor = match.index + match[0].length;
  }
  if (cursor < line.length) pieces.push({ text: line.slice(cursor), keepTogether: false });
  return pieces;
}
