// @vitest-environment node
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, describe, expect, it } from "vitest";

import {
  check,
  EXIT_ERROR,
  EXIT_OK,
  EXIT_STALE,
  generate,
  main,
  OUTPUT_FILE,
  REQUIRED_CARGO_ABOUT,
} from "../third-party-licenses.mjs";
import { makeFixtureDir, removeFixtureDir } from "./helpers.mjs";

const REPO_ROOT = fileURLToPath(new URL("../..", import.meta.url));
const MIT_BODY = "Permission is hereby granted, free of charge, to any person obtaining a copy\nof this software";
const REGISTRY = "registry+https://github.com/rust-lang/crates.io-index";

const fixtureDirs = [];

afterEach(() => {
  while (fixtureDirs.length > 0) removeFixtureDir(fixtureDirs.pop());
});

/** 생성에 필요한 파일만 가진 작은 저장소. registry/ 는 cargo 가 크레이트를 풀어 두는 폴더 노릇을 한다. */
function fixtureRepo(extra = {}) {
  const root = makeFixtureDir({
    "Cargo.lock": '[[package]]\nname = "alpha"\nversion = "1.0.0"\n',
    LICENSE: "MIT License\n\nCopyright (c) 2026 owner\n",
    "licenses/about.toml": 'accepted = ["MIT", "Apache-2.0"]\ntargets = ["target-one", "target-two"]\n',
    "licenses/Apache-2.0.txt": "Apache License\nVersion 2.0, January 2004\n",
    "licenses/android-notices.txt": "Jackson notices\n",
    "licenses/WebView2-SDK-LICENSE.txt": "Copyright (C) Example Loader Corp.\n\nRedistribution and use in source and binary forms\n",
    "THIRD_PARTY_NOTICES.md": [
      "## ethan-trackit/tailremote-viewer",
      "",
      "- 저장소: <https://github.com/ethan-trackit/tailremote-viewer>",
      "",
      "```text",
      `MIT License\n\nCopyright (c) 2026 Credited\n\n${MIT_BODY}`,
      "```",
      "",
    ].join("\n"),
    "package.json": JSON.stringify({
      repository: { type: "git", url: "git+https://example.com/owner/app.git" },
      dependencies: { ui: "^1" },
    }),
    "pnpm-lock.yaml": "packages:\n\n  ui@1.2.0:\n    resolution: {integrity: sha512-x}\n",
    "node_modules/ui/package.json": JSON.stringify({ name: "ui", version: "1.2.0", license: "MIT" }),
    "node_modules/ui/LICENSE": `MIT License\n\nCopyright (c) Ui\n\n${MIT_BODY}\n`,
    "src-tauri/gen/android/app/build.gradle.kts": 'dependencies {\n    implementation("androidx.webkit:webkit:1.14.0")\n}\n',
    "src-tauri/gen/android/build.gradle.kts": 'classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:2.2.10")\n',
    "registry/alpha-1.0.0/Cargo.toml": "",
    "registry/alpha-1.0.0/LICENSE-MIT": `Copyright (c) Alpha\n\n${MIT_BODY}\n`,
    // Tauri 크레이트가 가진 Android 모듈처럼, 크레이트 안의 Gradle 파일이 라이브러리를 더 끌어온다.
    "registry/alpha-1.0.0/android/build.gradle.kts": 'implementation("androidx.browser:browser:1.8.0")\n',
    ...extra,
  });
  fixtureDirs.push(root);
  return root;
}

function aboutJson(root, crateName = "alpha") {
  const alpha = {
    name: crateName,
    version: "1.0.0",
    source: REGISTRY,
    authors: ["A <user@example.com>"],
    repository: `https://example.com/${crateName}`,
    manifest_path: path.join(root, "registry", "alpha-1.0.0", "Cargo.toml"),
  };
  return {
    licenses: [
      {
        id: "MIT",
        name: "MIT License",
        text: `Copyright (c) Alpha\n\n${MIT_BODY}\n`,
        source_path: path.join(root, "registry", "alpha-1.0.0", "LICENSE-MIT"),
        used_by: [{ crate: alpha }],
      },
    ],
  };
}

/** cargo 를 흉내 낸다. 부른 명령을 calls 에 남긴다. */
function fakeTools(root, overrides = {}) {
  const calls = [];
  const answers = {
    version: { status: 0, stdout: `cargo-about ${REQUIRED_CARGO_ABOUT}\n`, stderr: "" },
    about: { status: 0, stdout: JSON.stringify(aboutJson(root)), stderr: "" },
    tree: { status: 0, stdout: "app v0.1.0 (/somewhere/app)\nalpha v1.0.0\n", stderr: "" },
    ...overrides,
  };
  const run = (command, args) => {
    calls.push([command, ...args].join(" "));
    if (args[0] === "about" && args[1] === "--version") return answers.version;
    if (args[0] === "about") return answers.about;
    if (args[0] === "tree") return answers.tree;
    throw new Error(`예상하지 못한 명령: ${command} ${args.join(" ")}`);
  };
  return { run, calls };
}

function runMain(args, root, tools) {
  const output = { stdout: "", stderr: "" };
  const io = {
    stdout: (text) => { output.stdout += text; },
    stderr: (text) => { output.stderr += text; },
  };
  return { code: main(args, io, { root, ...tools }), ...output };
}

describe("the committed licence file", () => {
  // 낡음 검사. Cargo.lock, 앱에 실리는 npm 꾸러미, Android 의 Gradle 의존성, licenses/ 의 입력이 바뀌었는데
  // licenses/THIRD_PARTY_LICENSES.txt 를 다시 만들지 않았으면 여기서 실패한다. `pnpm licenses:generate` 로 다시 만든다.
  it("was generated from the current lockfiles and inputs", () => {
    expect(check(REPO_ROOT)).toEqual([]);
  });

  it("is the file that tauri.conf.json bundles into every package", () => {
    const config = JSON.parse(fs.readFileSync(path.join(REPO_ROOT, "src-tauri", "tauri.conf.json"), "utf8"));

    expect(config.bundle.resources).toMatchObject({ [`../${OUTPUT_FILE}`]: path.basename(OUTPUT_FILE) });
  });
});

describe("generate", () => {
  it("writes one file with the texts of crates, npm packages, Android libraries and the project itself", () => {
    const root = fixtureRepo();

    const summary = generate(root, fakeTools(root));

    const text = fs.readFileSync(path.join(root, OUTPUT_FILE), "utf8");
    expect(summary).toMatchObject({ crates: 1, npm: 1, android: 3 });
    expect(text).toContain("Copyright (c) 2026 owner");
    expect(text).toContain("alpha 1.0.0 - https://example.com/alpha");
    expect(text).toContain("Copyright (c) Alpha");
    expect(text).toContain("ui 1.2.0 (npm package)");
    expect(text).toContain("androidx.webkit:webkit 1.14.0 (Android library)");
    expect(text).toContain("androidx.browser:browser 1.8.0 (Android library)");
    expect(text).toContain("org.jetbrains.kotlin:kotlin-stdlib 2.2.10 (Android library)");
    expect(text).toContain("Rust standard library");
    expect(text).toContain("Copyright (c) 2026 Credited");
    expect(text).toContain("Apache License\nVersion 2.0, January 2004");
  });

  it("says where the project's source is, as package.json names the repository", () => {
    const root = fixtureRepo();

    generate(root, fakeTools(root));

    const text = fs.readFileSync(path.join(root, OUTPUT_FILE), "utf8");
    expect(text).toContain("Its source code is at\nhttps://example.com/owner/app\n");
  });

  it("fails when package.json does not name the repository", () => {
    const root = fixtureRepo({ "package.json": JSON.stringify({ dependencies: { ui: "^1" } }) });

    expect(() => generate(root, fakeTools(root))).toThrow(/repository/);
  });

  it("adds the licence of the WebView2 loader only when the crate that links it in is used", () => {
    const root = fixtureRepo();
    generate(root, fakeTools(root));
    const without = fs.readFileSync(path.join(root, OUTPUT_FILE), "utf8");
    const linking = {
      about: { status: 0, stdout: JSON.stringify(aboutJson(root, "webview2-com-sys")), stderr: "" },
      tree: { status: 0, stdout: "webview2-com-sys v1.0.0\n", stderr: "" },
    };

    generate(root, fakeTools(root, linking));

    const withLoader = fs.readFileSync(path.join(root, OUTPUT_FILE), "utf8");
    expect(without).not.toContain("Example Loader Corp.");
    expect(withLoader).toContain("Copyright (C) Example Loader Corp.");
    expect(withLoader).toMatch(/WebView2 loader.*webview2-com-sys/);
  });

  it("produces a file that passes the check and contains no path of this computer", () => {
    const root = fixtureRepo();

    generate(root, fakeTools(root));

    expect(check(root)).toEqual([]);
    expect(fs.readFileSync(path.join(root, OUTPUT_FILE), "utf8")).not.toContain(root);
  });

  it("gives the same bytes when run twice", () => {
    const root = fixtureRepo();
    generate(root, fakeTools(root));
    const first = fs.readFileSync(path.join(root, OUTPUT_FILE), "utf8");

    generate(root, fakeTools(root));

    expect(fs.readFileSync(path.join(root, OUTPUT_FILE), "utf8")).toBe(first);
  });

  it("asks cargo-about for the app crate with the lockfile untouched, and cargo for each target", () => {
    const root = fixtureRepo();
    const tools = fakeTools(root);

    generate(root, tools);

    const about = tools.calls.find((call) => call.startsWith("cargo about generate"));
    expect(about).toContain("--locked");
    expect(about).toContain("--format json");
    expect(about).toContain(path.join("licenses", "about.toml"));
    expect(about).toContain(path.join("src-tauri", "Cargo.toml"));
    const trees = tools.calls.filter((call) => call.startsWith("cargo tree"));
    expect(trees.map((call) => /--target (\S+)/.exec(call)[1])).toEqual(["target-one", "target-two"]);
    expect(trees.every((call) => call.includes("--locked") && call.includes("normal,no-proc-macro"))).toBe(true);
  });

  it("refuses another cargo-about version, which could give different texts", () => {
    const root = fixtureRepo();
    const tools = fakeTools(root, { version: { status: 0, stdout: "cargo-about 0.1.0\n", stderr: "" } });

    expect(() => generate(root, tools)).toThrow(new RegExp(`cargo-about@${REQUIRED_CARGO_ABOUT.replaceAll(".", "\\.")}`));
    expect(fs.existsSync(path.join(root, OUTPUT_FILE))).toBe(false);
  });

  it("refuses to generate from installed npm packages that differ from pnpm-lock.yaml", () => {
    const root = fixtureRepo({ "pnpm-lock.yaml": "packages:\n\n  ui@1.1.0:\n    resolution: {integrity: sha512-x}\n" });

    expect(() => generate(root, fakeTools(root))).toThrow(/ui@1\.2\.0.*pnpm install/s);
    expect(fs.existsSync(path.join(root, OUTPUT_FILE))).toBe(false);
  });

  it("explains how to install cargo-about when it is missing", () => {
    const root = fixtureRepo();
    const tools = fakeTools(root, { version: { status: 101, stdout: "", stderr: "error: no such command: `about`\n" } });

    expect(() => generate(root, tools)).toThrow(/cargo install --locked cargo-about@.* --features cli/);
  });

  it("stops when cargo-about warns, for example when it could not fetch a licence file", () => {
    const root = fixtureRepo();
    const warning = "2026-01-01T00:00:00Z [\u001b[33mWARN\u001b[0m] failed to validate all files specified in clarification\n";
    const tools = fakeTools(root, { about: { status: 0, stdout: JSON.stringify(aboutJson(root)), stderr: warning } });

    expect(() => generate(root, tools)).toThrow(/failed to validate/);
    expect(fs.existsSync(path.join(root, OUTPUT_FILE))).toBe(false);
  });

  it("stops when cargo-about fails", () => {
    const root = fixtureRepo();
    const tools = fakeTools(root, { about: { status: 1, stdout: "", stderr: "error: license not accepted\n" } });

    expect(() => generate(root, tools)).toThrow(/license not accepted/);
  });

  it("stops when cargo lists a runtime crate that cargo-about left out", () => {
    const root = fixtureRepo();
    const tools = fakeTools(root, { tree: { status: 0, stdout: "alpha v1.0.0\nomitted v2.0.0\n", stderr: "" } });

    expect(() => generate(root, tools)).toThrow(/omitted 2\.0\.0/);
  });
});

describe("check", () => {
  it("reports a lockfile that changed after the file was generated", () => {
    const root = fixtureRepo();
    generate(root, fakeTools(root));

    fs.appendFileSync(path.join(root, "Cargo.lock"), '\n[[package]]\nname = "beta"\nversion = "2.0.0"\n');

    expect(check(root).join("\n")).toMatch(/Cargo\.lock/);
  });

  it("reports a changed npm package and a changed Android dependency", () => {
    const root = fixtureRepo();
    generate(root, fakeTools(root));

    fs.writeFileSync(path.join(root, "node_modules", "ui", "package.json"), JSON.stringify({ name: "ui", version: "1.3.0", license: "MIT" }));
    fs.appendFileSync(path.join(root, "src-tauri", "gen", "android", "app", "build.gradle.kts"), 'implementation("androidx.core:core-ktx:1.9.0")\n');

    const problems = check(root).join("\n");
    expect(problems).toContain("ui@1.3.0");
    expect(problems).toContain("androidx.core:core-ktx:1.9.0");
    // 설치된 것이 잠금 파일과 다르다는 것도 알린다. 이때는 다시 만들기 전에 설치부터 맞춰야 한다.
    expect(problems).toContain("pnpm install");
  });

  it("reports a repository address that changed in package.json", () => {
    const root = fixtureRepo();
    generate(root, fakeTools(root));

    const manifest = { repository: "https://example.com/moved/app", dependencies: { ui: "^1" } };
    fs.writeFileSync(path.join(root, "package.json"), JSON.stringify(manifest));

    expect(check(root).join("\n")).toContain("https://example.com/moved/app");
  });

  it("does not mind an edit to the Gradle file that leaves the libraries as they were", () => {
    const root = fixtureRepo();
    generate(root, fakeTools(root));

    fs.appendFileSync(path.join(root, "src-tauri", "gen", "android", "app", "build.gradle.kts"), "// 주석\n");

    expect(check(root)).toEqual([]);
  });

  it("reports a missing file", () => {
    expect(check(fixtureRepo()).join("\n")).toContain(OUTPUT_FILE);
  });
});

describe("main", () => {
  it("generate writes the file and says what it holds", () => {
    const root = fixtureRepo();

    const result = runMain(["generate"], root, fakeTools(root));

    expect(result.code).toBe(EXIT_OK);
    expect(result.stdout).toContain(OUTPUT_FILE);
    expect(result.stdout).not.toContain(root);
  });

  it("check exits 0 for a fresh file and 1 for a stale one, naming the command that fixes it", () => {
    const root = fixtureRepo();
    generate(root, fakeTools(root));
    expect(runMain(["check"], root).code).toBe(EXIT_OK);

    fs.appendFileSync(path.join(root, "Cargo.lock"), "# changed\n");
    const stale = runMain(["check"], root);

    expect(stale.code).toBe(EXIT_STALE);
    expect(stale.stderr).toContain("pnpm licenses:generate");
  });

  it("exits 2 for a failed generation and for an unknown command", () => {
    const root = fixtureRepo();
    const failing = fakeTools(root, { about: { status: 1, stdout: "", stderr: "error: boom\n" } });

    expect(runMain(["generate"], root, failing).code).toBe(EXIT_ERROR);
    expect(runMain(["publish"], root).code).toBe(EXIT_ERROR);
    expect(runMain([], root).code).toBe(EXIT_ERROR);
  });

  it("prints the usage for --help", () => {
    const result = runMain(["--help"], fixtureRepo());

    expect(result.code).toBe(EXIT_OK);
    expect(result.stdout).toContain("generate");
    expect(result.stdout).toContain("check");
  });
});
