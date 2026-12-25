import type { ReactNode } from 'react';
import { useI18n } from '../i18n';
import type { I18n } from '../i18n';
import type { EmptyContent, Notice } from '../lib/notices';
import { ExternalLink } from './ExternalLink';
import { noticeText } from './noticeContent';
import { Prose } from './Prose';
import type { NoticeAction, NoticeText, NoticeTone } from './noticeContent';
import { AlertIcon, DisplayIcon, InfoIcon, Spinner } from './icons';

export interface NoticeHandlers {
  onAddDevice: () => void;
  onRetry: () => void;
  /** 도움말 링크를 기본 브라우저로 연다(`open_external`). */
  onOpenExternal: (url: string) => void;
}

const TONE_ICONS: Record<NoticeTone, (size: number) => ReactNode> = {
  info: (size) => <InfoIcon size={size} />,
  warning: (size) => <AlertIcon size={size} />,
  danger: (size) => <AlertIcon size={size} />,
};

const BANNER_ICON_SIZE = 18;
const EMPTY_ICON_SIZE = 32;

type ActionsProps = {
  actions: NoticeAction[];
  handlers: NoticeHandlers;
  isRefreshing: boolean;
  /** 빈 화면에서는 첫 버튼을 강조한다. 배너에서는 전부 조용한 버튼이다. */
  isProminent: boolean;
};

function NoticeActions({ actions, handlers, isRefreshing, isProminent }: ActionsProps) {
  const { t } = useI18n();
  if (actions.length === 0) return null;

  return (
    <div className="notice__actions">
      {actions.map((action, index) => {
        const buttonClass = isProminent && index === 0 ? 'button button--primary' : 'button';
        if (action.type === 'addDevice') {
          return (
            <button key="add" type="button" className={buttonClass} onClick={handlers.onAddDevice}>
              {t('header.addDevice')}
            </button>
          );
        }
        if (action.type === 'retry') {
          // `disabled` 로 막으면 누르는 순간 포커스가 문서 바탕으로 떨어진다. 포커스는 두고 누르는 것만 막는다.
          return (
            <button
              key="retry"
              type="button"
              className={buttonClass}
              aria-disabled={isRefreshing}
              onClick={isRefreshing ? undefined : handlers.onRetry}
            >
              {t(action.labelKey)}
            </button>
          );
        }
        return (
          <ExternalLink key={action.url} url={action.url} label={t(action.labelKey)} onOpen={handlers.onOpenExternal} />
        );
      })}
    </div>
  );
}

type BannerProps = {
  notice: Notice;
  handlers: NoticeHandlers;
  isRefreshing: boolean;
};

/** 목록 위에 얇게 깔리는 알림. */
export function NoticeBanner({ notice, handlers, isRefreshing }: BannerProps) {
  const i18n = useI18n();
  const text = noticeText(i18n, notice);

  return (
    <section className={`notice notice--${text.tone}`} data-notice={notice.kind}>
      <span className="notice__icon">{TONE_ICONS[text.tone](BANNER_ICON_SIZE)}</span>
      <div className="notice__text">
        <h2 className="notice__title">{text.title}</h2>
        {text.body && <Prose className="notice__body" text={text.body} />}
        {text.detail && <p className="notice__detail">{text.detail}</p>}
      </div>
      <NoticeActions actions={text.actions} handlers={handlers} isRefreshing={isRefreshing} isProminent={false} />
    </section>
  );
}

type EmptyProps = {
  content: EmptyContent;
  handlers: NoticeHandlers;
  isRefreshing: boolean;
};

const NONE_ACTIONS: NoticeAction[] = [{ type: 'addDevice' }, { type: 'retry', labelKey: 'empty.none.retry' }];

function emptyText(content: EmptyContent, i18n: I18n): NoticeText {
  const { t } = i18n;
  if (content.kind === 'notice') return noticeText(i18n, content.notice);
  if (content.kind === 'searching') {
    return {
      tone: 'info',
      title: t('empty.searching.title'),
      body: t('empty.searching.body'),
      detail: null,
      actions: [],
    };
  }
  return {
    tone: 'info',
    title: t('empty.none.title'),
    body: t('empty.none.body'),
    detail: null,
    actions: NONE_ACTIONS,
  };
}

function emptyIcon(content: EmptyContent, tone: NoticeTone): ReactNode {
  if (content.kind === 'searching') return <Spinner size={EMPTY_ICON_SIZE} />;
  if (content.kind === 'none') return <DisplayIcon size={EMPTY_ICON_SIZE} />;
  return TONE_ICONS[tone](EMPTY_ICON_SIZE);
}

/** 장치가 하나도 없을 때 목록 자리를 채운다. 왜 비었는지와 다음에 할 일을 말한다. */
export function EmptyState({ content, handlers, isRefreshing }: EmptyProps) {
  const i18n = useI18n();
  const text = emptyText(content, i18n);

  return (
    <section className={`empty empty--${text.tone}`} data-empty={content.kind}>
      <span className="empty__icon">{emptyIcon(content, text.tone)}</span>
      <h2 className="empty__title">{text.title}</h2>
      {text.body && <Prose className="empty__body" text={text.body} />}
      {text.detail && <p className="empty__detail">{text.detail}</p>}
      <NoticeActions actions={text.actions} handlers={handlers} isRefreshing={isRefreshing} isProminent />
    </section>
  );
}
