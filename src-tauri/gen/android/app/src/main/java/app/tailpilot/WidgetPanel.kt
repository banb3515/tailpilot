package app.tailpilot

import android.content.Context
import android.view.View
import android.widget.RemoteViews

/**
 * 머리글과 타일로 된 짜임(`widget_panel`)을 채운다: 좁은 위젯, 기본 4x2 칸, 그보다 긴 위젯
 * (docs/ARCHITECTURE.md 8절의 「홈 화면 위젯」). 무엇을 몇 개 보일지는 [WidgetPlans.panel] 이 정한다.
 */
internal object WidgetPanel {
  fun build(context: Context, scene: WidgetScene, sizeClass: WidgetSizeClass, size: WidgetSize): RemoteViews {
    val views = RemoteViews(context.packageName, R.layout.widget_panel)
    val devices = (scene.body as? WidgetBody.Devices)?.rows.orEmpty()
    val plan =
      WidgetPlans.panel(sizeClass, size, devices.size, scene.header, scene.stamp != null, scene.fontScale)
    val isNarrow = sizeClass == WidgetSizeClass.SMALL
    if (isNarrow) showNarrowHeader(context, views, scene, plan) else showWideHeader(context, views, scene, plan)
    when (val body = scene.body) {
      is WidgetBody.Devices -> showTiles(context, views, plan, size)
      is WidgetBody.Notice -> showNotice(context, views, scene.header, body.notice, plan, isNarrow)
    }
    return views
  }

  /** 넓은 머리글: 표시와 앱 이름, 상태 칩, (있으면) 「연결」 단추, 새로 고침. */
  private fun showWideHeader(context: Context, views: RemoteViews, scene: WidgetScene, plan: PanelPlan) {
    views.setViewVisibility(R.id.widget_identity, View.VISIBLE)
    views.setViewVisibility(R.id.widget_status, View.GONE)
    views.setViewVisibility(R.id.widget_action_icon, View.GONE)
    // 이름을 감춰도 자리는 둔다. 그 자리가 칩과 단추를 오른쪽으로 밀어 둔다.
    views.setViewVisibility(R.id.widget_name, if (plan.showsName) View.VISIBLE else View.INVISIBLE)
    views.setOnClickPendingIntent(R.id.widget_identity, WidgetIntents.openApp(context))
    WidgetChrome.showChip(context, views, scene.header)
    WidgetChrome.showActionPill(context, views, scene.header, plan.action == ActionPlace.HEADER_PILL)
    WidgetChrome.showRefresh(context, views, scene, showsTime = true)
  }

  /**
   * 좁은 머리글: 점과 두 줄짜리 상태(「Tailscale」, 「연결됨」). 목록을 확인한 시각은 둘째 줄에 붙여 적는다.
   * 오른쪽 자리는 하나뿐이라 Tailscale 에 할 일이 있으면 그 단추를, 없으면 새로 고침을 둔다.
   */
  private fun showNarrowHeader(context: Context, views: RemoteViews, scene: WidgetScene, plan: PanelPlan) {
    val state = scene.header.state
    val short = context.getString(WidgetLooks.shortState(state))
    val value = scene.stamp?.let { context.getString(R.string.widget_state_with_time, short, it) } ?: short
    val title = context.getString(WidgetLooks.title(state))
    views.setViewVisibility(R.id.widget_identity, View.GONE)
    views.setViewVisibility(R.id.widget_chip, View.GONE)
    views.setViewVisibility(R.id.widget_action_pill, View.GONE)
    views.setViewVisibility(R.id.widget_status, View.VISIBLE)
    views.setImageViewResource(R.id.widget_status_dot, WidgetLooks.dot(state))
    views.setTextViewText(R.id.widget_status_value, value)
    views.setContentDescription(R.id.widget_status, context.getString(R.string.widget_title_opens_app, title))
    views.setOnClickPendingIntent(R.id.widget_status, WidgetIntents.openApp(context))

    val action = scene.header.action?.takeIf { plan.action == ActionPlace.HEADER_ICON }
    views.setViewVisibility(R.id.widget_action_icon, WidgetChrome.visibleIf(action != null))
    if (action == null) {
      WidgetChrome.showRefresh(context, views, scene, showsTime = false)
      return
    }
    views.setViewVisibility(R.id.widget_refresh, View.GONE)
    views.setImageViewResource(R.id.widget_action_icon_image, WidgetLooks.actionIcon(action))
    views.setContentDescription(R.id.widget_action_icon, context.getString(WidgetLooks.actionDescription(action)))
    views.setOnClickPendingIntent(R.id.widget_action_icon, WidgetIntents.askTailscale(context))
  }

  /**
   * 장치의 타일. 한 열이면 목록이, 두 열이면 격자가 그린다. 타일은 목록 서비스([WidgetRowsService])가 대 주고,
   * 모양과 높이는 주소로 알린다([PanelPlan.look]). 보이는 줄들이 머리글 아래의 높이를 나눠 가지므로 여백으로 갈 것은
   * 나누고 남은 몇 dp 뿐이다. 목록의 높이는 그 줄들에 꼭 맞춘다([WidgetPlans.bodyPadding]). 잘린 타일이 보이지 않고,
   * 굴릴 것이 없는 목록이 굴러가지 않는다. 장치가 더 있으면 목록은 그대로 굴러간다.
   */
  @Suppress("DEPRECATION") // `RemoteViewsService` 를 쓰는 길은 Android 15 에서 낡은 것으로 표시됐지만 모든 버전에서 같게 돈다.
  private fun showTiles(context: Context, views: RemoteViews, plan: PanelPlan, size: WidgetSize) {
    val shown = if (plan.isGrid) R.id.widget_grid else R.id.widget_list
    val hidden = if (plan.isGrid) R.id.widget_list else R.id.widget_grid
    views.setViewVisibility(R.id.widget_notice, View.GONE)
    views.setViewVisibility(hidden, View.GONE)
    views.setViewVisibility(shown, View.VISIBLE)
    views.setRemoteAdapter(shown, WidgetIntents.tiles(context, plan.look))
    views.setPendingIntentTemplate(shown, WidgetIntents.connectTemplate(context))
    padBody(context, views, WidgetPlans.bodyPadding(plan, size, pixelsOf(context)))
  }

  /**
   * 레이아웃의 치수를 시스템이 넣는 px 그대로 읽는다. 머리글의 높이와 여백, `ListView` 의 타일 사이(`dividerHeight`)는
   * 반올림한 값(`getDimensionPixelSize`)이고, `GridView` 의 줄 사이(`verticalSpacing`)는 버린 값
   * (`getDimensionPixelOffset`)이다. Android 14 의 프레임워크 코드에서 두 뷰의 생성자가 부르는 것을 확인했고,
   * 그 프레임워크로 그려 잰 목록의 높이와도 맞았다. 다른 버전의 것은 읽지 않았다.
   */
  private fun pixelsOf(context: Context): PanelPixels {
    val resources = context.resources
    return PanelPixels(
      density = resources.displayMetrics.density,
      headPx =
        resources.getDimensionPixelSize(R.dimen.widget_panel_top) +
          resources.getDimensionPixelSize(R.dimen.widget_header_height),
      bodyTopPx = resources.getDimensionPixelSize(R.dimen.widget_body_top),
      listGapPx = resources.getDimensionPixelSize(R.dimen.widget_tile_gap),
      gridGapPx = resources.getDimensionPixelOffset(R.dimen.widget_tile_gap),
    )
  }

  /**
   * 장치가 없을 때의 안내. 통째로 누른다. 좁으면 그림을 빼고 제목을 「장치 없음」으로 줄이고(까닭은 머리글의 상태가
   * 알린다. 긴 제목은 그 너비에 들어가지 않는다). 단추가 있는데 좁거나 글자가 크면 작은 글도 뺀다
   * ([PanelPlan.showsNoticeHint]). 제목과 작은 글은 두 줄까지 쓴다. 줄은 띄어 쓴 곳에서만 바뀌게 한다([WidgetWords]).
   */
  private fun showNotice(
    context: Context,
    views: RemoteViews,
    header: WidgetHeader,
    notice: WidgetNotice,
    plan: PanelPlan,
    isNarrow: Boolean,
  ) {
    val action = header.action?.takeIf { plan.action == ActionPlace.NOTICE_BUTTON }
    val title =
      context.getString(if (isNarrow) R.string.widget_no_devices_short else WidgetLooks.noticeTitle(notice))
    val hint = context.getString(WidgetLooks.noticeHint(notice))
    val spoken = context.getString(WidgetLooks.noticeSpokenHint(notice, action))
    views.setViewVisibility(R.id.widget_list, View.GONE)
    views.setViewVisibility(R.id.widget_grid, View.GONE)
    views.setViewVisibility(R.id.widget_notice, View.VISIBLE)
    views.setViewVisibility(R.id.widget_notice_icon, WidgetChrome.visibleIf(!isNarrow))
    views.setImageViewResource(R.id.widget_notice_icon, WidgetLooks.noticeIcon(notice))
    views.setTextViewText(R.id.widget_notice_title, WidgetWords.whole(title))
    views.setTextViewText(R.id.widget_notice_hint, WidgetWords.whole(hint))
    views.setViewVisibility(R.id.widget_notice_hint, WidgetChrome.visibleIf(plan.showsNoticeHint))
    views.setViewVisibility(R.id.widget_notice_button, WidgetChrome.visibleIf(action != null))
    views.setContentDescription(R.id.widget_notice, context.getString(R.string.widget_two_sentences, title, spoken))
    padBody(context, views, noticePadding(context))
    if (action == null) {
      views.setOnClickPendingIntent(R.id.widget_notice, WidgetIntents.openApp(context))
      return
    }
    views.setTextViewText(R.id.widget_notice_button, context.getString(WidgetLooks.actionLabel(action)))
    views.setOnClickPendingIntent(R.id.widget_notice, WidgetIntents.askTailscale(context))
  }

  /** 안내가 있는 자리의 위아래 여백: 레이아웃에 적힌 치수 그대로다. */
  private fun noticePadding(context: Context): BodyPadding =
    BodyPadding(
      topPx = context.resources.getDimensionPixelSize(R.dimen.widget_body_top),
      bottomPx = context.resources.getDimensionPixelSize(R.dimen.widget_panel_bottom),
    )

  /** 머리글 아래 자리의 여백을 넣는다. 양옆은 레이아웃과 같은 치수다. */
  private fun padBody(context: Context, views: RemoteViews, padding: BodyPadding) {
    val side = context.resources.getDimensionPixelSize(R.dimen.widget_side)
    views.setViewPadding(R.id.widget_body, side, padding.topPx, side, padding.bottomPx)
  }
}
