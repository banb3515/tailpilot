import '@testing-library/jest-dom/vitest';
import { cleanup } from '@testing-library/react';
import { afterEach } from 'vitest';
import { setBackend } from '../lib/api';

// vitest 를 `globals: false` 로 쓰므로 testing-library 가 스스로 정리하지 못한다. 직접 걸어 준다.
afterEach(() => {
  cleanup();
  // 테스트가 끼운 가짜 셸이 다음 테스트로 새지 않게 한다.
  setBackend(null);
});
