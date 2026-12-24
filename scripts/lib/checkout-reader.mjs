// 원본 체크아웃을 읽는 reader. 계약 검사 로직(contract-check.mjs)에 주입한다.
// 체크아웃은 남의 저장소이므로 읽기만 한다. 밖으로 나가는 경로는 거절하고, 밖을 가리키는 심볼릭 링크는 없는 파일로 다룬다.

import fs from "node:fs";
import path from "node:path";

/** 이보다 큰 파일은 소스가 아니라고 보고 디렉터리 검색에서 뺀다. */
export const MAX_TEXT_FILE_BYTES = 2 * 1024 * 1024;

const SKIPPED_DIRECTORIES = new Set([".git", "node_modules"]);
// 「그 파일이 없다」로 다루는 오류. 그 밖의 오류(권한 등)는 그대로 던져 검사 자체를 실패시킨다.
const MISSING_ERROR_CODES = new Set(["ENOENT", "ENOTDIR", "EISDIR", "ELOOP"]);

function isMissing(error) {
  return MISSING_ERROR_CODES.has(error?.code);
}

function toPosix(relativePath) {
  return relativePath.split(path.sep).join("/");
}

/** absolutePath 가 root 자신이거나 그 아래인지 본다. 둘 다 정규화된 절대 경로여야 한다. */
export function isInside(root, absolutePath, separator = path.sep) {
  // 루트 디렉터리("/", "C:\\")는 이미 구분자로 끝난다. 하나 더 붙이면 아래의 어떤 경로와도 맞지 않는다.
  const prefix = root.endsWith(separator) ? root : root + separator;
  return absolutePath === root || absolutePath.startsWith(prefix);
}

/** 체크아웃 기준 상대 경로를 절대 경로로 바꾼다. 체크아웃 밖을 가리키면 던진다. */
function resolveInside(root, relativePath) {
  const absolutePath = path.resolve(root, relativePath);
  if (path.isAbsolute(relativePath) || !isInside(root, absolutePath)) {
    throw new Error(`체크아웃 밖을 가리키는 경로다: ${relativePath}`);
  }
  return absolutePath;
}

/** 심볼릭 링크를 따라간 실제 위치가 체크아웃 밖이면 참. 없는 경로면 던진다(ENOENT). */
function leadsOutside(root, absolutePath) {
  return !isInside(root, fs.realpathSync(absolutePath));
}

function readTextFile(root, absolutePath) {
  try {
    if (leadsOutside(root, absolutePath)) return null;
    return fs.readFileSync(absolutePath, "utf8");
  } catch (error) {
    if (isMissing(error)) return null;
    throw error;
  }
}

/** 디렉터리 아래의 일반 파일을 재귀로 모은다. 심볼릭 링크와 너무 큰 파일은 뺀다. */
function walk(absoluteDir, found) {
  for (const entry of fs.readdirSync(absoluteDir, { withFileTypes: true })) {
    const absolutePath = path.join(absoluteDir, entry.name);
    if (entry.isDirectory()) {
      if (!SKIPPED_DIRECTORIES.has(entry.name)) walk(absolutePath, found);
    } else if (entry.isFile() && fs.statSync(absolutePath).size <= MAX_TEXT_FILE_BYTES) {
      found.push(absolutePath);
    }
  }
}

function listTextFiles(root, absoluteDir) {
  try {
    if (leadsOutside(root, absoluteDir) || !fs.statSync(absoluteDir).isDirectory()) return null;
    const found = [];
    walk(absoluteDir, found);
    return found.map((absolutePath) => toPosix(path.relative(root, absolutePath))).sort();
  } catch (error) {
    if (isMissing(error)) return null;
    throw error;
  }
}

/**
 * rootDir 를 원본 체크아웃으로 읽는 reader 를 만든다.
 * - readFile(상대 경로): 내용(UTF-8) 또는 없으면 null
 * - listFiles(상대 디렉터리): 그 아래 파일의 상대 경로 목록(정렬) 또는 없으면 null. "." 은 체크아웃 전체
 * 같은 파일을 여러 항목이 읽으므로 결과를 기억해 둔다.
 */
export function createCheckoutReader(rootDir) {
  const root = fs.realpathSync(path.resolve(rootDir));
  const texts = new Map();
  const listings = new Map();

  const remember = (cache, key, compute) => {
    if (!cache.has(key)) cache.set(key, compute());
    return cache.get(key);
  };

  return {
    readFile(relativePath) {
      const absolutePath = resolveInside(root, relativePath);
      return remember(texts, absolutePath, () => readTextFile(root, absolutePath));
    },
    listFiles(relativeDir) {
      const absoluteDir = resolveInside(root, relativeDir);
      return remember(listings, absoluteDir, () => listTextFiles(root, absoluteDir));
    },
  };
}
