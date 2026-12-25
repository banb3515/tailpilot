// Rust 크레이트가 아닌 것들의 라이선스 정보를 모은다: npm 꾸러미, Android 라이브러리, 방식을 옮겨 온 프로젝트.
// 사용 하나의 모양은 licenses-crates.mjs 와 같다: { component, license: { id, name }, text, noNotice }.
import fs from "node:fs";
import path from "node:path";

import { findLicenseTexts, NOTICE_LICENSE } from "./licenses-crates.mjs";
import { normalizeText } from "./licenses-text.mjs";

const LICENSE_NAMES = {
  MIT: "MIT License",
  "Apache-2.0": "Apache License 2.0",
  ISC: "ISC License",
  "BSD-3-Clause": 'BSD 3-Clause "New" or "Revised" License',
};

function compareText(left, right) {
  if (left < right) return -1;
  return left > right ? 1 : 0;
}

/** TOML 의 맨 위(첫 표 머리 앞)에 있는 `이름 = [ "값", ... ]` 을 읽는다. 주석은 건너뛴다. */
function topLevelStringArray(toml, name) {
  const top = toml.split(/^\s*\[/m)[0].replace(/#.*$/gm, "");
  const match = new RegExp(`^${name}\\s*=\\s*\\[([^\\]]*)\\]`, "m").exec(top);
  const values = match ? [...match[1].matchAll(/"([^"]+)"/g)].map((found) => found[1]) : [];
  if (values.length === 0) throw new Error(`licenses/about.toml 에 ${name} 목록이 없다`);
  return values;
}

/** licenses/about.toml 에서 받아들이는 라이선스(우선순위 순)와 배포 대상을 읽는다. */
export function parseAboutConfig(toml) {
  return { accepted: topLevelStringArray(toml, "accepted"), targets: topLevelStringArray(toml, "targets") };
}

/** `A OR B` 꼴의 라이선스 표현에서 accepted 의 앞쪽 것을 고른다. AND 나 WITH 가 있으면 읽지 않고 멈춘다. */
export function chooseLicense(expression, accepted) {
  if (typeof expression !== "string" || expression.trim() === "") {
    throw new Error("license 항목이 없다");
  }
  const ids = expression.replace(/[()]/g, " ").trim().split(/\s+OR\s+/i);
  if (ids.some((id) => /\s/.test(id))) throw new Error(`읽을 수 없는 라이선스 표현: ${expression}`);
  const chosen = accepted.find((id) => ids.includes(id));
  if (chosen === undefined) throw new Error(`받아들이는 라이선스가 아니다: ${expression}`);
  return chosen;
}

function readJson(file) {
  return JSON.parse(fs.readFileSync(file, "utf8"));
}

/** Node 와 같은 순서로 꾸러미 폴더를 찾는다: fromDir 의 node_modules 부터 위로 올라간다. 링크는 실제 경로로 바꾼다. */
function resolvePackageDir(name, fromDir) {
  for (let dir = fromDir; ; dir = path.dirname(dir)) {
    const candidate = path.join(dir, "node_modules", ...name.split("/"));
    if (fs.existsSync(path.join(candidate, "package.json"))) return fs.realpathSync(candidate);
    if (path.dirname(dir) === dir) return null;
  }
}

/** 앱에 실리는 npm 꾸러미: 루트 package.json 의 dependencies 와 그것들이 실행에 쓰는 꾸러미 전부. */
export function npmClosure(rootDir) {
  const found = new Map();
  const queue = Object.keys(readJson(path.join(rootDir, "package.json")).dependencies ?? {}).map((name) => ({
    name,
    fromDir: fs.realpathSync(rootDir),
  }));
  while (queue.length > 0) {
    const { name, fromDir } = queue.shift();
    const dir = resolvePackageDir(name, fromDir);
    if (dir === null) throw new Error(`npm 꾸러미 ${name} 가 설치돼 있지 않다. pnpm install 을 먼저 돌린다`);
    if (found.has(dir)) continue;
    const manifest = readJson(path.join(dir, "package.json"));
    found.set(dir, { name: manifest.name, version: manifest.version, license: manifest.license, dir });
    for (const dependency of Object.keys(manifest.dependencies ?? {})) queue.push({ name: dependency, fromDir: dir });
  }
  return [...found.values()].sort(
    (left, right) => compareText(left.name, right.name) || compareText(left.version, right.version),
  );
}

/**
 * 설치된 꾸러미(node_modules)가 pnpm-lock.yaml 에 적힌 버전인지 본다. 아닌 것을 문장으로 돌려준다.
 * 본문은 node_modules 에서 읽으므로, 둘이 어긋나 있으면 잠금 파일과 다른 버전의 고지를 싣게 된다.
 */
export function npmLockProblems(lockText, packages) {
  const escape = (text) => text.replace(/[.*+?^${}()|[\]\\/]/g, "\\$&");
  return packages
    .filter(({ name, version }) => !new RegExp(`^  '?${escape(name)}@${escape(version)}'?:`, "m").test(lockText))
    .map(({ name, version }) => `설치된 ${name}@${version} 이 pnpm-lock.yaml 에 없다. pnpm install 로 맞춘 뒤 다시 한다`);
}

/** npm 꾸러미마다 고른 라이선스와, 그 꾸러미 안의 라이선스 파일 본문. */
export function collectNpmUses(rootDir, accepted) {
  return npmClosure(rootDir).flatMap((item) => {
    const label = `${item.name}@${item.version}`;
    let id;
    try {
      id = chooseLicense(item.license, accepted);
    } catch (error) {
      throw new Error(`npm 꾸러미 ${label}: ${error.message}`);
    }
    const texts = findLicenseTexts(item.dir, id);
    if (texts.length === 0) throw new Error(`npm 꾸러미 ${label} 에 ${id} 본문이 든 라이선스 파일이 없다`);
    const component = {
      kind: "npm",
      name: item.name,
      version: item.version,
      url: `https://www.npmjs.com/package/${item.name}/v/${item.version}`,
    };
    const license = { id, name: LICENSE_NAMES[id] ?? id };
    return texts.map((text) => ({ component, license, text, noNotice: false }));
  });
}

/** Gradle 파일에서 앱에 들어가는 라이브러리(implementation, api)를 읽는다. 테스트용과 주석은 뺀다. */
export function parseGradleDependencies(text) {
  const pattern = /^[ \t]*(?:implementation|api)\("([^":]+):([^":]+):([^":]+)"\)/gm;
  return [...text.matchAll(pattern)].map(([, group, artifact, version]) => ({ group, artifact, version }));
}

/** "1.10.0" 과 "1.7.1" 같은 버전을 숫자 조각으로 견준다. */
function compareVersions(left, right) {
  const leftParts = left.split(/[.-]/);
  const rightParts = right.split(/[.-]/);
  for (let index = 0; index < Math.max(leftParts.length, rightParts.length); index += 1) {
    const a = leftParts[index] ?? "0";
    const b = rightParts[index] ?? "0";
    const bothNumbers = /^\d+$/.test(a) && /^\d+$/.test(b);
    const order = bothNumbers ? Number(a) - Number(b) : compareText(a, b);
    if (order !== 0) return order;
  }
  return 0;
}

/**
 * APK 에 들어가는 Android 라이브러리. 앱의 build.gradle.kts, Tauri 크레이트가 가진 Android 모듈의 build.gradle.kts,
 * 그리고 Kotlin 플러그인 버전(= Kotlin 표준 라이브러리 버전)에서 읽는다. 같은 라이브러리는 가장 높은 버전만 남긴다
 * (Gradle 도 그렇게 고른다). 이 라이브러리들이 끌어오는 것까지는 여기서 알 수 없다.
 */
export function androidLibraries({ appGradle, rootGradle, moduleGradles }) {
  const kotlin = /org\.jetbrains\.kotlin:kotlin-gradle-plugin:([^"\s]+)"/.exec(rootGradle);
  if (!kotlin) throw new Error("Android 의 build.gradle.kts 에서 kotlin-gradle-plugin 버전을 읽지 못했다");
  const declared = [
    ...[appGradle, ...moduleGradles].flatMap(parseGradleDependencies),
    { group: "org.jetbrains.kotlin", artifact: "kotlin-stdlib", version: kotlin[1] },
  ];
  const highest = new Map();
  for (const library of declared) {
    const key = `${library.group}:${library.artifact}`;
    const current = highest.get(key);
    if (!current || compareVersions(library.version, current.version) > 0) highest.set(key, library);
  }
  return [...highest.entries()].sort(([left], [right]) => compareText(left, right)).map(([, library]) => library);
}

// 라이선스를 확인한 Android 라이브러리 계열. 모두 Apache-2.0 이다.
// 여기 없는 계열이 Gradle 파일에 들어오면 멈춘다. 라이선스를 확인하고 이 표에 더한다.
// noticeVersion: 그 계열의 jar 가 NOTICE 를 싣고 있어 licenses/android-notices.txt 에 옮겨 둔 버전.
const ANDROID_FAMILIES = [
  { prefix: "androidx.", url: "https://developer.android.com/jetpack/androidx" },
  { prefix: "com.google.android.material", url: "https://github.com/material-components/material-components-android" },
  { prefix: "org.jetbrains.kotlin", url: "https://kotlinlang.org" },
  { prefix: "com.fasterxml.jackson", url: "https://github.com/FasterXML/jackson", noticeVersion: "2.15.3" },
];

function androidFamily(library) {
  const label = `${library.group}:${library.artifact}`;
  const family = ANDROID_FAMILIES.find((candidate) => library.group.startsWith(candidate.prefix));
  if (!family) throw new Error(`라이선스를 확인하지 않은 Android 라이브러리: ${label} ${library.version}`);
  if (family.noticeVersion !== undefined && family.noticeVersion !== library.version) {
    throw new Error(
      `${label} 의 버전이 ${library.version} 으로 바뀌었다. ` +
        "그 jar 의 META-INF/NOTICE 를 licenses/android-notices.txt 에 다시 옮기고 noticeVersion 을 고친다",
    );
  }
  return family;
}

/** Android 라이브러리의 사용 목록. 본문은 저장소에 둔 Apache-2.0 전문이고, NOTICE 를 싣는 계열은 그 글도 더한다. */
export function collectAndroidUses(libraries, { apacheText, noticesText }) {
  const license = { id: "Apache-2.0", name: LICENSE_NAMES["Apache-2.0"] };
  return libraries.flatMap((library) => {
    const family = androidFamily(library);
    const component = {
      kind: "android",
      name: `${library.group}:${library.artifact}`,
      version: library.version,
      url: family.url,
    };
    const uses = [{ component, license, text: normalizeText(apacheText), noNotice: false }];
    if (family.noticeVersion !== undefined) {
      uses.push({ component, license: NOTICE_LICENSE, text: normalizeText(noticesText), noNotice: false });
    }
    return uses;
  });
}

/** THIRD_PARTY_NOTICES.md 에서 `## <name>` 절의 저장소 주소와 첫 ```text 블록(라이선스 전문)을 꺼낸다. */
export function extractCreditNotice(markdown, name) {
  const sections = markdown.replace(/\r\n/g, "\n").split(/^## /m);
  const section = sections.find((candidate) => candidate.split("\n")[0].trim() === name);
  const url = section && /<(https:\/\/[^>]+)>/.exec(section);
  const block = section && /```text\n([\s\S]*?)\n```/.exec(section);
  if (!url || !block) throw new Error(`THIRD_PARTY_NOTICES.md 의 「${name}」 절에서 저장소 주소와 라이선스 전문을 찾지 못했다`);
  return { name, url: url[1], text: normalizeText(block[1]) };
}
