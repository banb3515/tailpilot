package app.tailpilot

import android.content.Context
import android.view.View
import android.widget.RemoteViews

/**
 * 여러 짜임이 같이 쓰는 조각을 채운다: 상태 칩과 그 옆의 단추, 새로 고침과 목록을 확인한 시각
 * (docs/ARCHITECTURE.md 8절의 「홈 화면 위젯」). 레이아웃마다 같은 id 를 쓴다.
 */
internal object WidgetChrome {
  fun visibleIf(shown: Boolean): Int = if (shown) View.VISIBLE else View.GONE

  /** 상태 칩: 점과 「Tailscale 연결됨」. 누르면 TailPilot 이 열린다. */
  fun showChip(context: Context, views: RemoteViews, header: WidgetHeader) {
    val title = context.getString(WidgetLooks.title(header.state))
    views.setViewVisibility(R.id.widget_chip, View.VISIBLE)
    views.setImageViewResource(R.id.widget_chip_dot, WidgetLooks.dot(header.state))
    views.setTextViewText(R.id.widget_chip_label, title)
    views.setContentDescription(R.id.widget_chip, context.getString(R.string.widget_title_opens_app, title))
    views.setOnClickPendingIntent(R.id.widget_chip, WidgetIntents.openApp(context))
  }

  /** 칩 옆의 「연결」「설치」. [shown] 이 아니면 감춘다. */
  fun showActionPill(context: Context, views: RemoteViews, header: WidgetHeader, shown: Boolean) {
    val action = header.action?.takeIf { shown }
    views.setViewVisibility(R.id.widget_action_pill, visibleIf(action != null))
    if (action == null) return
    views.setTextViewText(R.id.widget_action_pill, context.getString(WidgetLooks.actionLabel(action)))
    views.setContentDescription(
      R.id.widget_action_pill,
      context.getString(WidgetLooks.actionDescription(action)),
    )
    views.setOnClickPendingIntent(R.id.widget_action_pill, WidgetIntents.askTailscale(context))
  }

  /**
   * 새로 고침. 확인하는 동안에는 화살표 자리에 도는 표시가 보인다. 목록이 새것이 아니면 확인한 시각을, 다시 확인하지
   * 못했으면 그 앞에 경고 표시를 같이 보인다. [showsTime] 이 아니면(좁은 위젯) 시각의 글자는 다른 자리에 적는다.
   */
  fun showRefresh(context: Context, views: RemoteViews, scene: WidgetScene, showsTime: Boolean) {
    views.setViewVisibility(R.id.widget_refresh, View.VISIBLE)
    views.setViewVisibility(R.id.widget_refresh_icon, visibleIf(!scene.isBusy))
    views.setViewVisibility(R.id.widget_refresh_progress, visibleIf(scene.isBusy))
    views.setViewVisibility(R.id.widget_check_failed, visibleIf(scene.stamp != null && scene.checkFailed))
    views.setViewVisibility(R.id.widget_stamp, visibleIf(scene.stamp != null && showsTime))
    views.setTextViewText(R.id.widget_stamp, scene.stamp.orEmpty())
    views.setContentDescription(R.id.widget_refresh, refreshDescription(context, scene))
    views.setOnClickPendingIntent(R.id.widget_refresh, WidgetIntents.refresh(context))
  }

  /** 화면 낭독기가 읽는 말: 「장치 다시 확인. 18:40 기준」. */
  private fun refreshDescription(context: Context, scene: WidgetScene): String {
    val refresh = context.getString(R.string.widget_refresh)
    val stamp = scene.stamp ?: return refresh
    val asOf = if (scene.checkFailed) R.string.widget_check_failed_as_of else R.string.widget_as_of
    return context.getString(R.string.widget_two_sentences, refresh, context.getString(asOf, stamp))
  }

  /** 타일이나 칩 하나에 장치의 OS 그림과 이름을 넣는다. 레이아웃마다 같은 id 를 쓴다. */
  fun showDevice(context: Context, views: RemoteViews, row: WidgetRow) {
    views.setImageViewResource(R.id.widget_tile_os, WidgetLooks.glyph(row.os))
    views.setTextViewText(R.id.widget_tile_name, row.name)
  }
}
