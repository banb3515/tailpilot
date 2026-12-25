// @vitest-environment node
import path from "node:path";
import { afterEach, describe, expect, it } from "vitest";

import {
  collectCrateUses,
  findLicenseTexts,
  missingRuntimeCrates,
  mplSources,
  parseCargoTree,
} from "../lib/licenses-crates.mjs";
import { makeFixtureDir, removeFixtureDir } from "./helpers.mjs";

const MIT_BODY = "Permission is hereby granted, free of charge, to any person obtaining a copy\nof this software";
const MIT_CANONICAL = `MIT License\n\nCopyright (c) <year> <copyright holders>\n\n${MIT_BODY}`;
const APACHE_BODY = "Apache License\nVersion 2.0, January 2004\nhttp://www.apache.org/licenses/";
const REGISTRY = "registry+https://github.com/rust-lang/crates.io-index";

const fixtureDirs = [];

function fixture(files) {
  const root = makeFixtureDir(files);
  fixtureDirs.push(root);
  return root;
}

afterEach(() => {
  while (fixtureDirs.length > 0) removeFixtureDir(fixtureDirs.pop());
});

/** cargo-about 이 내는 크레이트 정보의 필요한 부분만 만든다. */
function crate(root, name, overrides = {}) {
  return {
    name,
    version: "1.0.0",
    source: REGISTRY,
    authors: [],
    repository: `https://example.com/${name}`,
    manifest_path: path.join(root, name, "Cargo.toml"),
    ...overrides,
  };
}

function license(id, text, sourcePath, crates) {
  return { id, name: `${id} name`, text, source_path: sourcePath, used_by: crates.map((item) => ({ crate: item })) };
}

describe("findLicenseTexts", () => {
  it("returns the files with a licence name whose text is that licence", () => {
    const root = fixture({
      "license-mit": `    MIT License\n\n    Copyright (c) Example Corp.\n\n    ${MIT_BODY}\n`,
      "license-apache-2.0": APACHE_BODY,
      "README.md": MIT_BODY,
    });

    expect(findLicenseTexts(root, "MIT")).toEqual([
      `    MIT License\n\n    Copyright (c) Example Corp.\n\n    ${MIT_BODY}`,
    ]);
  });

  it("returns nothing for a missing directory", () => {
    expect(findLicenseTexts(path.join(fixture({}), "absent"), "MIT")).toEqual([]);
  });
});

describe("collectCrateUses", () => {
  it("keeps the text of a licence file and drops a source file that only carries a licence header", () => {
    const root = fixture({ "alpha/Cargo.toml": "" });
    const alpha = crate(root, "alpha");
    const about = {
      licenses: [
        license("MIT", `Copyright (c) Alpha\n\n${MIT_BODY}\n`, path.join(root, "alpha", "LICENSE-MIT"), [alpha]),
        license("MIT", `// Copyright (c) Other\n// ${MIT_BODY}\nfn main() {}\n`, path.join(root, "alpha", "src", "lib.rs"), [
          alpha,
        ]),
      ],
    };

    const { crates, uses } = collectCrateUses(about);

    expect(crates).toEqual([
      { kind: "crate", name: "alpha", version: "1.0.0", url: "https://example.com/alpha", authors: null, source: REGISTRY },
    ]);
    expect(uses).toEqual([
      {
        component: crates[0],
        license: { id: "MIT", name: "MIT name" },
        text: `Copyright (c) Alpha\n\n${MIT_BODY}`,
        noNotice: false,
      },
    ]);
  });

  it("leaves out the crates of this workspace", () => {
    const root = fixture({ "own/Cargo.toml": "" });
    const about = { licenses: [license("MIT", MIT_CANONICAL, null, [crate(root, "own", { source: null })])] };

    expect(collectCrateUses(about)).toEqual({ crates: [], uses: [] });
  });

  it("finds a licence file whose name cargo-about does not recognise", () => {
    const root = fixture({
      "win/Cargo.toml": "",
      "win/license-mit": `MIT License\n\nCopyright (c) Example Corporation.\n\n${MIT_BODY}\n`,
    });
    const about = { licenses: [license("MIT", MIT_CANONICAL, null, [crate(root, "win")])] };

    const { uses } = collectCrateUses(about);

    expect(uses).toHaveLength(1);
    expect(uses[0].text).toBe(`MIT License\n\nCopyright (c) Example Corporation.\n\n${MIT_BODY}`);
    expect(uses[0].noNotice).toBe(false);
  });

  it("uses the standard text without the blank copyright line when a crate ships no notice at all", () => {
    const root = fixture({ "bare/Cargo.toml": "" });
    const bare = crate(root, "bare", { authors: ["Jane Doe <user@example.com>", "The Bare Team"], repository: null });
    const about = { licenses: [license("MIT", MIT_CANONICAL, null, [bare])] };

    const { uses } = collectCrateUses(about);

    expect(uses[0].text).toBe(`MIT License\n\n${MIT_BODY}`);
    expect(uses[0].noNotice).toBe(true);
    expect(uses[0].component.authors).toBe("Jane Doe, The Bare Team");
    expect(uses[0].component.url).toBe("https://crates.io/crates/bare/1.0.0");
  });

  it("keeps a standard text that has no blank to fill in", () => {
    const root = fixture({ "apache-only/Cargo.toml": "" });
    const about = { licenses: [license("Apache-2.0", APACHE_BODY, null, [crate(root, "apache-only")])] };

    const { uses } = collectCrateUses(about);

    expect(uses[0]).toMatchObject({ text: APACHE_BODY, noNotice: false });
  });

  it("fails when the only text found for a licence is a source file", () => {
    const root = fixture({ "odd/Cargo.toml": "" });
    const about = {
      licenses: [license("ISC", "// header\nfn main() {}\n", path.join(root, "odd", "src", "lib.rs"), [crate(root, "odd")])],
    };

    expect(() => collectCrateUses(about)).toThrow(/odd 1\.0\.0.*ISC.*about\.toml/s);
  });

  it("adds a notice file the crate ships, once", () => {
    const thirdParty = `Copyright (c) 2009 The Go Authors\n\nRedistribution and use in source and binary forms\n`;
    const root = fixture({
      "chan/Cargo.toml": "",
      "chan/LICENSE-MIT": `Copyright (c) Chan\n\n${MIT_BODY}\n`,
      "chan/LICENSE-THIRD-PARTY": thirdParty,
      "waker/Cargo.toml": "",
      "waker/LICENSE-THIRD-PARTY": `Copyright (c) Waker\n\n${MIT_BODY}\n`,
    });
    const chan = crate(root, "chan");
    const waker = crate(root, "waker");
    const about = {
      licenses: [
        license("MIT", `Copyright (c) Chan\n\n${MIT_BODY}\n`, path.join(root, "chan", "LICENSE-MIT"), [chan]),
        // cargo-about 이 고지 파일을 MIT 본문으로 알아본 경우: 같은 글을 두 번 넣지 않는다.
        license("MIT", `Copyright (c) Waker\n\n${MIT_BODY}\n`, path.join(root, "waker", "LICENSE-THIRD-PARTY"), [waker]),
      ],
    };

    const { uses } = collectCrateUses(about);

    expect(uses.map((use) => [use.component.name, use.license.id])).toEqual([
      ["chan", "MIT"],
      ["chan", "NOTICE"],
      ["waker", "MIT"],
    ]);
    expect(uses[1].text).toBe(thirdParty.trim());
  });

  it("orders crates by name and version whatever order cargo-about lists them in", () => {
    const root = fixture({ "b/Cargo.toml": "", "a/Cargo.toml": "" });
    const text = `Copyright (c) X\n\n${MIT_BODY}`;
    const about = {
      licenses: [
        license("MIT", text, path.join(root, "b", "LICENSE"), [
          crate(root, "b"),
          crate(root, "a", { version: "2.0.0" }),
          crate(root, "a", { version: "1.5.0" }),
        ]),
      ],
    };

    const { crates } = collectCrateUses(about);

    expect(crates.map((item) => `${item.name} ${item.version}`)).toEqual(["a 1.5.0", "a 2.0.0", "b 1.0.0"]);
  });
});

describe("mplSources", () => {
  const mpl = (name, source = REGISTRY) => ({
    component: { kind: "crate", name, version: "0.3.0", url: `https://example.com/${name}`, source },
    license: { id: "MPL-2.0", name: "Mozilla Public License 2.0" },
  });

  it("lists the repository and the crates.io page of every MPL-2.0 crate", () => {
    const uses = [mpl("cssish"), { ...mpl("other"), license: { id: "MIT", name: "MIT License" } }];

    expect(mplSources(uses)).toEqual([
      {
        label: "cssish 0.3.0",
        repository: "https://example.com/cssish",
        page: "https://crates.io/crates/cssish/0.3.0",
      },
    ]);
  });

  it("refuses an MPL-2.0 crate that does not come from crates.io, because the source link would be wrong", () => {
    expect(() => mplSources([mpl("forked", "git+https://example.com/forked")])).toThrow(/forked.*crates\.io/s);
  });
});

describe("parseCargoTree", () => {
  it("reads name and version and skips the crates of this workspace", () => {
    const output = [
      "tailpilot v0.1.1 (/work/tailpilot/src-tauri)",
      "serde v1.0.230",
      "serde_derive v1.0.230 (proc-macro)",
      "serde v1.0.230 (*)",
      "ndk-sys v0.6.0+11769913",
      "",
    ].join("\n");

    expect(parseCargoTree(output)).toEqual(["ndk-sys 0.6.0+11769913", "serde 1.0.230", "serde_derive 1.0.230"]);
  });
});

describe("missingRuntimeCrates", () => {
  it("names the crates cargo lists that the licence list does not have", () => {
    const crates = [{ name: "serde", version: "1.0.230" }];
    const trees = ["serde v1.0.230\nring v0.17.14\n", "ring v0.17.14\nserde v1.0.230\n"];

    expect(missingRuntimeCrates(crates, trees)).toEqual(["ring 0.17.14"]);
  });

  it("is empty when every runtime crate is covered", () => {
    expect(missingRuntimeCrates([{ name: "serde", version: "1.0.230" }], ["serde v1.0.230\n"])).toEqual([]);
  });
});
