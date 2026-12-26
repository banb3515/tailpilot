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

  override fun onCreate() = Unit

  /** 위젯이 다시 그려질 때마다 불린다(`notifyAppWidgetViewDataChanged`). 다른 스레드에서 오므로 여기서 읽어 둔다. */
  override fun onDataSetChanged() {
    rows = WidgetStore(context).load().snapshot?.rows.orEmpty()
  }

  override fun onDestroy() = Unit

  override fun getCount(): Int = rows.size

  /** 타일 하나. 누르면 틀([WidgetIntents.connectTemplate])에 이 장치의 id 만 채워 보낸다. */
  override fun getViewAt(position: Int): RemoteViews {
    val views = blankTile()
    // 목록이 바뀌는 사이에 예전 자리를 물어 올 수 있다. 그때는 빈 타일을 준다.
    val row = rows.getOrNull(position) ?: return views
    val (key, deviceId) = WidgetActions.rowExtra(row)
    WidgetChrome.showDevice(context, views, row)
    views.setInt(R.id.widget_tile_name, SET_MAX_LINES, look.nameLines)
    // 두 줄이 될 수 있는 이름은 띄어 쓴 곳과 이음표 뒤에서만 줄이 바뀌게 한다. 한 줄짜리 이름은 그대로 둔다.
    if (look.nameLines > 1) views.setTextViewText(R.id.widget_tile_name, WidgetWords.name(row.name))
    showOsName(views, row.os)
    views.setContentDescription(R.id.widget_tile, WidgetLooks.connectDescription(context, row))
    views.setOnClickFillInIntent(R.id.widget_tile, Intent().putExtra(key, deviceId))
    return views
  }

  /**
   * 내용이 없는 타일: 이 목록의 모양과 높이만 갖춘 것. 높이는 가장 낮은 높이를 올려서 맞춘다. 타일의 높이를 직접 넣는
   * 호출(`setViewLayoutHeight`)은 Android 12 부터이고, `setMinimumHeight` 는 Android 7.0 에서도 위젯에 쓸 수 있다
   * (AOSP 의 `View.java` 로 확인했다). 내용이 그보다 높으면 타일이 그만큼 자란다. 글자가 잘리지는 않는다.
   * 치수는 dp 로 넣는다. 홈 화면이 줄여 그릴 때의 배율 맞춤은 카드를 통째로 키우므로 타일도 같이 맞는다.
   */
  private fun blankTile(): RemoteViews {
    val views = RemoteViews(context.packageName, WidgetLooks.tileLayout(look.style))
    val heightPx = WidgetPlans.tilePx(look.heightDp, context.resources.displayMetrics.density)
    views.setInt(R.id.widget_tile, SET_MINIMUM_HEIGHT, heightPx)
    return views
  }

  /** 이름 아래의 OS 이름. 이 목록이 적지 않거나 모르는 장치면 그 줄을 없애 이름이 타일의 가운데에 오게 한다. */
  private fun showOsName(views: RemoteViews, os: DeviceOs) {
    val name = WidgetLooks.osName(os).takeIf { look.showsOs }
    views.setViewVisibility(R.id.widget_tile_os_name, WidgetChrome.visibleIf(name != null))
    if (name != null) views.setTextViewText(R.id.widget_tile_os_name, context.getString(name))
  }

  /** 타일을 읽는 동안 보일 것. 기본값은 영어 「Loading…」 이라 빈 타일로 바꾼다. */
  override fun getLoadingView(): RemoteViews = blankTile()

  override fun getViewTypeCount(): Int = 1

  override fun getItemId(position: Int): Long = position.toLong()

  override fun hasStableIds(): Boolean = false

  private companion object {
    // `RemoteViews` 로 부르는 뷰의 메서드 이름.
    const val SET_MAX_LINES = "setMaxLines"
    const val SET_MINIMUM_HEIGHT = "setMinimumHeight"
  }
}
