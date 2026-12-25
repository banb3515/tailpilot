// @vitest-environment node
import { describe, expect, it } from "vitest";

import {
  assembleDocument,
  checkDocument,
  componentLabel,
  groupUses,
  renderBody,
  splitDocument,
} from "../lib/licenses-render.mjs";

const MIT = { id: "MIT", name: "MIT License" };
const APACHE = { id: "Apache-2.0", name: "Apache License 2.0" };
const MPL = { id: "MPL-2.0", name: "Mozilla Public License 2.0" };
const NOTICE = { id: "NOTICE", name: "Additional notices shipped with a component" };

function crate(name, version = "1.0.0", extra = {}) {
  return { kind: "crate", name, version, url: `https://example.com/${name}`, authors: null, ...extra };
}

function use(component, license, text, noNotice = false) {
  return { component, license, text, noNotice };
}

const mitOf = (holder) => `Copyright (c) ${holder}\n\nPermission is hereby granted, free of charge`;

describe("componentLabel", () => {
  it("names each kind of component so a reader can tell where it comes from", () => {
    expect(componentLabel(crate("serde", "1.0.230"))).toBe("serde 1.0.230 - https://example.com/serde");
    expect(componentLabel({ kind: "npm", name: "react", version: "19.3.1", url: "https://npm.example/react" })).toBe(
      "react 19.3.1 (npm package) - https://npm.example/react",
    );
    expect(
      componentLabel({ kind: "android", name: "androidx.webkit:webkit", version: "1.14.0", url: "https://a.example" }),
    ).toBe("androidx.webkit:webkit 1.14.0 (Android library) - https://a.example");
    expect(componentLabel({ kind: "other", name: "Rust standard library", version: null, url: "https://r.example" })).toBe(
      "Rust standard library - https://r.example",
    );
  });

  it("adds the authors only when asked, for components that ship no notice", () => {
    const bare = crate("bare", "0.3.0", { authors: "Jane Doe" });

    expect(componentLabel(bare)).not.toContain("Jane Doe");
    expect(componentLabel(bare, { withAuthors: true })).toBe("bare 0.3.0 - https://example.com/bare [authors: Jane Doe]");
  });
});

describe("groupUses", () => {
  it("prints one text for components whose texts differ only in whitespace, the most common variant", () => {
    const wrapped = "Copyright (c) X\n\nPermission is hereby granted,\nfree of charge";
    const flat = "Copyright (c) X\n\nPermission is hereby granted, free of charge";
    const uses = [use(crate("a"), MIT, wrapped), use(crate("b"), MIT, flat), use(crate("c"), MIT, flat)];

    const sections = groupUses(uses);

    expect(sections).toHaveLength(1);
    expect(sections[0].groups).toHaveLength(1);
    expect(sections[0].groups[0].text).toBe(flat);
    expect(sections[0].groups[0].components.map((item) => item.name)).toEqual(["a", "b", "c"]);
  });

  it("keeps texts with different copyright lines apart, the most used first", () => {
    const uses = [use(crate("solo"), MIT, mitOf("Solo")), use(crate("x"), MIT, mitOf("Team")), use(crate("y"), MIT, mitOf("Team"))];

    const [section] = groupUses(uses);

    expect(section.groups.map((group) => group.components.map((item) => item.name))).toEqual([["x", "y"], ["solo"]]);
  });

  it("keeps components without a notice of their own apart from those that have the same text as a file", () => {
    const text = "MIT License\n\nPermission is hereby granted, free of charge";
    const uses = [use(crate("has-file"), MIT, text), use(crate("bare"), MIT, text, true)];

    const [section] = groupUses(uses);

    expect(section.groups.map((group) => [group.noNotice, group.components[0].name])).toEqual([
      [false, "has-file"],
      [true, "bare"],
    ]);
  });

  it("orders licences by the number of components and puts the extra notices last", () => {
    const uses = [
      use(crate("n"), NOTICE, "notice text"),
      use(crate("n"), APACHE, "Apache License"),
      use(crate("m1"), MIT, mitOf("A")),
      use(crate("m2"), MIT, mitOf("B")),
    ];

    expect(groupUses(uses).map((section) => section.license.id)).toEqual(["MIT", "Apache-2.0", "NOTICE"]);
  });

  it("lists a component once under a text even when it reaches that text twice", () => {
    const text = mitOf("Same");
    const serde = crate("serde");

    const [section] = groupUses([use(serde, MIT, text), use(serde, MIT, `${text}\n`)]);

    expect(section.groups[0].components).toEqual([serde]);
  });
});

function sampleBody(overrides = {}) {
  const uses = [
    use(crate("zeta"), MIT, mitOf("Zeta")),
    use(crate("alpha"), MIT, mitOf("Alpha")),
    use(crate("bare", "0.3.0", { authors: "Jane Doe" }), MIT, "MIT License\n\nPermission is hereby granted, free of charge", true),
    use(crate("css"), MPL, "Mozilla Public License Version 2.0"),
    use({ kind: "npm", name: "react", version: "19.3.1", url: "https://npm.example/react" }, MIT, mitOf("Meta")),
    use({ kind: "android", name: "androidx.webkit:webkit", version: "1.14.0", url: "https://a.example" }, APACHE, "Apache License"),
    use({ kind: "other", name: "Rust standard library", version: null, url: "https://r.example" }, APACHE, "Apache License"),
  ];
  return renderBody({
    project: { name: "TailPilot", url: "https://example.com/tailpilot", licenseText: "MIT License\n\nCopyright (c) 2026 owner" },
    uses,
    mpl: [{ label: "css 1.0.0", repository: "https://example.com/css", page: "https://crates.io/crates/css/1.0.0" }],
    ...overrides,
  });
}

describe("renderBody", () => {
  it("starts with the project's own licence and says where the source is", () => {
    const body = sampleBody();

    expect(body.startsWith("TailPilot third-party notices\n")).toBe(true);
    expect(body).toContain("https://example.com/tailpilot");
    expect(body.indexOf("Copyright (c) 2026 owner")).toBeLessThan(body.indexOf("Copyright (c) Alpha"));
  });

  it("counts the components of each kind", () => {
    const body = sampleBody();

    expect(body).toMatch(/Rust crates\s+4\b/);
    expect(body).toMatch(/npm packages\s+1\b/);
    expect(body).toMatch(/Android libraries\s+1\b/);
  });

  it("tells where to get the source of the MPL-2.0 components", () => {
    const body = sampleBody();
    const section = body.slice(body.indexOf("Source code of the MPL-2.0 components"));

    expect(section).toContain("css 1.0.0");
    expect(section).toContain("https://crates.io/crates/css/1.0.0");
    expect(section).toContain("https://example.com/css");
  });

  it("prints every licence text with the components it applies to above it", () => {
    const body = sampleBody();
    const alpha = body.indexOf("alpha 1.0.0 - https://example.com/alpha");

    expect(alpha).toBeGreaterThan(-1);
    expect(body.indexOf("Copyright (c) Alpha")).toBeGreaterThan(alpha);
    expect(body).toContain("react 19.3.1 (npm package)");
    expect(body).toContain("androidx.webkit:webkit 1.14.0 (Android library)");
  });

  it("names the authors of a component that ships no notice and says why", () => {
    const body = sampleBody();

    expect(body).toContain("bare 0.3.0 - https://example.com/bare [authors: Jane Doe]");
    expect(body).toMatch(/without a licence file or copyright notice of their own/);
  });

  it("does not depend on the order the uses arrive in", () => {
    const body = sampleBody();
    const reordered = renderBody({
      project: { name: "TailPilot", url: "https://example.com/tailpilot", licenseText: "MIT License\n\nCopyright (c) 2026 owner" },
      uses: [
        use({ kind: "other", name: "Rust standard library", version: null, url: "https://r.example" }, APACHE, "Apache License"),
        use({ kind: "android", name: "androidx.webkit:webkit", version: "1.14.0", url: "https://a.example" }, APACHE, "Apache License"),
        use({ kind: "npm", name: "react", version: "19.3.1", url: "https://npm.example/react" }, MIT, mitOf("Meta")),
        use(crate("css"), MPL, "Mozilla Public License Version 2.0"),
        use(crate("bare", "0.3.0", { authors: "Jane Doe" }), MIT, "MIT License\n\nPermission is hereby granted, free of charge", true),
        use(crate("alpha"), MIT, mitOf("Alpha")),
        use(crate("zeta"), MIT, mitOf("Zeta")),
      ],
      mpl: [{ label: "css 1.0.0", repository: "https://example.com/css", page: "https://crates.io/crates/css/1.0.0" }],
    });

    expect(reordered).toBe(body);
  });

  it("leaves out the MPL-2.0 section when there is no such component", () => {
    expect(sampleBody({ mpl: [] })).not.toContain("Source code of the MPL-2.0 components");
  });
});

describe("assembleDocument and checkDocument", () => {
  const inputs = ["Cargo.lock sha256:aaaa", "npm react@19.3.1"];
  const document = assembleDocument("Title\n\nbody text\n", inputs);

  it("puts the record of the inputs after the body and reads it back", () => {
    expect(document.startsWith("Title\n\nbody text\n")).toBe(true);
    expect(splitDocument(document)).toMatchObject({ body: "Title\n\nbody text\n", inputs });
  });

  it("finds nothing wrong when the inputs are the same", () => {
    expect(checkDocument(document, inputs)).toEqual([]);
  });

  it("reports the input that changed, with both values", () => {
    const problems = checkDocument(document, ["Cargo.lock sha256:bbbb", "npm react@19.3.1"]);

    expect(problems).toHaveLength(1);
    expect(problems[0]).toContain("Cargo.lock sha256:aaaa");
    expect(problems[0]).toContain("Cargo.lock sha256:bbbb");
  });

  it("reports an input that was added or removed", () => {
    expect(checkDocument(document, [...inputs, "android x:y:1"]).join("\n")).toContain("android x:y:1");
    expect(checkDocument(document, ["npm react@19.3.1"]).join("\n")).toContain("Cargo.lock sha256:aaaa");
  });

  it("reports a body that was edited after it was generated", () => {
    const edited = document.replace("body text", "body text, edited");

    expect(checkDocument(edited, inputs).join("\n")).toMatch(/본문/);
  });

  it("reports a file without a record", () => {
    expect(checkDocument("just some text\n", inputs).join("\n")).toMatch(/생성 기록/);
  });

  it("reports a path of the computer that generated the file", () => {
    for (const leaked of ["/Users/tester/.cargo/registry/src/x/LICENSE", "C:\\Users\\tester\\x", "/home/tester/x"]) {
      const withPath = assembleDocument(`Title\n\nsee ${leaked}\n`, inputs);

      expect(checkDocument(withPath, inputs).join("\n")).toMatch(/경로/);
    }
  });
});
