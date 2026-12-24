// 테스트용 도우미: 임시 원본 체크아웃과 작은 계약을 만든다.
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

/** 상대 경로 → 내용 맵으로 임시 디렉터리를 만든다. 지우는 것은 호출한 쪽 책임이다. */
export function makeFixtureDir(files) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "tailpilot-contract-"));
  for (const [relativePath, content] of Object.entries(files)) {
    const absolutePath = path.join(root, ...relativePath.split("/"));
    fs.mkdirSync(path.dirname(absolutePath), { recursive: true });
    fs.writeFileSync(absolutePath, content);
  }
  return root;
}

export function removeFixtureDir(root) {
  fs.rmSync(root, { recursive: true, force: true });
}

/** 파일 시스템 없이 쓰는 reader. 키는 체크아웃 기준 상대 경로다. */
export function memoryReader(files) {
  const paths = Object.keys(files).sort();
  return {
    readFile: (file) => (Object.hasOwn(files, file) ? files[file] : null),
    listFiles: (dir) => {
      if (dir === ".") return paths;
      const inside = paths.filter((candidate) => candidate.startsWith(`${dir}/`));
      return inside.length > 0 ? inside : null;
    },
  };
}

/** 검사 로직 테스트에 쓰는 가장 작은 정상 계약. */
export function sampleContract() {
  return {
    schemaVersion: 1,
    repo: "example/upstream",
    testedTag: "v1.2.3",
    ports: {
      tailnetHttps: {
        value: 7443,
        purpose: "Tailscale 모드 포트",
        usedBy: ["crates/tailpilot-core/src/contract.rs"],
        where: [{ dir: "host", pattern: "remotePort\\s*=\\s*7443" }],
      },
    },
    deviceServiceId: {
      value: "tailremote",
      usedBy: ["crates/tailpilot-core/src/contract.rs"],
      where: [{ dir: "host", literal: '"service": "tailremote"' }],
    },
    viewer: {
      domIds: {
        stage: {
          value: "stage",
          usedBy: ["shim/viewer-shim.js"],
          where: [{ file: "web/index.html", literal: 'id="stage"' }],
        },
      },
      keyEvents: {
        value: ["keydown"],
        usedBy: ["shim/viewer-shim.js"],
        where: [
          { dir: "web", literal: "addEventListener('keydown'" },
          { dir: "web", literal: "isTrusted", absent: true },
        ],
      },
    },
  };
}

/** sampleContract() 를 모두 만족하는 원본 파일들. */
export function sampleUpstreamFiles() {
  return {
    "host/Access.swift": "static let remotePort = 7443\n",
    "host/Routes.swift": 'return ["service": "tailremote", "name": deviceName]\n',
    "web/index.html": '<main><div id="stage" tabindex="0"></div></main>\n',
    "web/input.js": "stage.addEventListener('keydown', hardwareKey);\n",
  };
}
