package app.tailpilot

import android.appwidget.AppWidgetManager
import android.content.ComponentName
import android.content.Context
import android.os.Build
import android.os.Bundle
import android.text.format.DateFormat
import android.text.format.DateUtils
import android.util.SizeF
import android.widget.RemoteViews
import androidx.annotation.RequiresApi
import java.util.Date
import java.util.TimeZone

/** 위젯 하나를 그리는 데 드는 것. 놓인 위젯이 여럿이어도 내용은 같고 크기만 다르다. */
internal class WidgetScene(
  val header: WidgetHeader,
  val body: WidgetBody,
  /** 목록을 확인한 시각. 새 목록이면 보이지 않으므로 `null` 이다([WidgetModels.showsStamp]). */
  val stamp: String?,
  /** 마지막 확인이 끝나지 못했는가. [stamp] 앞에 경고 표시를 붙인다. */
  val checkFailed: Boolean,
  val isBusy: Boolean,
  /** 시스템의 글자 크기 배율. 글자가 크면 덜 보인다([WidgetPlans]). */
  val fontScale: Float,
)

/**
 * 위젯을 그린다(docs/ARCHITECTURE.md 8절의 「홈 화면 위젯」). 무엇을 보일지는 [WidgetModels], 크기마다 어떤 짜임으로
 * 몇 개를 보일지는 [WidgetSizes] 와 [WidgetPlans] 가 정하고, 여기서는 홈 화면이 알려 준 크기마다 `RemoteViews` 를 만든다.
 *
 * 그릴 때마다 Tailscale 상태를 새로 읽는다([TailscaleApp]). 목록과 그 시각은 적어 둔 것([WidgetStore])을 쓴다.
 * 색은 자원(`values`, `values-night`)으로만 정한다. 그림은 홈 화면이 그리므로 시스템의 밝은·어두운 모드를 따른다.
 */
internal object WidgetRenderer {
  /**
   * 놓여 있는 위젯을 모두 지금 상태로 다시 그린다. 놓인 것이 없으면 아무것도 하지 않는다.
   *
   * 그리지 못해도 예외를 밖으로 내보내지 않고 기록만 한다([WidgetWork.runAll]). 부르는 곳은 화면(UI) 스레드
   * (리시버, 플러그인)와 위젯의 일꾼 스레드이고, 어느 쪽에서 새어 나가도 앱이 죽어 보고 있던 원격 화면이 끊긴다.
   * 위젯은 앞서 그린 모습으로 남고 다음에 그릴 때 다시 맞춘다.
   */
  fun renderAll(context: Context) {
    WidgetWork.runAll(WidgetRefresher::noteFailure, { render(context) })
  }

  private fun render(context: Context) {
    val manager = AppWidgetManager.getInstance(context) ?: return
    val ids = manager.getAppWidgetIds(ComponentName(context, DevicesWidget::class.java))
    if (ids.isEmpty()) return
    val scene = sceneOf(context)
    for (id in ids) {
      manager.updateAppWidget(id, viewsFor(context, scene, manager.getAppWidgetOptions(id)))
    }
    refreshTiles(manager, ids)
  }

  private fun sceneOf(context: Context): WidgetScene {
    val stored = WidgetStore(context).load()
    val state = TailscaleState.of(TailscaleApp(context).factsOrNull())
    val now = System.currentTimeMillis()
    return WidgetScene(
      header = WidgetModels.header(state),
      body = WidgetModels.body(state, stored.snapshot),
      stamp = if (WidgetModels.showsStamp(stored, now)) stampText(context, stored, now) else null,
      checkFailed = stored.lastCheckFailed,
      isBusy = WidgetRefresher.isBusy,
      fontScale = context.resources.configuration.fontScale,
    )
  }

  /** 목록을 확인한 시각(「18:40」, 「오후 6:40」). 오늘이 아니면 날짜(「12월 24일」)다. */
  private fun stampText(context: Context, stored: WidgetStored, nowMillis: Long): String? {
    val checkedAt = stored.snapshot?.checkedAtMillis ?: return null
    return when (WidgetModels.stamp(checkedAt, nowMillis, TimeZone.getDefault())) {
      Stamp.NONE -> null
      Stamp.TIME -> DateFormat.getTimeFormat(context).format(Date(checkedAt))
      Stamp.DATE -> DateUtils.formatDateTime(context, checkedAt, DATE_ONLY)
    }
  }

  /**
   * 홈 화면이 알려 준 크기마다 그 크기에 맞는 짜임을 만들어 묶는다. 홈 화면은 그 가운데 지금 크기의 것을 쓴다.
   * Android 12 부터는 크기의 목록을 그대로 받고, 그 전에는 세로·가로 화면의 크기 하나씩을 받는다.
   * 크기가 바뀌면 [DevicesWidget.onAppWidgetOptionsChanged] 가 다시 그리게 한다.
   */
  private fun viewsFor(context: Context, scene: WidgetScene, options: Bundle?): RemoteViews {
    val scale = contentScale(options)
    val build = { reported: SizeF? -> sized(context, scene, reported, scale) }
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
      val sizes = reportedSizes(options)
      if (sizes.isNotEmpty()) return RemoteViews(sizes.associateWith(build))
    }
    val bounds = boundsOf(options)
    val portrait = bounds.portrait?.let { SizeF(it.widthDp.toFloat(), it.heightDp.toFloat()) }
    val landscape = bounds.landscape?.let { SizeF(it.widthDp.toFloat(), it.heightDp.toFloat()) }
    return if (portrait != null && landscape != null && portrait != landscape) {
      RemoteViews(build(landscape), build(portrait))
    } else {
      build(portrait ?: landscape)
    }
  }

  /** [reported] 는 홈 화면이 알려 준 크기(dp)다. 모르면 기본 4x2 칸의 짜임으로 그린다. */
  private fun sized(context: Context, scene: WidgetScene, reported: SizeF?, scale: Float): RemoteViews {
    val size = reported?.let { WidgetSizes.content(it.width, it.height, scale) } ?: WidgetSizes.DEFAULT
    val views =
      when (val sizeClass = WidgetSizes.classOf(size)) {
        WidgetSizeClass.TINY -> WidgetCompact.tiny(context, scene, size)
        WidgetSizeClass.STRIP -> WidgetCompact.strip(context, scene, size)
        WidgetSizeClass.SMALL,
        WidgetSizeClass.MEDIUM,
        WidgetSizeClass.LARGE -> WidgetPanel.build(context, scene, sizeClass, size)
      }
    fitToHomeScreen(views, scale)
    return views
  }

  /** 이 위젯이 그려질 수 있는 크기들(화면 방향, 접힌 화면마다 하나). 홈 화면이 주지 않으면 비어 있다. */
  @RequiresApi(Build.VERSION_CODES.S)
  private fun reportedSizes(options: Bundle?): List<SizeF> {
    @Suppress("DEPRECATION") // 형식을 받는 새 읽기는 Android 13 부터다. 꺼낸 것의 형식은 아래에서 다시 본다.
    val sizes = options?.getParcelableArrayList<SizeF>(AppWidgetManager.OPTION_APPWIDGET_SIZES)
    return sizes.orEmpty().filterIsInstance<SizeF>().distinct().take(MAX_SIZES)
  }

  private fun boundsOf(options: Bundle?): WidgetBounds =
    WidgetSizes.fromBounds(
      minWidth = options?.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH) ?: 0,
      maxWidth = options?.getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_WIDTH) ?: 0,
      minHeight = options?.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT) ?: 0,
      maxHeight = options?.getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT) ?: 0,
    )

  /** 홈 화면이 이 위젯을 줄여 그리는 비율(Galaxy 의 `hsResizeRatio`)을 읽어, 몇 배로 그릴지 정한다. */
  private fun contentScale(options: Bundle?): Float {
    val ratio = options?.getFloat(OPTION_RESIZE_RATIO, FULL_SIZE)
    return WidgetModels.contentScale(ratio, Build.VERSION.SDK_INT)
  }

  /**
   * 카드를 [scale] 배로 그린다. 1 이면 손대지 않는다.
   *
   * 가로와 세로를 한 겹씩 따로 맞춘다. 가로 틀(`widget_fit`)은 위젯 자리의 1/[scale] 너비만 차지하게 놓고(바깥의
   * weightSum) 왼쪽을 축으로 가로로 [scale] 배 키운다. 카드는 그 안에서 1/[scale] 높이만 차지하게 놓고 위쪽을 축으로
   * 세로로 [scale] 배 키운다. 그러면 카드는 자리를 꼭 채우고, 그 안의 글자와 치수는 홈 화면이 줄인 만큼 커진다.
   * 한 겹에서 가로세로를 같이 키우면 안 된다. 키운 뷰가 제 부모(더 좁은 틀)의 자리를 벗어나 잘리고, 벗어난 곳은
   * 눌리지도 않는다. 이렇게 하면 키운 뷰가 늘 부모의 자리 안에 있다.
   */
  private fun fitToHomeScreen(views: RemoteViews, scale: Float) {
    if (scale == FULL_SIZE) return
    views.setFloat(android.R.id.background, SET_WEIGHT_SUM, scale)
    views.setFloat(R.id.widget_fit, SET_PIVOT_X, 0f)
    views.setFloat(R.id.widget_fit, SET_SCALE_X, scale)
    views.setFloat(R.id.widget_fit, SET_WEIGHT_SUM, scale)
    views.setFloat(R.id.widget_card, SET_PIVOT_Y, 0f)
    views.setFloat(R.id.widget_card, SET_SCALE_Y, scale)
  }

  /**
   * 목록의 타일을 적어 둔 것으로 다시 읽게 한다([WidgetRowsService]). 한 열은 목록, 두 열은 격자가 그린다.
   * `RemoteViewsService` 를 쓰는 길은 Android 15 에서 낡은 것으로 표시됐지만 지원하는 모든 버전에서 같게 돈다.
   */
  @Suppress("DEPRECATION")
  private fun refreshTiles(manager: AppWidgetManager, ids: IntArray) {
    manager.notifyAppWidgetViewDataChanged(ids, R.id.widget_list)
    manager.notifyAppWidgetViewDataChanged(ids, R.id.widget_grid)
  }

  /** Galaxy 의 홈 화면이 위젯 옵션에 넣어 주는, 이 위젯을 줄여 그리는 비율. 다른 런처에는 없다. */
  private const val OPTION_RESIZE_RATIO = "hsResizeRatio"
  private const val FULL_SIZE = 1f

  /** 크기마다의 `RemoteViews` 를 묶을 수 있는 수의 상한(플랫폼의 값은 16 이다). 보통은 하나나 둘이 온다. */
  private const val MAX_SIZES = 8

  // `RemoteViews` 로 부르는 뷰의 메서드 이름. 넷은 Android 12 부터, weightSum 은 그 전부터 부를 수 있다.
  private const val SET_WEIGHT_SUM = "setWeightSum"
  private const val SET_PIVOT_X = "setPivotX"
  private const val SET_PIVOT_Y = "setPivotY"
  private const val SET_SCALE_X = "setScaleX"
  private const val SET_SCALE_Y = "setScaleY"

  /** 다른 날의 목록에 적는 날짜: 「12월 24일」, `Dec 24`. */
  private const val DATE_ONLY =
    DateUtils.FORMAT_SHOW_DATE or DateUtils.FORMAT_NO_YEAR or DateUtils.FORMAT_ABBREV_MONTH
}
