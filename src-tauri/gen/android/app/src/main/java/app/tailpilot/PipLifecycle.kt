package app.tailpilot

/** 작은 창(PIP) 알림이 뜻하는 일. */
internal enum class PipChange {
  /** 작은 창이 됐다. */
  ENTERED,

  /** 작은 창을 눌러 다시 화면 전체로 키웠다. */
  EXPANDED,

  /** 작은 창을 치웠다(끌어서 버리기, 닫기 단추). 앱은 뒤에 남는다. */
  CLOSED,

  /** 달라진 것이 없다. */
  NONE,
}

/**
 * 작은 창(PIP)에서 나왔을 때 화면 전체로 돌아온 것인지 닫힌 것인지 가린다.
 *
 * 시스템은 둘을 같은 알림(작은 창이 아니다)으로 알려 준다. 다른 점은 화면의 상태다. 키웠으면 화면이 보이는
 * 채로 알림이 오고 곧 앞으로 온다. 닫았으면 화면이 먼저 가려지고(onStop) 그 뒤에 알림이 온다. 알림이 먼저
 * 오고 화면이 나중에 가려지는 순서에도 닫힌 것으로 알아보게, 앞으로 오지 않은 채 가려지는지를 같이 본다.
 * 알림이 왔을 때 화면이 이미 앞에 와 있으면 키운 것으로 끝난 일이라 더 기다리지 않는다. 기다리면 한참 뒤에
 * 화면을 끄거나 다른 앱으로 넘어갈 때 치운 것으로 잘못 보아 보고 있던 원격 화면을 끊는다.
 *
 * 화면(UI) 스레드에서만 쓴다.
 */
internal class PipLifecycle {
  var isInPip = false
    private set

  /** 작은 창에서 나와 화면이 보이는 채로 있다. 앞으로 올지 가려질지 아직 모른다. */
  private var isLeaving = false

  /**
   * 시스템의 작은 창 알림. [isStarted] 는 그때 화면이 보이는 상태(가려지지 않음)인지,
   * [isResumed] 는 화면이 이미 앞에 와 있는지다. 작은 창인 화면은 앞에 있지 않다(멈춤 상태다).
   */
  fun onModeChanged(isInPipNow: Boolean, isStarted: Boolean, isResumed: Boolean): PipChange {
    if (isInPipNow) {
      val entered = !isInPip
      isInPip = true
      isLeaving = false
      return if (entered) PipChange.ENTERED else PipChange.NONE
    }
    if (!isInPip) return PipChange.NONE
    isInPip = false
    if (!isStarted) return PipChange.CLOSED
    isLeaving = !isResumed
    return PipChange.EXPANDED
  }

  /** 화면이 앞으로 왔다. */
  fun onResumed() {
    isLeaving = false
  }

  /** 화면이 가려졌다. 작은 창에서 나오던 참이었으면 닫힌 것이므로 `true`. */
  fun onStopped(): Boolean {
    val closed = isLeaving
    isLeaving = false
    return closed
  }
}
