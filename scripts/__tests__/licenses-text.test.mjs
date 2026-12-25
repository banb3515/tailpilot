// @vitest-environment node
import { describe, expect, it } from "vitest";

import {
  isLicenseFileName,
  isNoticeFileName,
  looksLikeLicense,
  normalizeText,
  sha256,
  stripPlaceholderNotice,
  textKey,
} from "../lib/licenses-text.mjs";

describe("normalizeText", () => {
  it("uses LF, drops trailing spaces and surrounding blank lines but keeps indentation", () => {
    const text = "\r\n\r\n    MIT License   \r\n\r\n  Copyright (c) Someone\t\r\n\r\n";

    expect(normalizeText(text)).toBe("    MIT License\n\n  Copyright (c) Someone");
  });

  it("removes a byte order mark", () => {
    expect(normalizeText("\uFEFFMIT License\n")).toBe("MIT License");
  });
});

describe("textKey", () => {
  it("is the same for texts that differ only in whitespace", () => {
    const wrapped = "Permission is hereby granted,\n   free of charge";
    const flat = "Permission is hereby granted, free of charge\n";

    expect(textKey(wrapped)).toBe(textKey(flat));
  });

  it("differs when the copyright line differs", () => {
    expect(textKey("Copyright (c) A\n\nPermission")).not.toBe(textKey("Copyright (c) B\n\nPermission"));
  });
});

describe("sha256", () => {
  it("hashes text as UTF-8 and returns lowercase hex", () => {
    expect(sha256("abc")).toBe("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
  });

  it("gives the same value for LF and CRLF checkouts of the same file", () => {
    expect(sha256("a\r\nb\r\n")).toBe(sha256("a\nb\n"));
  });
});

describe("isLicenseFileName", () => {
  it.each([
    "LICENSE",
    "LICENCE",
    "LICENSE-MIT",
    "LICENSE.txt",
    "LICENSE-APACHE.md",
    "license-mit",
    "LICENSE_MIT",
    "LICENSE-THIRD-PARTY",
    "MIT-LICENSE",
    "COPYING",
    "UNLICENSE",
  ])("accepts %s", (name) => {
    expect(isLicenseFileName(name)).toBe(true);
  });

  it.each(["mod.rs", "ecp_nistz384.h", "README.md", "licenses.rs", "Cargo.toml", "COPYRIGHT-RUST.txt"])(
    "rejects %s",
    (name) => {
      expect(isLicenseFileName(name)).toBe(false);
    },
  );
});

describe("isNoticeFileName", () => {
  it.each(["NOTICE", "NOTICE.txt", "LICENSE-THIRD-PARTY", "THIRD-PARTY-NOTICES.md", "ThirdPartyNotices.txt"])(
    "accepts %s",
    (name) => {
      expect(isNoticeFileName(name)).toBe(true);
    },
  );

  it.each(["LICENSE", "LICENSE-MIT", "notice.rs", "README.md"])("rejects %s", (name) => {
    expect(isNoticeFileName(name)).toBe(false);
  });
});

describe("looksLikeLicense", () => {
  const mit = "    MIT License\n\n    Permission is hereby granted, free of charge, to any\n    person obtaining a copy";

  it("recognises a licence text whatever its wrapping and indentation", () => {
    expect(looksLikeLicense("MIT", mit)).toBe(true);
    expect(looksLikeLicense("Apache-2.0", "\n   Apache License\n   Version 2.0, January 2004\n")).toBe(true);
  });

  it("does not take one licence for another", () => {
    expect(looksLikeLicense("Apache-2.0", mit)).toBe(false);
    expect(looksLikeLicense("MIT", "Redistribution and use in source and binary forms")).toBe(false);
  });

  it("answers false for a licence it has no signature for", () => {
    expect(looksLikeLicense("CDLA-Permissive-2.0", mit)).toBe(false);
  });
});

describe("stripPlaceholderNotice", () => {
  it("removes the template copyright line of a canonical MIT text", () => {
    const canonical = "MIT License\n\nCopyright (c) <year> <copyright holders>\n\nPermission is hereby granted";

    expect(stripPlaceholderNotice(canonical)).toEqual({
      text: "MIT License\n\nPermission is hereby granted",
      hadPlaceholder: true,
    });
  });

  it("removes the template line at the top of a canonical BSD text", () => {
    const canonical = "Copyright (c) <year> <owner>. \n\nRedistribution and use";

    expect(stripPlaceholderNotice(canonical)).toEqual({ text: "Redistribution and use", hadPlaceholder: true });
  });

  it("leaves a real notice alone", () => {
    const real = "Copyright (c) 2016 Example, Inc.\n\nRedistribution and use";

    expect(stripPlaceholderNotice(real)).toEqual({ text: real, hadPlaceholder: false });
  });

  it("keeps the fill-in appendix of the Apache licence, which is part of the official text", () => {
    const apache = "Apache License\n\n   Copyright [yyyy] [name of copyright owner]\n";

    expect(stripPlaceholderNotice(apache).hadPlaceholder).toBe(false);
  });
});
