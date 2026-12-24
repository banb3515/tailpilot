import { createContext, useContext, useEffect, useMemo } from 'react';
import type { ReactNode } from 'react';
import { detectLocale, translatorFor } from './translate';
import type { Locale, Translate } from './translate';

export type { MessageKey } from './en';
export type { Locale, MessageParams, Translate } from './translate';
export { DEFAULT_LOCALE, FALLBACK_LOCALE, createTranslator, detectLocale, pickLocale } from './translate';

export interface I18n {
  locale: Locale;
  t: Translate;
}

function createI18n(locale: Locale): I18n {
  return { locale, t: translatorFor(locale) };
}

const I18nContext = createContext<I18n | null>(null);

type Props = {
  /** 주지 않으면 `navigator.language` 로 고른다. */
  locale?: Locale;
  children: ReactNode;
};

export function I18nProvider({ locale, children }: Props) {
  const resolved = useMemo(() => locale ?? detectLocale(), [locale]);
  const value = useMemo(() => createI18n(resolved), [resolved]);

  useEffect(() => {
    document.documentElement.lang = resolved;
  }, [resolved]);

  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export function useI18n(): I18n {
  const value = useContext(I18nContext);
  if (!value) throw new Error('useI18n must be used inside <I18nProvider>');
  return value;
}
