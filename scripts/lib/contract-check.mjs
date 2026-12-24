// 원본 계약 검사의 순수 로직.
// 파일 시스템은 reader({ readFile, listFiles })로 주입받으므로 메모리 안에서도 테스트할 수 있다.

import { META_KEYS, validateContract } from "./contract-schema.mjs";

export { CONTRACT_SCHEMA_VERSION, validateContract } from "./contract-schema.mjs";

/** 결과에 싣는 파일 이름 개수의 상한(일치한 파일, 다른 곳에서 찾은 파일). */
export const MAX_LISTED_FILES = 3;
/** reader.listFiles 에 넘기면 체크아웃 전체를 뜻한다. */
export const CHECKOUT_ROOT = ".";

/** contract.json 형식이 틀렸을 때 던진다. errors 에 문제 목록이 들어 있다. */
export class ContractFormatError extends Error {
  constructor(errors) {
    super(`contract.json 형식 오류:\n${errors.map((error) => `  - ${error}`).join("\n")}`);
    this.name = "ContractFormatError";
    this.errors = errors;
  }
}

/** where 목록을 가진 객체가 검사 항목이다. */
export function isItem(node) {
  return typeof node === "object" && node !== null && !Array.isArray(node) && Object.hasOwn(node, "where");
}

/**
 * 계약에서 검사 항목을 문서 순서대로 뽑는다. id 는 점으로 이은 경로다(예: "viewer.domIds.stage").
 * 형식이 맞는 계약(validateContract 통과)을 넘겨야 한다.
 */
export function collectItems(contract) {
  const items = [];
  const visit = (id, node) => {
    if (isItem(node)) {
      items.push({
        id,
        value: node.value,
        purpose: node.purpose ?? null,
        usedBy: [...node.usedBy],
        where: node.where,
      });
      return;
    }
    for (const [key, child] of Object.entries(node)) visit(`${id}.${key}`, child);
  };
  for (const [key, node] of Object.entries(contract)) {
    if (!META_KEYS.has(key)) visit(key, node);
  }
  return items;
}

function buildMatcher(entry) {
  if (typeof entry.literal === "string") return (text) => text.includes(entry.literal);
  // g, y 플래그는 스키마가 막으므로 test() 는 상태를 남기지 않는다.
  const regex = new RegExp(entry.pattern, entry.flags ?? "");
  return (text) => regex.test(text);
}

/** 범위에 드는 파일 목록. 파일이나 디렉터리가 없으면 null. */
function filesInScope(scope, target, reader) {
  if (scope === "dir") return reader.listFiles(target);
  return reader.readFile(target) === null ? null : [target];
}

function findMatches(files, reader, matches, limit = MAX_LISTED_FILES) {
  const matched = [];
  for (const file of files) {
    const text = reader.readFile(file);
    if (text !== null && matches(text)) matched.push(file);
    if (matched.length >= limit) break;
  }
  return matched;
}

/**
 * 범위 밖에서 같은 문자열이 보이는 파일. 코드가 옮겨진 것인지 가늠하는 단서다.
 * 너무 여러 파일에 나오는 흔한 문자열은 단서가 못 되므로 빈 목록을 돌려준다.
 */
function findElsewhere(scopeFiles, reader, matches) {
  const inScope = new Set(scopeFiles ?? []);
  const others = (reader.listFiles(CHECKOUT_ROOT) ?? []).filter((file) => !inScope.has(file));
  const found = findMatches(others, reader, matches, MAX_LISTED_FILES + 1);
  return found.length > MAX_LISTED_FILES ? [] : found;
}

function decide({ scope, absent, scopeFiles, matchedFiles }) {
  if (scopeFiles === null) return scope === "file" ? "file-missing" : "dir-missing";
  const found = matchedFiles.length > 0;
  if (absent) return found ? "unexpected-match" : null;
  return found ? null : "not-found";
}

/**
 * where 한 줄을 검사한다.
 * reason: null(통과) | "file-missing" | "dir-missing" | "not-found" | "unexpected-match"
 */
export function checkWhere(entry, reader) {
  const matches = buildMatcher(entry);
  const scope = typeof entry.file === "string" ? "file" : "dir";
  const target = scope === "file" ? entry.file : entry.dir;
  const absent = entry.absent === true;
  const isLiteral = typeof entry.literal === "string";

  const scopeFiles = filesInScope(scope, target, reader);
  const matchedFiles = scopeFiles === null ? [] : findMatches(scopeFiles, reader, matches);
  const reason = decide({ scope, absent, scopeFiles, matchedFiles });
  // 「있어야 하는데 없다」일 때만 다른 곳을 찾아본다.
  const lookElsewhere = reason !== null && !absent;

  return {
    scope,
    target,
    kind: isLiteral ? "literal" : "pattern",
    expected: isLiteral ? entry.literal : entry.pattern,
    flags: isLiteral ? null : (entry.flags ?? ""),
    absent,
    note: entry.note ?? null,
    ok: reason === null,
    reason,
    matchedFiles,
    foundElsewhere: lookElsewhere ? findElsewhere(scopeFiles, reader, matches) : [],
  };
}

function checkItem(item, reader) {
  const checks = item.where.map((entry) => checkWhere(entry, reader));
  return {
    id: item.id,
    value: item.value,
    purpose: item.purpose,
    usedBy: item.usedBy,
    ok: checks.every((check) => check.ok),
    checks,
  };
}

function summarize(items) {
  const checks = items.flatMap((item) => item.checks);
  const passed = items.filter((item) => item.ok).length;
  return {
    items: items.length,
    passed,
    failed: items.length - passed,
    checks: checks.length,
    checksFailed: checks.filter((check) => !check.ok).length,
  };
}

/**
 * 계약 전체를 체크아웃에 대어 본다.
 * reader.readFile(path) 는 파일 내용 또는 null, reader.listFiles(dir) 는 그 아래 파일 목록 또는 null 을 돌려준다.
 * 계약 형식이 틀리면 통과로 보고하지 않고 ContractFormatError 를 던진다.
 */
export function checkContract(contract, reader) {
  const errors = validateContract(contract);
  if (errors.length > 0) throw new ContractFormatError(errors);

  const items = collectItems(contract).map((item) => checkItem(item, reader));
  const summary = summarize(items);
  return {
    repo: contract.repo,
    testedTag: contract.testedTag,
    ok: summary.failed === 0,
    summary,
    items,
  };
}
