// @vitest-environment node
// 실제 upstream/contract.json 을 지키는 테스트. 검사 스크립트는 where 만 보므로 value 는 여기서 붙잡는다:
// 설계 문서 4절의 값과 같은지, 그리고 우리 쪽 파일(contract.rs, shim)이 같은 값을 쓰는지.
import fs from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

import { collectItems, validateContract } from "../lib/contract-check.mjs";

const REPO_ROOT = new URL("../../", import.meta.url);
const CONTRACT_RS = "crates/tailpilot-core/src/contract.rs";
const SHIM = "shim/viewer-shim.js";
const HOST_TREES = ["macos/", "windows/", "linux/"];
// 호스트가 내려주는 값이라 세 호스트 소스를 모두 봐야 하는 묶음.
const HOST_SIDE_SECTIONS = ["ports", "addresses", "apiPaths", "deviceServiceId", "responses", "directAuth", "mdns"];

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

  it("explains every item and points only at the two files of ours that carry the contract", () => {
    for (const item of items) {
      expect(item.purpose, item.id).toBeTruthy();
      for (const file of item.usedBy) expect([CONTRACT_RS, SHIM], item.id).toContain(file);
    }
  });

  it("checks all three hosts for every host-side item", () => {
    const hostSide = items.filter((item) => HOST_SIDE_SECTIONS.includes(item.id.split(".")[0]));

    expect(hostSide.length).toBeGreaterThan(0);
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
 * 문자열, 정수(`31_536_000`), 문자열 배열 리터럴만 안다. 상수가 없거나 다른 꼴이면 undefined.
 */
function rustConstant(source, name) {
  // 타입에 `;` 가 들어갈 수 있다(`[&str; 2]`). 값은 `=` 뒤부터 첫 `;` 까지다.
  const match = new RegExp(`\\bconst ${name}\\s*:[^=]+=\\s*([^;]+);`).exec(source);
  if (match === null) return undefined;
  const raw = match[1].trim();
  if (/^[0-9][0-9_]*$/.test(raw)) return Number(raw.replaceAll("_", ""));
  if (!/^"[^"\\]*"$/.test(raw) && !/^\[\s*"[^"\\]*"(\s*,\s*"[^"\\]*")*\s*,?\s*\]$/.test(raw)) return undefined;
  return JSON.parse(raw.replace(/,\s*\]$/, "]"));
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
  ].join("\n");

  it("reads string, integer and string-array literals", () => {
    expect(rustConstant(source, "NAME")).toBe("tail");
    expect(rustConstant(source, "PORT")).toBe(7443);
    expect(rustConstant(source, "YEAR")).toBe(31536000);
    expect(rustConstant(source, "IDS")).toEqual(["a", "b"]);
    expect(rustConstant(source, "TRAILING")).toEqual(["a", "b"]);
  });

  it("returns undefined for a missing constant or one that is not a plain literal", () => {
    expect(rustConstant(source, "MISSING")).toBeUndefined();
    expect(rustConstant(source, "COMPUTED")).toBeUndefined();
  });
});
