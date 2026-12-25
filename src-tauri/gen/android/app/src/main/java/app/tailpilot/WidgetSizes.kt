package app.tailpilot

import kotlin.math.roundToInt

/** 위젯의 내용이 쓰는 자리(dp). 홈 화면이 줄여 그리는 만큼 키워 그린 뒤의, 화면에 보이는 크기다. */
internal data class WidgetSize(val widthDp: Int, val heightDp: Int)

/** 화면 방향마다의 크기. 홈 화면이 알려 주지 않았으면 `null`. */
internal data class WidgetBounds(val portrait: WidgetSize?, val landscape: WidgetSize?)

/**
 * 크기에 따라 달라지는 위젯의 짜임(docs/ARCHITECTURE.md 8절의 「홈 화면 위젯」). 작아지면 잘라 내지 않고 덜 보인다.
 */
internal enum class WidgetSizeClass {
  /** 2x1 칸쯤: 장치 하나(또는 장치 수)와 Tailscale 상태. 단추는 없고 통째로 누른다. */
  TINY,

  /** 4x1 칸쯤: 머리글 한 줄과, 장치 칩을 가로로 한 줄. */
  STRIP,

  /** 2x2 칸쯤: Tailscale 상태와 좁은 타일. */
  SMALL,

  /** 기본 4x2 칸: 머리글과 타일. */
  MEDIUM,

  /** 세 줄 이상의 넓은 위젯: [MEDIUM] 과 짜임이 같고 타일이 더 들어간다. */
  LARGE,
}

/** 크기에서 짜임을 고르는 규칙. 화면을 건드리지 않는 계산만 둔다. */
internal object WidgetSizes {
  /** 이보다 좁으면 머리글 한 줄(표시, 상태 칩, 새로 고침)이 들어가지 않는다. 네 칸은 넘고 세 칸은 못 미치는 너비다. */
  const val WIDE_MIN_WIDTH_DP = 250

  /** 머리글 아래에 타일 하나가 온전히 들어가는 가장 낮은 높이. 한 줄짜리 칸은 이보다 낮다. */
  const val REGULAR_MIN_HEIGHT_DP = 120

  /** 타일 세 줄이 들어가기 시작하는 높이. */
  const val TALL_MIN_HEIGHT_DP = 250

  /** 홈 화면이 크기를 알려 주지 않을 때 쓰는 기본 4x2 칸의 크기. */
  val DEFAULT = WidgetSize(widthDp = 300, heightDp = 170)

  fun classOf(size: WidgetSize): WidgetSizeClass {
    val isWide = size.widthDp >= WIDE_MIN_WIDTH_DP
    return when {
      size.heightDp < REGULAR_MIN_HEIGHT_DP -> if (isWide) WidgetSizeClass.STRIP else WidgetSizeClass.TINY
      !isWide -> WidgetSizeClass.SMALL
      size.heightDp < TALL_MIN_HEIGHT_DP -> WidgetSizeClass.MEDIUM
      else -> WidgetSizeClass.LARGE
    }
  }

  /**
   * 홈 화면이 알려 준 크기를 내용이 쓰는 크기로 바꾼다. 내용을 [contentScale] 배로 키워 그리면
   * ([WidgetModels.contentScale]) 그만큼 좁은 자리에 놓이므로 나눈다.
   */
  fun content(reportedWidthDp: Float, reportedHeightDp: Float, contentScale: Float): WidgetSize {
    val scale = if (contentScale > 0f) contentScale else 1f
    return WidgetSize((reportedWidthDp / scale).roundToInt(), (reportedHeightDp / scale).roundToInt())
  }

  /**
   * 옵션의 최소·최대 크기(Android 11 까지는 이것뿐이다)에서 방향마다의 크기를 얻는다.
   * 세로 화면에서는 가장 좁고 가장 긴 크기, 가로 화면에서는 가장 넓고 가장 낮은 크기로 그려진다.
   */
  fun fromBounds(minWidth: Int, maxWidth: Int, minHeight: Int, maxHeight: Int): WidgetBounds =
    WidgetBounds(portrait = sizeOrNull(minWidth, maxHeight), landscape = sizeOrNull(maxWidth, minHeight))

  private fun sizeOrNull(widthDp: Int, heightDp: Int): WidgetSize? =
    if (widthDp > 0 && heightDp > 0) WidgetSize(widthDp, heightDp) else null
}
