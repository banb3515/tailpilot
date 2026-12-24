// @vitest-environment node
import fs from "node:fs";
import path from "node:path";
import { afterEach, describe, expect, it } from "vitest";

import { checkContract } from "../lib/contract-check.mjs";
import { EXIT_ERROR, EXIT_OK, ISSUE_BODY_FILE, ISSUE_TITLE_FILE, main } from "../upstream-watch.mjs";
import {
  makeFixtureDir,
  memoryReader,
  removeFixtureDir,
  sampleContract,
  sampleUpstreamFiles,
} from "./helpers.mjs";

const fixtureDirs = [];

function fixture(files) {
  const root = makeFixtureDir(files);
  fixtureDirs.push(root);
  return root;
}

function contractFile(contract = sampleContract()) {
  return path.join(fixture({ "contract.json": JSON.stringify(contract) }), "contract.json");
}

function run(args, stdin = "") {
  const output = { stdout: "", stderr: "" };
  const io = {
    stdout: (text) => { output.stdout += text; },
    stderr: (text) => { output.stderr += text; },
    readStdin: () => stdin,
  };
  return { code: main(args, io), ...output };
}

afterEach(() => {
  while (fixtureDirs.length > 0) removeFixtureDir(fixtureDirs.pop());
});

describe("upstream-watch tested", () => {
  it("prints the repository and the tested tag as name=value lines", () => {
    const result = run(["tested", "--contract", contractFile()]);

    expect(result.code).toBe(EXIT_OK);
    expect(result.stdout).toBe("repo=example/upstream\ntag=v1.2.3\n");
  });

  it("fails on a malformed contract instead of printing a bad tag", () => {
    const result = run(["tested", "--contract", contractFile({ ...sampleContract(), testedTag: "x\ny=1" })]);

    expect(result.code).toBe(EXIT_ERROR);
    expect(result.stdout).toBe("");
    expect(result.stderr).toContain("testedTag");
  });
});

describe("upstream-watch plan", () => {
  it("reports a newer release read from git ls-remote output", () => {
    const lsRemote = "aaaa\trefs/tags/v1.2.3\nbbbb\trefs/tags/v1.3.0\ncccc\trefs/tags/v2.0.0-beta.1\n";

    const result = run(["plan", "--contract", contractFile()], lsRemote);

    expect(result.code).toBe(EXIT_OK);
    expect(result.stdout).toBe("repo=example/upstream\ntested=v1.2.3\nlatest=v1.3.0\nnewer=true\n");
  });

  it("reports nothing newer when the tested tag is the latest", () => {
    const result = run(["plan", "--contract", contractFile()], "aaaa\trefs/tags/v1.2.3\n");

    expect(result.stdout).toContain("newer=false");
  });

  it("fails when the remote lists no release tag", () => {
    const result = run(["plan", "--contract", contractFile()], "");

    expect(result.code).toBe(EXIT_ERROR);
    expect(result.stderr).toContain("태그");
  });
});

describe("upstream-watch issue", () => {
  function resultFile(upstream) {
    const result = checkContract(sampleContract(), memoryReader(upstream));
    return path.join(fixture({ "result.json": JSON.stringify(result) }), "result.json");
  }

  it("writes the title and the body for a passing check", () => {
    const outDir = path.join(fixture({}), "issue");

    const result = run(["issue", resultFile(sampleUpstreamFiles()), "v1.3.0", outDir, "--run-url", "https://example.com/run/1"]);

    expect(result.code).toBe(EXIT_OK);
    expect(fs.readFileSync(path.join(outDir, ISSUE_TITLE_FILE), "utf8")).toBe("원본 v1.3.0 계약 검사: 통과\n");
    const body = fs.readFileSync(path.join(outDir, ISSUE_BODY_FILE), "utf8");
    expect(body).toContain("https://example.com/run/1");
    expect(body).toContain('"testedTag": "v1.3.0"');
    expect(result.stdout).toContain("ok=true");
  });

  it("writes a failing title when the check found drift", () => {
    const outDir = path.join(fixture({}), "issue");
    const drifted = { ...sampleUpstreamFiles(), "web/index.html": "<main></main>" };

    const result = run(["issue", resultFile(drifted), "v1.3.0", outDir]);

    expect(result.code).toBe(EXIT_OK);
    expect(fs.readFileSync(path.join(outDir, ISSUE_TITLE_FILE), "utf8")).toBe("원본 v1.3.0 계약 검사: 실패\n");
    expect(result.stdout).toContain("ok=false");
  });

  it("refuses a tag that is not a plain release tag", () => {
    const outDir = path.join(fixture({}), "issue");

    const result = run(["issue", resultFile(sampleUpstreamFiles()), "main", outDir]);

    expect(result.code).toBe(EXIT_ERROR);
    expect(fs.existsSync(outDir)).toBe(false);
  });

  it("fails when the result file is not a check result", () => {
    const notResult = path.join(fixture({ "x.json": "{}" }), "x.json");

    expect(run(["issue", notResult, "v1.3.0", path.join(fixture({}), "issue")]).code).toBe(EXIT_ERROR);
  });
});

describe("upstream-watch usage", () => {
  it("fails without a command", () => {
    const result = run([]);

    expect(result.code).toBe(EXIT_ERROR);
    expect(result.stderr).toContain("사용법");
  });

  it("fails on an unknown command", () => {
    expect(run(["deploy"]).code).toBe(EXIT_ERROR);
  });

  it("prints usage for --help", () => {
    const result = run(["--help"]);

    expect(result.code).toBe(EXIT_OK);
    expect(result.stdout).toContain("사용법");
  });
});
