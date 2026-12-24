import type { MouseEvent } from 'react';
import { isHttpsUrl } from '../lib/links';
import { ExternalIcon } from './icons';

type Props = {
  url: string;
  label: string;
  /** 주소를 기본 브라우저로 연다(`open_external`). */
  onOpen: (url: string) => void;
};

const MIDDLE_MOUSE_BUTTON = 1;
const EXTERNAL_ICON_SIZE = 14;

/**
 * 바깥 주소로 가는 링크. 앱 창이 그 주소로 옮겨 가지 않게 막고 기본 브라우저에 넘긴다.
 * https 주소만 링크로 그린다. 주소는 다른 프로그램이 준 값일 수 있어서, 부르는 쪽의 확인에만 기대지 않는다.
 */
export function ExternalLink({ url, label, onOpen }: Props) {
  if (!isHttpsUrl(url)) return null;

  const open = (event: MouseEvent<HTMLAnchorElement>) => {
    event.preventDefault();
    onOpen(url);
  };
  const openFromAuxClick = (event: MouseEvent<HTMLAnchorElement>) => {
    // 가운데 버튼은 click 이 아니라 auxclick 으로 온다. 그대로 두면 WebView 가 새 창으로 그 주소를 연다.
    if (event.button === MIDDLE_MOUSE_BUTTON) open(event);
  };

  return (
    <a className="link" href={url} rel="noopener noreferrer" onClick={open} onAuxClick={openFromAuxClick}>
      <span>{label}</span>
      <ExternalIcon size={EXTERNAL_ICON_SIZE} />
    </a>
  );
}
