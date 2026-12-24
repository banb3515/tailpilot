// 첫 화면이 기본 브라우저로 넘기는 바깥 주소.

/** 승인 대기 중인 기기를 관리자가 승인하는 화면. */
export const TAILSCALE_MACHINES_ADMIN_URL = 'https://login.tailscale.com/admin/machines';

const HTTPS_PREFIX = 'https://';

/**
 * 셸이나 Tailscale 이 알려준 주소를 링크로 내도 되는가.
 * `open_external` 도 https 만 받지만, 다른 스킴은 화면에 링크로도 그리지 않는다.
 */
export function isHttpsUrl(url: string | null | undefined): url is string {
  return typeof url === 'string' && url.toLowerCase().startsWith(HTTPS_PREFIX) && url.length > HTTPS_PREFIX.length;
}
