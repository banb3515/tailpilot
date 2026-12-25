// @vitest-environment node
import { afterEach, describe, expect, it } from "vitest";

import {
  androidLibraries,
  chooseLicense,
  collectAndroidUses,
  collectNpmUses,
  extractCreditNotice,
  npmClosure,
  npmLockProblems,
  parseAboutConfig,
  parseGradleDependencies,
} from "../lib/licenses-sources.mjs";
import { makeFixtureDir, removeFixtureDir } from "./helpers.mjs";

const MIT_TEXT = "MIT License\n\nCopyright (c) Example\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\n";
const APACHE_TEXT = "Apache License\nVersion 2.0, January 2004\n";

const fixtureDirs = [];

function fixture(files) {
  const root = makeFixtureDir(files);
  fixtureDirs.push(root);
  return root;
}

afterEach(() => {
  while (fixtureDirs.length > 0) removeFixtureDir(fixtureDirs.pop());
});

describe("parseAboutConfig", () => {
  it("reads the accepted licences in priority order and the targets", () => {
    const toml = '# 설명\naccepted = [\n    "MIT",\n    "Apache-2.0", # 둘째\n]\ntargets = ["aarch64-apple-darwin", "x86_64-pc-windows-msvc"]\n';

    expect(parseAboutConfig(toml)).toEqual({
      accepted: ["MIT", "Apache-2.0"],
      targets: ["aarch64-apple-darwin", "x86_64-pc-windows-msvc"],
    });
  });

  it("does not take a crate's own accepted list for the global one", () => {
    const toml = 'accepted = ["MIT"]\ntargets = ["t"]\n\n[ring]\naccepted = ["OpenSSL"]\n';

    expect(parseAboutConfig(toml).accepted).toEqual(["MIT"]);
  });

  it("fails when a list is missing", () => {
    expect(() => parseAboutConfig('accepted = ["MIT"]\n')).toThrow(/targets/);
    expect(() => parseAboutConfig("targets = []\naccepted = []\n")).toThrow(/accepted/);
  });
});

describe("chooseLicense", () => {
  it("takes the first accepted licence of a choice", () => {
    expect(chooseLicense("Apache-2.0 OR MIT", ["MIT", "Apache-2.0"])).toBe("MIT");
    expect(chooseLicense("(MIT OR Apache-2.0)", ["Apache-2.0"])).toBe("Apache-2.0");
    expect(chooseLicense("MIT", ["MIT"])).toBe("MIT");
  });

  it("fails for a licence that is not accepted", () => {
    expect(() => chooseLicense("GPL-3.0-only", ["MIT"])).toThrow(/GPL-3\.0-only/);
  });

  it("fails for an expression it cannot read instead of guessing", () => {
    expect(() => chooseLicense("MIT AND BSD-3-Clause", ["MIT", "BSD-3-Clause"])).toThrow(/MIT AND BSD-3-Clause/);
    expect(() => chooseLicense(undefined, ["MIT"])).toThrow(/license/);
  });
});

function npmFixture(extra = {}) {
  return fixture({
    "package.json": JSON.stringify({ dependencies: { ui: "^1", "@scope/api": "^2" }, devDependencies: { tool: "^3" } }),
    "node_modules/ui/package.json": JSON.stringify({ name: "ui", version: "1.2.0", license: "MIT", dependencies: { sched: "^0.1" } }),
    "node_modules/ui/LICENSE": MIT_TEXT,
    // 의존성은 그 꾸러미의 node_modules 에서 먼저 찾고, 없으면 위로 올라가며 찾는다.
    "node_modules/ui/node_modules/sched/package.json": JSON.stringify({ name: "sched", version: "0.1.5", license: "MIT" }),
    "node_modules/ui/node_modules/sched/LICENSE": MIT_TEXT,
    "node_modules/@scope/api/package.json": JSON.stringify({ name: "@scope/api", version: "2.0.1", license: "Apache-2.0 OR MIT" }),
    "node_modules/@scope/api/LICENSE-APACHE-2.0": APACHE_TEXT,
    "node_modules/@scope/api/LICENSE-MIT": MIT_TEXT,
    "node_modules/tool/package.json": JSON.stringify({ name: "tool", version: "3.0.0", license: "GPL-3.0-only" }),
    ...extra,
  });
}

describe("npmClosure", () => {
  it("lists the runtime dependencies and what they depend on, not the development tools", () => {
    const closure = npmClosure(npmFixture());

    expect(closure.map((item) => `${item.name}@${item.version}`)).toEqual(["@scope/api@2.0.1", "sched@0.1.5", "ui@1.2.0"]);
  });

  it("finds a dependency hoisted to the top node_modules", () => {
    const root = fixture({
      "package.json": JSON.stringify({ dependencies: { ui: "^1" } }),
      "node_modules/ui/package.json": JSON.stringify({ name: "ui", version: "1.0.0", license: "MIT", dependencies: { sched: "*" } }),
      "node_modules/sched/package.json": JSON.stringify({ name: "sched", version: "0.2.0", license: "MIT" }),
    });

    expect(npmClosure(root).map((item) => item.name)).toEqual(["sched", "ui"]);
  });

  it("fails with a hint when a package is not installed", () => {
    const root = fixture({ "package.json": JSON.stringify({ dependencies: { ui: "^1" } }) });

    expect(() => npmClosure(root)).toThrow(/ui.*pnpm install/s);
  });
});

describe("npmLockProblems", () => {
  const lock = [
    "lockfileVersion: '9.0'",
    "",
    "packages:",
    "",
    "  '@scope/api@2.0.1':",
    "    resolution: {integrity: sha512-x}",
    "",
    "  ui@1.2.0:",
    "    resolution: {integrity: sha512-y}",
    "",
    "snapshots:",
    "",
    "  ui@1.2.0(peer@1.0.0): {}",
    "",
  ].join("\n");

  it("is empty when every installed package is the version the lockfile names", () => {
    const installed = [
      { name: "@scope/api", version: "2.0.1" },
      { name: "ui", version: "1.2.0" },
    ];

    expect(npmLockProblems(lock, installed)).toEqual([]);
  });

  it("names an installed package the lockfile does not have, and says to install again", () => {
    const problems = npmLockProblems(lock, [{ name: "ui", version: "1.3.0" }]);

    expect(problems).toHaveLength(1);
    expect(problems[0]).toContain("ui@1.3.0");
    expect(problems[0]).toContain("pnpm install");
  });

  it("does not take a longer name or version for a match", () => {
    expect(npmLockProblems(lock, [{ name: "ui", version: "1.2" }])).toHaveLength(1);
    expect(npmLockProblems(lock, [{ name: "i", version: "1.2.0" }])).toHaveLength(1);
  });
});

describe("collectNpmUses", () => {
  it("uses each package under the first accepted licence, with the text from its own licence file", () => {
    const uses = collectNpmUses(npmFixture(), ["MIT", "Apache-2.0"]);

    expect(uses.map((use) => [use.component.name, use.license.id])).toEqual([
      ["@scope/api", "MIT"],
      ["sched", "MIT"],
      ["ui", "MIT"],
    ]);
    expect(uses[0]).toEqual({
      component: { kind: "npm", name: "@scope/api", version: "2.0.1", url: "https://www.npmjs.com/package/@scope/api/v/2.0.1" },
      license: { id: "MIT", name: "MIT License" },
      text: MIT_TEXT.trim(),
      noNotice: false,
    });
  });

  it("fails when a package has no file with the text of its licence", () => {
    const root = fixture({
      "package.json": JSON.stringify({ dependencies: { bare: "^1" } }),
      "node_modules/bare/package.json": JSON.stringify({ name: "bare", version: "1.0.0", license: "MIT" }),
    });

    expect(() => collectNpmUses(root, ["MIT"])).toThrow(/bare@1\.0\.0.*MIT/s);
  });
});

describe("parseGradleDependencies", () => {
  it("reads the libraries the app is built with and skips the test-only ones", () => {
    const gradle = [
      "dependencies {",
      '    implementation("androidx.webkit:webkit:1.14.0")',
      '    api("androidx.core:core-ktx:1.9.0")',
      '    implementation("com.example.json:json-org:2.15.3") {',
      '    testImplementation("junit:junit:4.13.2")',
      '    androidTestImplementation("androidx.test.ext:junit:1.1.4")',
      '    implementation(project(":tauri-android"))',
      '    // implementation("com.example:commented:1.0")',
      "}",
    ].join("\n");

    expect(parseGradleDependencies(gradle)).toEqual([
      { group: "androidx.webkit", artifact: "webkit", version: "1.14.0" },
      { group: "androidx.core", artifact: "core-ktx", version: "1.9.0" },
      { group: "com.example.json", artifact: "json-org", version: "2.15.3" },
    ]);
  });
});

describe("androidLibraries", () => {
  const appGradle = 'dependencies {\n    implementation("androidx.appcompat:appcompat:1.7.1")\n}\n';
  const rootGradle = 'classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:2.2.10")\n';

  it("adds the Kotlin standard library at the version of the Kotlin plugin", () => {
    expect(androidLibraries({ appGradle, rootGradle, moduleGradles: [] })).toEqual([
      { group: "androidx.appcompat", artifact: "appcompat", version: "1.7.1" },
      { group: "org.jetbrains.kotlin", artifact: "kotlin-stdlib", version: "2.2.10" },
    ]);
  });

  it("keeps the highest version when several build files name the same library", () => {
    const moduleGradle = 'implementation("androidx.appcompat:appcompat:1.6.0")\nimplementation("androidx.browser:browser:1.8.0")\n';
    const newer = 'implementation("androidx.appcompat:appcompat:1.10.0")\n';

    const libraries = androidLibraries({ appGradle, rootGradle, moduleGradles: [moduleGradle, newer] });

    expect(libraries.map((item) => `${item.group}:${item.artifact}:${item.version}`)).toEqual([
      "androidx.appcompat:appcompat:1.10.0",
      "androidx.browser:browser:1.8.0",
      "org.jetbrains.kotlin:kotlin-stdlib:2.2.10",
    ]);
  });

  it("fails when the Kotlin plugin version cannot be read", () => {
    expect(() => androidLibraries({ appGradle, rootGradle: "", moduleGradles: [] })).toThrow(/kotlin-gradle-plugin/);
  });
});

describe("collectAndroidUses", () => {
  const texts = { apacheText: APACHE_TEXT, noticesText: "Jackson notices\n" };

  it("puts every library under Apache-2.0 with a link to its project", () => {
    const uses = collectAndroidUses([{ group: "androidx.webkit", artifact: "webkit", version: "1.14.0" }], texts);

    expect(uses).toEqual([
      {
        component: {
          kind: "android",
          name: "androidx.webkit:webkit",
          version: "1.14.0",
          url: "https://developer.android.com/jetpack/androidx",
        },
        license: { id: "Apache-2.0", name: "Apache License 2.0" },
        text: APACHE_TEXT.trim(),
        noNotice: false,
      },
    ]);
  });

  it("adds the notices that the Jackson libraries ship", () => {
    const uses = collectAndroidUses([{ group: "com.fasterxml.jackson.core", artifact: "jackson-core", version: "2.15.3" }], texts);

    expect(uses.map((use) => use.license.id)).toEqual(["Apache-2.0", "NOTICE"]);
    expect(uses[1].text).toBe("Jackson notices");
  });

  it("fails for another Jackson version, whose notices have not been copied", () => {
    const libraries = [{ group: "com.fasterxml.jackson.core", artifact: "jackson-core", version: "2.16.0" }];

    expect(() => collectAndroidUses(libraries, texts)).toThrow(/jackson-core.*2\.16\.0.*android-notices\.txt/s);
  });

  it("fails for a library of a family nobody has checked the licence of", () => {
    const libraries = [{ group: "com.unknown", artifact: "thing", version: "1.0" }];

    expect(() => collectAndroidUses(libraries, texts)).toThrow(/com\.unknown:thing/);
  });
});

describe("extractCreditNotice", () => {
  const markdown = [
    "# 제3자 고지",
    "",
    "## example-owner/example-viewer",
    "",
    "- 저장소: <https://github.com/example-owner/example-viewer>",
    "- 라이선스: MIT",
    "",
    "```text",
    "MIT License",
    "",
    "Copyright (c) 2026 Example",
    "```",
    "",
    "## Other",
    "",
    "```text",
    "not this one",
    "```",
  ].join("\n");

  it("returns the repository and the licence text of the credited project", () => {
    expect(extractCreditNotice(markdown, "example-owner/example-viewer")).toEqual({
      name: "example-owner/example-viewer",
      url: "https://github.com/example-owner/example-viewer",
      text: "MIT License\n\nCopyright (c) 2026 Example",
    });
  });

  it("fails when the section or its text block is gone", () => {
    expect(() => extractCreditNotice(markdown, "missing/project")).toThrow(/missing\/project/);
    expect(() => extractCreditNotice("## a/b\n\nno block\n", "a/b")).toThrow(/a\/b/);
  });
});
