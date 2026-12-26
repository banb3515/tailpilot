package app.tailpilot

import android.content.Context

/**
 * 위젯이 보일 것(상태, OS, 안내)을 글과 그림의 자원으로 옮기는 표(docs/ARCHITECTURE.md 8절의 「홈 화면 위젯」).
 * 판단은 없다. 무엇을 보일지는 [WidgetModels] 와 [WidgetPlans] 가 정한다.
 */
internal object WidgetLooks {
  /** 상태 칩의 글: 「Tailscale 연결됨」. */
  fun title(state: TailscaleState): Int =
    when (state) {
      TailscaleState.CONNECTED -> R.string.widget_title_connected
      TailscaleState.OFF -> R.string.widget_title_off
      TailscaleState.NOT_INSTALLED -> R.string.widget_title_not_installed
      TailscaleState.UNKNOWN -> R.string.widget_title_unknown
    }

  /** 좁은 위젯에서 「Tailscale」 아래에 적는 짧은 말: 「연결됨」. */
  fun shortState(state: TailscaleState): Int =
    when (state) {
      TailscaleState.CONNECTED -> R.string.widget_state_connected
      TailscaleState.OFF -> R.string.widget_state_off
      TailscaleState.NOT_INSTALLED -> R.string.widget_state_not_installed
      TailscaleState.UNKNOWN -> R.string.widget_state_unknown
    }

  /** 상태 점. 연결됨은 꽉 찬 점, 꺼짐과 모름은 속이 빈 고리라서 색을 가리지 못해도 갈린다. */
  fun dot(state: TailscaleState): Int =
    when (state) {
      TailscaleState.CONNECTED -> R.drawable.widget_dot_on
      TailscaleState.NOT_INSTALLED -> R.drawable.widget_dot_alert
      TailscaleState.OFF,
      TailscaleState.UNKNOWN -> R.drawable.widget_dot_off
    }

  fun actionLabel(action: HeaderAction): Int =
    when (action) {
      HeaderAction.CONNECT -> R.string.widget_action_connect
      HeaderAction.INSTALL -> R.string.widget_action_install
    }

  fun actionDescription(action: HeaderAction): Int =
    when (action) {
      HeaderAction.CONNECT -> R.string.widget_action_connect_description
      HeaderAction.INSTALL -> R.string.widget_action_install_description
    }

  fun actionIcon(action: HeaderAction): Int =
    when (action) {
      HeaderAction.CONNECT -> R.drawable.ic_widget_power
      HeaderAction.INSTALL -> R.drawable.ic_widget_download
    }

  /** 타일과 칩에 넣는 OS 그림. 상표의 로고가 아니라 이 앱이 그린 그림이다. */
  fun glyph(os: DeviceOs): Int =
    when (os) {
      DeviceOs.MACOS -> R.drawable.ic_widget_os_macos
      DeviceOs.WINDOWS -> R.drawable.ic_widget_os_windows
      DeviceOs.LINUX -> R.drawable.ic_widget_os_linux
      DeviceOs.UNKNOWN -> R.drawable.ic_widget_os_unknown
    }

  /** 타일의 모양마다의 레이아웃. OS 그림 자리와 글자의 크기가 레이아웃에 적혀 있다. 높이는 목록 서비스가 따로 넣는다. */
  fun tileLayout(style: TileStyle): Int =
    when (style) {
      TileStyle.FULL -> R.layout.widget_tile
      TileStyle.COMPACT -> R.layout.widget_tile_compact
      TileStyle.ROOMY -> R.layout.widget_tile_roomy
      TileStyle.GRAND -> R.layout.widget_tile_grand
      TileStyle.STACKED -> R.layout.widget_tile_stacked
    }

  /** 앱 바로 가기의 그림: 옅은 원 위에 [glyph] 와 같은 그림. */
  fun shortcutIcon(os: DeviceOs): Int =
    when (os) {
      DeviceOs.MACOS -> R.drawable.ic_shortcut_os_macos
      DeviceOs.WINDOWS -> R.drawable.ic_shortcut_os_windows
      DeviceOs.LINUX -> R.drawable.ic_shortcut_os_linux
      DeviceOs.UNKNOWN -> R.drawable.ic_shortcut_os_unknown
    }

  /** OS 의 이름. 모르는 장치에는 적을 이름이 없다. */
  fun osName(os: DeviceOs): Int? =
    when (os) {
      DeviceOs.MACOS -> R.string.widget_os_macos
      DeviceOs.WINDOWS -> R.string.widget_os_windows
      DeviceOs.LINUX -> R.string.widget_os_linux
      DeviceOs.UNKNOWN -> null
    }

  fun noticeTitle(notice: WidgetNotice): Int =
    when (notice) {
      WidgetNotice.TAILSCALE_OFF -> R.string.widget_tailscale_off_title
      WidgetNotice.TAILSCALE_NOT_INSTALLED -> R.string.widget_tailscale_missing_title
      WidgetNotice.NEVER_LOADED -> R.string.widget_never_loaded_title
      WidgetNotice.NO_DEVICES -> R.string.widget_empty
    }

  fun noticeHint(notice: WidgetNotice): Int =
    when (notice) {
      WidgetNotice.TAILSCALE_OFF -> R.string.widget_tailscale_off_hint
      WidgetNotice.TAILSCALE_NOT_INSTALLED -> R.string.widget_tailscale_missing_hint
      WidgetNotice.NEVER_LOADED -> R.string.widget_never_loaded
      WidgetNotice.NO_DEVICES -> R.string.widget_open_app_hint
    }

  /**
   * 화면 낭독기가 안내의 제목 뒤에 읽는 말. 안내에 단추가 있으면 통째로 눌렀을 때 그 단추의 일을 하므로
   * 그 일(「Tailscale 앱에 연결 요청」)을 읽고, 없으면 작은 글을 읽는다. 낭독기는 단추의 글을 따로 읽지 않는다.
   */
  fun noticeSpokenHint(notice: WidgetNotice, action: HeaderAction?): Int =
    if (action != null) actionDescription(action) else noticeHint(notice)

  fun noticeIcon(notice: WidgetNotice): Int =
    when (notice) {
      WidgetNotice.TAILSCALE_OFF -> R.drawable.ic_widget_power
      WidgetNotice.TAILSCALE_NOT_INSTALLED -> R.drawable.ic_widget_download
      WidgetNotice.NEVER_LOADED,
      WidgetNotice.NO_DEVICES -> R.drawable.ic_widget_os_unknown
    }

  /** 화면 낭독기가 타일을 읽는 말: 「책상 Mac(macOS)에 연결」. OS 를 모르면 이름만 넣는다. */
  fun connectDescription(context: Context, row: WidgetRow): String {
    val os = osName(row.os) ?: return context.getString(R.string.widget_row_connect, row.name)
    return context.getString(R.string.widget_row_connect_os, row.name, context.getString(os))
  }
}
