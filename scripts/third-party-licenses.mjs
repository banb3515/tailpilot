#!/usr/bin/env node
// 배포 파일에 함께 넣는 제3자 라이선스 모음(licenses/THIRD_PARTY_LICENSES.txt)을 만들고, 낡았는지 검사한다.
// 사용법은 USAGE 를 본다. 만드는 데는 cargo 와 cargo-about 이 필요하고, 검사에는 필요 없다.

import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { collectCrateUses, crateDirs, missingRuntimeCrates, mplSources } from "./lib/licenses-crates.mjs";
import { assembleDocument, checkDocument, FORMAT_VERSION, renderBody } from "./lib/licenses-render.mjs";
import {
  androidLibraries,
  collectAndroidUses,
  collectNpmUses,
  extractCreditNotice,
  npmClosure,
  npmLockProblems,
  parseAboutConfig,
} from "./lib/licenses-sources.mjs";
import { looksLikeLicense, normalizeText, sha256 } from "./lib/licenses-text.mjs";

export const EXIT_OK = 0;
export const EXIT_STALE = 1;
export const EXIT_ERROR = 2;

/** 본문을 찾는 방식이 버전마다 다를 수 있어서 한 버전에 묶는다. 올릴 때는 다시 만들어 차이를 확인한다. */
export const REQUIRED_CARGO_ABOUT = "0.9.3";
export const OUTPUT_FILE = "licenses/THIRD_PARTY_LICENSES.txt";

const DEFAULT_ROOT = fileURLToPath(new URL("..", import.meta.url));
const PROJECT_NAME = "TailPilot";
const CREDIT_PROJECT = "ethan-trackit/tailremote-viewer";
const APP_MANIFEST = path.join("src-tauri", "Cargo.toml");
const ABOUT_CONFIG = path.join("licenses", "about.toml");
const ANDROID_APP_GRADLE = path.join("src-tauri", "gen", "android", "app", "build.gradle.kts");
const ANDROID_ROOT_GRADLE = path.join("src-tauri", "gen", "android", "build.gradle.kts");
// Tauri 와 그 플러그인 크레이트가 Android 모듈을 두는 자리.
const CRATE_GRADLE_FILES = [path.join("android", "build.gradle.kts"), path.join("mobile", "android", "build.gradle.kts")];
// 그대로 해시를 기록하는 입력 파일. 이 중 하나가 바뀌면 다시 만들어야 한다.
const HASHED_FILES = [
  "Cargo.lock",
  "LICENSE",
  "licenses/about.toml",
  "licenses/Apache-2.0.txt",
  "licenses/android-notices.txt",
  "licenses/WebView2-SDK-LICENSE.txt",
];
// 크레이트가 실어 와서 앱에 함께 링크되는 남의 바이너리. 크레이트의 라이선스 표현에는 들어 있지 않아 따로 싣는다.
// webview2-com-sys 는 Microsoft 의 WebView2 로더(WebView2LoaderStatic.lib)를 Windows 빌드에 정적으로 링크한다.
const LINKED_BINARIES = [
  {
    crate: "webview2-com-sys",
    name: "Microsoft Edge WebView2 loader (linked into the Windows build by the webview2-com-sys crate)",
    url: "https://www.nuget.org/packages/Microsoft.Web.WebView2",
    license: { id: "BSD-3-Clause", name: 'BSD 3-Clause "New" or "Revised" License' },
    file: "licenses/WebView2-SDK-LICENSE.txt",
  },
];
const APACHE = { id: "Apache-2.0", name: "Apache License 2.0" };
const MIT = { id: "MIT", name: "MIT License" };
const INSTALL_HINT = `cargo install --locked cargo-about@${REQUIRED_CARGO_ABOUT} --features cli`;

const USAGE = `사용법:
  node scripts/third-party-licenses.mjs generate
      ${OUTPUT_FILE} 을 다시 만든다. cargo-about ${REQUIRED_CARGO_ABOUT} 이 필요하다:
        ${INSTALL_HINT}
      일부 크레이트의 라이선스 파일을 GitHub 에서 받으므로 네트워크가 필요하다.
  node scripts/third-party-licenses.mjs check
      커밋된 파일이 지금의 Cargo.lock, npm 꾸러미, Android 의존성으로 만든 것인지 본다.
      종료 코드: ${EXIT_OK} 맞다, ${EXIT_STALE} 다시 만들어야 한다, ${EXIT_ERROR} 검사하지 못했다
`;

function readText(root, relative) {
  try {
    return fs.readFileSync(path.join(root, ...relative.split(/[\\/]/)), "utf8");
  } catch (error) {
    throw new Error(`${relative} 을 읽지 못했다 (${error.code ?? error.message})`);
  }
}

/** package.json 의 repository 에서 소스 저장소 주소를 읽는다(git+https://…/이름.git → https://…/이름). */
function projectUrl(root) {
  const repository = JSON.parse(readText(root, "package.json")).repository;
  const url = typeof repository === "string" ? repository : repository?.url;
  if (typeof url !== "string") throw new Error("package.json 에 repository 주소가 없다");
  return url.replace(/^git\+/, "").replace(/\.git$/, "");
}

function defaultRun(command, args, options) {
  const result = spawnSync(command, args, { ...options, encoding: "utf8", maxBuffer: 256 * 1024 * 1024 });
  if (result.error) throw new Error(`${command} 을 실행하지 못했다 (${result.error.code ?? result.error.message})`);
  return result;
}

/** cargo 없이 읽을 수 있는 입력을 모은다. lines 는 생성 기록에 들어가는 줄이다. */
export function readInputs(root) {
  const credit = extractCreditNotice(readText(root, "THIRD_PARTY_NOTICES.md"), CREDIT_PROJECT);
  const gradle = { appGradle: readText(root, ANDROID_APP_GRADLE), rootGradle: readText(root, ANDROID_ROOT_GRADLE) };
  const declaredAndroid = androidLibraries({ ...gradle, moduleGradles: [] });
  const npm = npmClosure(root);
  const lines = [
    `project ${projectUrl(root)}`,
    ...HASHED_FILES.map((file) => `${file} sha256:${sha256(readText(root, file))}`),
    `credit sha256:${sha256(credit.text)}`,
    `npm ${npm.map((item) => `${item.name}@${item.version}`).join(" ")}`,
    `android ${declaredAndroid.map((item) => `${item.group}:${item.artifact}:${item.version}`).join(" ")}`,
    `cargo-about ${REQUIRED_CARGO_ABOUT}`,
    `format ${FORMAT_VERSION}`,
  ];
  return {
    lines,
    credit,
    gradle,
    projectUrl: projectUrl(root),
    config: parseAboutConfig(readText(root, "licenses/about.toml")),
    lockProblems: npmLockProblems(readText(root, "pnpm-lock.yaml"), npm),
  };
}

function requireCargoAbout(root, run) {
  const result = run("cargo", ["about", "--version"], { cwd: root });
  const version = result.status === 0 ? /cargo-about (\S+)/.exec(result.stdout)?.[1] : undefined;
  if (version === REQUIRED_CARGO_ABOUT) return;
  const found = version ? `설치된 것은 ${version} 이다` : "설치돼 있지 않다";
  throw new Error(`cargo-about@${REQUIRED_CARGO_ABOUT} 이 필요한데 ${found}. 설치: ${INSTALL_HINT}`);
}

/** cargo-about 을 돌려 JSON 을 받는다. 실패하거나 경고를 내면 멈춘다(경고는 본문을 제대로 못 찾았다는 뜻이다). */
function runCargoAbout(root, run) {
  const args = ["about", "generate", "--locked", "--fail", "--format", "json", "-c", ABOUT_CONFIG, "-m", APP_MANIFEST];
  const result = run("cargo", args, { cwd: root });
  const messages = result.stderr.replace(/\u001b\[[0-9;]*m/g, "").trim();
  if (result.status !== 0) throw new Error(`cargo about 이 실패했다:\n${messages}`);
  const warnings = messages.split("\n").filter((line) => /\[(?:WARN|ERROR)\]/.test(line));
  if (warnings.length > 0) throw new Error(`cargo about 이 경고를 냈다:\n${warnings.join("\n")}`);
  return JSON.parse(result.stdout);
}

/** 대상마다 cargo 에게 실행에 쓰이는 크레이트를 묻는다(proc-macro 와 빌드 스크립트 쪽은 뺀다). */
function runtimeTrees(root, run, targets) {
  return targets.map((target) => {
    const args = ["tree", "--locked", "--manifest-path", APP_MANIFEST, "--edges", "normal,no-proc-macro"];
    const result = run("cargo", [...args, "--target", target, "--prefix", "none", "--format", "{p}"], { cwd: root });
    if (result.status !== 0) throw new Error(`cargo tree (${target}) 가 실패했다:\n${result.stderr.trim()}`);
    return result.stdout;
  });
}

function crateGradleTexts(about) {
  return crateDirs(about).flatMap(({ dir }) =>
    CRATE_GRADLE_FILES.map((relative) => path.join(dir, relative))
      .filter((file) => fs.existsSync(file))
      .map((file) => fs.readFileSync(file, "utf8")),
  );
}

/** 크레이트도 npm 꾸러미도 Android 라이브러리도 아닌 구성 요소의 사용 하나. */
function fixedUse(name, url, license, text) {
  return { component: { kind: "other", name, version: null, url }, license, text: normalizeText(text), noNotice: false };
}

/** 모든 Rust 프로그램에 들어가는 표준 라이브러리. MIT 또는 Apache-2.0 이고, 저장소에 둔 Apache-2.0 전문으로 싣는다. */
function rustStdUse(apacheText) {
  const name = "Rust standard library (std, core, alloc), part of every Rust program; offered under MIT or Apache-2.0";
  return fixedUse(name, "https://github.com/rust-lang/rust", APACHE, apacheText);
}

/** 방식을 옮겨 온 프로젝트. 코드는 가져오지 않았지만 THIRD_PARTY_NOTICES.md 와 같은 고지를 배포 파일에도 싣는다. */
function creditUse(credit) {
  if (!looksLikeLicense("MIT", credit.text)) {
    throw new Error(`THIRD_PARTY_NOTICES.md 의 「${CREDIT_PROJECT}」 본문이 MIT 라이선스가 아니다`);
  }
  const name = `${credit.name} (the script ${PROJECT_NAME} adds to the viewer page follows its approach; no code is copied)`;
  return fixedUse(name, credit.url, MIT, credit.text);
}

function linkedBinaryUses(root, crates) {
  return LINKED_BINARIES.filter((binary) => crates.some((crate) => crate.name === binary.crate)).map((binary) =>
    fixedUse(binary.name, binary.url, binary.license, readText(root, binary.file)),
  );
}

/** Rust 크레이트가 아닌 것들의 사용 목록: npm, Android, 그리고 따로 적어 둔 것들. */
function otherUses(root, inputs, about, crates) {
  const apacheText = readText(root, "licenses/Apache-2.0.txt");
  const libraries = androidLibraries({ ...inputs.gradle, moduleGradles: crateGradleTexts(about) });
  const android = collectAndroidUses(libraries, { apacheText, noticesText: readText(root, "licenses/android-notices.txt") });
  const extra = [rustStdUse(apacheText), creditUse(inputs.credit), ...linkedBinaryUses(root, crates)];
  return { npm: collectNpmUses(root, inputs.config.accepted), android, libraries, extra };
}

/** 파일을 다시 만든다. tools.run 은 (명령, 인자, 옵션) → { status, stdout, stderr } 이다. 요약을 돌려준다. */
export function generate(root, tools = {}) {
  const run = tools.run ?? defaultRun;
  const inputs = readInputs(root);
  if (inputs.lockProblems.length > 0) throw new Error(inputs.lockProblems.join("; "));
  requireCargoAbout(root, run);
  const about = runCargoAbout(root, run);
  const { crates, uses: crateUses } = collectCrateUses(about);
  const missing = missingRuntimeCrates(crates, runtimeTrees(root, run, inputs.config.targets));
  if (missing.length > 0) {
    throw new Error(`cargo 는 실행에 쓰인다고 하는데 cargo-about 의 목록에 없는 크레이트: ${missing.join(", ")}`);
  }
  const others = otherUses(root, inputs, about, crates);
  const body = renderBody({
    project: { name: PROJECT_NAME, url: inputs.projectUrl, licenseText: normalizeText(readText(root, "LICENSE")) },
    uses: [...crateUses, ...others.npm, ...others.android, ...others.extra],
    mpl: mplSources(crateUses),
  });
  const document = assembleDocument(body, inputs.lines);
  const problems = checkDocument(document, inputs.lines);
  for (const place of [os.homedir(), path.resolve(root)]) {
    if (document.includes(place)) problems.push("이 컴퓨터의 경로가 들어갔다");
  }
  if (problems.length > 0) throw new Error(`만든 파일을 쓸 수 없다: ${problems.join("; ")}`);
  fs.writeFileSync(path.join(root, ...OUTPUT_FILE.split("/")), document);
  const npm = new Set(others.npm.map((use) => use.component.name)).size;
  return { crates: crates.length, npm, android: others.libraries.length, bytes: Buffer.byteLength(document) };
}

/** 커밋된 파일이 지금의 입력과 맞는지 본다. 문제를 문장 목록으로 돌려준다(없으면 빈 목록). cargo 를 쓰지 않는다. */
export function check(root) {
  const file = path.join(root, ...OUTPUT_FILE.split("/"));
  if (!fs.existsSync(file)) return [`${OUTPUT_FILE} 이 없다`];
  const inputs = readInputs(root);
  return [...inputs.lockProblems, ...checkDocument(fs.readFileSync(file, "utf8"), inputs.lines)];
}

/** 명령줄 진입점. io 는 { stdout, stderr }, options 는 테스트가 저장소 위치와 명령 실행을 바꿀 때 쓴다. 종료 코드를 돌려준다. */
export function main(args, io, options = {}) {
  const root = options.root ?? DEFAULT_ROOT;
  try {
    const [command] = args;
    if (command === "--help" || command === "-h") {
      io.stdout(USAGE);
      return EXIT_OK;
    }
    if (command === "generate") {
      const summary = generate(root, options);
      const size = Math.round(summary.bytes / 1024);
      io.stdout(`${OUTPUT_FILE} 을 만들었다 (${size} KB): 크레이트 ${summary.crates}, npm ${summary.npm}, Android ${summary.android}\n`);
      return EXIT_OK;
    }
    if (command === "check") {
      const problems = check(root);
      if (problems.length === 0) return EXIT_OK;
      io.stderr(`${OUTPUT_FILE} 을 다시 만들어야 한다 (pnpm licenses:generate):\n${problems.map((line) => `  - ${line}\n`).join("")}`);
      return EXIT_STALE;
    }
    throw new Error(command === undefined ? `명령이 필요하다\n\n${USAGE}` : `모르는 명령: ${command}`);
  } catch (error) {
    io.stderr(`오류: ${error.message}\n`);
    return EXIT_ERROR;
  }
}

function isRunDirectly() {
  if (!process.argv[1]) return false;
  return import.meta.url === pathToFileURL(fs.realpathSync(path.resolve(process.argv[1]))).href;
}

if (isRunDirectly()) {
  process.exitCode = main(process.argv.slice(2), {
    stdout: (text) => process.stdout.write(text),
    stderr: (text) => process.stderr.write(text),
  });
}
