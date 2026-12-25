// 사용 목록을 배포 파일에 넣는 글 하나로 만든다. 같은 입력이면 항상 같은 글이 나온다(정렬을 모두 여기서 한다).
// 글 끝에는 「생성 기록」 이 붙는다: 무엇으로 만들었는지와 본문의 해시. 검사는 이 기록을 지금의 입력과 견준다.
import { sha256, textKey } from "./licenses-text.mjs";

/** 글의 모양을 바꾸면 올린다. 생성 기록에 들어가므로, 올리면 검사가 다시 만들라고 한다. */
export const FORMAT_VERSION = 1;

const RECORD_MARKER = "==== generation record (read by the project's staleness check) ====";
const NOTICE_ID = "NOTICE";
const THICK_RULE = "=".repeat(80);
const THIN_RULE = "-".repeat(80);
const KIND_ORDER = ["crate", "npm", "android", "other"];
const KIND_TAGS = { npm: " (npm package)", android: " (Android library)" };
const KIND_TITLES = { crate: "Rust crates", npm: "npm packages", android: "Android libraries", other: "Other" };
// 이 컴퓨터의 경로로 보이는 것: 홈 폴더(macOS, Linux, Windows)와 cargo 가 소스를 푸는 폴더.
const MACHINE_PATH = /\/Users\/[^/\s]+\/|\/home\/[^/\s]+\/|[A-Za-z]:\\Users\\|\.cargo[\\/]registry/;

function compareText(left, right) {
  if (left < right) return -1;
  return left > right ? 1 : 0;
}

function componentKey(component) {
  return `${component.kind}\n${component.name}\n${component.version ?? ""}`;
}

function compareComponents(left, right) {
  return (
    KIND_ORDER.indexOf(left.kind) - KIND_ORDER.indexOf(right.kind) ||
    compareText(left.name, right.name) ||
    compareText(left.version ?? "", right.version ?? "")
  );
}

/** 구성 요소 한 줄: 이름, 버전, 종류, 받을 수 있는 곳. withAuthors 면 꾸러미 정보의 작성자도 붙인다. */
export function componentLabel(component, { withAuthors = false } = {}) {
  const version = component.version ? ` ${component.version}` : "";
  const authors = withAuthors && component.authors ? ` [authors: ${component.authors}]` : "";
  return `${component.name}${version}${KIND_TAGS[component.kind] ?? ""} - ${component.url}${authors}`;
}

/** 공백만 다른 본문들 중 가장 많이 쓰인 것을 고른다. 같으면 글자 순서로 앞선 것. */
function mostCommonText(variants) {
  return [...variants.entries()].sort(
    ([leftText, leftCount], [rightText, rightCount]) => rightCount - leftCount || compareText(leftText, rightText),
  )[0][0];
}

function finishGroup(group) {
  return {
    text: mostCommonText(group.variants),
    noNotice: group.noNotice,
    components: [...group.components.values()].sort(compareComponents),
  };
}

/** 많이 쓰인 본문이 앞에 온다. 자기 표시가 없는 구성 요소의 묶음은 그 라이선스의 맨 끝에 둔다. */
function compareGroups(left, right) {
  return (
    Number(left.noNotice) - Number(right.noNotice) ||
    right.components.length - left.components.length ||
    compareComponents(left.components[0], right.components[0]) ||
    compareText(left.text, right.text)
  );
}

function componentCount(section) {
  return new Set(section.groups.flatMap((group) => group.components.map(componentKey))).size;
}

function compareSections(left, right) {
  return (
    Number(left.license.id === NOTICE_ID) - Number(right.license.id === NOTICE_ID) ||
    componentCount(right) - componentCount(left) ||
    compareText(left.license.id, right.license.id)
  );
}

/**
 * 사용 목록을 라이선스별, 본문별로 묶는다. 공백만 다른 본문은 한 번만 싣는다.
 * 결과: [{ license, groups: [{ text, noNotice, components }] }] (라이선스는 구성 요소가 많은 순, 고지 모음은 맨 끝)
 */
export function groupUses(uses) {
  const sections = new Map();
  for (const use of uses) {
    if (!sections.has(use.license.id)) sections.set(use.license.id, { license: use.license, groups: new Map() });
    const groups = sections.get(use.license.id).groups;
    const key = `${use.noNotice ? "bare" : "file"}\n${textKey(use.text)}`;
    if (!groups.has(key)) groups.set(key, { noNotice: use.noNotice, variants: new Map(), components: new Map() });
    const group = groups.get(key);
    group.variants.set(use.text, (group.variants.get(use.text) ?? 0) + 1);
    group.components.set(componentKey(use.component), use.component);
  }
  return [...sections.values()]
    .map((section) => ({
      license: section.license,
      groups: [...section.groups.values()].map(finishGroup).sort(compareGroups),
    }))
    .sort(compareSections);
}

function heading(number, title) {
  const line = `${number}. ${title}`;
  return [line, "-".repeat(line.length), ""];
}

function introLines(project, titles) {
  return [
    `${project.name} third-party notices`,
    "=".repeat(`${project.name} third-party notices`.length),
    "",
    `${project.name} 에 들어 있는 오픈소스 소프트웨어의 저작권 표시와 라이선스 전문입니다.`,
    "",
    `This file comes with every ${project.name} package: the macOS app, the Windows installer and the`,
    "Android APK. It lists the open-source software that is built into those packages, with its",
    "copyright notices and the full text of its licences.",
    "",
    "One file covers all three packages, so a package does not necessarily contain every component",
    `listed here. Where a component offers a choice of licences, ${project.name} uses it under the licence`,
    "it is listed under.",
    "",
    "Contents",
    ...titles.map((title, index) => `  ${index + 1}. ${title}`),
    "",
  ];
}

function projectLines(number, title, project) {
  return [
    ...heading(number, title),
    `${project.name} itself is released under the licence below. Its source code is at`,
    project.url,
    "",
    project.licenseText,
    "",
  ];
}

/** [제목, 개수] 줄들을 개수 자리를 맞춰 적는다. */
function countTable(rows) {
  const width = Math.max(...rows.map(([title]) => title.length)) + 2;
  return rows.map(([title, count]) => `  ${title.padEnd(width)}${String(count).padStart(5)}`);
}

// Gradle 파일에 이름이 적힌 라이브러리만 목록에 넣을 수 있다. 그것들이 끌어오는 라이브러리는 Gradle 을 돌려야 알 수 있어서
// 계열 이름으로 적는다. 이 문장은 `./gradlew :app:dependencies --configuration arm64ReleaseRuntimeClasspath` 의
// 결과로 확인한 것이다(THIRD_PARTY_NOTICES.md 의 「파일을 다시 만드는 법」). Tauri 나 AndroidX 를 올리면 다시 확인한다.
const ANDROID_LINES = [
  "The Android libraries are only in the APK. They are listed with the versions named in the",
  "Gradle build files; Gradle may pick a newer version when another library asks for one. They",
  "bring in further libraries (other AndroidX libraries, kotlinx.coroutines, kotlinx.serialization,",
  "JetBrains and JSpecify annotations, Guava ListenableFuture and Error Prone annotations), which",
  "are under the Apache License 2.0 as well.",
];

function summaryLines(number, title, sections) {
  const components = new Map();
  for (const section of sections) {
    for (const group of section.groups) for (const item of group.components) components.set(componentKey(item), item);
  }
  const kinds = KIND_ORDER.map((kind) => [kind, [...components.values()].filter((item) => item.kind === kind).length]);
  const present = kinds.filter(([, count]) => count > 0);
  const lines = [...heading(number, title), ...countTable(present.map(([kind, count]) => [KIND_TITLES[kind], count])), ""];
  lines.push(
    "The Rust crates are those of the macOS, Windows and Android builds together. They include macro",
    "crates, which run only while the app is being compiled.",
    "",
  );
  if (present.some(([kind]) => kind === "android")) lines.push(...ANDROID_LINES, "");
  const licensed = sections.filter((section) => section.license.id !== NOTICE_ID);
  const rows = licensed.map((section) => [`${section.license.name} (${section.license.id})`, componentCount(section)]);
  return [...lines, "Components by licence:", ...countTable(rows), ""];
}

function mplLines(number, title, project, mpl) {
  const lines = [
    ...heading(number, title),
    `These components are under the Mozilla Public License 2.0. ${project.name} uses them unchanged, as`,
    "published on crates.io. Their source code is available from the page of each release and from",
    "its repository:",
    "",
  ];
  for (const source of mpl) lines.push(`  ${source.label}`, `    ${source.page}`, `    ${source.repository}`);
  return [...lines, ""];
}

const NO_NOTICE_LINES = [
  "These components are published under this licence without a licence file or copyright notice of their own.",
  "The authors named in their package information are given in brackets. The text below is the",
  "standard text of the licence.",
];

function groupLines(group) {
  const labels = group.components.map((item) => `  ${componentLabel(item, { withAuthors: group.noNotice })}`);
  const note = group.noNotice ? ["", ...NO_NOTICE_LINES] : [];
  return [THIN_RULE, "Applies to:", ...labels, ...note, THIN_RULE, "", group.text, ""];
}

function textsLines(number, title, sections) {
  const lines = [...heading(number, title), "Each text follows the list of the components it applies to.", ""];
  for (const section of sections) {
    const name = section.license.id === NOTICE_ID ? section.license.name : `${section.license.name} (${section.license.id})`;
    lines.push(THICK_RULE, name, THICK_RULE, "", ...section.groups.flatMap(groupLines));
  }
  return lines;
}

/**
 * 본문을 만든다.
 * project: { name, url, licenseText }, uses: 사용 목록, mpl: licenses-crates.mjs 의 mplSources() 결과
 */
export function renderBody({ project, uses, mpl }) {
  const sections = groupUses(uses);
  const parts = [
    [`${project.name}`, (number, title) => projectLines(number, title, project)],
    ["What is included", (number, title) => summaryLines(number, title, sections)],
    ...(mpl.length > 0
      ? [["Source code of the MPL-2.0 components", (number, title) => mplLines(number, title, project, mpl)]]
      : []),
    ["Licence texts and copyright notices", (number, title) => textsLines(number, title, sections)],
  ];
  const lines = [
    ...introLines(project, parts.map(([title]) => title)),
    ...parts.flatMap(([title, render], index) => render(index + 1, title)),
  ];
  return `${lines.join("\n").replace(/\n+$/, "")}\n`;
}

/** 본문 뒤에 생성 기록을 붙여 파일 전체를 만든다. inputs 는 "이름 값" 꼴의 줄들이다. */
export function assembleDocument(body, inputs) {
  const record = [RECORD_MARKER, ...inputs.map((line) => `input: ${line}`), `body: sha256:${sha256(body)}`];
  return `${body}${record.join("\n")}\n`;
}

/** 파일을 본문과 생성 기록으로 가른다. 기록이 없으면 null. */
export function splitDocument(text) {
  const normalized = text.replace(/\r\n/g, "\n");
  const start = normalized.lastIndexOf(`${RECORD_MARKER}\n`);
  if (start === -1) return null;
  const record = normalized.slice(start + RECORD_MARKER.length + 1).split("\n");
  const inputs = record.filter((line) => line.startsWith("input: ")).map((line) => line.slice("input: ".length));
  const bodyLine = record.find((line) => line.startsWith("body: sha256:"));
  return { body: normalized.slice(0, start), inputs, bodyHash: bodyLine ? bodyLine.slice("body: sha256:".length) : null };
}

/** 생성 기록의 줄과 지금 입력의 줄을 이름(첫 낱말)이 같은 것끼리 견줘, 다른 것을 문장으로 돌려준다. */
function inputProblems(recorded, current) {
  const name = (line) => line.split(" ")[0];
  const recordedByName = new Map(recorded.map((line) => [name(line), line]));
  const currentByName = new Map(current.map((line) => [name(line), line]));
  const problems = [];
  for (const [key, line] of currentByName) {
    const before = recordedByName.get(key);
    if (before === undefined) problems.push(`입력이 새로 생겼다: ${line}`);
    else if (before !== line) problems.push(`입력이 바뀌었다. 만들 때: ${before} / 지금: ${line}`);
  }
  for (const [key, line] of recordedByName) {
    if (!currentByName.has(key)) problems.push(`입력이 없어졌다: ${line}`);
  }
  return problems;
}

/**
 * 커밋된 파일이 지금의 입력으로 만든 것인지 본다. 문제를 문장 목록으로 돌려준다(없으면 빈 목록).
 * cargo 를 돌리지 않는다: 생성 기록의 입력과 본문 해시만 견준다.
 */
export function checkDocument(text, currentInputs) {
  const parts = splitDocument(text);
  if (parts === null) return ["생성 기록이 없다. 생성 스크립트로 만든 파일이 아니다"];
  const problems = inputProblems(parts.inputs, currentInputs);
  if (parts.bodyHash !== sha256(parts.body)) problems.push("본문이 만들어진 뒤에 바뀌었다(본문 해시가 기록과 다르다)");
  const leaked = MACHINE_PATH.exec(parts.body);
  if (leaked) problems.push(`이 컴퓨터의 경로로 보이는 글이 들어 있다: ${leaked[0]}`);
  return problems;
}
