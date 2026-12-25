// 언어 고르기와 문구 찾기. React 에 기대지 않는 순수 함수다.

import { en } from './en';
import type { MessageKey, Messages } from './en';
import { ko } from './ko';

export type Locale = 'ko' | 'en';
export type MessageParams = Record<string, string | number>;
export type Translate = (key: MessageKey, params?: MessageParams) => string;

/** 언어를 알 수 없을 때 쓰는 기본 언어. */
export const DEFAULT_LOCALE: Locale = 'ko';
/** 지원하지 않는 언어일 때 쓰는 언어. */
export const FALLBACK_LOCALE: Locale = 'en';

const DICTIONARIES: Record<Locale, Partial<Messages>> = { ko, en };
const PLACEHOLDER_PATTERN = /\{(\w+)\}/g;

/** `navigator.language` 값으로 언어를 고른다. 한국어가 아니면 영어다. */
export function pickLocale(language: string | null | undefined): Locale {
  const tag = language?.trim().toLowerCase();
  if (!tag) return DEFAULT_LOCALE;
  return tag === 'ko' || tag.startsWith('ko-') ? 'ko' : FALLBACK_LOCALE;
}

export function detectLocale(): Locale {
  return pickLocale(typeof navigator === 'undefined' ? undefined : navigator.language);
}

function interpolate(template: string, params: MessageParams | undefined): string {
  if (!params) return template;
  return template.replace(PLACEHOLDER_PATTERN, (placeholder, name: string) =>
    name in params ? String(params[name]) : placeholder,
  );
}

/** 사전에 없는 키는 영어 문구로, 영어에도 없으면 키 그대로 보여 준다. */
export function createTranslator(dictionary: Partial<Messages>, fallback: Partial<Messages> = en): Translate {
  return (key, params) => interpolate(dictionary[key] ?? fallback[key] ?? key, params);
}

export function translatorFor(locale: Locale): Translate {
  return createTranslator(DICTIONARIES[locale]);
}

/**
 * 화면 언어와 그 언어의 문구 찾기.
 * 문구를 고르는 일만 하는 함수는 `t` 만 받는다. 셸이 준 글을 이 언어의 화면에 내도 되는지까지 가려야 하는 함수가 이것을 받는다.
 */
export interface I18n {
  locale: Locale;
  t: Translate;
}

export function i18nFor(locale: Locale): I18n {
  return { locale, t: translatorFor(locale) };
}
