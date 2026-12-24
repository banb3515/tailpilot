// 가짜 셸용 주소 해석. 실제 규칙은 crates/tailpilot-core 의 `parse_host_input` 이 정하고,
// 여기는 브라우저에서 추가 대화상자를 실제처럼 써 볼 수 있을 만큼만 흉내 낸다.

import { commandError } from '../errors';
import type { HostKind } from '../types';
import { DIRECT_PORT, TAILNET_PORT } from './fixtures';

export interface MockParsedInput {
  origin: string;
  kind: HostKind;
  host: string;
  hostLabel: string;
  token: string | null;
}

const SCHEME_PATTERN = /^([a-z][a-z0-9+.-]*):\/\//i;
const HOST_PATTERN = /^[a-z0-9]([a-z0-9.-]*[a-z0-9])?$/;
const IPV6_PATTERN = /^\[[0-9a-f:]+\]$/;
const IPV4_PATTERN = /^\d{1,3}(\.\d{1,3}){3}$/;
const TOKEN_PATH_PATTERN = /^\/t\/([^/?#]+)/i;
const TOKEN_QUERY_PATTERN = /[?&]token=([^&#]+)/i;
const LEGACY_TOKEN_PATTERN = /^[A-Za-z0-9_-]{8,64}$/;
const CROCKFORD_PATTERN = /^[0-9A-HJKMNP-TV-Z]{6}$/;
const SHORT_TOKEN_LENGTH = 6;
const MAX_PORT = 65535;
const TAILNET_DOMAIN = '.ts.net';

type Scheme = 'http' | 'https';

function invalidAddress(detail: string): never {
  throw commandError('invalidAddress', detail);
}

function splitHostPort(authority: string): { host: string; port: number | null } {
  const ipv6End = authority.startsWith('[') ? authority.indexOf(']') : -1;
  const colon = authority.lastIndexOf(':');
  if (colon === -1 || colon < ipv6End) return { host: authority, port: null };
  const port = Number(authority.slice(colon + 1));
  if (!Number.isInteger(port) || port < 1 || port > MAX_PORT) invalidAddress('bad port');
  return { host: authority.slice(0, colon), port };
}

function decodeToken(raw: string): string {
  try {
    return decodeURIComponent(raw);
  } catch {
    throw commandError('invalidToken', 'token is not valid percent-encoding');
  }
}

function normalizeToken(raw: string): string {
  const compact = decodeToken(raw).replace(/[\s-]/g, '');
  if (compact.length === SHORT_TOKEN_LENGTH) {
    const upper = compact.toUpperCase().replace(/O/g, '0').replace(/[IL]/g, '1');
    if (CROCKFORD_PATTERN.test(upper)) return upper;
    throw commandError('invalidToken', 'token is not Crockford base32');
  }
  if (LEGACY_TOKEN_PATTERN.test(compact)) return compact;
  throw commandError('invalidToken', 'token has an unexpected length');
}

function extractToken(tail: string): string | null {
  const match = TOKEN_PATH_PATTERN.exec(tail) ?? TOKEN_QUERY_PATTERN.exec(tail);
  return match ? normalizeToken(match[1]) : null;
}

function inferScheme(host: string, suffix: string | null): { scheme: Scheme; host: string } {
  if (host.endsWith(TAILNET_DOMAIN)) return { scheme: 'https', host };
  const singleLabel = !host.includes('.') && !host.startsWith('[') && host !== 'localhost';
  if (singleLabel && suffix) return { scheme: 'https', host: `${host}.${suffix}` };
  return { scheme: 'http', host };
}

export function parseMockInput(input: string, suffix: string | null): MockParsedInput {
  const trimmed = input.trim();
  if (!trimmed) invalidAddress('empty input');

  const schemeMatch = SCHEME_PATTERN.exec(trimmed);
  const explicitScheme = schemeMatch ? schemeMatch[1].toLowerCase() : null;
  if (explicitScheme && explicitScheme !== 'http' && explicitScheme !== 'https') {
    invalidAddress('unsupported scheme');
  }

  const rest = schemeMatch ? trimmed.slice(schemeMatch[0].length) : trimmed;
  const tailStart = rest.search(/[/?#]/);
  const authority = (tailStart === -1 ? rest : rest.slice(0, tailStart)).toLowerCase();
  const tail = tailStart === -1 ? '' : rest.slice(tailStart);
  if (authority.includes('@')) invalidAddress('user info is not allowed');

  const { host: rawHost, port } = splitHostPort(authority);
  if (!HOST_PATTERN.test(rawHost) && !IPV6_PATTERN.test(rawHost)) invalidAddress('bad host');

  const resolved = explicitScheme
    ? { scheme: explicitScheme as Scheme, host: rawHost }
    : inferScheme(rawHost, IPV4_PATTERN.test(rawHost) ? null : suffix);
  const finalPort = port ?? (resolved.scheme === 'https' ? TAILNET_PORT : DIRECT_PORT);
  const kind: HostKind = resolved.scheme === 'https' ? 'tailnet' : 'direct';

  return {
    origin: `${resolved.scheme}://${resolved.host}:${finalPort}`,
    kind,
    host: resolved.host,
    hostLabel: kind === 'tailnet' ? resolved.host : `${resolved.host}:${finalPort}`,
    token: extractToken(tail),
  };
}
