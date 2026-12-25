package app.tailpilot

/** 타일의 모양. */
internal enum class TileStyle {
  /** 이름 한 줄과 그 아래의 OS 이름. */
  FULL,

  /** 이름만. 자리가 좁거나 글자가 클 때 쓴다. OS 는 그림이 알린다. */
  COMPACT,
}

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
  /** 온전히 들어가는 타일의 줄 수. 목록의 높이를 이 줄 수에 맞춘다. */
  val rows: Int,
  val columns: Int,
  /** 타일을 [rows] 줄 놓고 남는 높이(dp). 목록의 위아래 여백으로 돌린다. */
  val slackDp: Int,
  val tile: TileStyle,
  /** 타일의 이름을 몇 줄까지 보일지. */
  val nameLines: Int,
  /** 머리글에 앱 이름을 글자로도 보일지. 표시(그림)는 늘 보인다. */
  val showsName: Boolean,
  val action: ActionPlace,
  /**
   * 장치가 없을 때의 안내에서 제목 아래의 작은 글을 보일지. 안내에 단추가 있는데 좁은 위젯이거나 글자가 크면 뺀다.
   * 제목, 작은 글, 단추가 다 들어가지 않아 단추의 아래쪽이 잘리기 때문이다. 단추가 없으면 늘 보인다.
   */
  val showsNoticeHint: Boolean,
) {
  /** 남는 높이 가운데 목록 위로 돌리는 몫. 반씩 나누되 위쪽은 [WidgetPlans.MAX_TOP_SLACK_DP] 까지만 준다. */
  val topSlackDp: Int
    get() = minOf(slackDp / 2, WidgetPlans.MAX_TOP_SLACK_DP)
}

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
  const val TILE_HEIGHT_DP = 56
  const val TILE_GAP_DP = 6

  /** 타일이 아닌 것이 쓰는 높이: 위 여백 6, 머리글 40, 머리글 아래 4, 아래 여백 12. */
  const val PANEL_CHROME_DP = 62

  /** 목록 위로 돌리는 남는 높이의 상한. 그보다 많으면 머리글과 타일이 따로 떨어져 보인다. */
  const val MAX_TOP_SLACK_DP = 8

  /** 머리글에 앱 이름까지 들어가는 너비. 그보다 좁으면 상태 칩이 잘린다. */
  const val NAME_MIN_WIDTH_DP = 300

  /** 글자를 이보다 키워 쓰면(시스템의 글자 크기) 이름 아래의 OS 줄과 머리글의 앱 이름을 뺀다. */
  const val ROOMY_FONT_SCALE = 1.15f

  /** 한 줄짜리 짜임의 양옆 여백(12 + 12)과 칩 하나의 최소 너비, 칩 사이. */
  const val STRIP_PADDING_DP = 24
  const val CHIP_MIN_WIDTH_DP = 116
  const val CHIP_GAP_DP = 6
  const val MAX_CHIPS = 3

  /** 가장 작은 짜임에서 글 두 줄(장치, Tailscale 상태)이 들어가는 가장 낮은 높이. */
  const val TINY_STATE_MIN_HEIGHT_DP = 56

  private const val COMPACT_NAME_LINES = 2

  fun panel(
    sizeClass: WidgetSizeClass,
    size: WidgetSize,
    devices: Int,
    header: WidgetHeader,
    showsStamp: Boolean,
    fontScale: Float,
  ): PanelPlan {
    val isNarrow = sizeClass == WidgetSizeClass.SMALL
    val isLargeText = fontScale > ROOMY_FONT_SCALE
    val bodyDp = (size.heightDp - PANEL_CHROME_DP).coerceAtLeast(TILE_HEIGHT_DP)
    val rows = (bodyDp + TILE_GAP_DP) / (TILE_HEIGHT_DP + TILE_GAP_DP)
    val columns = if (!isNarrow && devices > rows) 2 else 1
    val isCompact = isNarrow || columns == 2 || isLargeText
    val action = actionPlace(header, devices, isNarrow)
    // 이름은 머리글에 다른 것(「연결」 단추, 확인한 시각)이 들어오지 않을 때만 들어간다.
    val hasRoomForName = action != ActionPlace.HEADER_PILL && !showsStamp && !isLargeText
    return PanelPlan(
      rows = rows,
      columns = columns,
      slackDp = bodyDp - rows * TILE_HEIGHT_DP - (rows - 1) * TILE_GAP_DP,
      tile = if (isCompact) TileStyle.COMPACT else TileStyle.FULL,
      nameLines = if (isCompact && !isLargeText) COMPACT_NAME_LINES else 1,
      showsName = !isNarrow && size.widthDp >= NAME_MIN_WIDTH_DP && hasRoomForName,
      action = action,
      showsNoticeHint = action != ActionPlace.NOTICE_BUTTON || (!isNarrow && !isLargeText),
    )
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
