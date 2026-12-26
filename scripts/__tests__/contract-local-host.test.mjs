// @vitest-environment node
// 「이 기기의 호스트」(docs/ARCHITECTURE.md 11절) 계약 항목이 원본의 변화를 실제로 잡는지 지키는 테스트.
// 실제 upstream/contract.json 에서 그 항목만 떼어, 모두 만족하는 가짜 원본(fixtures)에 대어 본다.
// 그런 다음 사실을 하나씩 지우거나 바꿔, 그 항목이(그리고 그 항목만) 실패하는지 본다.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, describe, expect, it } from "vitest";

import { EXIT_DRIFT, EXIT_OK, main } from "../check-upstream-contract.mjs";
import { checkContract, collectItems } from "../lib/contract-check.mjs";
import * as upstream from "./fixtures/local-host-upstream.mjs";
import { makeFixtureDir, memoryReader, removeFixtureDir } from "./helpers.mjs";

const CONTRACT_PATH = fileURLToPath(new URL("../../upstream/contract.json", import.meta.url));
const STATUS_READINESS_FIELDS = ["screenRecording", "accessibility", "networkError"];
const BINARY_PLIST_STEP = 'plutil -convert binary1 "$app/Contents/Info.plist"\n';

/** 실제 계약에서 이 기기의 호스트에 관한 항목만 남긴 계약. */
function localHostContract() {
  const contract = JSON.parse(fs.readFileSync(CONTRACT_PATH, "utf8"));
  const status = Object.fromEntries(STATUS_READINESS_FIELDS.map((field) => [field, contract.responses.status[field]]));
  return {
    schemaVersion: contract.schemaVersion,
    repo: contract.repo,
    testedTag: contract.testedTag,
    responses: { status },
    localHost: contract.localHost,
  };
}

/** 파일 안의 글자를 바꾼다. 바꿀 글자가 없으면 테스트가 헛돌지 않게 던진다. */
function swap(file, from, to) {
  return (files) => {
    if (!files[file].includes(from)) throw new Error(`${file} 에 바꿀 글자가 없다: ${from}`);
    return { ...files, [file]: files[file].replace(from, to) };
  };
}

function append(file, text) {
  return (files) => ({ ...files, [file]: files[file] + text });
}

function drop(file) {
  return (files) => Object.fromEntries(Object.entries(files).filter(([name]) => name !== file));
}

const STATUS = "responses.status";
const HOST = "localHost";

// [원본에서 달라진 것, 실패해야 하는 항목(들), 바꾸는 방법]. 확인(where) 한 줄마다 그것만 깨는 경우가 하나씩 있다.
const REMOVED_FACTS = [
  ["macOS status renames screenRecording", `${STATUS}.screenRecording`, swap(upstream.MAC_STATUS, '"screenRecording":', '"screenCapture":')],
  ["Windows status renames screenRecording", `${STATUS}.screenRecording`, swap(upstream.WIN_STATUS, 'set("screenRecording"', 'set("screenCapture"')],
  ["Linux status renames screenRecording", `${STATUS}.screenRecording`, swap(upstream.LINUX_STATUS, '"screenRecording"', '"screenCapture"')],
  ["macOS status renames accessibility", `${STATUS}.accessibility`, swap(upstream.MAC_STATUS, '"accessibility":', '"inputAccess":')],
  ["Windows status renames accessibility", `${STATUS}.accessibility`, swap(upstream.WIN_STATUS, 'set("accessibility"', 'set("inputAccess"')],
  ["Linux status renames accessibility", `${STATUS}.accessibility`, swap(upstream.LINUX_STATUS, '"accessibility"', '"inputAccess"')],
  ["macOS status renames networkError", `${STATUS}.networkError`, swap(upstream.MAC_STATUS, '"networkError":', '"tailnetError":')],
  ["Windows status renames networkError", `${STATUS}.networkError`, swap(upstream.WIN_STATUS, 'set("networkError"', 'set("tailnetError"')],
  ["Linux status renames networkError", `${STATUS}.networkError`, swap(upstream.LINUX_STATUS, '"networkError"', '"tailnetError"')],

  ["macOS host listens on every address", `${HOST}.loopbackHost`, swap(upstream.MAC_SERVER, 'host: "127.0.0.1"', 'host: "0.0.0.0"')],
  ["Windows host listens on every address", `${HOST}.loopbackHost`, swap(upstream.WIN_HOST, 'bind_to_port("127.0.0.1"', 'bind_to_port("0.0.0.0"')],
  ["macOS loopback port changes", `${HOST}.loopbackPort`, swap(upstream.MAC_ACCESS, "17581", "17590")],
  ["macOS server stops using the port constant", `${HOST}.loopbackPort`, swap(upstream.MAC_SERVER, "TSAccess.localPort", "0")],
  ["Windows loopback port changes", `${HOST}.loopbackPort`, swap(upstream.WIN_HOST, "17581", "17590")],

  ["bundle id changes", `${HOST}.macos.bundleId`, swap(upstream.MAC_INFO_PLIST, "com.reddawn.tailremote", "com.example.host")],
  ["build makes a bundle with another name", `${HOST}.macos.bundleName`, swap(upstream.MAC_BUILD_SH, ".build/TailRemote.app", ".build/Host.app")],
  ["release image holds a bundle with another name", `${HOST}.macos.bundleName`, swap(upstream.MAC_RELEASE_SH, "$staging/TailRemote.app", "$staging/Host.app")],
  ["release image loses the /Applications link", `${HOST}.macos.bundleName`, swap(upstream.MAC_RELEASE_SH, 'ln -s /Applications "$staging/Applications"', "")],
  ["source install goes to another folder", `${HOST}.macos.bundleName`, swap(upstream.MAC_INSTALL_SH, "$HOME/Applications/", "$HOME/Apps/")],
  ["build puts the executable elsewhere", `${HOST}.macos.executable`, swap(upstream.MAC_BUILD_SH, '"$app/Contents/MacOS/"', '"$app/Contents/Helpers/"')],
  ["bundle names another executable", `${HOST}.macos.executable`, swap(upstream.MAC_INFO_PLIST, "<string>TailRemote</string>", "<string>Host</string>")],
  ["Info.plist source becomes binary", `${HOST}.macos.infoPlist`, swap(upstream.MAC_INFO_PLIST, "<?xml ", "bplist00 ")],
  ["build stops copying Info.plist as is", `${HOST}.macos.infoPlist`, swap(upstream.MAC_BUILD_SH, "cp Packaging/Info.plist", "render_plist Packaging/Info.plist")],
  ["version key is renamed", `${HOST}.macos.infoPlist`, swap(upstream.MAC_INFO_PLIST, "CFBundleShortVersionString", "CFBundleVersion")],
  ["build converts Info.plist to binary", `${HOST}.macos.infoPlist`, append(upstream.MAC_BUILD_SH, BINARY_PLIST_STEP)],
  ["release converts Info.plist to binary", `${HOST}.macos.infoPlist`, append(upstream.MAC_RELEASE_SH, BINARY_PLIST_STEP)],
  ["session assertion gets another name", `${HOST}.macos.sessionAssertion`, swap(upstream.MAC_POWER, "Active TailRemote remote", "Active remote")],
  ["session assertion is held without a viewer", `${HOST}.macos.sessionAssertion`, swap(upstream.MAC_MEDIA, "!sessions.isEmpty", "true")],
  ["session assertion is not released", `${HOST}.macos.sessionAssertion`, swap(upstream.MAC_POWER, "releaseAssertionOp(displaySleepAssertion)", "")],

  ["Windows install folder is renamed", `${HOST}.windows.installPath`, swap(upstream.WIN_INSTALLER, 'fs::join(pf, L"TailRemote")', 'fs::join(pf, L"Tail Remote")')],
  ["Windows executable is renamed", `${HOST}.windows.installPath`, swap(upstream.WIN_INSTALLER, 'L"TailRemote.exe"', 'L"Host.exe"')],
  ["registry key is renamed", `${HOST}.windows.registry`, swap(upstream.WIN_INSTALLER, "Software\\\\TailRemote", "Software\\\\Other")],
  ["registry InstallLocation is renamed", `${HOST}.windows.registry`, swap(upstream.WIN_INSTALLER, 'L"InstallLocation"', 'L"InstallDir"')],
  ["registry Version is renamed", `${HOST}.windows.registry`, swap(upstream.WIN_INSTALLER, 'L"Version"', 'L"DisplayVersion"')],
  ["Windows service is renamed", `${HOST}.windows.serviceName`, swap(upstream.WIN_SERVICE, 'kServiceName[] = L"TailRemote"', 'kServiceName[] = L"TailRemoteHost"')],
  ["cancelled approval gets another wording", `${HOST}.windows.adminApprovalCancelled`, swap(upstream.WIN_SERVICE, "Administrator approval was cancelled", "Elevation was declined")],
  ["start stops reporting the cancelled approval", `${HOST}.windows.adminApprovalCancelled`, swap(upstream.WIN_CLI_SERVICE, "return fail(", "return quiet(")],

  ["macOS start verb is renamed", `${HOST}.cli.start`, swap(upstream.MAC_CLI, 'case "start":', 'case "up":')],
  ["Windows start verb is renamed", `${HOST}.cli.start`, swap(upstream.WIN_CLI, 'cmd == "start"', 'cmd == "up"')],
  ["macOS failure prefix changes", `${HOST}.cli.errorPrefix`, swap(upstream.MAC_CLI, 'fputs("Error: ", stderr)', 'fputs("Failed: ", stderr)')],
  ["Windows failure goes to stdout", `${HOST}.cli.errorPrefix`, swap(upstream.WIN_CLI, "std::fprintf(stderr,", "std::fprintf(stdout,")],
  ["download page moves", `${HOST}.downloadUrl`, swap(upstream.README_DOC, "releases/latest)", "releases/latest/download/TailRemote-arm64.dmg)")],

  ["Info.plist is gone", [`${HOST}.macos.bundleId`, `${HOST}.macos.executable`, `${HOST}.macos.infoPlist`], drop(upstream.MAC_INFO_PLIST)],
  ["Windows installer sources are gone", [`${HOST}.windows.installPath`, `${HOST}.windows.registry`], drop(upstream.WIN_INSTALLER)],
].map(([fact, breaks, change]) => ({ fact, breaks: [breaks].flat(), change }));

function check(files) {
  return checkContract(localHostContract(), memoryReader(files));
}

const failedIds = (result) => result.items.filter((item) => !item.ok).map((item) => item.id);

/** 실패한 확인을 「항목 id#where 순번」으로 모은다. */
function failedChecks(result) {
  return result.items.flatMap((item) =>
    item.checks.flatMap((entry, index) => (entry.ok ? [] : [`${item.id}#${index}`])),
  );
}

describe("local host items of upstream/contract.json", () => {
  it("pass on an upstream that has every fact", () => {
    const result = check(upstream.localHostUpstreamFiles());

    expect(failedChecks(result)).toEqual([]);
    expect(result.ok).toBe(true);
    expect(result.summary.items).toBe(collectItems(localHostContract()).length);
  });

  it.for(REMOVED_FACTS)("fail when $fact", ({ breaks, change }) => {
    const result = check(change(upstream.localHostUpstreamFiles()));

    expect(result.ok).toBe(false);
    expect(failedIds(result)).toEqual(breaks);
  });

  it("report a conversion to binary plist as something that must not be there", () => {
    const result = check(append(upstream.MAC_BUILD_SH, BINARY_PLIST_STEP)(upstream.localHostUpstreamFiles()));
    const failed = result.items.flatMap((item) => item.checks).filter((entry) => !entry.ok);

    expect(failed).toHaveLength(1);
    expect(failed[0]).toMatchObject({ target: upstream.MAC_BUILD_SH, absent: true, reason: "unexpected-match" });
  });

  it("have a removal case for every item and every where line", () => {
    const everyCheck = collectItems(localHostContract()).flatMap((item) => item.where.map((_, index) => `${item.id}#${index}`));

    const broken = new Set(REMOVED_FACTS.flatMap(({ change }) => failedChecks(check(change(upstream.localHostUpstreamFiles())))));

    expect(everyCheck.filter((key) => !broken.has(key))).toEqual([]);
  });

  it("look only at the macOS and Windows hosts, where a local host exists", () => {
    const targets = (item) => item.where.map((entry) => entry.file ?? entry.dir);
    const items = collectItems({ localHost: localHostContract().localHost });

    for (const item of items) {
      const [, group] = item.id.split(".");
      const wanted = { macos: ["macos/"], windows: ["windows/"], downloadUrl: [] }[group] ?? ["macos/", "windows/"];
      for (const tree of wanted) {
        expect(targets(item).some((target) => target.startsWith(tree)), `${item.id} 에 ${tree} 확인이 없다`).toBe(true);
      }
      expect(targets(item).filter((target) => target.startsWith("linux/")), item.id).toEqual([]);
    }
  });
});

describe("check-upstream-contract with the local host items", () => {
  const fixtureDirs = [];

  function fixture(files) {
    const root = makeFixtureDir(files);
    fixtureDirs.push(root);
    return root;
  }

  function run(upstreamFiles) {
    const contractDir = fixture({ "contract.json": JSON.stringify(localHostContract()) });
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

  it("exits 0 on a checkout that has every fact", () => {
    const result = run(upstream.localHostUpstreamFiles());

    expect(result.stderr).toBe("");
    expect(result.code).toBe(EXIT_OK);
    expect(result.stdout).toContain("[통과] localHost.loopbackPort = 17581");
  });

  it("exits 1 and names the item and our file when the loopback port changes", () => {
    const files = swap(upstream.WIN_HOST, "17581", "17590")(upstream.localHostUpstreamFiles());

    const result = run(files);

    expect(result.code).toBe(EXIT_DRIFT);
    expect(result.stdout).toContain("[실패] localHost.loopbackPort = 17581");
    expect(result.stdout).toContain("우리 쪽 파일: crates/tailpilot-core/src/contract.rs");
    expect(result.stdout).toContain("windows/host/ 아래");
    expect(result.stdout).toContain("[통과] localHost.loopbackHost");
  });

  it("exits 1 when the host program's sources are missing from the checkout", () => {
    const withoutHosts = Object.fromEntries(
      Object.entries(upstream.localHostUpstreamFiles()).filter(([name]) => name === upstream.README_DOC),
    );

    const result = run(withoutHosts);

    expect(result.code).toBe(EXIT_DRIFT);
    expect(result.stdout).toContain("디렉터리가 없다");
    expect(result.stdout).toContain("[통과] localHost.downloadUrl");
  });
});
