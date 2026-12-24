// @vitest-environment node
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, describe, expect, it } from "vitest";

import { EXIT_DRIFT, EXIT_OK, EXIT_USAGE, main } from "../check-upstream-contract.mjs";
import { makeFixtureDir, removeFixtureDir, sampleContract, sampleUpstreamFiles } from "./helpers.mjs";

const SCRIPT_PATH = fileURLToPath(new URL("../check-upstream-contract.mjs", import.meta.url));
const fixtureDirs = [];

function fixture(files) {
  const root = makeFixtureDir(files);
  fixtureDirs.push(root);
  return root;
}

/** 계약 파일과 원본 체크아웃을 임시 디렉터리에 만든다. */
function setup({ contract = sampleContract(), upstream = sampleUpstreamFiles() } = {}) {
  const contractDir = fixture({ "contract.json": JSON.stringify(contract) });
  return { contractPath: path.join(contractDir, "contract.json"), checkout: fixture(upstream) };
}

function run(args) {
  const output = { stdout: "", stderr: "" };
  const io = {
    stdout: (text) => { output.stdout += text; },
    stderr: (text) => { output.stderr += text; },
  };
  return { code: main(args, io), ...output };
}

afterEach(() => {
  while (fixtureDirs.length > 0) removeFixtureDir(fixtureDirs.pop());
});

describe("check-upstream-contract main", () => {
  it("exits 0 and prints a Korean report when everything holds", () => {
    const { contractPath, checkout } = setup();

    const result = run([checkout, "--contract", contractPath]);

    expect(result.code).toBe(EXIT_OK);
    expect(result.stdout).toContain("통과 4 / 실패 0");
    expect(result.stdout).toContain("[통과] ports.tailnetHttps");
    expect(result.stdout).toContain("결과: 통과");
    expect(result.stderr).toBe("");
  });

  it("exits 1 and names the file and the expected literal on drift", () => {
    const upstream = { ...sampleUpstreamFiles(), "web/index.html": "<main></main>" };
    const { contractPath, checkout } = setup({ upstream });

    const result = run([checkout, "--contract", contractPath]);

    expect(result.code).toBe(EXIT_DRIFT);
    expect(result.stdout).toContain("[실패] viewer.domIds.stage");
    expect(result.stdout).toContain("web/index.html");
    expect(result.stdout).toContain('id="stage"');
    expect(result.stdout).toContain("shim/viewer-shim.js");
    expect(result.stdout).toContain("결과: 실패");
  });

  it("prints machine-readable JSON with --json", () => {
    const upstream = { ...sampleUpstreamFiles(), "web/index.html": "<main></main>" };
    const { contractPath, checkout } = setup({ upstream });

    const result = run([checkout, "--json", "--contract", contractPath]);
    const report = JSON.parse(result.stdout);

    expect(result.code).toBe(EXIT_DRIFT);
    expect(report.ok).toBe(false);
    expect(report.testedTag).toBe("v1.2.3");
    expect(report.summary).toMatchObject({ items: 4, passed: 3, failed: 1 });
    expect(report.items.find((item) => item.id === "viewer.domIds.stage").checks[0]).toMatchObject({
      target: "web/index.html",
      expected: 'id="stage"',
      reason: "not-found",
    });
  });

  it("accepts the flags before the path", () => {
    const { contractPath, checkout } = setup();

    expect(run(["--json", "--contract", contractPath, checkout]).code).toBe(EXIT_OK);
  });

  it("exits 2 with usage when the checkout path is missing", () => {
    const result = run([]);

    expect(result.code).toBe(EXIT_USAGE);
    expect(result.stderr).toContain("사용법");
    expect(result.stdout).toBe("");
  });

  it("exits 2 on an unknown option", () => {
    const { contractPath, checkout } = setup();

    const result = run([checkout, "--contract", contractPath, "--verbose"]);

    expect(result.code).toBe(EXIT_USAGE);
    expect(result.stderr).toContain("--verbose");
  });

  it("exits 2 when the checkout is not a directory", () => {
    const { contractPath, checkout } = setup();

    const result = run([path.join(checkout, "does-not-exist"), "--contract", contractPath]);

    expect(result.code).toBe(EXIT_USAGE);
    expect(result.stderr).toContain("디렉터리");
  });

  it("exits 2 when the contract file cannot be read", () => {
    const { checkout } = setup();

    const result = run([checkout, "--contract", path.join(checkout, "no-contract.json")]);

    expect(result.code).toBe(EXIT_USAGE);
    expect(result.stderr).toContain("no-contract.json");
  });

  it("exits 2 when the contract file is not valid JSON", () => {
    const { checkout } = setup();
    const broken = path.join(fixture({ "contract.json": "{ not json" }), "contract.json");

    expect(run([checkout, "--contract", broken]).code).toBe(EXIT_USAGE);
  });

  it("exits 2 and lists the problems when the contract is malformed", () => {
    const contract = { ...sampleContract(), testedTag: "latest" };
    const { contractPath, checkout } = setup({ contract });

    const result = run([checkout, "--contract", contractPath]);

    expect(result.code).toBe(EXIT_USAGE);
    expect(result.stderr).toContain("testedTag");
  });

  it("prints usage and exits 0 for --help", () => {
    const result = run(["--help"]);

    expect(result.code).toBe(EXIT_OK);
    expect(result.stdout).toContain("사용법");
  });

  it("keeps stdout valid JSON with --json when the check cannot run", () => {
    const { contractPath, checkout } = setup();
    const missing = path.join(checkout, "does-not-exist");

    const result = run([missing, "--json", "--contract", contractPath]);
    const report = JSON.parse(result.stdout);

    expect(result.code).toBe(EXIT_USAGE);
    expect(report.ok).toBe(false);
    expect(report.error.kind).toBe("input");
    expect(report.error.message).toContain("does-not-exist");
    expect(report).not.toHaveProperty("items");
    expect(result.stderr).toContain("does-not-exist");
  });

  it("reports a usage mistake as JSON too when --json is given", () => {
    const result = run(["--json", "--verbose"]);
    const report = JSON.parse(result.stdout);

    expect(result.code).toBe(EXIT_USAGE);
    expect(report).toMatchObject({ ok: false, error: { kind: "usage" } });
    expect(report.error.message).toContain("--verbose");
  });

  it("reads a checkout whose path has spaces and non-ASCII letters", () => {
    const { contractPath } = setup();
    const parent = fixture({});
    const checkout = path.join(parent, "원본 체크아웃 (사본)");
    fs.mkdirSync(checkout);
    for (const [relativePath, content] of Object.entries(sampleUpstreamFiles())) {
      const target = path.join(checkout, ...relativePath.split("/"));
      fs.mkdirSync(path.dirname(target), { recursive: true });
      fs.writeFileSync(target, content);
    }

    expect(run([checkout, "--contract", contractPath]).code).toBe(EXIT_OK);
  });
});

describe("check-upstream-contract as a process", () => {
  it("returns the drift exit code to the shell", () => {
    const upstream = { ...sampleUpstreamFiles(), "host/Access.swift": "static let remotePort = 8443\n" };
    const { contractPath, checkout } = setup({ upstream });

    const child = spawnSync(process.execPath, [SCRIPT_PATH, checkout, "--contract", contractPath], {
      encoding: "utf8",
    });

    expect(child.status).toBe(EXIT_DRIFT);
    expect(child.stdout).toContain("[실패] ports.tailnetHttps");
  });

  it("uses upstream/contract.json of this repository by default", () => {
    const checkout = fixture({ "README.md": "empty checkout" });

    const child = spawnSync(process.execPath, [SCRIPT_PATH, checkout, "--json"], { encoding: "utf8" });
    const report = JSON.parse(child.stdout);
    const contract = JSON.parse(
      fs.readFileSync(fileURLToPath(new URL("../../upstream/contract.json", import.meta.url)), "utf8"),
    );

    expect(child.status).toBe(EXIT_DRIFT);
    expect(report.testedTag).toBe(contract.testedTag);
    expect(report.summary.passed).toBe(0);
  });
});
