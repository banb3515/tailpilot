// 라이선스 본문을 다루는 작은 도우미. 파일 시스템을 건드리지 않는다.
import crypto from "node:crypto";

/** 글의 SHA-256(소문자 16진수). CRLF 로 받은 체크아웃에서도 같은 값이 나오게 LF 로 맞춘 뒤 센다. */
export function sha256(text) {
  return crypto.createHash("sha256").update(text.replace(/\r\n/g, "\n"), "utf8").digest("hex");
}

/** 출력에 넣을 모양으로 다듬는다: LF, 줄 끝 공백 없음, 앞뒤 빈 줄 없음. 들여쓰기와 줄 나눔은 그대로 둔다. */
export function normalizeText(text) {
  const lines = text
    .replace(/^\uFEFF/, "")
    .replace(/\r\n?/g, "\n")
    .split("\n")
    .map((line) => line.replace(/[ \t\f\v]+$/, ""));
  while (lines.length > 0 && lines[0] === "") lines.shift();
  while (lines.length > 0 && lines.at(-1) === "") lines.pop();
  return lines.join("\n");
}

/** 공백과 줄 나눔만 다른 본문을 같은 것으로 묶는 키. 글자가 하나라도 다르면 다른 키다. */
export function textKey(text) {
  return text.replace(/\s+/g, " ").trim();
}

// 이름이 라이선스 파일인지: LICENSE, LICENCE, COPYING, UNLICENSE 로 시작하거나(-MIT, _MIT, .txt 가 붙어도 된다)
// MIT-LICENSE 처럼 그 낱말로 끝나는 것. 소스 파일(licenses.rs)은 아니다.
const LICENSE_FILE_NAME = /^(?:licen[cs]e|copying|unlicen[cs]e)(?:$|[._-])|[._-]licen[cs]e(?:$|[._-])/i;
const NOTICE_FILE_NAME = /^notice(?:$|[._-])|third[-_ ]?party/i;
const SOURCE_FILE_NAME = /\.(?:rs|c|h|cc|cpp|s|asm|pl|py|js|ts|go|java|kt|toml|json)$/i;

export function isLicenseFileName(name) {
  return LICENSE_FILE_NAME.test(name) && !SOURCE_FILE_NAME.test(name);
}

/** 라이브러리가 따로 실어 보내는 고지 파일인지(NOTICE, LICENSE-THIRD-PARTY 등). */
export function isNoticeFileName(name) {
  return NOTICE_FILE_NAME.test(name) && !SOURCE_FILE_NAME.test(name);
}

// 본문이 그 라이선스인지 알아보는 문장. 공백을 하나로 줄인 본문에서 찾는다.
const SIGNATURES = {
  MIT: "Permission is hereby granted, free of charge, to any person obtaining a copy",
  "Apache-2.0": "Apache License Version 2.0, January 2004",
  "BSD-3-Clause": "Redistribution and use in source and binary forms",
  ISC: "Permission to use, copy, modify, and/or distribute this software for any purpose with or without fee",
  "BSL-1.0": "Boost Software License - Version 1.0",
  "MPL-2.0": "Mozilla Public License Version 2.0",
  "Unicode-3.0": "UNICODE LICENSE V3",
  Zlib: "This software is provided 'as-is', without any express or implied warranty",
};

/** text 가 SPDX id 의 라이선스 본문으로 보이는지. 알아보는 문장이 없는 id 는 false 다. */
export function looksLikeLicense(id, text) {
  const signature = SIGNATURES[id];
  return signature !== undefined && textKey(text).includes(signature);
}

// 표준 본문의 빈칸 줄: "Copyright (c) <year> <copyright holders>", "Copyright (c) <year> <owner>."
const PLACEHOLDER_LINE = /^.*<(?:year|copyright holders?|owner)>.*$/i;

/**
 * 저작권자 자리가 빈칸인 표준 본문에서 그 줄을 뺀다.
 * 라이브러리가 저작권 표시를 어디에도 두지 않았을 때, 채우지 않은 빈칸을 그대로 내보내지 않으려는 것이다.
 */
export function stripPlaceholderNotice(text) {
  const lines = text.replace(/\r\n?/g, "\n").split("\n");
  if (!lines.some((line) => PLACEHOLDER_LINE.test(line))) return { text, hadPlaceholder: false };
  const kept = [];
  let justRemoved = false;
  for (const line of lines) {
    if (PLACEHOLDER_LINE.test(line)) {
      justRemoved = true;
      continue;
    }
    // 뺀 줄의 앞뒤 빈 줄이 겹치지 않게 하나만 남긴다.
    const followsBlank = kept.length === 0 || kept.at(-1).trim() === "";
    if (justRemoved && line.trim() === "" && followsBlank) continue;
    justRemoved = false;
    kept.push(line);
  }
  return { text: normalizeText(kept.join("\n")), hadPlaceholder: true };
}
