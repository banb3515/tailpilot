// @vitest-environment node
import fs from "node:fs";
import path from "node:path";
import { afterEach, describe, expect, it } from "vitest";

import { MAX_TEXT_FILE_BYTES, createCheckoutReader, isInside } from "../lib/checkout-reader.mjs";
import { checkWhere } from "../lib/contract-check.mjs";
import { makeFixtureDir, removeFixtureDir } from "./helpers.mjs";

const fixtureDirs = [];

function fixture(files) {
  const root = makeFixtureDir(files);
  fixtureDirs.push(root);
  return root;
}

afterEach(() => {
  while (fixtureDirs.length > 0) removeFixtureDir(fixtureDirs.pop());
});

describe("test environment", () => {
  it("is plain Node, as the first line of each script test asks for", () => {
    expect(typeof window).toBe("undefined");
  });
});

describe("isInside", () => {
  it("accepts the root itself and paths below it, but not a sibling with the same prefix", () => {
    expect(isInside("/work/up", "/work/up", "/")).toBe(true);
    expect(isInside("/work/up", "/work/up/web/app.js", "/")).toBe(true);
    expect(isInside("/work/up", "/work/upstream/app.js", "/")).toBe(false);
    expect(isInside("/work/up", "/work", "/")).toBe(false);
  });

  it("works when the checkout is a file system root", () => {
    expect(isInside("/", "/web/app.js", "/")).toBe(true);
    expect(isInside("C:\\", "C:\\web\\app.js", "\\")).toBe(true);
    expect(isInside("C:\\", "D:\\web\\app.js", "\\")).toBe(false);
  });
});

describe("createCheckoutReader", () => {
  it("reads a file whose checkout path has spaces", () => {
    const parent = fixture({});
    const root = path.join(parent, "up stream (copy)");
    fs.mkdirSync(path.join(root, "web dir"), { recursive: true });
    fs.writeFileSync(path.join(root, "web dir", "index page.html"), "needle");
    const reader = createCheckoutReader(root);

    expect(reader.readFile("web dir/index page.html")).toBe("needle");
    expect(reader.listFiles("web dir")).toEqual(["web dir/index page.html"]);
  });

  it("reads a file by its path relative to the checkout", () => {
    const reader = createCheckoutReader(fixture({ "web/index.html": '<div id="stage"></div>' }));

    expect(reader.readFile("web/index.html")).toBe('<div id="stage"></div>');
  });

  it("returns null for a file that does not exist", () => {
    const reader = createCheckoutReader(fixture({ "web/index.html": "x" }));

    expect(reader.readFile("web/missing.js")).toBeNull();
    expect(reader.readFile("web/index.html/child")).toBeNull();
  });

  it("returns null when the path is a directory", () => {
    const reader = createCheckoutReader(fixture({ "web/index.html": "x" }));

    expect(reader.readFile("web")).toBeNull();
  });

  it("lists files under a directory recursively, sorted, with forward slashes", () => {
    const reader = createCheckoutReader(
      fixture({ "host/b.c": "b", "host/sub/a.c": "a", "host/a.c": "a", "web/app.js": "w" }),
    );

    expect(reader.listFiles("host")).toEqual(["host/a.c", "host/b.c", "host/sub/a.c"]);
  });

  it("lists the whole checkout for the root directory", () => {
    const reader = createCheckoutReader(fixture({ "host/a.c": "a", "web/app.js": "w" }));

    expect(reader.listFiles(".")).toEqual(["host/a.c", "web/app.js"]);
  });

  it("returns null for a directory that does not exist", () => {
    const reader = createCheckoutReader(fixture({ "host/a.c": "a" }));

    expect(reader.listFiles("linux/src")).toBeNull();
  });

  it("does not treat a sibling with the same name prefix as the directory", () => {
    const reader = createCheckoutReader(fixture({ "hostile/a.c": "needle" }));

    expect(reader.listFiles("host")).toBeNull();
  });

  it("skips version control metadata", () => {
    const reader = createCheckoutReader(fixture({ ".git/config": "needle", "web/app.js": "w" }));

    expect(reader.listFiles(".")).toEqual(["web/app.js"]);
  });

  it("skips files too large to be source text", () => {
    const root = fixture({ "web/app.js": "w" });
    fs.writeFileSync(path.join(root, "web", "huge.bin"), Buffer.alloc(MAX_TEXT_FILE_BYTES + 1));

    expect(createCheckoutReader(root).listFiles("web")).toEqual(["web/app.js"]);
  });

  it("does not follow symbolic links out of the checkout", () => {
    const outside = fixture({ "secret.txt": "needle" });
    const root = fixture({ "web/app.js": "w" });
    fs.symlinkSync(path.join(outside, "secret.txt"), path.join(root, "web", "link.txt"));
    fs.symlinkSync(outside, path.join(root, "linked-dir"));
    const reader = createCheckoutReader(root);

    expect(reader.listFiles(".")).toEqual(["web/app.js"]);
    expect(reader.readFile("web/link.txt")).toBeNull();
    expect(reader.readFile("linked-dir/secret.txt")).toBeNull();
  });

  it("reads through a link that stays inside the checkout, but does not list it twice", () => {
    const root = fixture({ "shared/api.js": "needle" });
    fs.mkdirSync(path.join(root, "web"));
    fs.symlinkSync(path.join(root, "shared", "api.js"), path.join(root, "web", "api.js"));
    const reader = createCheckoutReader(root);

    expect(reader.readFile("web/api.js")).toBe("needle");
    expect(reader.listFiles(".")).toEqual(["shared/api.js"]);
  });

  it.each([["../outside.txt"], ["/etc/hosts"], ["web/../../outside.txt"]])(
    "refuses the path %j that leaves the checkout",
    (unsafePath) => {
      const reader = createCheckoutReader(fixture({ "web/app.js": "w" }));

      expect(() => reader.readFile(unsafePath)).toThrow(/체크아웃 밖/);
      expect(() => reader.listFiles(unsafePath)).toThrow(/체크아웃 밖/);
    },
  );

  it("works together with checkWhere on a real directory", () => {
    const reader = createCheckoutReader(
      fixture({ "host/Access.swift": "static let remotePort = 7443\n", "docs/notes.md": "remotePort = 7443" }),
    );

    const found = checkWhere({ dir: "host", pattern: "remotePort\\s*=\\s*7443" }, reader);
    const moved = checkWhere({ file: "host/Old.swift", literal: "remotePort = 7443" }, reader);

    expect(found).toMatchObject({ ok: true, matchedFiles: ["host/Access.swift"] });
    expect(moved).toMatchObject({ ok: false, reason: "file-missing" });
    expect(moved.foundElsewhere).toEqual(["docs/notes.md", "host/Access.swift"]);
  });
});
