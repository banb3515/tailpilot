// 키 주입(window.__tailpilot.key)과 나가기(window.__tailpilot.exit).
import { afterEach, describe, expect, test } from 'vitest';
import { EMPTY_HTML, createViewer, disposeViewers } from './harness.js';

const SHIFT = 1;
const CTRL = 2;
const ALT = 4;
const META = 8;
const CAPS = 16;

afterEach(() => {
  disposeViewers();
});

/** #stage 에 도착한 키 이벤트에서 원본 input.js 가 읽는 값만 뽑아 적어 둔다. */
function captureKeys(viewer, target = viewer.byId('stage')) {
  const seen = [];
  for (const type of ['keydown', 'keyup']) {
    target.addEventListener(type, (event) => {
      seen.push({
        type: event.type,
        code: event.code,
        key: event.key,
        location: event.location,
        repeat: event.repeat,
        shiftKey: event.shiftKey,
        ctrlKey: event.ctrlKey,
        altKey: event.altKey,
        metaKey: event.metaKey,
        capsLock: event.getModifierState('CapsLock'),
        bubbles: event.bubbles,
        cancelable: event.cancelable,
        composed: event.composed,
        target: event.target.id,
      });
    });
  }
  return seen;
}

function loadedViewer(options) {
  const viewer = createViewer(options);
  viewer.load();
  return viewer;
}

describe('window.__tailpilot.key', () => {
  test('dispatches keydown on #stage with the fields the viewer reads', () => {
    const viewer = loadedViewer();
    const seen = captureKeys(viewer);

    const dispatched = viewer.window.__tailpilot.key('KeyA', true, 0);

    expect(dispatched).toBe(true);
    expect(seen).toEqual([
      {
        type: 'keydown',
        code: 'KeyA',
        key: 'a',
        location: 0,
        repeat: false,
        shiftKey: false,
        ctrlKey: false,
        altKey: false,
        metaKey: false,
        capsLock: false,
        bubbles: true,
        cancelable: true,
        composed: true,
        target: 'stage',
      },
    ]);
  });

  test('dispatches keyup and maps the modifier bitmask', () => {
    const viewer = loadedViewer();
    const seen = captureKeys(viewer);

    viewer.window.__tailpilot.key('KeyA', false, SHIFT | CTRL | ALT | META);

    expect(seen).toHaveLength(1);
    expect(seen[0]).toMatchObject({
      type: 'keyup',
      code: 'KeyA',
      key: 'A',
      shiftKey: true,
      ctrlKey: true,
      altKey: true,
      metaKey: true,
      capsLock: false,
    });
  });

  test.each([
    [SHIFT, { shiftKey: true, ctrlKey: false, altKey: false, metaKey: false }],
    [CTRL, { shiftKey: false, ctrlKey: true, altKey: false, metaKey: false }],
    [ALT, { shiftKey: false, ctrlKey: false, altKey: true, metaKey: false }],
    [META, { shiftKey: false, ctrlKey: false, altKey: false, metaKey: true }],
  ])('modifier bit %i sets exactly one modifier flag', (mods, expected) => {
    const viewer = loadedViewer();
    const seen = captureKeys(viewer);

    viewer.window.__tailpilot.key('KeyV', true, mods);

    expect(seen[0]).toMatchObject({ ...expected, capsLock: false });
  });

  test('the caps bit drives getModifierState("CapsLock") and letter case', () => {
    const viewer = loadedViewer();
    const seen = captureKeys(viewer);

    viewer.window.__tailpilot.key('KeyA', true, CAPS);
    viewer.window.__tailpilot.key('KeyA', true, CAPS | SHIFT);

    expect(seen[0]).toMatchObject({ capsLock: true, shiftKey: false, key: 'A' });
    expect(seen[1]).toMatchObject({ capsLock: true, shiftKey: true, key: 'a' });
  });

  test('honours the caps bit even when the engine ignores modifierCapsLock', () => {
    const viewer = loadedViewer();
    const original = viewer.window.KeyboardEvent.prototype.getModifierState;
    viewer.window.KeyboardEvent.prototype.getModifierState = function getModifierState(name) {
      return name === 'CapsLock' ? false : original.call(this, name);
    };
    const seen = captureKeys(viewer);
    let shiftState;
    viewer.byId('stage').addEventListener('keydown', (event) => {
      shiftState = event.getModifierState('Shift');
    });

    viewer.window.__tailpilot.key('KeyA', true, CAPS | SHIFT);

    expect(seen[0].capsLock).toBe(true);
    expect(shiftState).toBe(true);
  });

  test.each([
    ['Digit1', '1', 0],
    ['Numpad7', '7', 3],
    ['MetaLeft', 'Meta', 1],
    ['ShiftRight', 'Shift', 2],
    ['ControlLeft', 'Control', 1],
    ['AltRight', 'Alt', 2],
    ['Tab', 'Tab', 0],
    ['Space', ' ', 0],
    ['Enter', 'Enter', 0],
    ['NumpadEnter', 'Enter', 3],
    ['Escape', 'Escape', 0],
    ['ArrowLeft', 'ArrowLeft', 0],
    ['F5', 'F5', 0],
    ['Slash', '/', 0],
    ['Lang1', 'Unidentified', 0],
  ])('gives %s a best-effort key %j and location %i', (code, key, location) => {
    const viewer = loadedViewer();
    const seen = captureKeys(viewer);

    viewer.window.__tailpilot.key(code, true, 0);

    expect(seen[0]).toMatchObject({ code, key, location });
  });

  test('the event bubbles to window and can be cancelled like a real key', () => {
    const viewer = loadedViewer();
    const seenOnWindow = captureKeys(viewer, viewer.window);
    let prevented;
    viewer.byId('stage').addEventListener('keydown', (event) => {
      event.preventDefault();
      prevented = event.defaultPrevented;
    });

    viewer.window.__tailpilot.key('Tab', true, META);

    expect(prevented).toBe(true);
    expect(seenOnWindow).toHaveLength(1);
    expect(seenOnWindow[0]).toMatchObject({ code: 'Tab', metaKey: true, target: 'stage' });
  });

  test('does not move focus', () => {
    const viewer = loadedViewer();
    const field = viewer.byId('otherField');
    field.focus();

    viewer.window.__tailpilot.key('KeyA', true, 0);

    expect(viewer.document.activeElement).toBe(field);
  });

  test('returns false without throwing when #stage is missing', () => {
    const viewer = loadedViewer({ html: EMPTY_HTML });

    expect(viewer.window.__tailpilot.key('KeyA', true, 0)).toBe(false);
  });

  test.each([[''], [undefined], [null], [65]])('returns false for an invalid code %j', (code) => {
    const viewer = loadedViewer();
    const seen = captureKeys(viewer);

    expect(viewer.window.__tailpilot.key(code, true, 0)).toBe(false);
    expect(seen).toEqual([]);
  });

  test('treats a missing or non-numeric bitmask as no modifiers', () => {
    const viewer = loadedViewer();
    const seen = captureKeys(viewer);

    viewer.window.__tailpilot.key('KeyA', true);
    viewer.window.__tailpilot.key('KeyA', false, 'x');

    expect(seen).toHaveLength(2);
    for (const event of seen) {
      expect(event).toMatchObject({ shiftKey: false, ctrlKey: false, altKey: false, metaKey: false, capsLock: false });
    }
  });
});

describe('window.__tailpilot.exit', () => {
  test('asks the shell to leave the viewer', async () => {
    const viewer = loadedViewer();

    await expect(viewer.window.__tailpilot.exit()).resolves.toBe(true);

    expect(viewer.argsFor('viewer_exit')).toEqual([{}]);
  });

  test('resolves false instead of rejecting when the bridge fails', async () => {
    const viewer = loadedViewer({
      handlers: {
        viewer_exit: () => {
          throw new Error('not on android');
        },
      },
    });

    await expect(viewer.window.__tailpilot.exit()).resolves.toBe(false);
  });
});
