import { CrashScreen, ErrorBoundary } from './components/ErrorBoundary';
import { I18nProvider } from './i18n';
import type { Locale } from './i18n';
import { Launcher } from './screens/Launcher';

type Props = {
  /** 주지 않으면 시스템 언어를 따른다. 테스트에서 언어를 고정할 때 쓴다. */
  locale?: Locale;
};

function App({ locale }: Props) {
  return (
    <I18nProvider locale={locale}>
      <ErrorBoundary fallback={(error) => <CrashScreen error={error} />}>
        <Launcher />
      </ErrorBoundary>
    </I18nProvider>
  );
}

export default App;
