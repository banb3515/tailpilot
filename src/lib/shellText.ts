// 셸이 준 설명 문구를 지금 화면 언어에 그대로 내도 되는지 가린다.

import type { Locale } from '../i18n';

/** 한글 자모(U+1100~11FF), 호환용 자모(U+3130~318F), 음절(U+AC00~D7A3). */
const HANGUL_PATTERN = /[\u1100-\u11FF\u3130-\u318F\uAC00-\uD7A3]/;

/**
 * 셸이 준 설명을 지금 화면 언어로 읽을 수 있으면 그대로, 아니면 `null` 을 돌려준다.
 *
 * 셸(Rust)이 스스로 쓴 오류 문구는 한국어뿐이다. 영어 화면에 그대로 내면 읽을 수 없는 줄이 되므로 뺀다.
 * 영어 이유를 한국어 문장으로 감싼 것도 통째로 뺀다. 반쪽만 읽히는 줄은 없는 것보다 낫지 않다.
 * 호스트·Tailscale·OS 가 준 문구는 영어라서 어느 언어의 화면에서나 그대로 보여 준다.
 *
 * 장치 이름이나 별칭처럼 사용자가 정한 글에는 쓰지 않는다. 그것은 설명이 아니라 내용이다.
 */
export function readableShellText(locale: Locale, text: string | null | undefined): string | null {
  if (!text) return null;
  if (locale !== 'ko' && HANGUL_PATTERN.test(text)) return null;
  return text;
}
