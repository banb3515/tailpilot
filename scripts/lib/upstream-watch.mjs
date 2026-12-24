// 원본 릴리스 감시(.github/workflows/upstream-watch.yml)가 쓰는 순수 로직:
// 태그 고르기, 이슈 제목과 본문 만들기.

import { describeReason, formatSummary, formatValue } from "./contract-report.mjs";
import { RELEASE_TAG } from "./contract-schema.mjs";

const TAG_REF_PREFIX = "refs/tags/";
// 태그 객체가 가리키는 커밋을 따로 보여 주는 줄(`v1.0.0^{}`)의 꼬리.
const PEELED_SUFFIX = "^{}";

/**
 * 이슈 본문 크기의 상한(UTF-8 바이트). GitHub 은 65,536자를 넘는 본문을 받지 않는다.
 * 세는 단위가 글자든 바이트든 걸리지 않게 바이트로 재고 여유를 둔다.
 */
export const MAX_ISSUE_BODY_BYTES = 60_000;
/** 줄였다고 알리는 줄에 남겨 두는 자리. */
const SHORTENED_NOTE_BYTES = 300;

const CONTRACT_DOC = "upstream/CONTRACT.md";
const CONTRACT_JSON = "upstream/contract.json";
const CONTRACT_RS = "crates/tailpilot-core/src/contract.rs";

/** `git ls-remote --tags` 출력에서 태그 이름만 뽑는다. */
export function parseTagRefs(lsRemoteOutput) {
  return lsRemoteOutput
    .split("\n")
    .map((line) => line.trim().split(/\s+/)[1] ?? "")
    .filter((ref) => ref.startsWith(TAG_REF_PREFIX) && !ref.endsWith(PEELED_SUFFIX))
    .map((ref) => ref.slice(TAG_REF_PREFIX.length));
}

/** "v1.2.3"(또는 "1.2.3") 형태의 정식 릴리스 태그면 [1, 2, 3], 아니면(시험판 포함) null. */
function releaseNumbers(tag) {
  const match = RELEASE_TAG.exec(tag);
  return match ? match.slice(1).map(Number) : null;
}

function requireReleaseNumbers(tag) {
  const numbers = releaseNumbers(tag);
  if (numbers === null) throw new Error(`정식 릴리스 태그가 아니다: ${JSON.stringify(tag)}`);
  return numbers;
}

/** 두 릴리스 태그를 숫자로 비교한다. a 가 더 새것이면 양수. */
export function compareReleaseTags(a, b) {
  const left = requireReleaseNumbers(a);
  const right = requireReleaseNumbers(b);
  for (let index = 0; index < left.length; index += 1) {
    if (left[index] !== right[index]) return left[index] - right[index];
  }
  return 0;
}

/** 가장 새 정식 릴리스 태그. 시험판과 그 밖의 태그는 무시한다. 없으면 null. */
export function newestReleaseTag(tags) {
  const releases = tags.filter((tag) => releaseNumbers(tag) !== null);
  if (releases.length === 0) return null;
  return releases.reduce((newest, tag) => (compareReleaseTags(tag, newest) > 0 ? tag : newest));
}

/** 검증한 태그보다 새 릴리스가 원본에 있는지 정한다. */
export function planWatch({ testedTag, lsRemoteOutput }) {
  const latest = newestReleaseTag(parseTagRefs(lsRemoteOutput));
  if (latest === null) throw new Error("원본에서 정식 릴리스 태그를 찾지 못했다");
  return { tested: testedTag, latest, newer: compareReleaseTags(latest, testedTag) > 0 };
}

/** 이슈 제목. 워크플로가 같은 제목의 이슈(닫힌 것 포함)가 있는지 이 문자열로 찾는다. */
export function issueTitle(tag, ok) {
  requireReleaseNumbers(tag);
  return `원본 ${tag} 계약 검사: ${ok ? "통과" : "실패"}`;
}

/** 마크다운 코드 스팬. 안의 글자는 서식이나 @멘션으로 해석되지 않는다. */
function code(text) {
  const flat = String(text).replace(/\s+/g, " ");
  const longestRun = Math.max(0, ...(flat.match(/`+/g) ?? []).map((run) => run.length));
  const fence = "`".repeat(longestRun + 1);
  const pad = flat.startsWith("`") || flat.endsWith("`") ? " " : "";
  return `${fence}${pad}${flat}${pad}${fence}`;
}

function expectedMarkdown(check) {
  if (check.kind === "literal") return `문자열 ${code(check.expected)}`;
  return `정규식 ${code(`/${check.expected}/${check.flags ?? ""}`)}`;
}

function scopeMarkdown(check) {
  return check.scope === "file" ? code(check.target) : `${code(`${check.target}/`)} 아래`;
}

function failedCheckLines(check) {
  const expectation = check.absent ? " (없어야 한다)" : "";
  const lines = [
    `  - ${scopeMarkdown(check)} 에서 ${expectedMarkdown(check)}${expectation}: ${describeReason(check)}`,
  ];
  if (check.reason === "unexpected-match") lines.push(`    - 나온 곳: ${check.matchedFiles.map(code).join(", ")}`);
  if (check.foundElsewhere.length > 0) {
    lines.push(`    - 다른 파일에는 있다: ${check.foundElsewhere.map(code).join(", ")}`);
  }
  return lines;
}

function failedItemLines(item) {
  return [
    `- ${code(item.id)} = ${code(formatValue(item.value))}`,
    `  - 살펴볼 우리 쪽 파일: ${item.usedBy.map(code).join(", ")}`,
    ...item.checks.filter((check) => !check.ok).flatMap(failedCheckLines),
  ];
}

function nextStepLines(tag, result) {
  if (result.ok) {
    return [
      `1. ${code(CONTRACT_JSON)} 을 ${code(`"testedTag": "${tag}"`)} 로 고친다.`,
      `2. ${code(CONTRACT_RS)} 의 ${code("TESTED_UPSTREAM")} 을 같은 값으로 고친다.`,
      `3. ${tag} 호스트에 실제로 접속해 화면, 입력, 클립보드를 확인하고, 그 호스트를 설치한 기기에서 첫 화면의 「이 기기의 TailRemote」도 확인한다(${code(CONTRACT_DOC)} 의 「원본이 새 릴리스를 냈을 때」).`,
      "4. 이 이슈를 닫는다.",
    ];
  }
  const ourFiles = [...new Set(result.items.filter((item) => !item.ok).flatMap((item) => item.usedBy))];
  return [
    `1. ${code(CONTRACT_DOC)} 의 「검사가 실패했을 때」 순서를 따른다.`,
    `2. 원본에서 값이 바뀌었으면 고칠 곳: ${ourFiles.map(code).join(", ")}, 그리고 ${code(CONTRACT_JSON)}.`,
    `3. 파일만 옮겨졌으면(「다른 파일에는 있다」) ${code(CONTRACT_JSON)} 의 ${code("where")} 만 고친다.`,
    `4. 검사가 통과하면 ${code("testedTag")} 와 ${code("TESTED_UPSTREAM")} 을 새 태그(${code(tag)})로 올린다.`,
  ];
}

/** 줄들을 줄바꿈으로 이었을 때의 크기(UTF-8 바이트). */
function byteSize(lines) {
  return lines.reduce((total, line) => total + Buffer.byteLength(line) + 1, 0);
}

/** 앞에서부터 예산에 드는 줄만 남긴다. 줄였으면 몇 줄을 뺐는지 알리는 줄을 붙인다. */
function fitLines(lines, budgetBytes) {
  let used = 0;
  let kept = 0;
  while (kept < lines.length && used + Buffer.byteLength(lines[kept]) + 1 <= budgetBytes) {
    used += Buffer.byteLength(lines[kept]) + 1;
    kept += 1;
  }
  if (kept === lines.length) return lines;
  const note = `(길어서 ${lines.length - kept}줄을 줄였다. 전체는 ${code("node scripts/check-upstream-contract.mjs <원본>")} 으로 본다.)`;
  return [...lines.slice(0, kept), "", note];
}

function detailLines(result) {
  const failed = result.items.filter((item) => !item.ok);
  const passed = result.items.filter((item) => item.ok);
  const lines = [];
  if (failed.length > 0) lines.push("", "### 실패한 항목", "", ...failed.flatMap(failedItemLines));
  if (passed.length > 0) {
    lines.push("", "### 통과한 항목", "", ...passed.map((item) => `- ${code(item.id)} (확인 ${item.checks.length}건)`));
  }
  return lines;
}

/**
 * 계약 검사 결과를 이슈 본문(마크다운)으로 만든다.
 * 원본 체크아웃에서 온 글자(파일 이름 등)는 모두 코드 스팬 안에 넣는다.
 * 항목 목록이 너무 길면 뒤쪽을 줄인다. 요약과 「다음 할 일」은 늘 남긴다.
 */
export function renderIssueBody({ tag, result, runUrl = null }) {
  requireReleaseNumbers(tag);
  const head = [
    `원본 ${code(result.repo)} 의 새 릴리스 ${code(tag)} 에 계약 검사를 돌렸다.`,
    `지금까지 검증한 태그: ${code(result.testedTag)}`,
    "",
    `**${result.ok ? "통과" : "실패"}** — ${formatSummary(result.summary)}`,
    ...(runUrl ? ["", `실행 기록: ${runUrl}`] : []),
  ];
  const tail = ["", "### 다음 할 일", "", ...nextStepLines(tag, result)];
  const budget = MAX_ISSUE_BODY_BYTES - byteSize(head) - byteSize(tail) - SHORTENED_NOTE_BYTES;
  const lines = [...head, ...fitLines(detailLines(result), budget), ...tail];
  return `${lines.join("\n")}\n`;
}
