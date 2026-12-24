// upstream/contract.json 의 형식 검사. 오타 난 키나 where 없는 값이 조용히 통과하지 않게 한다.

export const CONTRACT_SCHEMA_VERSION = 1;

/** 최상위에서 검사 항목이 아닌 키. */
export const META_KEYS = new Set(["$schema", "schemaVersion", "repo", "testedTag", "description"]);

/**
 * 정식 릴리스 태그. 캡처 그룹은 주·부·수 번호다.
 * 원본은 지금 "v1.2.3" 으로 쓰지만, 앞의 v 를 떼더라도 감시가 조용히 멈추지 않게 "1.2.3" 도 받는다.
 * 시험판("v1.2.3-rc1")과 자릿수가 다른 태그는 릴리스로 보지 않는다.
 */
export const RELEASE_TAG = /^v?(\d+)\.(\d+)\.(\d+)$/;
const REPO_SLUG = /^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/;
const KEY_NAME = /^[A-Za-z0-9_$-]+$/;
// g, y 는 RegExp 에 상태를 남기므로 받지 않는다.
const ALLOWED_FLAGS = /^[imsu]*$/;
const ITEM_KEYS = new Set(["value", "purpose", "usedBy", "where"]);
const WHERE_KEYS = new Set(["file", "dir", "literal", "pattern", "flags", "absent", "note"]);
const UNSAFE_SEGMENTS = new Set(["", ".", ".."]);

function isPlainObject(value) {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isNonEmptyString(value) {
  return typeof value === "string" && value.length > 0;
}

/** 원본 체크아웃 안쪽을 가리키는 상대 경로인지 본다("a/b.c" 형태, 역슬래시·".."·절대 경로 불가). */
export function isSafeRelativePath(candidate) {
  if (!isNonEmptyString(candidate)) return false;
  if (candidate.includes("\\") || candidate.includes("\0")) return false;
  return candidate.split("/").every((segment) => !UNSAFE_SEGMENTS.has(segment));
}

function unknownKeys(node, allowed) {
  return Object.keys(node).filter((key) => !allowed.has(key));
}

function exactlyOne(node, first, second) {
  return Object.hasOwn(node, first) !== Object.hasOwn(node, second);
}

function validateMeta(contract) {
  const errors = [];
  if (contract.schemaVersion !== CONTRACT_SCHEMA_VERSION) {
    errors.push(`schemaVersion 은 ${CONTRACT_SCHEMA_VERSION} 이어야 한다`);
  }
  if (typeof contract.repo !== "string" || !REPO_SLUG.test(contract.repo)) {
    errors.push('repo 는 "소유자/저장소" 형태여야 한다');
  }
  if (typeof contract.testedTag !== "string" || !RELEASE_TAG.test(contract.testedTag)) {
    errors.push('testedTag 는 "v1.2.3" 형태의 정식 릴리스 태그여야 한다');
  }
  return errors;
}

function validatePattern(id, entry, errors) {
  const flags = entry.flags ?? "";
  if (typeof flags !== "string" || !ALLOWED_FLAGS.test(flags)) {
    errors.push(`${id}: flags 는 i, m, s, u 만 쓸 수 있다`);
    return;
  }
  try {
    new RegExp(entry.pattern, flags);
  } catch (error) {
    errors.push(`${id}: pattern 이 정규식으로 해석되지 않는다 (${error.message})`);
  }
}

function validateMatcher(id, entry, errors) {
  if (!exactlyOne(entry, "literal", "pattern")) {
    errors.push(`${id}: literal 과 pattern 중 정확히 하나를 써야 한다`);
    return;
  }
  const key = Object.hasOwn(entry, "literal") ? "literal" : "pattern";
  if (!isNonEmptyString(entry[key])) {
    errors.push(`${id}: ${key} 은 빈 문자열이 아니어야 한다`);
    return;
  }
  if (key === "pattern") validatePattern(id, entry, errors);
  else if (Object.hasOwn(entry, "flags")) errors.push(`${id}: flags 는 pattern 과 함께만 쓴다`);
}

function validateWhere(id, entry, errors) {
  if (!isPlainObject(entry)) {
    errors.push(`${id}: 객체여야 한다`);
    return;
  }
  for (const key of unknownKeys(entry, WHERE_KEYS)) errors.push(`${id}: 모르는 키 "${key}"`);

  if (!exactlyOne(entry, "file", "dir")) {
    errors.push(`${id}: file 과 dir 중 정확히 하나를 써야 한다`);
  } else {
    const scopeKey = Object.hasOwn(entry, "file") ? "file" : "dir";
    if (!isSafeRelativePath(entry[scopeKey])) {
      errors.push(`${id}: ${scopeKey} 은 원본 체크아웃 기준 상대 경로여야 한다 ("a/b.c" 형태)`);
    }
  }
  validateMatcher(id, entry, errors);
  if (Object.hasOwn(entry, "absent") && typeof entry.absent !== "boolean") {
    errors.push(`${id}: absent 는 true 또는 false 여야 한다`);
  }
  if (Object.hasOwn(entry, "note") && typeof entry.note !== "string") {
    errors.push(`${id}: note 는 문자열이어야 한다`);
  }
}

function validateItem(id, item, errors) {
  for (const key of unknownKeys(item, ITEM_KEYS)) errors.push(`${id}: 모르는 키 "${key}"`);
  if (!Object.hasOwn(item, "value")) errors.push(`${id}: value 가 없다`);
  if (Object.hasOwn(item, "purpose") && typeof item.purpose !== "string") {
    errors.push(`${id}: purpose 는 문자열이어야 한다`);
  }
  if (!Array.isArray(item.usedBy) || item.usedBy.length === 0 || !item.usedBy.every(isNonEmptyString)) {
    errors.push(`${id}: usedBy 에 이 값을 쓰는 우리 쪽 파일을 하나 이상 적어야 한다`);
  }
  if (!Array.isArray(item.where) || item.where.length === 0) {
    errors.push(`${id}: where 목록이 비어 있다`);
    return;
  }
  item.where.forEach((entry, index) => validateWhere(`${id}.where[${index}]`, entry, errors));
}

/** 노드 하나를 검사하고 그 아래 검사 항목 수를 돌려준다. */
function validateNode(id, node, errors) {
  if (!isPlainObject(node)) {
    errors.push(`${id}: 값에 where 목록이 없다 ({ value, usedBy, where } 형태로 써야 한다)`);
    return 0;
  }
  if (Object.hasOwn(node, "where")) {
    validateItem(id, node, errors);
    return 1;
  }
  let count = 0;
  for (const [key, child] of Object.entries(node)) {
    if (!KEY_NAME.test(key)) errors.push(`${id}: 키 "${key}" 에 쓸 수 없는 문자가 있다`);
    count += validateNode(`${id}.${key}`, child, errors);
  }
  if (count === 0) errors.push(`${id}: 검사 항목이 없는 묶음이다`);
  return count;
}

/** contract.json 의 형식 문제를 한국어 문장 목록으로 돌려준다. 빈 배열이면 정상이다. */
export function validateContract(contract) {
  if (!isPlainObject(contract)) return ["계약은 JSON 객체여야 한다"];

  const errors = validateMeta(contract);
  let itemCount = 0;
  for (const [key, node] of Object.entries(contract)) {
    if (META_KEYS.has(key)) continue;
    if (!KEY_NAME.test(key)) errors.push(`키 "${key}" 에 쓸 수 없는 문자가 있다`);
    itemCount += validateNode(key, node, errors);
  }
  if (itemCount === 0) errors.push("검사 항목이 하나도 없다");
  return errors;
}
