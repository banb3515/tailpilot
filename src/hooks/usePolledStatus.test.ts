import { act, renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { createDeferred } from '../test/fakeBackend';
import { NOT_POLLED, usePolledStatus } from './usePolledStatus';

describe('usePolledStatus', () => {
  it('reads nothing until the first poll and then once per poll key', async () => {
    const read = vi.fn(() => Promise.resolve('first'));
    const { result, rerender } = renderHook(({ pollKey }) => usePolledStatus(read, pollKey), {
      initialProps: { pollKey: NOT_POLLED },
    });
    expect(read).not.toHaveBeenCalled();
    expect(result.current.value).toBeNull();

    rerender({ pollKey: 1 });
    await waitFor(() => expect(result.current.value).toBe('first'));
    rerender({ pollKey: 1 });
    expect(read).toHaveBeenCalledTimes(1);

    rerender({ pollKey: 2 });
    await waitFor(() => expect(read).toHaveBeenCalledTimes(2));
  });

  it('keeps the value a command returned when an older read arrives late', async () => {
    const slow = createDeferred<string>();
    const read = vi.fn(() => slow.promise);
    const { result } = renderHook(() => usePolledStatus(read, 1));
    await waitFor(() => expect(read).toHaveBeenCalledTimes(1));

    act(() => result.current.apply('from the command'));
    await act(async () => slow.resolve('stale'));

    expect(result.current.value).toBe('from the command');
  });

  it('takes only the result of the latest read', async () => {
    const first = createDeferred<string>();
    const second = createDeferred<string>();
    const read = vi.fn().mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise);
    const { result } = renderHook(() => usePolledStatus<string>(read, 1));
    await waitFor(() => expect(read).toHaveBeenCalledTimes(1));

    act(() => result.current.reload());
    await act(async () => second.resolve('newer'));
    await act(async () => first.resolve('older'));

    expect(result.current.value).toBe('newer');
  });

  it('remembers a failed read, keeps the last value, and clears the error on the next success', async () => {
    const read = vi
      .fn<() => Promise<string>>()
      .mockResolvedValueOnce('good')
      .mockRejectedValueOnce({ code: 'internal', message: 'boom' })
      .mockResolvedValueOnce('good again');
    const { result } = renderHook(() => usePolledStatus(read, 1));
    await waitFor(() => expect(result.current.value).toBe('good'));

    act(() => result.current.reload());
    await waitFor(() => expect(result.current.error).toEqual({ code: 'internal', message: 'boom' }));
    expect(result.current.value).toBe('good');

    act(() => result.current.reload());
    await waitFor(() => expect(result.current.value).toBe('good again'));
    expect(result.current.error).toBeNull();
  });

  it('changes nothing when the shell withheld the reply: neither the value nor the error', async () => {
    const withheld = { code: 'withheld', message: '화면이 바뀌어 결과를 전달하지 않습니다' };
    const read = vi
      .fn<() => Promise<string>>()
      .mockResolvedValueOnce('good')
      .mockRejectedValueOnce(withheld)
      .mockRejectedValueOnce({ code: 'internal', message: 'boom' })
      .mockRejectedValueOnce(withheld);
    const { result } = renderHook(() => usePolledStatus(read, 1));
    await waitFor(() => expect(result.current.value).toBe('good'));

    act(() => result.current.reload());
    await waitFor(() => expect(read).toHaveBeenCalledTimes(2));
    await act(async () => undefined);
    expect(result.current).toMatchObject({ value: 'good', error: null });

    // 이미 알고 있던 실패도 그대로 둔다.
    act(() => result.current.reload());
    await waitFor(() => expect(result.current.error).toEqual({ code: 'internal', message: 'boom' }));
    act(() => result.current.reload());
    await waitFor(() => expect(read).toHaveBeenCalledTimes(4));
    await act(async () => undefined);
    expect(result.current).toMatchObject({ value: 'good', error: { code: 'internal', message: 'boom' } });
  });
});
