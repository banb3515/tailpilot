// @vitest-environment node
import { describe, expect, it } from "vitest";

import { checkContract } from "../lib/contract-check.mjs";
import { formatReport, formatSummary, formatValue } from "../lib/contract-report.mjs";
import { memoryReader, sampleContract, sampleUpstreamFiles } from "./helpers.mjs";

describe("formatValue", () => {
  it("prints values as compact JSON", () => {
    expect(formatValue(7443)).toBe("7443");
    expect(formatValue(["a", "b"])).toBe('["a","b"]');
  });

  it("shortens long values", () => {
    const text = formatValue("x".repeat(200));

    expect(text.length).toBeLessThanOrEqual(80);
    expect(text.endsWith("…")).toBe(true);
  });
});

describe("formatSummary", () => {
  it("counts items and checks", () => {
    const summary = { items: 4, passed: 3, failed: 1, checks: 5, checksFailed: 2 };

    expect(formatSummary(summary)).toBe("통과 3 / 실패 1 (항목 4개, 확인 5건 중 2건 실패)");
  });
});

describe("formatReport", () => {
  it("names the repository, the tested tag and the checkout", () => {
    const result = checkContract(sampleContract(), memoryReader(sampleUpstreamFiles()));

    const report = formatReport(result, { checkout: "../upstream" });

    expect(report).toContain("원본 계약 검사: example/upstream (검증한 태그 v1.2.3)");
    expect(report).toContain("대상 체크아웃: ../upstream");
  });

  it("lists failed items before passed ones", () => {
    const files = { ...sampleUpstreamFiles(), "web/index.html": "<main></main>" };
    const result = checkContract(sampleContract(), memoryReader(files));

    const report = formatReport(result);

    expect(report.indexOf("[실패] viewer.domIds.stage")).toBeGreaterThan(-1);
    expect(report.indexOf("[실패] viewer.domIds.stage")).toBeLessThan(report.indexOf("[통과] ports.tailnetHttps"));
  });

  it("shows the file that matched a directory check", () => {
    const result = checkContract(sampleContract(), memoryReader(sampleUpstreamFiles()));

    expect(formatReport(result)).toContain("host/ 아래: 정규식 /remotePort\\s*=\\s*7443/ (host/Access.swift)");
  });

  it("says where a moved literal can still be found", () => {
    const files = { ...sampleUpstreamFiles(), "web/index.html": "<main></main>", "web/shell.html": '<div id="stage">' };
    const result = checkContract(sampleContract(), memoryReader(files));

    const report = formatReport(result);

    expect(report).toContain("web/index.html: 문자열 「id=\"stage\"」 — 찾지 못했다");
    expect(report).toContain("다른 파일에는 있다: web/shell.html");
  });

  it("names the offending file when something that must stay absent appears", () => {
    const files = { ...sampleUpstreamFiles(), "web/guard.js": "if (!event.isTrusted) return;" };
    const result = checkContract(sampleContract(), memoryReader(files));

    const report = formatReport(result);

    expect(report).toContain("문자열 「isTrusted」 (없어야 한다) — 없어야 하는데 있다");
    expect(report).toContain("나온 곳: web/guard.js");
  });

  it("explains a missing file and a missing directory in words", () => {
    const result = checkContract(sampleContract(), memoryReader({ "web/input.js": "stage.addEventListener('keydown', k);" }));

    const report = formatReport(result);

    expect(report).toContain("파일이 없다");
    expect(report).toContain("디렉터리가 없다");
  });
});
