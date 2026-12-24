import { afterEach, describe, expect, it, vi } from 'vitest';
import { BACK_HOOK_NAME, registerBackHandler } from './backButton';

/** Android 쪽(MainActivity)이 뒤로 가기를 받았을 때 하는 것과 같은 호출. */
function pressBack(): unknown {
  return window[BACK_HOOK_NAME]?.();
}

describe('backButton', () => {
  const cleanups: Array<() => void> = [];
  const register = (handler: () => void) => {
    const unregister = registerBackHandler(handler);
    cleanups.push(unregister);
    return unregister;
  };

  afterEach(() => {
    for (const cleanup of cleanups.splice(0)) cleanup();
  });

  it('answers false when nothing is open, so the system handles Back', () => {
    expect(pressBack()).toBe(false);
  });

  it('gives Back to the handler registered last and answers true', () => {
    const dialog = vi.fn();
    const menu = vi.fn();
    register(dialog);
    register(menu);

    expect(pressBack()).toBe(true);

    expect(menu).toHaveBeenCalledTimes(1);
    expect(dialog).not.toHaveBeenCalled();
  });

  it('falls back to the one below after the top handler is unregistered', () => {
    const dialog = vi.fn();
    const menu = vi.fn();
    register(dialog);
    const closeMenu = register(menu);

    closeMenu();

    expect(pressBack()).toBe(true);
    expect(dialog).toHaveBeenCalledTimes(1);
    expect(menu).not.toHaveBeenCalled();
  });

  it('removes only its own handler, wherever it is in the stack', () => {
    const first = vi.fn();
    const second = vi.fn();
    const removeFirst = register(first);
    register(second);

    removeFirst();
    removeFirst();

    expect(pressBack()).toBe(true);
    expect(second).toHaveBeenCalledTimes(1);
    expect(first).not.toHaveBeenCalled();
  });

  it('keeps two registrations of the same function apart', () => {
    const handler = vi.fn();
    const removeFirst = register(handler);
    register(handler);

    removeFirst();

    expect(pressBack()).toBe(true);
    expect(handler).toHaveBeenCalledTimes(1);
  });

  it('answers false again once everything is closed', () => {
    const close = register(vi.fn());

    close();

    expect(pressBack()).toBe(false);
  });
});
