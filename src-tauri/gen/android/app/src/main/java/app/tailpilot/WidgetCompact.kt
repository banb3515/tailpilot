package app.tailpilot

import android.content.Context
import android.view.View
import android.widget.RemoteViews

/**
 * 한 줄 높이의 짜임 둘을 채운다(docs/ARCHITECTURE.md 8절의 「홈 화면 위젯」): 넓은 것(`widget_strip`)과 가장 작은 것
 * (`widget_tiny`). 굴릴 목록이 없어서 들어가는 만큼만 보이고, 누르는 자리마다 정해진 인텐트를 건다.
 */
internal object WidgetCompact {
  /** 가장 작은 위젯의 장치 하나가 쓰는 자리 번호. 칩의 번호(0부터)와 겹치지 않아야 한다. */
  private const val TINY_SLOT = WidgetPlans.MAX_CHIPS

  /** 윗줄에 상태 칩과 단추, 아랫줄에 장치 칩. 싣지 못한 장치는 「+3」으로 알리고, 누르면 TailPilot 이 열린다. */
  fun strip(context: Context, scene: WidgetScene, size: WidgetSize): RemoteViews {
    val views = RemoteViews(context.packageName, R.layout.widget_strip)
    val devices = (scene.body as? WidgetBody.Devices)?.rows.orEmpty()
    val plan = WidgetPlans.strip(size, devices.size)
    views.setOnClickPendingIntent(R.id.widget_identity, WidgetIntents.openApp(context))
    WidgetChrome.showChip(context, views, scene.header)
    WidgetChrome.showActionPill(context, views, scene.header, shown = true)
    WidgetChrome.showRefresh(context, views, scene, showsTime = true)

    views.removeAllViews(R.id.widget_strip_chips)
    devices.take(plan.chips).forEachIndexed { slot, row ->
      views.addView(R.id.widget_strip_chips, chip(context, row, slot))
    }
    views.setViewVisibility(R.id.widget_strip_chips, WidgetChrome.visibleIf(plan.chips > 0))
    views.setViewVisibility(R.id.widget_strip_more, WidgetChrome.visibleIf(plan.more > 0))
    if (plan.more > 0) {
      views.setTextViewText(R.id.widget_strip_more_label, context.getString(R.string.widget_more, plan.more))
      views.setContentDescription(
        R.id.widget_strip_more_label,
        context.getString(R.string.widget_more_description, plan.more),
      )
      views.setOnClickPendingIntent(R.id.widget_strip_more_label, WidgetIntents.openApp(context))
    }
    showStripNotice(context, views, (scene.body as? WidgetBody.Notice)?.notice)
    return views
  }

  private fun chip(context: Context, row: WidgetRow, slot: Int): RemoteViews {
    val views = RemoteViews(context.packageName, R.layout.widget_strip_chip)
    WidgetChrome.showDevice(context, views, row)
    views.setContentDescription(R.id.widget_tile, WidgetLooks.connectDescription(context, row))
    views.setOnClickPendingIntent(R.id.widget_tile, WidgetIntents.connectTo(context, row, slot))
    return views
  }

  /** 장치가 없을 때 아랫줄에 적는 안내 한 줄. Tailscale 에 할 일은 윗줄의 단추에 있다. 누르면 TailPilot 이 열린다. */
  private fun showStripNotice(context: Context, views: RemoteViews, notice: WidgetNotice?) {
    views.setViewVisibility(R.id.widget_notice, WidgetChrome.visibleIf(notice != null))
    if (notice == null) return
    views.setImageViewResource(R.id.widget_notice_icon, WidgetLooks.noticeIcon(notice))
    views.setTextViewText(R.id.widget_notice_title, context.getString(WidgetLooks.noticeTitle(notice)))
    views.setOnClickPendingIntent(R.id.widget_notice, WidgetIntents.openApp(context))
  }

  /**
   * 그림 하나와 글 두 줄. 윗줄은 하나뿐인 장치의 이름(누르면 바로 연결)이거나 장치의 수(누르면 TailPilot),
   * 아랫줄은 Tailscale 상태다(두 줄이 들어가지 않는 높이에서는 뺀다). 새로 고침과 Tailscale 단추는 둘 자리가 없어 뺐다.
   * 상태는 2칸 너비에서 두 줄이 된다. 줄은 띄어 쓴 곳에서만 바뀌게 한다([WidgetWords]).
   */
  fun tiny(context: Context, scene: WidgetScene, size: WidgetSize): RemoteViews {
    val views = RemoteViews(context.packageName, R.layout.widget_tiny)
    val state = context.getString(WidgetLooks.title(scene.header.state))
    views.setTextViewText(R.id.widget_tiny_state, WidgetWords.whole(state))
    views.setViewVisibility(R.id.widget_tiny_state, WidgetChrome.visibleIf(WidgetPlans.tinyShowsState(size)))
    val spoken =
      when (val content = WidgetPlans.tiny(scene.body)) {
        is TinyContent.Device -> showTinyDevice(context, views, content.row)
        is TinyContent.Count -> showTinyCount(context, views, context.getString(R.string.widget_devices_count, content.devices))
        is TinyContent.Notice -> showTinyNotice(context, views, content.notice)
      }
    views.setContentDescription(R.id.widget_card, context.getString(R.string.widget_two_sentences, spoken, state))
    return views
  }

  private fun showTinyDevice(context: Context, views: RemoteViews, row: WidgetRow): String {
    WidgetChrome.showDevice(context, views, row)
    views.setOnClickPendingIntent(R.id.widget_card, WidgetIntents.connectTo(context, row, TINY_SLOT))
    return WidgetLooks.connectDescription(context, row)
  }

  private fun showTinyCount(context: Context, views: RemoteViews, count: String): String {
    views.setImageViewResource(R.id.widget_tile_os, R.drawable.ic_widget_os_unknown)
    views.setTextViewText(R.id.widget_tile_name, count)
    views.setOnClickPendingIntent(R.id.widget_card, WidgetIntents.openApp(context))
    return count
  }

  private fun showTinyNotice(context: Context, views: RemoteViews, notice: WidgetNotice): String {
    val none = context.getString(R.string.widget_no_devices_short)
    views.setImageViewResource(R.id.widget_tile_os, WidgetLooks.noticeIcon(notice))
    views.setTextViewText(R.id.widget_tile_name, none)
    views.setOnClickPendingIntent(R.id.widget_card, WidgetIntents.openApp(context))
    return none
  }
}
