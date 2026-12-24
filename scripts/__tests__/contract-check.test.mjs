// @vitest-environment node
import { describe, expect, it } from "vitest";

import {
  checkContract,
  checkWhere,
  collectItems,
  validateContract,
} from "../lib/contract-check.mjs";
import { memoryReader, sampleContract, sampleUpstreamFiles } from "./helpers.mjs";

describe("validateContract", () => {
  it("accepts a well-formed contract", () => {
    expect(validateContract(sampleContract())).toEqual([]);
  });

  it("rejects a contract that is not an object", () => {
    expect(validateContract(null)).not.toEqual([]);
    expect(validateContract([])).not.toEqual([]);
  });

  it("rejects an unsupported schema version", () => {
    const contract = { ...sampleContract(), schemaVersion: 2 };

    expect(validateContract(contract).join("\n")).toContain("schemaVersion");
  });

  it("rejects a tag that is not a plain release tag", () => {
    for (const testedTag of ["v1.2.3-rc1", "v1.2", "latest", "v1.2.3\n", 123]) {
      const contract = { ...sampleContract(), testedTag };

      expect(validateContract(contract).join("\n"), String(testedTag)).toContain("testedTag");
    }
  });

  it("accepts a release tag written without the v prefix", () => {
    const contract = { ...sampleContract(), testedTag: "1.2.3" };

    expect(validateContract(contract)).toEqual([]);
  });

  it("rejects a repo that is not owner/name", () => {
    const contract = { ...sampleContract(), repo: "https://example.com/x" };

    expect(validateContract(contract).join("\n")).toContain("repo");
  });

  it("rejects a value that has no where list", () => {
    const contract = sampleContract();
    contract.ports.stray = 1234;

    expect(validateContract(contract).join("\n")).toContain("ports.stray");
  });

  it("rejects an item with an empty where list", () => {
    const contract = sampleContract();
    contract.deviceServiceId.where = [];

    expect(validateContract(contract).join("\n")).toContain("deviceServiceId");
  });

  it("rejects an item without usedBy", () => {
    const contract = sampleContract();
    delete contract.deviceServiceId.usedBy;

    expect(validateContract(contract).join("\n")).toContain("usedBy");
  });

  it("rejects an item without a value", () => {
    const contract = sampleContract();
    delete contract.deviceServiceId.value;

    expect(validateContract(contract).join("\n")).toContain("value");
  });

  it("rejects a where entry with both literal and pattern", () => {
    const contract = sampleContract();
    contract.deviceServiceId.where = [{ file: "a.txt", literal: "x", pattern: "x" }];

    expect(validateContract(contract).join("\n")).toContain("deviceServiceId.where[0]");
  });

  it("rejects a where entry with both file and dir", () => {
    const contract = sampleContract();
    contract.deviceServiceId.where = [{ file: "a.txt", dir: "host", literal: "x" }];

    expect(validateContract(contract).join("\n")).toContain("deviceServiceId.where[0]");
  });

  it.each([["../outside.txt"], ["/etc/hosts"], ["host\\file.c"], ["host/../../x"], [""], ["host//x"]])(
    "rejects the unsafe path %j",
    (unsafePath) => {
      const contract = sampleContract();
      contract.deviceServiceId.where = [{ file: unsafePath, literal: "x" }];

      expect(validateContract(contract)).not.toEqual([]);
    },
  );

  it("rejects a pattern that does not compile", () => {
    const contract = sampleContract();
    contract.deviceServiceId.where = [{ file: "a.txt", pattern: "(" }];

    expect(validateContract(contract).join("\n")).toContain("pattern");
  });

  it("rejects stateful pattern flags", () => {
    const contract = sampleContract();
    contract.deviceServiceId.where = [{ file: "a.txt", pattern: "x", flags: "g" }];

    expect(validateContract(contract).join("\n")).toContain("flags");
  });

  it("rejects unknown keys so that typos do not pass silently", () => {
    const contract = sampleContract();
    contract.deviceServiceId.where = [{ file: "a.txt", literl: "x" }];

    expect(validateContract(contract).join("\n")).toContain("literl");
  });
});

describe("collectItems", () => {
  it("flattens nested items into dotted ids in document order", () => {
    const ids = collectItems(sampleContract()).map((item) => item.id);

    expect(ids).toEqual([
      "ports.tailnetHttps",
      "deviceServiceId",
      "viewer.domIds.stage",
      "viewer.keyEvents",
    ]);
  });

  it("keeps the value and the files of ours that depend on it", () => {
    const [first] = collectItems(sampleContract());

    expect(first.value).toBe(7443);
    expect(first.usedBy).toEqual(["crates/tailpilot-core/src/contract.rs"]);
  });
});

describe("checkWhere", () => {
  const reader = memoryReader(sampleUpstreamFiles());

  it("passes when a literal is in the named file", () => {
    const result = checkWhere({ file: "web/index.html", literal: 'id="stage"' }, reader);

    expect(result).toMatchObject({ ok: true, reason: null, scope: "file", kind: "literal" });
    expect(result.matchedFiles).toEqual(["web/index.html"]);
  });

  it("fails with not-found when the literal is gone", () => {
    const result = checkWhere({ file: "web/index.html", literal: 'id="softKeyboard"' }, reader);

    expect(result).toMatchObject({ ok: false, reason: "not-found" });
  });

  it("fails with file-missing when the file is gone", () => {
    const result = checkWhere({ file: "web/gone.html", literal: 'id="stage"' }, reader);

    expect(result).toMatchObject({ ok: false, reason: "file-missing" });
  });

  it("tells where else the literal lives when the file was renamed", () => {
    const result = checkWhere({ file: "web/gone.html", literal: 'id="stage"' }, reader);

    expect(result.foundElsewhere).toEqual(["web/index.html"]);
  });

  it("gives no hint when the text is too common elsewhere to be a clue", () => {
    const common = memoryReader(
      Object.fromEntries(["a", "b", "c", "d"].map((name) => [`other/${name}.c`, '"name",'])),
    );

    const result = checkWhere({ dir: "host/mdns", literal: '"name",' }, common);

    expect(result).toMatchObject({ ok: false, reason: "dir-missing", foundElsewhere: [] });
  });

  it("passes a pattern found in any file under a directory", () => {
    const result = checkWhere({ dir: "host", pattern: "remotePort\\s*=\\s*7443" }, reader);

    expect(result).toMatchObject({ ok: true, scope: "dir", kind: "pattern" });
    expect(result.matchedFiles).toEqual(["host/Access.swift"]);
  });

  it("fails with dir-missing when the directory is gone", () => {
    const result = checkWhere({ dir: "linux/src", literal: "tailremote" }, reader);

    expect(result).toMatchObject({ ok: false, reason: "dir-missing" });
  });

  it("does not count a match outside the directory", () => {
    const outsideOnly = memoryReader({ "host/x.c": "nothing", "docs/x.md": "remotePort = 7443" });

    const result = checkWhere({ dir: "host", literal: "remotePort" }, outsideOnly);

    expect(result).toMatchObject({ ok: false, reason: "not-found", foundElsewhere: ["docs/x.md"] });
  });

  it("honours pattern flags", () => {
    const result = checkWhere({ dir: "host", pattern: "REMOTEPORT", flags: "i" }, reader);

    expect(result.ok).toBe(true);
  });

  it("passes an absent check while the literal stays away", () => {
    const result = checkWhere({ dir: "web", literal: "isTrusted", absent: true }, reader);

    expect(result).toMatchObject({ ok: true, absent: true, reason: null });
  });

  it("fails an absent check when the literal shows up, and names the file", () => {
    const guarded = memoryReader({ "web/input.js": "if (!event.isTrusted) return;" });

    const result = checkWhere({ dir: "web", literal: "isTrusted", absent: true }, guarded);

    expect(result).toMatchObject({ ok: false, reason: "unexpected-match" });
    expect(result.matchedFiles).toEqual(["web/input.js"]);
  });

  it("fails an absent check when its scope is gone, instead of passing vacuously", () => {
    const result = checkWhere({ dir: "viewer", literal: "isTrusted", absent: true }, reader);

    expect(result).toMatchObject({ ok: false, reason: "dir-missing" });
  });

  it("caps the list of matched files", () => {
    const many = memoryReader(
      Object.fromEntries(["a", "b", "c", "d", "e"].map((name) => [`web/${name}.js`, "needle"])),
    );

    const result = checkWhere({ dir: "web", literal: "needle" }, many);

    expect(result.matchedFiles).toHaveLength(3);
  });
});

describe("checkContract", () => {
  it("reports every item as passed for a matching checkout", () => {
    const result = checkContract(sampleContract(), memoryReader(sampleUpstreamFiles()));

    expect(result.ok).toBe(true);
    expect(result.summary).toEqual({ items: 4, passed: 4, failed: 0, checks: 5, checksFailed: 0 });
    expect(result.repo).toBe("example/upstream");
    expect(result.testedTag).toBe("v1.2.3");
  });

  it("fails only the items whose literals drifted", () => {
    const files = { ...sampleUpstreamFiles(), "host/Routes.swift": 'return ["svc": "tailremote"]\n' };

    const result = checkContract(sampleContract(), memoryReader(files));

    expect(result.ok).toBe(false);
    expect(result.summary).toMatchObject({ passed: 3, failed: 1, checksFailed: 1 });
    expect(result.items.filter((item) => !item.ok).map((item) => item.id)).toEqual(["deviceServiceId"]);
  });

  it("fails an item when any one of its where entries fails", () => {
    const files = { ...sampleUpstreamFiles(), "web/input.js": "stage.addEventListener('keydown', k); e.isTrusted;" };

    const result = checkContract(sampleContract(), memoryReader(files));

    const keyEvents = result.items.find((item) => item.id === "viewer.keyEvents");
    expect(keyEvents.ok).toBe(false);
    expect(keyEvents.checks.map((check) => check.ok)).toEqual([true, false]);
  });

  it("throws on an invalid contract rather than reporting a pass", () => {
    const contract = { ...sampleContract(), testedTag: "latest" };

    expect(() => checkContract(contract, memoryReader({}))).toThrow(/testedTag/);
  });
});
