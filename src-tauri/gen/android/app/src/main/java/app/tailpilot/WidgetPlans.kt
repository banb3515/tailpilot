package app.tailpilot

import kotlin.math.floor

/** Tailscale 에 할 수 있는 일(연결, 설치)을 어디에 둘지. */
internal enum class ActionPlace {
  NONE,

  /** 머리글의 상태 칩 옆에 글자 단추로. */
  HEADER_PILL,

  /** 좁은 머리글의 새로 고침 자리에 그림 단추로. */
  HEADER_ICON,

  /** 장치가 없을 때의 안내 글 아래에 단추로. */
  NOTICE_BUTTON,
}

/** 머리글과 타일로 된 짜임([WidgetSizeClass.SMALL], `MEDIUM`, `LARGE`)에서 보일 것. */
internal data class PanelPlan(
  /**
   * 목록에 보이는 타일의 줄 수. 목록의 높이를 이 줄 수에 맞춘다. 장치가 굴리지 않고 다 들어가면 장치가 차지하는 줄 수이고,
   * 아니면 56dp 타일로 온전히 들어가는 줄 수다.
   */
  val rows: Int,
  val columns: Int,
  /** 타일을 [rows] 줄 놓고 남는 높이(dp). 줄 수로 나누고 남은 나머지라 줄 수보다 작다. 목록의 위아래 여백으로 돌린다. */
  val slackDp: Int,
  /** 타일의 모양과 높이, 그 안에 보일 것. 목록 서비스에는 주소로 알린다([WidgetTiles.encode]). */
  val look: TileLook,
  /** 머리글에 앱 이름을 글자로도 보일지. 표시(그림)는 늘 보인다. */
  val showsName: Boolean,
  val action: ActionPlace,
  /**
   * 장치가 없을 때의 안내에서 제목 아래의 작은 글을 보일지. 안내에 단추가 있는데 좁은 위젯이거나 글자가 크면 뺀다.
   * 제목, 작은 글, 단추가 다 들어가지 않아 단추의 아래쪽이 잘리기 때문이다. 단추가 없으면 늘 보인다.
   */
  val showsNoticeHint: Boolean,
) {
  /** 타일 하나의 높이(dp). 머리글 아래의 높이를 보이는 줄들이 똑같이 나눠 가진 것이라 56dp 이상이다. 굴려 보는 목록도 같다. */
  val tileHeightDp: Int
    get() = look.heightDp

  /** 두 열의 격자(`GridView`)로 그리는가. 아니면 한 열의 목록(`ListView`)이다. */
  val isGrid: Boolean
    get() = columns > 1

  /** 남는 높이 가운데 목록 위로 돌리는 몫. 반씩 나누되 위쪽은 [WidgetPlans.MAX_TOP_SLACK_DP] 까지만 준다. */
  val topSlackDp: Int
    get() = minOf(slackDp / 2, WidgetPlans.MAX_TOP_SLACK_DP)
}

/** 목록의 줄: 보이는 줄 수와 열 수, 타일 하나의 너비와 높이, 타일을 놓고 남는 높이(dp). */
private data class TileGrid(
  val rows: Int,
  val columns: Int,
  val tileWidthDp: Int,
  val tileHeightDp: Int,
  val slackDp: Int,
)

/**
 * 짜임의 치수를 이 화면의 점(px)으로 옮긴 것. 시스템이 레이아웃에 넣는 값 그대로여야 한다. 시스템은 치수를 하나씩 따로
 * 옮기고(`Resources.getDimensionPixelSize` 는 반올림, `getDimensionPixelOffset` 은 버림), 그래서 px 의 합은 dp 의 합과 어긋난다.
 */
internal data class PanelPixels(
  /** 화면의 밀도: 1dp 가 몇 px 인가. */
  val density: Float,
  /** 카드의 위 끝에서 머리글의 아래 끝까지: 위 여백과 머리글. */
  val headPx: Int,
  /** 머리글 아래 자리의 기본 위 여백. */
  val bodyTopPx: Int,
  /** 한 열짜리 목록(`ListView`)의 타일 사이. */
  val listGapPx: Int,
  /** 두 열짜리 격자(`GridView`)의 줄 사이. */
  val gridGapPx: Int,
)

/** 머리글 아래 자리의 위아래 여백(px). */
internal data class BodyPadding(val topPx: Int, val bottomPx: Int)

/** 한 줄짜리 넓은 짜임([WidgetSizeClass.STRIP])에서 보일 것: 장치 칩의 수와, 싣지 못한 장치의 수. */
internal data class StripPlan(val chips: Int, val more: Int)

/** 가장 작은 짜임([WidgetSizeClass.TINY])에서 보일 것. */
internal sealed class TinyContent {
  /** 장치가 하나뿐이다. 누르면 그 장치에 연결한다. */
  data class Device(val row: WidgetRow) : TinyContent()

  /** 장치가 여럿이다. 누르면 TailPilot 이 열린다. */
  data class Count(val devices: Int) : TinyContent()

  data class Notice(val notice: WidgetNotice) : TinyContent()
}

/**
 * 크기와 내용에서 무엇을 몇 개 보일지 정하는 규칙(docs/ARCHITECTURE.md 8절의 「홈 화면 위젯」).
 * 화면을 건드리지 않는 계산만 둔다. 치수는 `res/values/widget_dimens.xml` 과 같아야 한다(테스트가 견준다).
 */
internal object WidgetPlans {
  /** 타일의 가장 낮은 높이. 줄 수와 열 수는 이 높이로 센다. 실제 타일은 남는 높이를 나눠 가져 이보다 높아진다. */
  const val TILE_HEIGHT_DP = 56
  const val TILE_GAP_DP = 6

  /** 카드의 양옆 여백. 타일의 너비를 셀 때 쓴다. */
  const val SIDE_DP = 12

  /** 타일이 아닌 것이 쓰는 높이: 위 여백 6, 머리글 40, 머리글 아래 4, 아래 여백 12. */
  const val PANEL_CHROME_DP = 62

  /** 목록 위로 돌리는 남는 높이의 상한. 그보다 많으면 머리글과 타일이 따로 떨어져 보인다. */
  const val MAX_TOP_SLACK_DP = 8

  /** 머리글에 앱 이름까지 들어가는 너비. 그보다 좁으면 상태 칩이 잘린다. */
  const val NAME_MIN_WIDTH_DP = 300

  /**
   * 글자를 이보다 키워 쓰면(시스템의 글자 크기) 56dp 타일의 이름 아래 OS 줄과 머리글의 앱 이름을 뺀다.
   * 더 높은 타일에는 그 높이에 들어가는 만큼 보인다([WidgetTiles.look]). 타일의 모양 [TileStyle.ROOMY] 와는 다른 것이다.
   */
  const val ROOMY_FONT_SCALE = 1.15f

  /** 글자 배율을 쓸 수 없을 때의 값: 시스템의 기본 글자 크기. */
  const val DEFAULT_FONT_SCALE = 1f

  /**
   * 홈 화면이 알려 준 크기를 dp 의 정수로 반올림하면서([WidgetSizes.content]) 올려 센 몫의 상한. 카드의 실제 높이는
   * 센 높이보다 이만큼까지 낮을 수 있다.
   */
  const val SIZE_ROUNDING_DP = 0.5f

  /** 한 줄짜리 짜임의 양옆 여백(12 + 12)과 칩 하나의 최소 너비, 칩 사이. */
  const val STRIP_PADDING_DP = 2 * SIDE_DP
  const val CHIP_MIN_WIDTH_DP = 116
  const val CHIP_GAP_DP = 6
  const val MAX_CHIPS = 3

  /** 가장 작은 짜임에서 글 두 줄(장치, Tailscale 상태)이 들어가는 가장 낮은 높이. */
  const val TINY_STATE_MIN_HEIGHT_DP = 56

  fun panel(
    sizeClass: WidgetSizeClass,
    size: WidgetSize,
    devices: Int,
    header: WidgetHeader,
    showsStamp: Boolean,
    fontScale: Float,
  ): PanelPlan {
    val isNarrow = sizeClass == WidgetSizeClass.SMALL
    val scale = usableFontScale(fontScale)
    val isLargeText = scale > ROOMY_FONT_SCALE
    val grid = grid(size, devices, isNarrow)
    val isHalfWidth = isNarrow || grid.columns == 2
    val action = actionPlace(header, devices, isNarrow)
    // 이름은 머리글에 다른 것(「연결」 단추, 확인한 시각)이 들어오지 않을 때만 들어간다.
    val hasRoomForName = action != ActionPlace.HEADER_PILL && !showsStamp && !isLargeText
    return PanelPlan(
      rows = grid.rows,
      columns = grid.columns,
      slackDp = grid.slackDp,
      look = WidgetTiles.look(grid.tileWidthDp, grid.tileHeightDp, isHalfWidth, scale),
      showsName = !isNarrow && size.widthDp >= NAME_MIN_WIDTH_DP && hasRoomForName,
      action = action,
      showsNoticeHint = action != ActionPlace.NOTICE_BUTTON || (!isNarrow && !isLargeText),
    )
  }

  /**
   * 셈에 쓸 글자 배율. 시스템이 준 값이 유한한 양수가 아니면(숫자가 아닌 값, 무한대, 0 이하) [DEFAULT_FONT_SCALE] 로 본다.
   * 그런 값으로 타일의 높이를 세면 예외가 난다.
   */
  fun usableFontScale(fontScale: Float): Float =
    if (fontScale.isFinite() && fontScale > 0f) fontScale else DEFAULT_FONT_SCALE

  /**
   * 크기와 장치 수에서 목록의 줄을 정한다. 줄 수와 열 수는 56dp 타일로 센다(한 열에 다 들어가지 않으면 넓은 위젯은 두 열).
   * 장치가 굴리지 않고 다 들어가면 장치가 차지하는 줄 수이고, 아니면(굴려 본다) 56dp 타일로 온전히 들어가는 줄 수다.
   *
   * 머리글 아래의 높이는 그 줄들이 똑같이 나눠 갖는다. 굴려 보는 목록의 보이는 줄도, 쌓아 그릴 수 없는 가로 타일도 같다.
   * 타일의 높이에는 상한이 없다. 줄 수로 나누고 남은 나머지만 [TileGrid.slackDp] 로 남아 목록의 위아래 여백이 된다.
   * 그래서 타일 아래에 띠로 남는 높이가 없다.
   */
  private fun grid(size: WidgetSize, devices: Int, isNarrow: Boolean): TileGrid {
    val bodyDp = (size.heightDp - PANEL_CHROME_DP).coerceAtLeast(TILE_HEIGHT_DP)
    val wholeRows = (bodyDp + TILE_GAP_DP) / (TILE_HEIGHT_DP + TILE_GAP_DP)
    val columns = if (!isNarrow && devices > wholeRows) 2 else 1
    val fits = devices in 1..wholeRows * columns
    val rows = if (fits) (devices + columns - 1) / columns else wholeRows
    val gapsDp = (rows - 1) * TILE_GAP_DP
    val widthDp = (size.widthDp - 2 * SIDE_DP - (columns - 1) * TILE_GAP_DP) / columns
    val heightDp = (bodyDp - gapsDp) / rows
    return TileGrid(rows, columns, widthDp, heightDp, slackDp = bodyDp - rows * heightDp - gapsDp)
  }

  /** 타일의 높이(px). 소수는 버린다. 목록 서비스가 타일에 넣는 값이고, 아래 여백을 셀 때도 같은 값을 쓴다. */
  fun tilePx(heightDp: Int, density: Float): Int = (heightDp * density).toInt()

  /**
   * 타일이 있는 자리의 위아래 여백(px). 위는 기본 여백에 남는 높이의 위쪽 몫을 더한 것이다. 아래는 dp 로 세어 옮기지 않고,
   * 카드의 높이에서 머리글, 위 여백, 보이는 타일과 그 사이를 px 로 빼고 남는 것으로 둔다.
   *
   * 시스템은 치수를 하나씩 따로 px 로 옮긴다. 밀도가 정수가 아니면(2.625 에서 머리글과 여백이 모두 1.25px, 목록의 타일
   * 사이가 0.25px 씩 더 크다) dp 로 맞춘 아래 여백으로는 마지막 타일이 목록을 1~3px 넘고, 굴릴 것이 없는 목록이 그만큼
   * 굴러간다. 아래 여백을 나머지로 두면 목록은 타일이 쓰는 높이에서 모자라지 않는다. 타일 아래에 보이는 높이는 달라지지
   * 않는다.
   *
   * 카드의 높이는 [size] 에서 [SIZE_ROUNDING_DP] 를 뺀 것으로 낮춰 잡는다. 실제 카드는 그보다 낮지 않고, 높아도 1dp 와
   * 1px 을 더한 것만큼은 되지 않는다. 그 차이가 목록에 남는데, 타일 사이(6dp)보다 작아서 굴려 보는 목록에서도 다음 줄이
   * 비치지 않는다.
   */
  fun bodyPadding(plan: PanelPlan, size: WidgetSize, pixels: PanelPixels): BodyPadding {
    val topPx = pixels.bodyTopPx + (plan.topSlackDp * pixels.density).toInt()
    val gapPx = if (plan.isGrid) pixels.gridGapPx else pixels.listGapPx
    val tilesPx = plan.rows * tilePx(plan.tileHeightDp, pixels.density) + (plan.rows - 1) * gapPx
    val cardPx = floor((size.heightDp - SIZE_ROUNDING_DP) * pixels.density).toInt()
    return BodyPadding(topPx, (cardPx - pixels.headPx - topPx - tilesPx).coerceAtLeast(0))
  }

  private fun actionPlace(header: WidgetHeader, devices: Int, isNarrow: Boolean): ActionPlace =
    when {
      header.action == null -> ActionPlace.NONE
      devices == 0 -> ActionPlace.NOTICE_BUTTON
      isNarrow -> ActionPlace.HEADER_ICON
      else -> ActionPlace.HEADER_PILL
    }

  /** 너비에 들어가는 만큼(많아야 [MAX_CHIPS])만 칩으로 보이고, 나머지는 수로 알린다. */
  fun strip(size: WidgetSize, devices: Int): StripPlan {
    val room = (size.widthDp - STRIP_PADDING_DP + CHIP_GAP_DP) / (CHIP_MIN_WIDTH_DP + CHIP_GAP_DP)
    val chips = minOf(devices, room.coerceIn(1, MAX_CHIPS))
    return StripPlan(chips = chips, more = devices - chips)
  }

  /** 가장 작은 짜임에서 아랫줄(Tailscale 상태)을 보일 높이인가. 아니면 윗줄만 남긴다. 잘린 글을 보이지 않는다. */
  fun tinyShowsState(size: WidgetSize): Boolean = size.heightDp >= TINY_STATE_MIN_HEIGHT_DP

  fun tiny(body: WidgetBody): TinyContent =
    when (body) {
      is WidgetBody.Notice -> TinyContent.Notice(body.notice)
      is WidgetBody.Devices ->
        body.rows.singleOrNull()?.let(TinyContent::Device) ?: TinyContent.Count(body.rows.size)
    }
}
