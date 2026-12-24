// 계약 검사 결과를 사람이 읽는 한국어 문장으로 바꾼다. 터미널 보고서와 이슈 본문이 같이 쓴다.

const MAX_VALUE_LENGTH = 80;

const REASON_TEXT = {
  "file-missing": "파일이 없다",
  "dir-missing": "디렉터리가 없다",
  "not-found": "찾지 못했다",
  "unexpected-match": "없어야 하는데 있다",
};

/** 계약 값을 한 줄로 줄여 보여 준다. */
export function formatValue(value) {
  const text = JSON.stringify(value);
  return text.length > MAX_VALUE_LENGTH ? `${text.slice(0, MAX_VALUE_LENGTH - 1)}…` : text;
}

/** 확인 한 건이 어디를 보는지: "web/index.html" 또는 "web/ 아래". */
export function describeScope(check) {
  return check.scope === "file" ? check.target : `${check.target}/ 아래`;
}

/** 확인 한 건이 무엇을 찾는지: 문자열 「…」 또는 정규식 /…/. */
export function describeExpected(check) {
  if (check.kind === "literal") return `문자열 「${check.expected}」`;
  return `정규식 /${check.expected}/${check.flags ?? ""}`;
}

export function describeReason(check) {
  return REASON_TEXT[check.reason] ?? check.reason;
}

function checkLines(check) {
  const expectation = check.absent ? " (없어야 한다)" : "";
  const subject = `${describeScope(check)}: ${describeExpected(check)}${expectation}`;
  if (check.ok) {
    const where = check.scope === "dir" && check.matchedFiles.length > 0 ? ` (${check.matchedFiles[0]})` : "";
    return [`    통과  ${subject}${where}`];
  }
  const lines = [`    실패  ${subject} — ${describeReason(check)}`];
  if (check.reason === "unexpected-match") lines.push(`          나온 곳: ${check.matchedFiles.join(", ")}`);
  if (check.foundElsewhere.length > 0) {
    lines.push(`          다른 파일에는 있다: ${check.foundElsewhere.join(", ")}`);
  }
  return lines;
}

function itemLines(item) {
  const lines = [`[${item.ok ? "통과" : "실패"}] ${item.id} = ${formatValue(item.value)}`];
  if (!item.ok) lines.push(`    우리 쪽 파일: ${item.usedBy.join(", ")}`);
  for (const check of item.checks) lines.push(...checkLines(check));
  return lines;
}

/** 한 줄 요약: "통과 38 / 실패 2 (항목 40개, 확인 120건 중 3건 실패)". */
export function formatSummary(summary) {
  return (
    `통과 ${summary.passed} / 실패 ${summary.failed} ` +
    `(항목 ${summary.items}개, 확인 ${summary.checks}건 중 ${summary.checksFailed}건 실패)`
  );
}

/** 터미널에 찍는 보고서. 실패한 항목을 먼저 보여 준다. */
export function formatReport(result, { checkout } = {}) {
  const failed = result.items.filter((item) => !item.ok);
  const passed = result.items.filter((item) => item.ok);
  const lines = [`원본 계약 검사: ${result.repo} (검증한 태그 ${result.testedTag})`];
  if (checkout) lines.push(`대상 체크아웃: ${checkout}`);
  lines.push("", formatSummary(result.summary), "");

  for (const item of [...failed, ...passed]) lines.push(...itemLines(item), "");

  lines.push(
    result.ok
      ? "결과: 통과 — 계약한 항목이 모두 원본에 있다."
      : "결과: 실패 — 원본이 계약에서 벗어났다. upstream/CONTRACT.md 의 「검사가 실패했을 때」를 따른다.",
  );
  return `${lines.join("\n")}\n`;
}
