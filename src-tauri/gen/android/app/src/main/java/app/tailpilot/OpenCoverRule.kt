package app.tailpilot

/** 가림 화면이 지금 어디에 있는가. */
internal enum class CoverPhase {
  /** 내려가 있다. 보이지 않는다. */
  DOWN,

  /** 올라와 WebView 를 가리고 있다. */
  UP,

  /** 내리라는 요청을 받았다. 밑의 페이지가 그려지기를 기다리는 중이라 아직 보인다. */
  LOWERING,
}

/**
 * 가림 화면의 상태.
 *
 * [serial] 은 올릴 때마다 느는 번호다. 그 전에 걸어 둔 타이머와 「그려졌다」 알림이 늦게 와서 다음 열기의
 * 가림 화면을 건드리지 않게 가려내는 데 쓴다. [isCancelSent] 는 이번에 올린 뒤로 사용자가 이미 그만두기를
 * 눌렀는가다.
 */
internal data class CoverState(
  val phase: CoverPhase = CoverPhase.DOWN,
  val serial: Int = 0,
  val isCancelSent: Boolean = false,
)

/** 셸이 가림 화면을 내려 주지 않을 때 차례로 하는 일. */
internal enum class FailSafeStep {
  /** 셸에 그만둔다고 한 번 더 알린다. */
  CANCEL_AGAIN,

  /** 그래도 내려가지 않아 스스로 내려간다. */
  FORCE_LOWER,
}

/** 가림 화면에 생기는 일. */
internal sealed class CoverEvent {
  /** 셸의 요청(`TailscalePlugin.setOpenCover`). [shown] 이 참이면 올리고, 거짓이면 내린다. */
  data class Requested(val shown: Boolean) : CoverEvent()

  /** 사용자가 뒤로 가기나 「취소」를 눌렀다. */
  object CancelPressed : CoverEvent()

  /**
   * [serial] 번에 내리기 시작하며 건 기다림이 끝났다. 밑의 페이지가 그려졌거나
   * ([OpenCoverRule.PAGE_DRAWN_TIMEOUT_MS] 가 지나) 더 기다리지 않는다.
   */
  data class PageDrawn(val serial: Int) : CoverEvent()

  /** [serial] 번에 올리며 건 안전장치의 시간이 됐다. */
  data class FailSafeDue(val serial: Int, val step: FailSafeStep) : CoverEvent()
}

/** 화면 쪽([OpenCover])이 실제로 할 일. */
internal enum class CoverEffect {
  /**
   * 걸어 둔 타이머를 거두고, 지금 장치의 글로 보이게 한다. 사라지기를 기다리던 셸의 요청이 있으면
   * (내려가는 중에 다시 올린 경우) 그 답도 이때 돌려준다.
   */
  SHOW,

  /** [FailSafeStep.CANCEL_AGAIN] 의 시간을 건다. */
  ARM_CANCEL_AGAIN,

  /** 걸어 둔 타이머를 거두고, 밑의 페이지가 그려지면 알려 달라고 한다. 답이 없을 때의 시간도 건다. */
  START_LOWERING,

  /** 걸어 둔 타이머를 거두고 숨긴다. 사라지기를 기다리던 셸의 요청에 답한다. */
  HIDE,

  /** 셸에 `ShellEvent.OpenCancelled` 를 보낸다. */
  SEND_CANCEL,

  /** [FailSafeStep.FORCE_LOWER] 의 시간을 건다. */
  ARM_FORCE_LOWER,
}

/** 일 하나를 받은 뒤의 상태와, 그때 화면 쪽이 차례대로 할 일. */
internal data class CoverPlan(val next: CoverState, val effects: List<CoverEffect> = emptyList())

/**
 * 연결하는 동안 WebView 를 가리는 화면의 규칙(docs/ARCHITECTURE.md 6절). 화면을 건드리지 않는 계산만 둔다.
 *
 * 가림 화면은 셸이 올리고 셸이 내린다. 사용자가 그만두면 셸에 알리기만 하고, 셸이 목록 화면으로 되돌린 뒤에
 * 내리라고 한다. 스스로 내려가는 것은 셸이 끝내 내려 주지 않을 때뿐이다. 먼저 내려가면 밑에 있는 것
 * (엔진이 그린 오류 화면일 수 있다)이 드러난다.
 */
internal object OpenCoverRule {
  /**
   * 올린 뒤 이만큼 지나도 그대로면 셸에 그만둔다고 다시 알린다. 셸은 호스트의 문서를 20초 기다리고
   * 포기하므로(`HOST_DOCUMENT_TIMEOUT`), 그보다 늦게까지 올라와 있으면 셸 쪽이 멈춘 것이다.
   */
  private const val CANCEL_AGAIN_AFTER_MS = 25_000L

  /** 다시 알린 뒤 셸이 목록 화면으로 되돌릴 시간. 지나면 스스로 내려가 가림 화면 밑에 갇히지 않게 한다. */
  private const val FORCE_LOWER_AFTER_MS = 3_000L

  /**
   * 내릴 때 밑의 페이지가 그려지기를 기다리는 가장 긴 시간. WebView 가 그리지 않는 동안(앱이 뒤에 있을 때)에는
   * 「그려졌다」 알림이 오지 않는다.
   */
  const val PAGE_DRAWN_TIMEOUT_MS = 1_000L

  fun on(state: CoverState, event: CoverEvent): CoverPlan =
    when (event) {
      is CoverEvent.Requested -> if (event.shown) raise(state) else lower(state)
      CoverEvent.CancelPressed -> cancel(state)
      is CoverEvent.PageDrawn -> pageDrawn(state, event.serial)
      is CoverEvent.FailSafeDue -> failSafe(state, event)
    }

  /** 가림 화면이 보이는가. 그동안 뒤로 가기를 받고, WebView 를 접근성에서 숨긴다. */
  fun covers(state: CoverState): Boolean = state.phase != CoverPhase.DOWN

  /**
   * 셸의 요청에 지금 답해도 되는가. [next] 는 그 요청을 받은 뒤의 상태다. 올리는 요청은 화면에 붙었으면 바로
   * 답하고, 내리는 요청은 실제로 사라진 뒤에 답한다.
   */
  fun answersNow(shown: Boolean, next: CoverState): Boolean = shown || !covers(next)

  /** [step] 을 걸 때부터 그 일이 돌 때까지의 시간. */
  fun delayOf(step: FailSafeStep): Long =
    when (step) {
      FailSafeStep.CANCEL_AGAIN -> CANCEL_AGAIN_AFTER_MS
      FailSafeStep.FORCE_LOWER -> FORCE_LOWER_AFTER_MS
    }

  /**
   * 시스템 막대 자리를 Viewer 의 색으로 칠할 것인가. 가림 화면이 Viewer 의 바탕색이라, 올라와 있는 동안에는
   * 밑의 페이지가 목록 화면이어도 그 색으로 칠한다.
   */
  fun paintsViewerBars(page: WebPage, isCoverUp: Boolean): Boolean = isCoverUp || page == WebPage.VIEWER

  /** 화면에 보일 장치 이름. 비어 있으면 이름이 없는 것이다. */
  fun shownName(name: String?): String? = name?.trim()?.takeIf(String::isNotEmpty)

  /** 이미 올라와 있어도 새 열기로 본다. 글을 바꾸고 안전장치의 시간을 처음부터 다시 센다. */
  private fun raise(state: CoverState): CoverPlan =
    CoverPlan(
      CoverState(CoverPhase.UP, state.serial + 1),
      listOf(CoverEffect.SHOW, CoverEffect.ARM_CANCEL_AGAIN),
    )

  private fun lower(state: CoverState): CoverPlan =
    when (state.phase) {
      CoverPhase.UP -> CoverPlan(state.copy(phase = CoverPhase.LOWERING), listOf(CoverEffect.START_LOWERING))
      // 내려가는 중이면 그 기다림에 얹힌다. 다시 걸면 그만큼 늦어진다.
      CoverPhase.LOWERING, CoverPhase.DOWN -> CoverPlan(state)
    }

  /** 여러 번 눌러도 한 번만 알린다. 알릴 때마다 셸이 목록 화면을 다시 부르기 때문이다. */
  private fun cancel(state: CoverState): CoverPlan {
    if (!covers(state) || state.isCancelSent) return CoverPlan(state)
    return CoverPlan(state.copy(isCancelSent = true), listOf(CoverEffect.SEND_CANCEL))
  }

  private fun pageDrawn(state: CoverState, serial: Int): CoverPlan {
    val isAwaited = state.phase == CoverPhase.LOWERING && state.serial == serial
    if (!isAwaited) return CoverPlan(state)
    return CoverPlan(state.copy(phase = CoverPhase.DOWN), listOf(CoverEffect.HIDE))
  }

  /** 올라와 있는 그 열기의 것만 듣는다. 내려가는 중이면 곧 사라지므로 손대지 않는다. */
  private fun failSafe(state: CoverState, due: CoverEvent.FailSafeDue): CoverPlan {
    val isStuck = state.phase == CoverPhase.UP && state.serial == due.serial
    if (!isStuck) return CoverPlan(state)
    return when (due.step) {
      FailSafeStep.CANCEL_AGAIN ->
        CoverPlan(
          state.copy(isCancelSent = true),
          listOf(CoverEffect.SEND_CANCEL, CoverEffect.ARM_FORCE_LOWER),
        )
      FailSafeStep.FORCE_LOWER -> CoverPlan(state.copy(phase = CoverPhase.DOWN), listOf(CoverEffect.HIDE))
    }
  }
}
