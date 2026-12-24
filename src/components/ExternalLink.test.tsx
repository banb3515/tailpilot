import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { ExternalLink } from './ExternalLink';

describe('ExternalLink', () => {
  it('hands an https address to the opener instead of navigating the window', async () => {
    const user = userEvent.setup();
    const onOpen = vi.fn();
    render(<ExternalLink url="https://tailscale.com/download" label="Tailscale 내려받기" onOpen={onOpen} />);

    await user.click(screen.getByRole('link', { name: 'Tailscale 내려받기' }));

    expect(onOpen).toHaveBeenCalledWith('https://tailscale.com/download');
  });

  it.each([
    ['a script address', 'javascript:alert(1)'],
    ['a data address', 'data:text/html,<script>alert(1)</script>'],
    ['a file address', 'file:///etc/hosts'],
    ['plain http', 'http://192.168.0.10/'],
    ['an app scheme', 'tailscale://login'],
    ['an empty address', ''],
    ['a bare scheme', 'https://'],
  ])('draws nothing for %s, whoever passes it in', (_label, url) => {
    // 주소는 다른 프로그램(Tailscale, 호스트)이 준 값일 수 있다. 부르는 쪽이 확인을 빠뜨려도 링크가 되지 않게 한다.
    const { container } = render(<ExternalLink url={url} label="열기" onOpen={vi.fn()} />);

    expect(screen.queryByRole('link')).not.toBeInTheDocument();
    expect(container).toBeEmptyDOMElement();
  });
});
