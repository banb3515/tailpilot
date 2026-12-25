package app.tailpilot

/** 위젯의 타일 하나: 누르면 연결할 장치의 id, 화면에 보일 이름, 그림을 고를 OS. */
internal data class WidgetRow(val deviceId: String, val name: String, val os: DeviceOs = DeviceOs.UNKNOWN)

/** 위젯이 들고 있는 목록과, 그 목록을 확인한 시각(unix 밀리초). 줄이 없어도 확인한 것이다. */
internal data class WidgetSnapshot(val rows: List<WidgetRow>, val checkedAtMillis: Long)

/**
 * 홈 화면 위젯(docs/ARCHITECTURE.md 8절의 「홈 화면 위젯」)에 올릴 줄을 고르는 규칙. 화면을 건드리지 않는 계산만 둔다.
 *
 * 무엇이 「바로 연결할 수 있는 장치」인지는 셸(Rust 의 `quick_connect`)이 정해서 보낸다. 여기서는 받은 것의
 * 모양만 다시 본다. 앱이 떠 있을 때는 플러그인으로, 아닐 때는 네이티브 함수의 답으로 온다.
 */
internal object WidgetEntries {
  /** 위젯에 싣는 줄의 수. Rust 의 `QUICK_ENTRY_LIMIT` 과 같아야 한다(그쪽 테스트가 이 줄을 읽어 확인한다). */
  const val MAX_ROWS = 10

  /** 이름의 최대 글자 수. 셸이 이 길이로 줄여 보낸다(`QUICK_LABEL_MAX_CHARS`). 넘는 것은 여기서도 줄인다. */
  const val NAME_MAX = 40

  /** 받은 목록을 받은 순서대로 [MAX_ROWS] 줄까지 위젯의 줄로 바꾼다. 쓸 수 없는 항목과 겹치는 장치는 뺀다. */
  fun rows(entries: List<QuickEntry>): List<WidgetRow> =
    QuickShortcuts.usable(entries).take(MAX_ROWS).map { entry ->
      WidgetRow(entry.id, QuickShortcuts.cut(entry.label, NAME_MAX), entry.os)
    }
}
