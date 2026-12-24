import { render } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { UserEvent } from '@testing-library/user-event';
import App from '../App';
import type { Locale } from '../i18n';
import type { DiscoveryReport } from '../lib/types';
import { installFakeBackend } from './fakeBackend';
import type { FakeBackend } from './fakeBackend';
import { makeReport } from './factories';

export interface RenderedApp {
  backend: FakeBackend;
  user: UserEvent;
}

interface RenderAppOptions {
  /** `refresh_devices` 가 돌려줄 결과. */
  report?: DiscoveryReport;
  /** 화면을 그리기 전에 가짜 셸의 응답을 바꾼다. */
  configure?: (backend: FakeBackend) => void;
  locale?: Locale;
}

/** 가짜 셸을 끼우고 첫 화면 전체를 그린다. 기본 언어는 한국어다. */
export function renderApp({ report = makeReport(), configure, locale = 'ko' }: RenderAppOptions = {}): RenderedApp {
  const backend = installFakeBackend(report);
  configure?.(backend);
  const user = userEvent.setup();
  render(<App locale={locale} />);
  return { backend, user };
}
