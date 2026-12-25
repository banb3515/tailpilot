// cargo-about 의 JSON 출력을 「어느 크레이트가 어느 라이선스 본문으로 쓰이는지」 목록으로 바꾼다.
//
// cargo-about 은 크레이트 목록과 고른 라이선스를 정한다. 본문은 아래 순서로 고른다.
//   1. cargo-about 이 라이선스 파일에서 찾은 본문 (소스 파일 머리말에서 찾은 것은 버린다: 파일 전체가 딸려 온다)
//   2. 없으면 크레이트 폴더에서 이름이 라이선스 파일인 것 (cargo-about 이 못 알아보는 license-mit, LICENSE_MIT 등)
//   3. 없으면 cargo-about 이 채워 준 표준 본문. 저작권자 자리가 빈칸이면 그 줄을 빼고 「표시 없음」 으로 적는다
//   4. 그것도 없으면 멈춘다. licenses/about.toml 에 보정(clarify)을 넣어야 한다
import fs from "node:fs";
import path from "node:path";

import {
  isLicenseFileName,
  isNoticeFileName,
  looksLikeLicense,
  normalizeText,
  stripPlaceholderNotice,
  textKey,
} from "./licenses-text.mjs";

export const NOTICE_LICENSE = { id: "NOTICE", name: "Additional notices shipped with a component" };
const CRATES_IO_SOURCE = "registry+https://github.com/rust-lang/crates.io-index";

function compareText(left, right) {
  if (left < right) return -1;
  return left > right ? 1 : 0;
}

/** 폴더 바로 아래 파일 이름을 정렬해 돌려준다. 폴더가 없으면 빈 목록이다. */
function listFiles(dir) {
  try {
    return fs
      .readdirSync(dir, { withFileTypes: true })
      .filter((entry) => entry.isFile())
      .map((entry) => entry.name)
      .sort(compareText);
  } catch (error) {
    if (error.code === "ENOENT" || error.code === "ENOTDIR") return [];
    throw error;
  }
}

function readNormalized(file) {
  return normalizeText(fs.readFileSync(file, "utf8"));
}

/** dir 바로 아래에서, 이름이 라이선스 파일이고 내용이 id 의 본문인 파일들의 글. 고지 파일은 따로 다루므로 뺀다. */
export function findLicenseTexts(dir, id) {
  return listFiles(dir)
    .filter((name) => isLicenseFileName(name) && !isNoticeFileName(name))
    .map((name) => readNormalized(path.join(dir, name)))
    .filter((text) => looksLikeLicense(id, text));
}

/** dir 바로 아래의 고지 파일(NOTICE, LICENSE-THIRD-PARTY 등)의 글. */
function findNoticeTexts(dir) {
  return listFiles(dir)
    .filter(isNoticeFileName)
    .map((name) => readNormalized(path.join(dir, name)))
    .filter((text) => text !== "");
}

/** "이름 <메일>" 목록에서 이름만 남긴다. 없으면 null. */
function authorNames(authors) {
  const names = (authors ?? []).map((author) => author.replace(/\s*<[^>]*>/g, "").trim()).filter(Boolean);
  return names.length > 0 ? names.join(", ") : null;
}

function crateComponent(info) {
  return {
    kind: "crate",
    name: info.name,
    version: info.version,
    url: info.repository || `https://crates.io/crates/${info.name}/${info.version}`,
    authors: authorNames(info.authors),
    source: info.source,
  };
}

/** cargo-about 의 licenses 를 (크레이트, 라이선스) 쌍으로 모은다. 워크스페이스 크레이트(source 없음)는 뺀다. */
function gatherPicks(about) {
  const picks = new Map();
  for (const license of about.licenses) {
    const sourceName = license.source_path ? path.basename(license.source_path) : null;
    for (const { crate } of license.used_by) {
      if (!crate.source) continue;
      const key = `${crate.name} ${crate.version}\n${license.id}`;
      if (!picks.has(key)) {
        const pick = { crate, license: { id: license.id, name: license.name }, fileTexts: [], standardText: null };
        picks.set(key, pick);
      }
      const pick = picks.get(key);
      if (sourceName === null) pick.standardText = license.text;
      else if (isLicenseFileName(sourceName)) pick.fileTexts.push(normalizeText(license.text));
    }
  }
  return [...picks.values()];
}

/** 한 (크레이트, 라이선스) 쌍에 쓸 본문들을 정한다. */
function resolveTexts(pick) {
  const dir = path.dirname(pick.crate.manifest_path);
  if (pick.fileTexts.length > 0) return { texts: pick.fileTexts, noNotice: false };
  const found = findLicenseTexts(dir, pick.license.id);
  if (found.length > 0) return { texts: found, noNotice: false };
  if (pick.standardText !== null) {
    const { text, hadPlaceholder } = stripPlaceholderNotice(normalizeText(pick.standardText));
    return { texts: [text], noNotice: hadPlaceholder };
  }
  throw new Error(
    `${pick.crate.name} ${pick.crate.version} 의 ${pick.license.id} 본문을 라이선스 파일에서 찾지 못했다. ` +
      "licenses/about.toml 에 이 크레이트의 clarify 를 넣는다",
  );
}

function compareUses(left, right) {
  return (
    compareText(left.component.name, right.component.name) ||
    compareText(left.component.version, right.component.version) ||
    Number(left.license.id === NOTICE_LICENSE.id) - Number(right.license.id === NOTICE_LICENSE.id) ||
    compareText(left.license.id, right.license.id) ||
    compareText(left.text, right.text)
  );
}

/**
 * cargo-about 의 JSON 에서 크레이트 목록과 사용 목록을 만든다.
 * 사용 하나는 { component, license: { id, name }, text, noNotice } 이고, 같은 크레이트가 여러 개 가질 수 있다.
 */
export function collectCrateUses(about) {
  const components = new Map();
  const dirs = new Map();
  const uses = [];
  for (const pick of gatherPicks(about)) {
    const key = `${pick.crate.name} ${pick.crate.version}`;
    if (!components.has(key)) {
      components.set(key, crateComponent(pick.crate));
      dirs.set(key, path.dirname(pick.crate.manifest_path));
    }
    const { texts, noNotice } = resolveTexts(pick);
    for (const text of texts) uses.push({ component: components.get(key), license: pick.license, text, noNotice });
  }
  for (const [key, component] of components) {
    const known = new Set(uses.filter((use) => use.component === component).map((use) => textKey(use.text)));
    for (const text of findNoticeTexts(dirs.get(key))) {
      if (known.has(textKey(text))) continue;
      known.add(textKey(text));
      uses.push({ component, license: NOTICE_LICENSE, text, noNotice: false });
    }
  }
  const crates = [...components.values()].sort(
    (left, right) => compareText(left.name, right.name) || compareText(left.version, right.version),
  );
  return { crates, uses: uses.sort(compareUses) };
}

/** 워크스페이스 밖 크레이트의 소스 폴더. 이름과 버전 순이다. 크레이트 안의 다른 파일(Android 모듈 등)을 볼 때 쓴다. */
export function crateDirs(about) {
  const dirs = new Map();
  for (const license of about.licenses) {
    for (const { crate } of license.used_by) {
      if (crate.source) dirs.set(`${crate.name} ${crate.version}`, path.dirname(crate.manifest_path));
    }
  }
  return [...dirs.entries()].sort(([left], [right]) => compareText(left, right)).map(([label, dir]) => ({ label, dir }));
}

/**
 * MPL-2.0 크레이트의 소스를 받을 곳. MPL-2.0 은 받는 사람에게 소스를 얻는 방법을 알리라고 한다.
 * crates.io 에서 받은 그대로일 때만 맞는 안내라서, 다른 곳(git, 경로)에서 온 크레이트면 멈춘다.
 */
export function mplSources(uses) {
  const sources = new Map();
  for (const { component, license } of uses) {
    if (license.id !== "MPL-2.0") continue;
    const label = `${component.name} ${component.version}`;
    if (component.source !== CRATES_IO_SOURCE) {
      throw new Error(`MPL-2.0 크레이트 ${label} 가 crates.io 에서 오지 않았다. 고친 소스를 어디서 받는지 따로 알려야 한다`);
    }
    sources.set(label, {
      label,
      repository: component.url,
      page: `https://crates.io/crates/${component.name}/${component.version}`,
    });
  }
  return [...sources.values()].sort((left, right) => compareText(left.label, right.label));
}

/** `cargo tree --prefix none --format "{p}"` 출력에서 "이름 버전" 을 뽑는다. 경로가 붙은 줄(이 저장소의 크레이트)은 뺀다. */
export function parseCargoTree(output) {
  const found = new Set();
  for (const line of output.split(/\r?\n/)) {
    // 끝의 " (*)" 는 「위에 이미 나온 크레이트」 표시다.
    const match = /^(\S+) v(\S+)(?: \((.*)\))?$/.exec(line.trim().replace(/ \(\*\)$/, ""));
    if (!match) continue;
    const [, name, version, note] = match;
    if (note !== undefined && note !== "proc-macro") continue;
    found.add(`${name} ${version}`);
  }
  return [...found].sort(compareText);
}

/** cargo 가 실행에 쓰인다고 답한 크레이트 중 라이선스 목록에 없는 것. cargo-about 의 그래프 계산을 한 번 더 확인한다. */
export function missingRuntimeCrates(crates, cargoTreeOutputs) {
  const covered = new Set(crates.map((crate) => `${crate.name} ${crate.version}`));
  const wanted = new Set(cargoTreeOutputs.flatMap(parseCargoTree));
  return [...wanted].filter((label) => !covered.has(label)).sort(compareText);
}
