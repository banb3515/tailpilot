import type { MouseEvent, ReactNode } from 'react';
import { useI18n } from '../i18n';
import type { Translate } from '../i18n';
import type { EmptyContent, Notice } from '../lib/notices';
import { noticeText } from './noticeContent';
import type { NoticeAction, NoticeText, NoticeTone } from './noticeContent';
import { AlertIcon, DisplayIcon, ExternalIcon, InfoIcon, Spinner } from './icons';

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

const MIDDLE_MOUSE_BUTTON = 1;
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

  const openLink = (event: MouseEvent<HTMLAnchorElement>, url: string) => {
    // 앱 창이 그 주소로 옮겨 가지 않게 막고 기본 브라우저에 넘긴다.
    event.preventDefault();
    handlers.onOpenExternal(url);
  };
  const openLinkFromAuxClick = (event: MouseEvent<HTMLAnchorElement>, url: string) => {
    // 가운데 버튼은 click 이 아니라 auxclick 으로 온다. 그대로 두면 WebView 가 새 창으로 그 주소를 연다.
    if (event.button === MIDDLE_MOUSE_BUTTON) openLink(event, url);
  };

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
          return (
            <button key="retry" type="button" className={buttonClass} disabled={isRefreshing} onClick={handlers.onRetry}>
              {t(action.labelKey)}
            </button>
          );
        }
        return (
          <a
            key={action.url}
            className="link"
            href={action.url}
            rel="noopener noreferrer"
            onClick={(event) => openLink(event, action.url)}
            onAuxClick={(event) => openLinkFromAuxClick(event, action.url)}
          >
            <span>{t(action.labelKey)}</span>
            <ExternalIcon size={14} />
          </a>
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
  const { t } = useI18n();
  const text = noticeText(t, notice);

  return (
    <section className={`notice notice--${text.tone}`} data-notice={notice.kind}>
      <span className="notice__icon">{TONE_ICONS[text.tone](BANNER_ICON_SIZE)}</span>
      <div className="notice__text">
        <h2 className="notice__title">{text.title}</h2>
        {text.body && <p className="notice__body">{text.body}</p>}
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

function emptyText(content: EmptyContent, t: Translate): NoticeText {
  if (content.kind === 'notice') return noticeText(t, content.notice);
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
  const { t } = useI18n();
  const text = emptyText(content, t);

  return (
    <section className={`empty empty--${text.tone}`} data-empty={content.kind}>
      <span className="empty__icon">{emptyIcon(content, text.tone)}</span>
      <h2 className="empty__title">{text.title}</h2>
      {text.body && <p className="empty__body">{text.body}</p>}
      {text.detail && <p className="empty__detail">{text.detail}</p>}
      <NoticeActions actions={text.actions} handlers={handlers} isRefreshing={isRefreshing} isProminent />
    </section>
  );
}
