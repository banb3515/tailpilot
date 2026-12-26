// @vitest-environment node
// 「호스트가 Viewer 페이지를 text/html 로 내려준다」는 계약 항목(viewer.contentType)이 원본의 변화를 실제로 잡는지 지키는 테스트.
// shim 은 HTML 문서에서만 돌고, 셸은 shim 이 없는 문서를 Viewer 가 아닌 것으로 보고 열기를 실패로 끝낸다
// (docs/ARCHITECTURE.md 7절). 그래서 호스트가 종류를 바꾸면 Viewer 가 열리지 않는다.
// 실제 upstream/contract.json 에서 그 항목만 떼어, 모두 만족하는 가짜 원본에 대어 본 다음 사실을 하나씩 바꿔 본다.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, describe, expect, it } from "vitest";

import { EXIT_DRIFT, EXIT_OK, main } from "../check-upstream-contract.mjs";
import { checkContract, collectItems } from "../lib/contract-check.mjs";
import { makeFixtureDir, memoryReader, removeFixtureDir } from "./helpers.mjs";

const CONTRACT_PATH = fileURLToPath(new URL("../../upstream/contract.json", import.meta.url));
const ITEM_ID = "viewer.contentType";

// 원본 소스를 옮겨 온 것이 아니다. 계약이 찾는 글자만 담아 새로 쓴 가장 작은 파일들이다.
const MAC_SERVER = "macos/Sources/TailRemote/Server.swift";
const WIN_ROUTES = "windows/host/HostRoutes.cpp";
const LINUX_STATUS = "linux/src/host/tr_host_status.c";
const HTML = "text/html; charset=utf-8";

const lines = (...rows) => `${rows.join("\n")}\n`;

function viewerPageUpstreamFiles() {
  return {
    [MAC_SERVER]: lines(
      "private static func staticResource(for path: String) -> (file: String, mime: String)? {",
      '    if path == "/" || path.hasPrefix("/display/") {',
      `        return ("index.html", "${HTML}")`,
      "    }",
      "    return nil",
      "}",
    ),
    [WIN_ROUTES]: lines(
      "auto serveIndexHtml = [&](const Request& r, Response& res) {",
      '    if (allowInline && r.method == "GET") {',
      `        res.set_content(std::move(html), "${HTML}");`,
      "        return;",
      "    }",
      `    if (!res.file(fs::join(web, L"index.html"), "${HTML}")) res.status = 404;`,
      "};",
    ),
    [LINUX_STATUS]: lines(
      "void tr_host_handle_index_html(tr_host_t *host, tailhttp_conn_t *conn) {",
      `    if (tailhttp_send_file(conn, idx_path, "${HTML}", hdr_buf) != 0) return;`,
      `    tailhttp_send_bytes(conn, 200, "${HTML}", out, total, hdr_buf);`,
      "}",
    ),
  };
}

/** 실제 계약에서 Viewer 페이지의 종류 항목만 남긴 계약. */
function viewerPageContract() {
  const contract = JSON.parse(fs.readFileSync(CONTRACT_PATH, "utf8"));
  return {
    schemaVersion: contract.schemaVersion,
    repo: contract.repo,
    testedTag: contract.testedTag,
    viewer: { contentType: contract.viewer.contentType },
  };
}

/** 파일 안의 글자를 바꾼다. 바꿀 글자가 없으면 테스트가 헛돌지 않게 던진다. */
function swap(file, from, to) {
  return (files) => {
    if (!files[file].includes(from)) throw new Error(`${file} 에 바꿀 글자가 없다: ${from}`);
    return { ...files, [file]: files[file].replace(from, to) };
  };
}

function drop(file) {
  return (files) => Object.fromEntries(Object.entries(files).filter(([name]) => name !== file));
}

// [원본에서 달라진 것, 바꾸는 방법]. 확인(where) 한 줄마다 그것만 깨는 경우가 하나씩 있다.
const REMOVED_FACTS = [
  ["macOS serves the page as JSON", swap(MAC_SERVER, `("index.html", "${HTML}")`, '("index.html", "application/json")')],
  ["macOS serves the page as plain text", swap(MAC_SERVER, `("index.html", "${HTML}")`, '("index.html", "text/plain")')],
  ["Windows serves the inlined page as another type", swap(WIN_ROUTES, `std::move(html), "${HTML}"`, 'std::move(html), "application/octet-stream"')],
  ["Windows serves the page file as another type", swap(WIN_ROUTES, `L"index.html"), "${HTML}"`, 'L"index.html"), "text/plain"')],
  ["Linux serves the page file as another type", swap(LINUX_STATUS, `idx_path, "${HTML}"`, 'idx_path, "text/plain"')],
  ["Linux serves the inlined page as another type", swap(LINUX_STATUS, `200, "${HTML}", out`, '200, "application/json", out')],
  ["a type that only starts like HTML is served", swap(MAC_SERVER, `"${HTML}"`, '"text/htmlx"')],
  ["the macOS host sources are gone", drop(MAC_SERVER)],
  ["the Windows host sources are gone", drop(WIN_ROUTES)],
  ["the Linux host sources are gone", drop(LINUX_STATUS)],
].map(([fact, change]) => ({ fact, change }));

// 종류는 그대로이고 적는 꼴만 달라진 것. 문서의 종류(document.contentType)는 같으므로 통과해야 한다.
const SAME_TYPE = [
  ["a host drops the charset", swap(MAC_SERVER, `"${HTML}"`, '"text/html"')],
  ["a host writes the charset without a space", swap(LINUX_STATUS, `idx_path, "${HTML}"`, 'idx_path, "text/html;charset=utf-8"')],
].map(([fact, change]) => ({ fact, change }));

function check(files) {
  return checkContract(viewerPageContract(), memoryReader(files));
}

/** 실패한 확인을 「항목 id#where 순번」으로 모은다. */
function failedChecks(result) {
  return result.items.flatMap((item) => item.checks.flatMap((entry, index) => (entry.ok ? [] : [`${item.id}#${index}`])));
}

describe("the viewer page content type item of upstream/contract.json", () => {
  it("passes on an upstream whose three hosts serve the page as text/html", () => {
    const result = check(viewerPageUpstreamFiles());

    expect(failedChecks(result)).toEqual([]);
    expect(result.ok).toBe(true);
    expect(result.items.map((item) => item.id)).toEqual([ITEM_ID]);
  });

  it.for(REMOVED_FACTS)("fails when $fact", ({ change }) => {
    const result = check(change(viewerPageUpstreamFiles()));

    expect(result.ok).toBe(false);
    expect(result.items.filter((item) => !item.ok).map((item) => item.id)).toEqual([ITEM_ID]);
  });

  it.for(SAME_TYPE)("still passes when $fact", ({ change }) => {
    const result = check(change(viewerPageUpstreamFiles()));

    expect(failedChecks(result)).toEqual([]);
  });

  it("has a removal case for every where line", () => {
    const everyCheck = collectItems(viewerPageContract()).flatMap((item) => item.where.map((_, index) => `${item.id}#${index}`));

    const broken = new Set(REMOVED_FACTS.flatMap(({ change }) => failedChecks(check(change(viewerPageUpstreamFiles())))));

    expect(everyCheck.length).toBeGreaterThan(0);
    expect(everyCheck.filter((key) => !broken.has(key))).toEqual([]);
  });

  it("looks at each of the three hosts, and at both ways Windows and Linux send the page", () => {
    const [item] = collectItems(viewerPageContract());
    const countIn = (tree) => item.where.filter((entry) => (entry.file ?? entry.dir).startsWith(tree)).length;

    expect(countIn("macos/")).toBeGreaterThanOrEqual(1);
    expect(countIn("windows/")).toBeGreaterThanOrEqual(2);
    expect(countIn("linux/")).toBeGreaterThanOrEqual(2);
    expect(item.usedBy).toEqual(["shim/viewer-shim.js"]);
  });
});

describe("check-upstream-contract with the viewer page content type item", () => {
  const fixtureDirs = [];

  function fixture(files) {
    const root = makeFixtureDir(files);
    fixtureDirs.push(root);
    return root;
  }

  function run(upstreamFiles) {
    const contractDir = fixture({ "contract.json": JSON.stringify(viewerPageContract()) });
    const output = { stdout: "", stderr: "" };
    const io = {
      stdout: (text) => { output.stdout += text; },
      stderr: (text) => { output.stderr += text; },
    };
    const code = main([fixture(upstreamFiles), "--contract", path.join(contractDir, "contract.json")], io);
    return { code, ...output };
  }

  afterEach(() => {
    while (fixtureDirs.length > 0) removeFixtureDir(fixtureDirs.pop());
  });

  it("exits 0 on a checkout whose hosts serve the page as text/html", () => {
    const result = run(viewerPageUpstreamFiles());

    expect(result.stderr).toBe("");
    expect(result.code).toBe(EXIT_OK);
    expect(result.stdout).toContain(`[통과] ${ITEM_ID} = "text/html"`);
  });

  it("exits 1 and names the item, the shim and the host when one host changes the type", () => {
    const files = swap(LINUX_STATUS, `200, "${HTML}", out`, '200, "application/json", out')(viewerPageUpstreamFiles());

    const result = run(files);

    expect(result.code).toBe(EXIT_DRIFT);
    expect(result.stdout).toContain(`[실패] ${ITEM_ID} = "text/html"`);
    expect(result.stdout).toContain("우리 쪽 파일: shim/viewer-shim.js");
    expect(result.stdout).toContain("linux/src/ 아래");
  });
});
