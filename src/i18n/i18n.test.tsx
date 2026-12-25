import { render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { en } from './en';
import { ko } from './ko';
import { I18nProvider, createTranslator, detectLocale, pickLocale, useI18n } from './index';
import type { MessageKey } from './index';
import { translatorFor } from './translate';

/** 문장의 끝: 마침표·물음표·느낌표·말줄임표 뒤에 빈칸이 오거나 글이 끝난다. 닫는 따옴표와 괄호는 그 사이에 올 수 있다. */
const SENTENCE_END_PATTERN = /[.?!…][”」)]*(?=\s|$)/g;
const MAX_SENTENCES_PER_PARAGRAPH = 2;

function Sample() {
  const { t, locale } = useI18n();
  return <p data-locale={locale}>{t('header.addDevice')}</p>;
}

describe('pickLocale', () => {
  it.each(['ko', 'ko-KR', 'KO-kr'])('chooses Korean for %s', (language) => {
    expect(pickLocale(language)).toBe('ko');
  });

  it.each(['en-US', 'ja-JP', 'fr', 'kok-IN'])('falls back to English for %s', (language) => {
    expect(pickLocale(language)).toBe('en');
  });

  it.each([undefined, null, '', '  '])('uses Korean when the language is unknown (%j)', (language) => {
    expect(pickLocale(language)).toBe('ko');
  });
});

describe('detectLocale', () => {
  it('reads navigator.language', () => {
    vi.spyOn(window.navigator, 'language', 'get').mockReturnValue('ko-KR');
    expect(detectLocale()).toBe('ko');

    vi.spyOn(window.navigator, 'language', 'get').mockReturnValue('de-DE');
    expect(detectLocale()).toBe('en');
  });
});

describe('dictionaries', () => {
  it('have the same keys in Korean and English', () => {
    expect(Object.keys(ko).sort()).toEqual(Object.keys(en).sort());
  });

  it('use the same placeholders in both languages', () => {
    const placeholders = (text: string) => (text.match(/\{\w+\}/g) ?? []).sort();

    for (const key of Object.keys(en) as Array<keyof typeof en>) {
      expect(placeholders(ko[key]), key).toEqual(placeholders(en[key]));
    }
  });

  // 문구 안의 줄바꿈은 문단을 가른다(src/lib/prose.ts). 두 언어가 같은 자리에서 같은 수의 문단으로 보여야 한다.
  it('break every message into the same number of paragraphs in both languages', () => {
    for (const key of Object.keys(en) as MessageKey[]) {
      expect(ko[key].split('\n'), key).toHaveLength(en[key].split('\n').length);
    }
  });

  it('have no empty paragraph and no space at either end of one', () => {
    for (const [locale, dictionary] of Object.entries({ ko, en })) {
      for (const key of Object.keys(en) as MessageKey[]) {
        for (const paragraph of dictionary[key].split('\n')) {
          expect(paragraph, `${locale} ${key}`).not.toBe('');
          expect(paragraph, `${locale} ${key}`).toBe(paragraph.trim());
        }
      }
    }
  });

  it('keep every paragraph to two sentences at most', () => {
    const sentences = (paragraph: string) => paragraph.match(SENTENCE_END_PATTERN)?.length ?? 0;

    for (const [locale, dictionary] of Object.entries({ ko, en })) {
      for (const key of Object.keys(en) as MessageKey[]) {
        for (const paragraph of dictionary[key].split('\n')) {
          expect(sentences(paragraph), `${locale} ${key}: ${paragraph}`).toBeLessThanOrEqual(MAX_SENTENCES_PER_PARAGRAPH);
        }
      }
    }
  });

  // 화면에 보이는 이름은 한국어는 낫표, 영어는 굽은 따옴표로 감싼다. 그래야 화면이 그 이름을 한 줄에 묶을 수 있다.
  it('quote the same UI names in both languages', () => {
    const count = (text: string, pattern: RegExp) => text.match(pattern)?.length ?? 0;

    for (const key of Object.keys(en) as MessageKey[]) {
      expect(count(ko[key], /「[^「」]*」/g), key).toBe(count(en[key], /“[^“”]*”/g));
    }
  });

  it('use the labels the spec names for the Korean screen', () => {
    const t = translatorFor('ko');

    expect(t('header.addDevice')).toBe('장치 추가');
    expect(t('group.online')).toBe('연결 가능');
    expect(t('group.needsPairing')).toBe('인증 필요');
    expect(t('group.probing')).toBe('확인 중');
    expect(t('group.offline')).toBe('오프라인');
    expect(t('device.connect')).toBe('연결');
    expect(t('device.showWindow')).toBe('창 보기');
    expect(t('footer.tested', { version: 'v2.4.0' })).toBe('TailRemote v2.4.0 기준 확인');
  });
});

describe('createTranslator', () => {
  it('fills in placeholders', () => {
    expect(translatorFor('en')('path.latency', { ms: 39 })).toBe('39 ms');
  });

  it('leaves a placeholder alone when no value was given', () => {
    expect(translatorFor('en')('path.latency')).toBe('{ms} ms');
  });

  it('falls back to English for a key the dictionary lacks', () => {
    const t = createTranslator({ 'header.refresh': '새로 고침' });

    expect(t('header.refresh')).toBe('새로 고침');
    expect(t('header.addDevice')).toBe('Add device');
  });

  it('shows the key itself when no dictionary has it', () => {
    expect(createTranslator({}, {})('header.addDevice')).toBe('header.addDevice');
  });
});

describe('I18nProvider', () => {
  it('uses the given locale and sets the document language', () => {
    render(
      <I18nProvider locale="ko">
        <Sample />
      </I18nProvider>,
    );

    expect(screen.getByText('장치 추가')).toHaveAttribute('data-locale', 'ko');
    expect(document.documentElement.lang).toBe('ko');
  });

  it('falls back to English when the browser language is not Korean', () => {
    vi.spyOn(window.navigator, 'language', 'get').mockReturnValue('fr-FR');

    render(
      <I18nProvider>
        <Sample />
      </I18nProvider>,
    );

    expect(screen.getByText('Add device')).toBeInTheDocument();
  });
});
