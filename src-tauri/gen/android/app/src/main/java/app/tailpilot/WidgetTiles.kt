package app.tailpilot

/** 목록의 타일을 어떤 모양으로 그릴지: 모양과 이름의 줄 수. */
internal data class TileLook(val style: TileStyle, val nameLines: Int)

/**
 * 타일의 모양을 목록 서비스([WidgetRowsService])에 알리는 주소. 위젯마다, 크기마다 모양이 다를 수 있는데 서비스는
 * 받은 인텐트로만 목록을 가린다. 화면을 건드리지 않는 계산만 둔다.
 */
internal object WidgetTiles {
  private const val PREFIX = "tailpilot-widget://tiles/"
  private const val MAX_NAME_LINES = 2

  /** 읽을 수 없는 주소일 때의 모양: 넓은 타일. */
  val DEFAULT = TileLook(TileStyle.FULL, nameLines = 1)

  fun encode(look: TileLook): String = "$PREFIX${look.style.name.lowercase()}/${look.nameLines}"

  fun decode(address: String?): TileLook {
    val parts = address?.removePrefix(PREFIX)?.takeIf { it != address }?.split("/") ?: return DEFAULT
    val style = TileStyle.values().firstOrNull { it.name.lowercase() == parts.getOrNull(0) } ?: return DEFAULT
    val lines = parts.getOrNull(1)?.toIntOrNull() ?: return DEFAULT
    return TileLook(style, lines.coerceIn(1, MAX_NAME_LINES))
  }
}
