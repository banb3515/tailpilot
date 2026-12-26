// @vitest-environment node
// 실제 upstream/contract.json 을 지키는 테스트. 검사 스크립트는 where 만 보므로 value 는 여기서 붙잡는다:
// 설계 문서 4절의 값과 같은지, 그리고 우리 쪽 파일(contract.rs, shim, key-remap.js, file-transfer.js, folder-paste.js)이 같은 값을 쓰는지.
import fs from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

import { collectItems, validateContract } from "../lib/contract-check.mjs";

const REPO_ROOT = new URL("../../", import.meta.url);
const CONTRACT_RS = "crates/tailpilot-core/src/contract.rs";
const SHIM = "shim/viewer-shim.js";
// Windows 에서 본체 뒤에 붙는 스크립트(Mac 의 입력 소스 전환 키). 원본의 값을 본체와 따로 가진다.
const KEY_REMAP = "shim/key-remap.js";
// 데스크톱에서 본체 뒤에 붙는 스크립트(보내는 파일의 이름과 안내).
const FILE_TRANSFER = "shim/file-transfer.js";
// 그 바로 뒤에 붙는 스크립트(폴더 붙여넣기). 올리기 요청의 값은 이 둘만 가진다.
const FOLDER_PASTE = "shim/folder-paste.js";
const PLIST_RS = "crates/tailpilot-core/src/local_host/plist.rs";
// Viewer 창을 만드는 곳. 값이 아니라 Viewer 의 동작(끌어 놓기 이벤트를 DOM 으로 받는다)에 기댄다.
const VIEWER_WINDOW_RS = "src-tauri/src/viewer/desktop.rs";
// 값이 아니라 형식이나 동작에 기대는 항목은 그것을 읽는 파일도 함께 가리킨다.
const EXTRA_USED_BY = {
  "localHost.macos.infoPlist": [PLIST_RS],
  "viewer.files.dropHandlers": [VIEWER_WINDOW_RS],
};
const HOST_TREES = ["macos/", "windows/", "linux/"];
// 호스트가 내려주는 값이라 세 호스트 소스를 모두 봐야 하는 묶음.
const HOST_SIDE_SECTIONS = ["ports", "addresses", "apiPaths", "deviceServiceId", "responses", "directAuth", "mdns"];
// 묶음은 Viewer 쪽이지만 값은 호스트가 정하는 항목. 이것도 세 호스트를 모두 본다.
const HOST_SIDE_ITEMS = ["viewer.contentType"];

function readRepoFile(relativePath) {
  return fs.readFileSync(fileURLToPath(new URL(relativePath, REPO_ROOT)), "utf8");
}

const contract = JSON.parse(readRepoFile("upstream/contract.json"));
const items = collectItems(contract);
const valueOf = (id) => items.find((item) => item.id === id)?.value;

describe("upstream/contract.json", () => {
  it("is well-formed", () => {
    expect(validateContract(contract)).toEqual([]);
  });

  it("names the upstream repository and a release tag", () => {
    expect(contract.repo).toBe("LewisOrton/tailremote");
    expect(contract.testedTag).toMatch(/^v?\d+\.\d+\.\d+$/);
  });

  it("holds the addresses and paths of docs/ARCHITECTURE.md section 4", () => {
    expect(valueOf("ports.tailnetHttps")).toBe(7443);
    expect(valueOf("ports.directHttpDefault")).toBe(7444);
    expect(valueOf("apiPaths.device")).toBe("/api/device");
    expect(valueOf("apiPaths.status")).toBe("/api/status");
    expect(valueOf("apiPaths.peers")).toBe("/api/peers");
    expect(valueOf("apiPaths.pairingPrefix")).toBe("/t/");
    expect(valueOf("deviceServiceId")).toBe("tailremote");
    expect(valueOf("viewer.paths.root")).toBe("/");
    expect(valueOf("viewer.paths.display")).toBe("/display/<displayId>");
  });

  it("holds the LAN mode authentication values", () => {
    expect(valueOf("directAuth.cookieNames")).toEqual({ macos: "tr_direct", windows: "tr_direct", linux: "tr_auth" });
    expect(valueOf("directAuth.tokenAlphabet")).toBe("0123456789ABCDEFGHJKMNPQRSTVWXYZ");
    expect(valueOf("directAuth.tokenLength")).toBe(6);
    expect(valueOf("directAuth.unauthorized")).toEqual({ status: 401, marker: "authRequired" });
    expect(valueOf("directAuth.pairingRedirect")).toBe("/");
  });

  it("holds the mDNS service type and TXT keys", () => {
    expect(valueOf("mdns.serviceType")).toBe("_tailremote._tcp.local.");
    expect(valueOf("mdns.txtKeys")).toEqual(["name", "os", "url", "scheme", "host", "port"]);
  });

  it("holds what the shim looks for in the viewer page", () => {
    for (const id of ["stage", "connection", "authForm", "softKeyboard", "screen"]) {
      expect(valueOf(`viewer.domIds.${id}`)).toBe(id);
    }
    expect(valueOf("viewer.titleSuffix")).toBe(" · TailRemote");
    expect(valueOf("viewer.clientIdStorageKey")).toBe("tailremote.clientId");
  });

  it("holds the document type the hosts serve the viewer page as", () => {
    // shim 은 HTML 문서에서만 돌고, 셸은 shim 이 없는 문서를 Viewer 가 아닌 것으로 본다(docs/ARCHITECTURE.md 7절).
    expect(valueOf("viewer.contentType")).toBe("text/html");
  });

  it("holds what finding and starting the local host relies on (docs/ARCHITECTURE.md section 11)", () => {
    expect(valueOf("localHost.loopbackHost")).toBe("127.0.0.1");
    expect(valueOf("localHost.loopbackPort")).toBe(17581);
    expect(valueOf("localHost.macos.bundleId")).toBe("com.reddawn.tailremote");
    expect(valueOf("localHost.macos.bundleName")).toBe("TailRemote.app");
    expect(valueOf("localHost.macos.executable")).toBe("Contents/MacOS/TailRemote");
    expect(valueOf("localHost.macos.infoPlist")).toMatchObject({ path: "Contents/Info.plist", format: "xml" });
    expect(valueOf("localHost.macos.sessionAssertion")).toBe("Active TailRemote remote desktop session");
    expect(valueOf("localHost.windows.installPath")).toEqual({ folder: "TailRemote", executable: "TailRemote.exe" });
    expect(valueOf("localHost.windows.registry")).toEqual({
      key: "Software\\TailRemote",
      installLocation: "InstallLocation",
      version: "Version",
    });
    expect(valueOf("localHost.windows.serviceName")).toBe("TailRemote");
    expect(valueOf("localHost.windows.adminApprovalCancelled")).toBe("Administrator approval was cancelled");
    expect(valueOf("localHost.cli.start")).toBe("start");
    expect(valueOf("localHost.cli.errorPrefix")).toBe("Error:");
    expect(valueOf("localHost.downloadUrl")).toMatch(/^https:\/\//);
  });

  it("holds what the key settings and file sending rely on (docs/ARCHITECTURE.md section 7)", () => {
    expect(valueOf("viewer.keys.swapPreference")).toBe("tailremote.swapCtrlCmd");
    expect(valueOf("viewer.keys.touchModeClass")).toBe("touch-mode");
    expect(valueOf("viewer.keys.capsLockBit")).toBe(16);
    expect(valueOf("viewer.keys.macControlSpace")).toEqual(["ControlLeft", "Space"]);
    expect(valueOf("viewer.keys.swapRule")).toContain("canSwapCtrlCmd");
    expect(valueOf("viewer.keys.inputSourceUnhandled")).toBeTruthy();
    expect(valueOf("viewer.files.nativePaste")).toContain("clipboardData.files");
    expect(valueOf("viewer.files.dropHandlers")).toEqual(["dragenter", "dragover", "drop"]);
    expect(valueOf("viewer.files.upload")).toEqual({
      path: "/api/files/upload",
      nameHeaders: ["X-Filename", "X-Relative-Path"],
      transferHeaders: ["X-Transfer-Id", "X-Destination"],
    });
    expect(valueOf("viewer.files.clipboardCommit")).toMatchObject({ path: "/api/clipboard", field: "files" });
    expect(valueOf("viewer.files.pasteUpload")).toMatchObject({ destination: "clipboard", stallMs: 10000, commitTimeoutMs: 5000 });
    expect(valueOf("viewer.files.folderUpload")).toEqual({
      entryTypeHeader: "X-Entry-Type",
      entryType: "directory",
      maxConcurrent: 2,
    });
    expect(valueOf("viewer.files.pastedFolder")).toMatchObject({
      signature: ["name", "size", "lastModified"],
      answer: ["status", "responseText"],
    });
  });

  it("names the file transfer script for the upload facts, and only for them", () => {
    const usedByFileTransfer = items.filter((item) => item.usedBy.includes(FILE_TRANSFER)).map((item) => item.id);

    expect(usedByFileTransfer.sort()).toEqual([
      "viewer.files.clipboardCommit",
      "viewer.files.pasteUpload",
      "viewer.files.upload",
    ]);
  });

  it("names the folder script for every fact it leans on", () => {
    const usedByFolderPaste = items.filter((item) => item.usedBy.includes(FOLDER_PASTE)).map((item) => item.id);

    expect(usedByFolderPaste.sort()).toEqual([
      "viewer.files.clipboardCommit",
      "viewer.files.folderUpload",
      "viewer.files.pastedFolder",
      "viewer.files.upload",
    ]);
  });

  it("names the key script wherever it reads an upstream value of its own", () => {
    const usedByKeyRemap = items.filter((item) => item.usedBy.includes(KEY_REMAP)).map((item) => item.id);

    expect(usedByKeyRemap.sort()).toEqual(
      [
        "apiPaths.status",
        "responses.status.platform",
        "viewer.keys.swapPreference",
        "viewer.keys.swapRule",
        "viewer.keys.touchModeClass",
        "viewer.keys.capsLockBit",
        "viewer.keys.macControlSpace",
        "viewer.keys.inputSourceUnhandled",
      ].sort(),
    );
  });

  it("holds the readiness fields of /api/status that the local host check reads", () => {
    for (const field of ["screenRecording", "accessibility", "networkError"]) {
      expect(valueOf(`responses.status.${field}`)).toBe(field);
    }
  });

  it("explains every item and points only at the files of ours that carry the contract", () => {
    for (const item of items) {
      const allowed = [CONTRACT_RS, SHIM, KEY_REMAP, FILE_TRANSFER, FOLDER_PASTE, ...(EXTRA_USED_BY[item.id] ?? [])];

      expect(item.purpose, item.id).toBeTruthy();
      for (const file of item.usedBy) expect(allowed, item.id).toContain(file);
    }
  });

  it("names only files of this repository as usedBy", () => {
    const named = [...new Set(items.flatMap((item) => item.usedBy))];

    const missing = named.filter((file) => !fs.existsSync(fileURLToPath(new URL(file, REPO_ROOT))));

    expect(missing).toEqual([]);
  });

  it("checks all three hosts for every host-side item", () => {
    const hostSide = items.filter(
      (item) => HOST_SIDE_SECTIONS.includes(item.id.split(".")[0]) || HOST_SIDE_ITEMS.includes(item.id),
    );

    expect(hostSide.length).toBeGreaterThan(0);
    expect(hostSide.map((item) => item.id)).toEqual(expect.arrayContaining(HOST_SIDE_ITEMS));
    for (const item of hostSide) {
      const targets = item.where.map((entry) => entry.file ?? entry.dir);
      for (const tree of HOST_TREES) {
        expect(targets.some((target) => target.startsWith(tree)), `${item.id} 에 ${tree} 확인이 없다`).toBe(true);
      }
    }
  });

  it("has every item explained in upstream/CONTRACT.md", () => {
    const document = readRepoFile("upstream/CONTRACT.md");

    const undocumented = items.map((item) => item.id).filter((id) => !document.includes(`\`${id}\``));

    expect(undocumented).toEqual([]);
  });

});

/** 우리 쪽 파일을 읽는다. 아직 없으면(다른 모듈이 만드는 중이면) null. */
function readOptionalRepoFile(relativePath) {
  try {
    return readRepoFile(relativePath);
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
    return null;
  }
}

/**
 * contract.rs 의 `pub const 이름: 타입 = 값;` 에서 값을 읽는다.
 * 문자열, raw 문자열(`r"a\\b"`), 정수(`31_536_000`), 문자열 배열 리터럴만 안다. 상수가 없거나 다른 꼴이면 undefined.
 */
function rustConstant(source, name) {
  // 타입에 `;` 가 들어갈 수 있다(`[&str; 2]`). 값은 `=` 뒤부터 첫 `;` 까지다.
  const match = new RegExp(`\\bconst ${name}\\s*:[^=]+=\\s*([^;]+);`).exec(source);
  if (match === null) return undefined;
  const raw = match[1].trim();
  if (/^[0-9][0-9_]*$/.test(raw)) return Number(raw.replaceAll("_", ""));
  // raw 문자열은 역슬래시를 글자 그대로 담는다.
  const rawString = /^r"([^"]*)"$/.exec(raw);
  if (rawString !== null) return rawString[1];
  if (!/^"[^"\\]*"$/.test(raw) && !/^\[\s*"[^"\\]*"(\s*,\s*"[^"\\]*")*\s*,?\s*\]$/.test(raw)) return undefined;
  return JSON.parse(raw.replace(/,\s*\]$/, "]"));
}

/**
 * shim 이 HTML 문서를 가려내는 정규식(`const HTML_CONTENT_TYPE = /…/i;`)을 원문에서 읽는다. 없으면 undefined.
 */
function shimHtmlContentTypeRule(source) {
  const match = /\bconst HTML_CONTENT_TYPE\s*=\s*\/(.+)\/([a-z]*);/.exec(source);
  return match === null ? undefined : new RegExp(match[1], match[2]);
}

const sorted = (values) => [...values].sort();
const domIdValues = () => items.filter((item) => item.id.startsWith("viewer.domIds.")).map((item) => item.value);

// 계약 값과 같아야 하는 contract.rs 의 상수. 검사 스크립트는 원본만 보므로, 한쪽만 고친 실수는 여기서 잡는다.
const RUST_CONSTANTS = [
  { constant: "TESTED_UPSTREAM", expected: () => contract.testedTag },
  { constant: "TAILNET_PORT", expected: () => valueOf("ports.tailnetHttps") },
  { constant: "DIRECT_DEFAULT_PORT", expected: () => valueOf("ports.directHttpDefault") },
  { constant: "DEVICE_PATH", expected: () => valueOf("apiPaths.device") },
  { constant: "STATUS_PATH", expected: () => valueOf("apiPaths.status") },
  { constant: "PEERS_PATH", expected: () => valueOf("apiPaths.peers") },
  { constant: "PAIRING_PATH_PREFIX", expected: () => valueOf("apiPaths.pairingPrefix") },
  { constant: "SERVICE_NAME", expected: () => valueOf("deviceServiceId") },
  { constant: "AUTH_REQUIRED_STATUS", expected: () => valueOf("directAuth.unauthorized").status },
  { constant: "AUTH_REQUIRED_FIELD", expected: () => valueOf("directAuth.unauthorized").marker },
  { constant: "DIRECT_AUTH_COOKIE_MAX_AGE_SECS", expected: () => valueOf("directAuth.cookieMaxAgeSeconds") },
  { constant: "TOKEN_QUERY_KEY", expected: () => valueOf("directAuth.tokenQueryKey") },
  { constant: "TOKEN_LENGTH", expected: () => valueOf("directAuth.tokenLength") },
  { constant: "TOKEN_ALPHABET", expected: () => valueOf("directAuth.tokenAlphabet") },
  { constant: "MDNS_SERVICE_TYPE", expected: () => valueOf("mdns.serviceType") },
  { constant: "VIEWER_ROOT_PATH", expected: () => valueOf("viewer.paths.root") },
  { constant: "VIEWER_CLIENT_ID_STORAGE_KEY", expected: () => valueOf("viewer.clientIdStorageKey") },
  {
    constant: "DIRECT_AUTH_COOKIE_NAMES",
    expected: () => sorted(new Set(Object.values(valueOf("directAuth.cookieNames")))),
    normalize: sorted,
  },
  { constant: "HOST_OS_NAMES", expected: () => sorted(valueOf("responses.status.platform")), normalize: sorted },
  { constant: "DEVICE_TYPES", expected: () => sorted(valueOf("responses.deviceTypeValues")), normalize: sorted },
  { constant: "SHIM_DOM_IDS", expected: () => sorted(domIdValues()), normalize: sorted },
  // /api/status 의 준비 상태 필드(contract.rs 의 status_fields)
  { constant: "SCREEN_RECORDING", expected: () => valueOf("responses.status.screenRecording") },
  { constant: "ACCESSIBILITY", expected: () => valueOf("responses.status.accessibility") },
  { constant: "NETWORK_ERROR", expected: () => valueOf("responses.status.networkError") },
  // 이 기기의 호스트(contract.rs 의 local_host)
  { constant: "LOOPBACK_HOST", expected: () => valueOf("localHost.loopbackHost") },
  { constant: "LOOPBACK_PORT", expected: () => valueOf("localHost.loopbackPort") },
  { constant: "MACOS_BUNDLE_ID", expected: () => valueOf("localHost.macos.bundleId") },
  { constant: "MACOS_BUNDLE_NAME", expected: () => valueOf("localHost.macos.bundleName") },
  { constant: "MACOS_EXECUTABLE", expected: () => valueOf("localHost.macos.executable") },
  { constant: "MACOS_INFO_PLIST", expected: () => valueOf("localHost.macos.infoPlist").path },
  { constant: "PLIST_BUNDLE_ID_KEY", expected: () => valueOf("localHost.macos.infoPlist").bundleIdKey },
  { constant: "PLIST_VERSION_KEY", expected: () => valueOf("localHost.macos.infoPlist").versionKey },
  { constant: "MACOS_SESSION_ASSERTION", expected: () => valueOf("localHost.macos.sessionAssertion") },
  { constant: "WINDOWS_INSTALL_DIR", expected: () => valueOf("localHost.windows.installPath").folder },
  { constant: "WINDOWS_EXECUTABLE", expected: () => valueOf("localHost.windows.installPath").executable },
  { constant: "WINDOWS_REGISTRY_KEY", expected: () => valueOf("localHost.windows.registry").key },
  { constant: "WINDOWS_REGISTRY_INSTALL_LOCATION", expected: () => valueOf("localHost.windows.registry").installLocation },
  { constant: "WINDOWS_REGISTRY_VERSION", expected: () => valueOf("localHost.windows.registry").version },
  { constant: "WINDOWS_SERVICE_NAME", expected: () => valueOf("localHost.windows.serviceName") },
  { constant: "CLI_START", expected: () => valueOf("localHost.cli.start") },
  { constant: "CLI_ERROR_PREFIX", expected: () => valueOf("localHost.cli.errorPrefix") },
  // core 는 소문자로 바꾼 출력과 견준다.
  {
    constant: "ADMIN_APPROVAL_CANCELLED_HINT",
    expected: () => valueOf("localHost.windows.adminApprovalCancelled").toLowerCase(),
  },
  { constant: "DOWNLOAD_URL", expected: () => valueOf("localHost.downloadUrl") },
];

describe("upstream/contract.json and our own files", () => {
  const rustSource = readOptionalRepoFile(CONTRACT_RS);
  const shimSource = readOptionalRepoFile(SHIM);

  // 상수가 없거나 리터럴이 아니면 비교할 수 없어 건너뛴다(건너뛴 것은 테스트 결과에 보인다). 값이 다르면 실패다.
  it.for(RUST_CONSTANTS)("holds the same value as $constant in contract.rs", ({ constant, expected, normalize }, context) => {
    const actual = rustSource === null ? undefined : rustConstant(rustSource, constant);
    if (actual === undefined) return context.skip();

    expect(normalize ? normalize(actual) : actual, `${CONTRACT_RS} 의 ${constant}`).toEqual(expected());
  });

  it("lists DOM ids that the shim really looks up", (context) => {
    if (shimSource === null) return context.skip();

    const unused = domIdValues().filter((id) => !shimSource.includes(`'${id}'`) && !shimSource.includes(`"${id}"`));

    expect(unused).toEqual([]);
  });

  it("has the shim run in a document of the type the contract names, as the hosts send it", (context) => {
    if (shimSource === null) return context.skip();
    const isHtml = shimHtmlContentTypeRule(shimSource);
    const type = valueOf("viewer.contentType");

    expect(isHtml, "shim 의 HTML_CONTENT_TYPE").toBeInstanceOf(RegExp);
    expect(isHtml.test(type)).toBe(true);
    // 호스트가 보내는 머리말은 글자 집합이 붙은 꼴이다(v2.4.0 의 세 호스트 모두).
    expect(isHtml.test(`${type}; charset=utf-8`)).toBe(true);
  });

  it("has the shim stay out of the document types a host answers with instead of the page", (context) => {
    if (shimSource === null) return context.skip();
    const isHtml = shimHtmlContentTypeRule(shimSource);

    // 호스트의 오류 답(JSON)과 글자뿐인 답. 값이 바뀌어 이런 종류가 되면 Viewer 가 열리지 않는다.
    for (const other of ["application/json", "text/plain", `${valueOf("viewer.contentType")}x`]) {
      expect(isHtml.test(other), other).toBe(false);
    }
  });
});

describe("upstream/contract.json and the key scripts", () => {
  const shimSource = readRepoFile(SHIM);
  const keyRemapSource = readRepoFile(KEY_REMAP);
  const quoted = (value) => `'${value}'`;

  it("has the main shim write the storage key the contract names", () => {
    expect(shimSource).toContain(quoted(valueOf("viewer.keys.swapPreference")));
  });

  it("has the key script use the contract's values and nothing else of the page", () => {
    const [control, space] = valueOf("viewer.keys.macControlSpace");

    for (const value of [
      valueOf("viewer.keys.swapPreference"),
      valueOf("viewer.keys.touchModeClass"),
      valueOf("viewer.domIds.stage"),
      valueOf("apiPaths.status"),
      control,
      space,
    ]) {
      expect(keyRemapSource, value).toContain(quoted(value));
    }
    // 호스트가 Mac 일 때만 돈다. 그 이름은 /api/status 의 platform 값 가운데 하나여야 한다.
    expect(valueOf("responses.status.platform")).toContain("macos");
    expect(keyRemapSource).toContain(quoted("macos"));
    // 페이지의 다른 요소는 찾지 않는다.
    const otherIds = domIdValues().filter((id) => id !== valueOf("viewer.domIds.stage"));
    for (const id of otherIds) expect(keyRemapSource, id).not.toContain(quoted(id));
  });

  it("has the key script decide the swap by the rule the contract pins", () => {
    // 원본의 canSwapCtrlCmd 와 같은 두 정규식이어야 한다(upstream/contract.json 의 viewer.keys.swapRule).
    expect(keyRemapSource).toContain("/iPhone|iPad|iPod|Android/i");
    expect(keyRemapSource).toContain("/Mac/i");
  });
});

describe("upstream/contract.json and the file transfer script", () => {
  const source = readRepoFile(FILE_TRANSFER);
  const quoted = (value) => `'${value}'`;

  it("has the script use the addresses, header names and body field the contract names", () => {
    const upload = valueOf("viewer.files.upload");
    const commit = valueOf("viewer.files.clipboardCommit");

    // 스크립트는 헤더 이름을 소문자로 견준다.
    const headers = [...upload.nameHeaders, ...upload.transferHeaders].map((name) => name.toLowerCase());
    for (const value of [upload.path, commit.path, valueOf("viewer.files.pasteUpload").destination, ...headers]) {
      expect(source, value).toContain(quoted(value));
    }
    expect(source).toContain(quoted(`"${commit.field}"`));
  });

  it("has the script tell a cancellation from the viewer's own timeouts by the contract's times", () => {
    const { stallMs, commitTimeoutMs } = valueOf("viewer.files.pasteUpload");

    expect(source).toContain(`const VIEWER_STALL_MS = ${stallMs};`);
    expect(source).toContain(`const VIEWER_COMMIT_TIMEOUT_MS = ${commitTimeoutMs};`);
  });
});

describe("upstream/contract.json and the folder script", () => {
  const source = readRepoFile(FOLDER_PASTE);

  it("has the script send what the viewer sends for a dropped folder", () => {
    const upload = valueOf("viewer.files.upload");
    const { entryTypeHeader, entryType, maxConcurrent } = valueOf("viewer.files.folderUpload");

    for (const value of [upload.path, ...upload.nameHeaders, ...upload.transferHeaders, entryTypeHeader, entryType]) {
      expect(source, value).toContain(`'${value}'`);
    }
    expect(source).toContain(`const MAX_CONCURRENT_UPLOADS = ${maxConcurrent};`);
  });

  it("has the script fill in only what the viewer reads from an answer", () => {
    for (const field of valueOf("viewer.files.pastedFolder").answer) expect(source, field).toContain(`${field}:`);
  });
});

describe("shimHtmlContentTypeRule", () => {
  it("reads the rule with its flags", () => {
    const rule = shimHtmlContentTypeRule("  const HTML_CONTENT_TYPE = /^text\\/html$/i;\n");

    expect(rule.source).toBe("^text\\/html$");
    expect(rule.flags).toBe("i");
  });

  it("returns undefined when the shim no longer has such a rule", () => {
    expect(shimHtmlContentTypeRule("const OTHER = /x/;")).toBeUndefined();
  });
});

describe("rustConstant", () => {
  const source = [
    'pub const NAME: &str = "tail";',
    "pub const PORT: u16 = 7443;",
    "pub const YEAR: u64 = 31_536_000;",
    'pub const IDS: [&str; 2] = ["a", "b"];',
    'pub const TRAILING: [&str; 2] = [\n    "a",\n    "b",\n];',
    "pub const COMPUTED: u64 = 365 * 24;",
    'pub const OTHER_NAME: &str = "other";',
    'pub const RAW: &str = r"Software\\Name";',
    'pub const WRAPPED: &str =\n        "wrapped";',
  ].join("\n");

  it("reads string, integer and string-array literals", () => {
    expect(rustConstant(source, "NAME")).toBe("tail");
    expect(rustConstant(source, "PORT")).toBe(7443);
    expect(rustConstant(source, "YEAR")).toBe(31536000);
    expect(rustConstant(source, "IDS")).toEqual(["a", "b"]);
    expect(rustConstant(source, "TRAILING")).toEqual(["a", "b"]);
  });

  it("reads a raw string without touching its backslashes", () => {
    expect(rustConstant(source, "RAW")).toBe("Software\\Name");
  });

  it("reads a value that rustfmt moved to the next line", () => {
    expect(rustConstant(source, "WRAPPED")).toBe("wrapped");
  });

  it("returns undefined for a missing constant or one that is not a plain literal", () => {
    expect(rustConstant(source, "MISSING")).toBeUndefined();
    expect(rustConstant(source, "COMPUTED")).toBeUndefined();
  });
});
