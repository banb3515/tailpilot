package app.tailpilot

import kotlin.math.roundToInt

/**
 * 타일의 모양. 타일이 넓고 높을수록 OS 그림과 이름을 크게 그리는 것을 쓴다. 모양마다 레이아웃이 하나씩 있다
 * ([WidgetLooks.tileLayout]). 높이는 모양과 따로 정한다([TileLook.heightDp]).
 */
internal enum class TileStyle {
  /** 넓은 타일: 이름 한 줄과 그 아래의 OS 이름. 56dp 타일의 기본이다. */
  FULL,

  /** 좁은 타일: 작은 OS 그림과 이름. 자리가 좁거나 글자가 클 때 쓴다. 높이가 되면 OS 이름도 적는다. */
  COMPACT,

  /** 넉넉한 타일: 80dp 쯤부터. OS 그림과 이름을 넓은 타일보다 한 단 키운다. 반 너비의 타일에도 쓴다. */
  ROOMY,

  /** 큰 타일: 넓고 높은(104dp 부터) 타일. OS 그림과 이름을 두 단 키운다. */
  GRAND,

  /**
   * 쌓는 타일: 160dp 쯤부터의 높은 타일. 큰 OS 그림 아래에 이름과 OS 이름을 가운데로 쌓는다. 장치가 하나뿐인 긴 위젯에서
   * 머리글 아래를 다 쓰는 타일이 그렇다. 가운데에 쌓은 것은 타일이 얼마나 높아져도 비어 보이지 않는다.
   */
  STACKED,
}

/** 목록의 타일을 어떻게 그릴지: 모양, 이름의 줄 수, 높이(dp), 이름 아래에 OS 이름을 적을지. */
internal data class TileLook(val style: TileStyle, val nameLines: Int, val heightDp: Int, val showsOs: Boolean)

/**
 * 모양 하나의 치수. 레이아웃에 적힌 것과 같아야 한다(테스트가 견준다).
 * [fixedDp] 는 글자를 키워도 늘지 않는 높이다: 위아래 8dp 씩과 글 사이의 틈, 쌓는 타일은 거기에 OS 그림과 그 아래의 틈.
 * [nameSp] 와 [osSp] 는 이름과 OS 이름의 글자 크기다.
 */
internal data class TileMetrics(val fixedDp: Int, val nameSp: Int, val osSp: Int) {
  /**
   * 이름 [nameLines] 줄과 OS 이름이 들어가는 가장 낮은 타일의 높이(dp). 글 줄의 높이는 글자 배율만큼 는다.
   * 이름의 줄은 한글의 줄 높이(글자 크기의 1.45배)로 센다. 로마자보다 높다. OS 이름은 로마자뿐이다(1.2배).
   */
  fun minHeightDp(nameLines: Int, fontScale: Float): Float {
    val scalePercent = (WidgetTiles.textScale(fontScale) * PERCENT).roundToInt()
    val textPercent = nameLines * nameSp * NAME_LINE_PERCENT + osSp * OS_LINE_PERCENT
    // 정수로 센다. 경계의 높이(넉넉한 타일의 80dp)가 소수 계산의 끝자리에 따라 갈리지 않게 하려는 것이다.
    return (fixedDp * PERCENT * PERCENT + scalePercent * textPercent) / (PERCENT * PERCENT).toFloat()
  }

  private companion object {
    const val PERCENT = 100
    const val NAME_LINE_PERCENT = 145
    const val OS_LINE_PERCENT = 120
  }
}

/**
 * 타일의 모양을 고르는 규칙과, 그 모양을 목록 서비스([WidgetRowsService])에 알리는 주소. 위젯마다, 크기마다 모양이 다를 수
 * 있는데 서비스는 받은 인텐트로만 목록을 가린다. 화면을 건드리지 않는 계산만 둔다.
 */
internal object WidgetTiles {
  private const val PREFIX = "tailpilot-widget://tiles/"
  private const val MAX_NAME_LINES = 2
  private const val WITH_OS = "os"
  private const val NAME_ONLY = "name"

  /** 주소에서 읽은 높이의 상한. 깨진 주소가 터무니없이 큰 타일을 만들지 못하게 한다. */
  const val MAX_HEIGHT_DP = 2000

  /**
   * 큰 타일([TileStyle.GRAND])을 쓰는 가장 낮은 높이. 글 석 줄은 94dp 에도 들어가지만, 그 높이에서는 52dp 의 OS 그림이
   * 타일을 꽉 채워 답답하다.
   */
  const val GRAND_MIN_HEIGHT_DP = 104

  // 너비의 경계(dp). 타일의 너비를 글자 배율로 나눈 값에 견준다. 글자를 키우면 같은 이름이 그만큼 넓어진다.
  /** 큰 타일과, 이름을 한 줄로 둔 쌓는 타일에 드는 너비. 20sp 의 이름 열네 자쯤이 한 줄에 들어간다. */
  const val GRAND_MIN_WIDTH_DP = 250

  /** 넉넉한 타일에 드는 너비. 그보다 좁으면 40dp 의 OS 그림 옆에 이름이 들어갈 자리가 모자란다. */
  const val ROOMY_MIN_WIDTH_DP = 170

  /** 읽을 수 없는 주소일 때의 모양: 56dp 의 넓은 타일. */
  val DEFAULT = TileLook(TileStyle.FULL, nameLines = 1, heightDp = WidgetPlans.TILE_HEIGHT_DP, showsOs = true)

  fun metrics(style: TileStyle): TileMetrics =
    when (style) {
      TileStyle.FULL -> TileMetrics(fixedDp = 18, nameSp = 15, osSp = 12)
      TileStyle.COMPACT -> TileMetrics(fixedDp = 18, nameSp = 13, osSp = 12)
      TileStyle.ROOMY -> TileMetrics(fixedDp = 18, nameSp = 16, osSp = 13)
      TileStyle.GRAND -> TileMetrics(fixedDp = 19, nameSp = 20, osSp = 14)
      TileStyle.STACKED -> TileMetrics(fixedDp = 85, nameSp = 20, osSp = 14)
    }

  /**
   * 타일 하나를 어떻게 그릴지. [widthDp] 와 [heightDp] 는 타일의 크기, [isHalfWidth] 는 좁은 위젯이나 두 열짜리 격자의
   * 타일인가다.
   *
   * 높은 타일은 큰 모양부터 견줘, 그 모양의 글 석 줄(이름 두 줄과 OS 이름)이 그 글자 크기로 들어가는 첫 모양을 쓴다
   * ([TileMetrics.minHeightDp]). 넘치게 고르면 타일이 혼자 자라 옆 타일과 높이가 어긋난다. 어느 것도 들어가지 않으면
   * 56dp 타일의 모양이다([regular]).
   */
  fun look(widthDp: Int, heightDp: Int, isHalfWidth: Boolean, fontScale: Float): TileLook {
    val scale = textScale(fontScale)
    val holds = { style: TileStyle -> heightDp >= metrics(style).minHeightDp(MAX_NAME_LINES, scale) }
    val grown = { style: TileStyle, lines: Int -> TileLook(style, lines, heightDp, showsOs = true) }
    val stackedLines = stackedLines(widthDp, heightDp, fontScale)
    return when {
      stackedLines != null -> grown(TileStyle.STACKED, stackedLines)
      isWide(widthDp, scale) && heightDp >= GRAND_MIN_HEIGHT_DP && holds(TileStyle.GRAND) ->
        grown(TileStyle.GRAND, MAX_NAME_LINES)
      widthDp / scale >= ROOMY_MIN_WIDTH_DP && holds(TileStyle.ROOMY) -> grown(TileStyle.ROOMY, MAX_NAME_LINES)
      else -> regular(heightDp, isHalfWidth, scale)
    }
  }

  /**
   * 이 크기의 타일을 쌓아 그릴 때의 이름 줄 수. 쌓을 수 없으면 `null` 이다. 이름 두 줄과 OS 이름이 그림 아래에 들어가면
   * 쌓는다. 이름을 한 줄로 두면 더 낮은 타일에도 쌓을 수 있는데, 넓은 타일에서만 그렇게 한다. 좁으면 긴 이름이 줄임표로 준다.
   * 쌓을 수 없는 타일은 가로 타일인 채로 높아진다. 타일의 높이는 모양과 상관없이 정해진다([WidgetPlans.panel]).
   */
  fun stackedLines(widthDp: Int, heightDp: Int, fontScale: Float): Int? {
    val scale = textScale(fontScale)
    val stacked = metrics(TileStyle.STACKED)
    return when {
      heightDp >= stacked.minHeightDp(MAX_NAME_LINES, scale) -> MAX_NAME_LINES
      isWide(widthDp, scale) && heightDp >= stacked.minHeightDp(1, scale) -> 1
      else -> null
    }
  }

  private fun isWide(widthDp: Int, scale: Float): Boolean = widthDp / scale >= GRAND_MIN_WIDTH_DP

  /**
   * 글 줄의 높이와 너비를 셀 때의 배율. 글자를 줄여 쓰는 설정(1 미만)에서는 줄이지 않은 것으로 세고, 쓸 수 없는 값은
   * 기본 글자 크기로 본다([WidgetPlans.usableFontScale]).
   */
  fun textScale(fontScale: Float): Float = maxOf(WidgetPlans.usableFontScale(fontScale), WidgetPlans.DEFAULT_FONT_SCALE)

  /**
   * 56dp 타일의 모양. 전과 같다: 넓으면 이름과 OS 이름, 반 너비면 이름만 두 줄까지, 글자가 크면 이름만 한 줄.
   * 「글자가 크다」는 타일의 높이에 견준 말이다. 56dp 타일에서는 글자 배율이 [WidgetPlans.ROOMY_FONT_SCALE] 을 넘을 때이고,
   * 타일이 높아지면 그만큼 큰 글자까지 받는다. 반 너비의 타일도 석 줄이 들어가는 높이면 OS 이름을 적는다.
   */
  private fun regular(heightDp: Int, isHalfWidth: Boolean, scale: Float): TileLook {
    val isCramped = heightDp * WidgetPlans.ROOMY_FONT_SCALE < WidgetPlans.TILE_HEIGHT_DP * scale
    if (isCramped) return TileLook(TileStyle.COMPACT, nameLines = 1, heightDp, showsOs = false)
    if (!isHalfWidth) return TileLook(TileStyle.FULL, nameLines = 1, heightDp, showsOs = true)
    val holdsOs = heightDp >= metrics(TileStyle.COMPACT).minHeightDp(MAX_NAME_LINES, scale)
    return TileLook(TileStyle.COMPACT, MAX_NAME_LINES, heightDp, showsOs = holdsOs)
  }

  fun encode(look: TileLook): String {
    val os = if (look.showsOs) WITH_OS else NAME_ONLY
    return "$PREFIX${look.style.name.lowercase()}/${look.nameLines}/${look.heightDp}/$os"
  }

  /**
   * 주소를 읽는다. 읽을 수 없으면 [DEFAULT] 다. 타일이 자라기 전의 주소(모양과 줄 수뿐이다)도 읽는다. 앱을 새로 깔아도
   * 홈 화면은 앞서 받은 주소로 붙을 수 있다. 그때 높이는 56dp, OS 이름은 그 모양의 예전대로(넓은 타일에만)다.
   */
  fun decode(address: String?): TileLook {
    val parts = address?.removePrefix(PREFIX)?.takeIf { it != address }?.split("/") ?: return DEFAULT
    val style = TileStyle.values().firstOrNull { it.name.lowercase() == parts.getOrNull(0) } ?: return DEFAULT
    val lines = parts.getOrNull(1)?.toIntOrNull() ?: return DEFAULT
    val height = parts.getOrNull(2).let { if (it == null) WidgetPlans.TILE_HEIGHT_DP else it.toIntOrNull() ?: return DEFAULT }
    val showsOs =
      when (parts.getOrNull(3)) {
        null -> style != TileStyle.COMPACT
        WITH_OS -> true
        NAME_ONLY -> false
        else -> return DEFAULT
      }
    return TileLook(
      style,
      lines.coerceIn(1, MAX_NAME_LINES),
      height.coerceIn(WidgetPlans.TILE_HEIGHT_DP, MAX_HEIGHT_DP),
      showsOs,
    )
  }
}
