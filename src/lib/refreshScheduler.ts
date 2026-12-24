// 탐색을 언제 돌릴지 정한다. 한 번에 하나만 돌고, 겹친 요청은 진행 중인 탐색을 같이 기다린다.

export const AUTO_REFRESH_INTERVAL_MS = 10_000;
/** 창이 다시 보일 때, 방금 끝난 탐색이 있으면 또 돌리지 않는 간격. */
export const REGAIN_MIN_GAP_MS = 2_000;

export interface RefreshSchedulerOptions {
  /** 탐색 한 번. 오류는 이 함수 안에서 처리하고 거절하지 않는다. */
  run: () => Promise<void>;
  /** 창이 지금 보이는가. 보이지 않으면 주기 탐색을 건너뛴다. */
  isVisible: () => boolean;
  onBusyChange: (busy: boolean) => void;
  now?: () => number;
  intervalMs?: number;
  regainGapMs?: number;
}

export interface RefreshRequest {
  /** 이미 진행 중이면 그 탐색이 끝난 뒤 한 번 더 돌린다. 방금 바꾼 내용을 결과에 담으려고 쓴다. */
  rerun?: boolean;
}

export class RefreshScheduler {
  private inFlight: Promise<void> | null = null;
  private rerunRequested = false;
  private lastFinishedAt = Number.NEGATIVE_INFINITY;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private active = false;

  private readonly now: () => number;
  private readonly intervalMs: number;
  private readonly regainGapMs: number;

  constructor(private readonly options: RefreshSchedulerOptions) {
    this.now = options.now ?? Date.now;
    this.intervalMs = options.intervalMs ?? AUTO_REFRESH_INTERVAL_MS;
    this.regainGapMs = options.regainGapMs ?? REGAIN_MIN_GAP_MS;
  }

  /** 화면이 붙을 때 부른다. 바로 한 번 탐색하고 주기 탐색을 건다. */
  start(): void {
    this.active = true;
    void this.request();
  }

  /** 화면이 떨어질 때 부른다. 진행 중인 탐색은 끝까지 가지만 다음 탐색은 걸지 않는다. */
  stop(): void {
    this.active = false;
    this.clearTimer();
  }

  request(request: RefreshRequest = {}): Promise<void> {
    if (this.inFlight) {
      if (request.rerun) this.rerunRequested = true;
      return this.inFlight;
    }
    this.clearTimer();
    this.options.onBusyChange(true);
    this.inFlight = this.runUntilSettled().finally(() => {
      this.inFlight = null;
      this.lastFinishedAt = this.now();
      this.options.onBusyChange(false);
      if (this.active) this.scheduleNext();
    });
    return this.inFlight;
  }

  /** 창이 포커스를 얻었거나 다시 보이게 됐을 때 부른다. */
  handleRegain(): void {
    if (!this.active || !this.options.isVisible()) return;
    if (this.now() - this.lastFinishedAt < this.regainGapMs) return;
    void this.request();
  }

  private async runUntilSettled(): Promise<void> {
    do {
      this.rerunRequested = false;
      await this.options.run();
    } while (this.rerunRequested && this.active);
  }

  private scheduleNext(): void {
    this.clearTimer();
    this.timer = setTimeout(() => {
      this.timer = null;
      if (!this.active) return;
      // 숨겨진 동안에는 탐색하지 않고 다음 주기에 다시 본다.
      if (this.options.isVisible()) void this.request();
      else this.scheduleNext();
    }, this.intervalMs);
  }

  private clearTimer(): void {
    if (this.timer === null) return;
    clearTimeout(this.timer);
    this.timer = null;
  }
}
