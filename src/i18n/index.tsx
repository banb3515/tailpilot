import { createContext, useContext, useEffect, useMemo } from 'react';
import type { ReactNode } from 'react';
import { detectLocale, i18nFor } from './translate';
import type { I18n, Locale } from './translate';

export type { MessageKey } from './en';
export type { I18n, Locale, MessageParams, Translate } from './translate';
export { DEFAULT_LOCALE, FALLBACK_LOCALE, createTranslator, detectLocale, pickLocale } from './translate';

const I18nContext = createContext<I18n | null>(null);

type Props = {
  /** 주지 않으면 `navigator.language` 로 고른다. */
  locale?: Locale;
  children: ReactNode;
};

export function I18nProvider({ locale, children }: Props) {
  const resolved = useMemo(() => locale ?? detectLocale(), [locale]);
  const value = useMemo(() => i18nFor(resolved), [resolved]);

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
