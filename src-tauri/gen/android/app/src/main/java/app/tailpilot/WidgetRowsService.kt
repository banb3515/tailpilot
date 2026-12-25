package app.tailpilot

import android.content.Context
import android.content.Intent
import android.widget.RemoteViews
import android.widget.RemoteViewsService

/**
 * 위젯의 목록에 타일을 대 준다(docs/ARCHITECTURE.md 8절의 「홈 화면 위젯」). 홈 화면이 시스템을 거쳐 이 서비스에 붙고,
 * 타일은 적어 둔 목록([WidgetStore])에서 읽는다. 매니페스트에서 `BIND_REMOTEVIEWS` 권한을 요구하므로 시스템만 붙을 수 있다.
 */
class WidgetRowsService : RemoteViewsService() {
  /** 타일의 모양은 인텐트의 주소에 적혀 온다([WidgetIntents.tiles]). 읽을 수 없으면 넓은 타일로 그린다. */
  override fun onGetViewFactory(intent: Intent): RemoteViewsFactory =
    RowsFactory(applicationContext, WidgetTiles.decode(intent.dataString))
}

private class RowsFactory(private val context: Context, private val look: TileLook) :
  RemoteViewsService.RemoteViewsFactory {
  private var rows: List<WidgetRow> = emptyList()

  private val layout: Int =
    when (look.style) {
      TileStyle.FULL -> R.layout.widget_tile
      TileStyle.COMPACT -> R.layout.widget_tile_compact
    }

  override fun onCreate() = Unit

  /** 위젯이 다시 그려질 때마다 불린다(`notifyAppWidgetViewDataChanged`). 다른 스레드에서 오므로 여기서 읽어 둔다. */
  override fun onDataSetChanged() {
    rows = WidgetStore(context).load().snapshot?.rows.orEmpty()
  }

  override fun onDestroy() = Unit

  override fun getCount(): Int = rows.size

  /** 타일 하나. 누르면 틀([WidgetIntents.connectTemplate])에 이 장치의 id 만 채워 보낸다. */
  override fun getViewAt(position: Int): RemoteViews {
    val views = RemoteViews(context.packageName, layout)
    // 목록이 바뀌는 사이에 예전 자리를 물어 올 수 있다. 그때는 빈 타일을 준다.
    val row = rows.getOrNull(position) ?: return views
    val (key, deviceId) = WidgetActions.rowExtra(row)
    WidgetChrome.showDevice(context, views, row)
    views.setInt(R.id.widget_tile_name, SET_MAX_LINES, look.nameLines)
    if (look.style == TileStyle.FULL) showOsName(views, row.os)
    views.setContentDescription(R.id.widget_tile, WidgetLooks.connectDescription(context, row))
    views.setOnClickFillInIntent(R.id.widget_tile, Intent().putExtra(key, deviceId))
    return views
  }

  /** 이름 아래의 OS 이름. 모르는 장치는 그 줄을 없애 이름이 타일의 가운데에 오게 한다. */
  private fun showOsName(views: RemoteViews, os: DeviceOs) {
    val name = WidgetLooks.osName(os)
    views.setViewVisibility(R.id.widget_tile_os_name, WidgetChrome.visibleIf(name != null))
    if (name != null) views.setTextViewText(R.id.widget_tile_os_name, context.getString(name))
  }

  /** 타일을 읽는 동안 보일 것. 기본값은 영어 「Loading…」 이라 빈 타일로 바꾼다. */
  override fun getLoadingView(): RemoteViews = RemoteViews(context.packageName, layout)

  override fun getViewTypeCount(): Int = 1

  override fun getItemId(position: Int): Long = position.toLong()

  override fun hasStableIds(): Boolean = false

  private companion object {
    /** `RemoteViews` 로 부르는 `TextView` 의 메서드 이름. */
    const val SET_MAX_LINES = "setMaxLines"
  }
}
