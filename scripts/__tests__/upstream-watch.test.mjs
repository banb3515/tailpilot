// @vitest-environment node
import { describe, expect, it } from "vitest";

import { checkContract } from "../lib/contract-check.mjs";
import {
  MAX_ISSUE_BODY_BYTES,
  compareReleaseTags,
  issueTitle,
  newestReleaseTag,
  parseTagRefs,
  planWatch,
  renderIssueBody,
} from "../lib/upstream-watch.mjs";
import { memoryReader, sampleContract, sampleUpstreamFiles } from "./helpers.mjs";

const LS_REMOTE = [
  "1111111111111111111111111111111111111111\trefs/tags/v2.3.2",
  "2222222222222222222222222222222222222222\trefs/tags/v2.10.0",
  "3333333333333333333333333333333333333333\trefs/tags/v2.9.1",
  "4444444444444444444444444444444444444444\trefs/tags/v2.9.1^{}",
  "5555555555555555555555555555555555555555\trefs/tags/v3.0.0-rc1",
  "6666666666666666666666666666666666666666\trefs/tags/nightly",
  "7777777777777777777777777777777777777777\trefs/heads/main",
  "",
].join("\n");

describe("parseTagRefs", () => {
  it("returns tag names and drops peeled refs and branches", () => {
    expect(parseTagRefs(LS_REMOTE)).toEqual(["v2.3.2", "v2.10.0", "v2.9.1", "v3.0.0-rc1", "nightly"]);
  });

  it("returns nothing for empty output", () => {
    expect(parseTagRefs("")).toEqual([]);
  });
});

describe("compareReleaseTags", () => {
  it("orders by number, not by text", () => {
    expect(compareReleaseTags("v2.10.0", "v2.9.1")).toBeGreaterThan(0);
    expect(compareReleaseTags("v2.4.0", "v2.4.1")).toBeLessThan(0);
    expect(compareReleaseTags("v2.4.0", "v2.4.0")).toBe(0);
  });

  it("refuses tags that are not plain releases", () => {
    expect(() => compareReleaseTags("v2.4.0", "v3.0.0-rc1")).toThrow(/v3\.0\.0-rc1/);
  });

  it("compares a tag without the v prefix by its numbers", () => {
    expect(compareReleaseTags("2.5.0", "v2.4.0")).toBeGreaterThan(0);
    expect(compareReleaseTags("2.4.0", "v2.4.0")).toBe(0);
  });

  it("refuses tags with a different number of parts or trailing text", () => {
    for (const tag of ["v2.5", "v2.5.0.1", "v2.5.0\n", "V2.5.0", "release-2.5.0"]) {
      expect(() => compareReleaseTags(tag, "v2.4.0"), tag).toThrow();
    }
  });
});

describe("newestReleaseTag", () => {
  it("picks the highest release and ignores pre-releases and other tags", () => {
    expect(newestReleaseTag(parseTagRefs(LS_REMOTE))).toBe("v2.10.0");
  });

  it("still sees a newer release when upstream drops the v prefix, and keeps the tag as written", () => {
    expect(newestReleaseTag(["v2.4.0", "2.5.0", "v2.3.2"])).toBe("2.5.0");
  });

  it("returns null when there is no release tag", () => {
    expect(newestReleaseTag(["nightly", "v1.0.0-beta.1"])).toBeNull();
  });
});

describe("planWatch", () => {
  it("flags a newer upstream release", () => {
    expect(planWatch({ testedTag: "v2.4.0", lsRemoteOutput: LS_REMOTE })).toEqual({
      tested: "v2.4.0",
      latest: "v2.10.0",
      newer: true,
    });
  });

  it("does not flag the tested tag itself or an older one", () => {
    expect(planWatch({ testedTag: "v2.10.0", lsRemoteOutput: LS_REMOTE }).newer).toBe(false);
    expect(planWatch({ testedTag: "v3.1.0", lsRemoteOutput: LS_REMOTE }).newer).toBe(false);
  });

  it("throws when upstream has no release tag at all", () => {
    expect(() => planWatch({ testedTag: "v2.4.0", lsRemoteOutput: "" })).toThrow(/태그/);
  });
});

describe("issueTitle", () => {
  it("follows the fixed title format", () => {
    expect(issueTitle("v2.5.0", true)).toBe("원본 v2.5.0 계약 검사: 통과");
    expect(issueTitle("v2.5.0", false)).toBe("원본 v2.5.0 계약 검사: 실패");
  });

  it("refuses a tag that could inject text into the title", () => {
    expect(() => issueTitle("v2.5.0\n@someone", true)).toThrow();
  });
});

describe("renderIssueBody", () => {
  const passing = checkContract(sampleContract(), memoryReader(sampleUpstreamFiles()));
  const failing = checkContract(
    sampleContract(),
    memoryReader({ ...sampleUpstreamFiles(), "web/index.html": "<main></main>" }),
  );

  it("lists every item and tells to bump the tag when the check passes", () => {
    const body = renderIssueBody({ tag: "v1.3.0", result: passing });

    expect(body).toContain("`ports.tailnetHttps`");
    expect(body).toContain("`viewer.domIds.stage`");
    expect(body).toContain("통과 4 / 실패 0");
    expect(body).toContain('"testedTag": "v1.3.0"');
    expect(body).toContain("TESTED_UPSTREAM");
    expect(body).toContain("이 기기의 TailRemote");
    expect(body).not.toContain("### 실패한 항목");
  });

  it("shows what failed, where, and which of our files to look at", () => {
    const body = renderIssueBody({ tag: "v1.3.0", result: failing });

    expect(body).toContain("### 실패한 항목");
    expect(body).toContain("`viewer.domIds.stage`");
    expect(body).toContain("`web/index.html`");
    expect(body).toContain('`id="stage"`');
    expect(body).toContain("`shim/viewer-shim.js`");
    expect(body).toContain("upstream/CONTRACT.md");
    expect(body).not.toContain('"testedTag": "v1.3.0"');
  });

  it("links the workflow run when given", () => {
    const body = renderIssueBody({
      tag: "v1.3.0",
      result: passing,
      runUrl: "https://github.com/example/app/actions/runs/1",
    });

    expect(body).toContain("https://github.com/example/app/actions/runs/1");
  });

  it("keeps text from the checkout inside code spans so that it cannot mention anyone", () => {
    const hostile = structuredClone(failing);
    hostile.items.find((item) => !item.ok).checks[0].foundElsewhere = ["web/@someone `x`.html"];

    const body = renderIssueBody({ tag: "v1.3.0", result: hostile });

    expect(body).toContain("``web/@someone `x`.html``");
  });

  it("does not shorten a body that fits", () => {
    const body = renderIssueBody({ tag: "v1.3.0", result: failing });

    expect(body).not.toContain("줄였다");
    expect(body).toContain("### 통과한 항목");
  });

  it("stays under the size GitHub accepts and keeps the next steps when very many items fail", () => {
    const failedItem = failing.items.find((item) => !item.ok);
    const items = Array.from({ length: 2000 }, (_, index) => ({ ...failedItem, id: `group.item${index}` }));
    const huge = { ...failing, items };

    const body = renderIssueBody({ tag: "v1.3.0", result: huge, runUrl: "https://github.com/example/app/actions/runs/1" });

    expect(Buffer.byteLength(body)).toBeLessThanOrEqual(MAX_ISSUE_BODY_BYTES);
    expect(body).toContain("`group.item0`");
    expect(body).not.toContain("`group.item1999`");
    expect(body).toMatch(/길어서 \d+줄을 줄였다/);
    expect(body).toContain("### 다음 할 일");
    expect(body).toContain("https://github.com/example/app/actions/runs/1");
  });
});
