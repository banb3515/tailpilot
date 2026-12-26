// @vitest-environment node
// 키를 다루는 계약 항목 가운데 원본 v2.5.0 이 적는 꼴을 바꾼 둘이 원본의 변화를 실제로 잡는지 지키는 테스트.
// - viewer.keys.swapPreference: key-remap.js 는 localStorage 의 getItem·setItem 호출을 지켜봐서 Viewer 의 값을 안다.
//   원본이 다른 길로 읽거나 두 번 읽으면 그 값을 잘못 알아 Mac 에 Command+Space 를 보낼 수 있다.
// - viewer.keys.inputSourceUnhandled: 원본이 Mac 의 입력 소스를 스스로 바꾸기 시작하면 두 번 바뀐다.
// 실제 upstream/contract.json 에서 두 항목만 떼어, 모두 만족하는 가짜 원본에 대어 본 다음 사실을 하나씩 바꿔 본다.
import fs from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

import { checkContract, collectItems } from "../lib/contract-check.mjs";
import { memoryReader } from "./helpers.mjs";

const CONTRACT_PATH = fileURLToPath(new URL("../../upstream/contract.json", import.meta.url));
const SWAP = "viewer.keys.swapPreference";
const SOURCE = "viewer.keys.inputSourceUnhandled";

// 원본 소스를 옮겨 온 것이 아니다. 계약이 찾는 글자만 담아 새로 쓴 가장 작은 파일들이다.
const APP = "web/app.js";
const API = "web/api.js";
const RESOLVER = "web/input-soft-keyboard.js";
const MAC_INPUT = "macos/Sources/TailRemote/Platform/PlatformInput.swift";
const READ = "readStorage('localStorage', 'tailremote.swapCtrlCmd') === '1';";

const lines = (...rows) => `${rows.join("\n")}\n`;

function keysUpstreamFiles() {
  return {
    [APP]: lines(
      `let swapCtrlCmd = ${READ}`,
      "const getSwapCtrlCmd = () => swapCtrlCmd;",
      "const setSwapCtrlCmd = (enabled) => {",
      "  swapCtrlCmd = Boolean(enabled);",
      "  writeStorage('localStorage', 'tailremote.swapCtrlCmd', swapCtrlCmd ? '1' : '0');",
      "};",
    ),
    [API]: lines(
      "if (kind === 'localStorage') return localStorage;",
      "return resolveStorage(kind)?.getItem(key) ?? null;",
      "resolveStorage(kind)?.setItem(key, value);",
    ),
    [RESOLVER]: lines("if (event.key === 'HangulMode') return 'Lang1';"),
    [MAC_INPUT]: lines("F8,F9,Lang2|NonConvert,F11,Lang1|KanaMode|Convert,F13"),
  };
}

/** 실제 계약에서 두 항목만 남긴 계약. */
function keysContract() {
  const { schemaVersion, repo, testedTag, viewer } = JSON.parse(fs.readFileSync(CONTRACT_PATH, "utf8"));
  const { swapPreference, inputSourceUnhandled } = viewer.keys;
  return { schemaVersion, repo, testedTag, viewer: { keys: { swapPreference, inputSourceUnhandled } } };
}

/** 파일 안의 글자를 바꾼다. 바꿀 글자가 없으면 테스트가 헛돌지 않게 던진다. */
function swap(file, from, to) {
  return (files) => {
    if (!files[file].includes(from)) throw new Error(`${file} 에 바꿀 글자가 없다: ${from}`);
    return { ...files, [file]: files[file].replace(from, to) };
  };
}

const append = (file, row) => (files) => ({ ...files, [file]: files[file] + lines(row) });

// [원본에서 달라진 것, 실패해야 하는 항목, 바꾸는 방법]. 확인(where) 한 줄마다 그것만 깨는 경우가 하나씩 있다.
const CHANGED_FACTS = [
  ["another value turns the swap on", SWAP, swap(APP, "=== '1';", "=== 'on';")],
  ["the preference is stored before memory changes", SWAP, swap(APP, "swapCtrlCmd = Boolean(enabled);", "")],
  ["the storage helper uses another storage", SWAP, swap(API, "return localStorage;", "return fallbackStorage;")],
  ["the storage helper stops reading with getItem", SWAP, swap(API, "?.getItem(key)", "?.[key]")],
  ["the storage helper stops writing with setItem", SWAP, swap(API, "?.setItem(key, value)", "?.save(key, value)")],
  ["keys read the storage instead of memory", SWAP, swap(APP, "() => swapCtrlCmd;", "() => readSwap();")],
  ["the page reads the preference a second time", SWAP, append(APP, `const again = ${READ}`)],
  ["the page reads the preference again without the helper", SWAP, append(APP, "localStorage.getItem('tailremote.swapCtrlCmd')")],
  ["the page follows other windows", SWAP, append(APP, "window.addEventListener('storage', reload);")],
  ["the Han/Eng key goes out as another key", SOURCE, swap(RESOLVER, "'Lang1'", "'F18'")],
  ["the Mac host takes Lang1 as another key", SOURCE, swap(MAC_INPUT, "Lang1|KanaMode|Convert", "KanaMode|Convert")],
  ["the page handles Caps Lock for Mac hosts", SOURCE, append(RESOLVER, "if (host.platform === 'macos' && event.key === 'CapsLock') return 'Lang1';")],
  ["the Mac host selects the input source itself", SOURCE, append(MAC_INPUT, "TISSelectInputSource(source)")],
].map(([fact, breaks, change]) => ({ fact, breaks, change }));

const check = (files) => checkContract(keysContract(), memoryReader(files));

/** 실패한 확인을 「항목 id#where 순번」으로 모은다. */
function failedChecks(result) {
  return result.items.flatMap((item) => item.checks.flatMap((entry, index) => (entry.ok ? [] : [`${item.id}#${index}`])));
}

describe("the key items of upstream/contract.json that v2.5.0 reworded", () => {
  it("pass on an upstream that has every fact", () => {
    const result = check(keysUpstreamFiles());

    expect(failedChecks(result)).toEqual([]);
    expect(result.items.map((item) => item.id).sort()).toEqual([SOURCE, SWAP].sort());
  });

  it.for(CHANGED_FACTS)("fail when $fact", ({ breaks, change }) => {
    const result = check(change(keysUpstreamFiles()));

    expect(result.items.filter((item) => !item.ok).map((item) => item.id)).toEqual([breaks]);
  });

  it("have a failing case for every where line", () => {
    const everyCheck = collectItems(keysContract()).flatMap((item) => item.where.map((_, index) => `${item.id}#${index}`));

    const broken = new Set(CHANGED_FACTS.flatMap(({ change }) => failedChecks(check(change(keysUpstreamFiles())))));

    expect(everyCheck.filter((key) => !broken.has(key))).toEqual([]);
  });
});
