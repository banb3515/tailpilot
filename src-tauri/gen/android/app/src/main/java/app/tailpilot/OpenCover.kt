package app.tailpilot

import android.annotation.SuppressLint
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.drawable.Drawable
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.os.Handler
import android.os.Looper
import android.text.TextUtils
import android.util.Log
import android.util.TypedValue
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.webkit.WebView
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import kotlin.math.roundToInt

/**
 * 연결하는 동안 WebView 를 가리는 화면(docs/ARCHITECTURE.md 6절). 셸이 WebView 를 호스트로 보내기 전에 올리고
 * (`TailscalePlugin.setOpenCover`), 호스트의 문서가 떴다고 보고했거나 목록 화면이 다시 뜬 뒤에 내린다.
 * 그 사이에 WebView 가 무엇을 그리든 사용자에게는 보이지 않는다. 호스트에 닿지 못했을 때 엔진이 스스로
 * 그리는 오류 화면이 그렇다.
 *
 * WebView 를 숨기지 않고 덮는다. 숨기면 페이지가 자기가 보이지 않는 줄 알아 Viewer 가 평소와 다르게 시작한다.
 *
 * 언제 올리고 내리고 그만둘지는 [OpenCoverRule] 이 정한다. 여기서는 그 답대로 뷰와 타이머를 움직인다.
 * 올라와 있는 동안에는
 * - 닿는 것과 마우스의 휠·움직임을 모두 받고, 떠 있던 키보드를 내린다.
 * - 밑의 WebView 를 접근성(TalkBack)에서 숨기고, 가림 화면의 글을 창 제목으로 읽게 한다.
 * - 뒤로 가기를 받는다. 뒤로 가기와 「취소」는 셸에 그만둔다고 알린다([onCancelled]).
 *
 * [webView] 는 지금 화면의 WebView 를, [onChanged] 는 가림 화면이 보이기 시작했거나 사라졌을 때 할 일
 * (시스템 막대 자리를 다시 칠하기)을 준다. 화면(UI) 스레드에서만 쓴다.
 */
internal class OpenCover(
  private val activity: ComponentActivity,
  private val webView: () -> WebView?,
  private val onCancelled: () -> Unit,
  private val onChanged: () -> Unit,
) {
  private val mainThread = Handler(Looper.getMainLooper())
  private var state = CoverState()

  /** 지금 가리고 있는 열기의 장치 이름. 모르면 `null`. */
  private var name: String? = null

  /** 가림 화면의 뷰. 처음 올릴 때 만든다. */
  private var views: CoverViews? = null

  /** 접근성에서 숨겨 둔 WebView 와, 숨기기 전에 그 WebView 가 갖고 있던 값. */
  private var hiddenPage: Pair<WebView, Int>? = null

  /** 가림 화면이 사라지기를 기다리는 답들(내리라는 요청의 것). */
  private val waiting = mutableListOf<() -> Unit>()

  private val back =
    object : OnBackPressedCallback(false) {
      override fun handleOnBackPressed() = handle(CoverEvent.CancelPressed)
    }

  init {
    // 뒤로 가기는 가장 늦게 등록한 처리기가 먼저 받는다. 이 가림 화면은 처음 올릴 때 만들어지므로
    // 목록 화면의 것([LauncherBack])과 Tauri 의 것보다 앞선다.
    activity.onBackPressedDispatcher.addCallback(activity, back)
  }

  /** 가림 화면이 보이는가. */
  val isUp: Boolean
    get() = OpenCoverRule.covers(state)

  /**
   * 셸의 요청. 올렸으면 화면에 붙은 뒤에, 내렸으면 실제로 사라진 뒤에 [onDone] 을 부른다.
   * 사라지기를 기다리는 사이에 다시 올리라는 요청이 오면, 기다리던 답도 그때 돌려준다.
   */
  fun request(shown: Boolean, name: String?, onDone: () -> Unit) {
    if (shown) this.name = OpenCoverRule.shownName(name)
    handle(CoverEvent.Requested(shown))
    if (OpenCoverRule.answersNow(shown, state)) onDone() else waiting += onDone
  }

  /** 화면이 사라지거나 가림 화면을 버릴 때 부른다. 걸어 둔 것을 모두 거두고, 기다리던 답을 돌려준다. */
  fun dispose() {
    disarm()
    back.remove()
    showPageToAccessibility()
    views?.root?.let { root -> (root.parent as? ViewGroup)?.removeView(root) }
    views = null
    state = CoverState()
    answerWaiting()
  }

  private fun handle(event: CoverEvent) {
    val plan = OpenCoverRule.on(state, event)
    state = plan.next
    if (event is CoverEvent.FailSafeDue && plan.effects.isNotEmpty()) {
      Log.w(TAG, "가림 화면을 셸이 내리지 않아 안전장치가 돎: ${event.step}")
    }
    plan.effects.forEach(::perform)
  }

  private fun perform(effect: CoverEffect) {
    when (effect) {
      CoverEffect.SHOW -> show()
      CoverEffect.ARM_CANCEL_AGAIN -> arm(FailSafeStep.CANCEL_AGAIN)
      CoverEffect.START_LOWERING -> startLowering()
      CoverEffect.HIDE -> hide()
      CoverEffect.SEND_CANCEL -> sendCancel()
      CoverEffect.ARM_FORCE_LOWER -> arm(FailSafeStep.FORCE_LOWER)
    }
  }

  private fun show() {
    disarm()
    val cover = attached()
    cover.describe(name?.let { activity.getString(R.string.open_cover_connecting, it) })
    cover.cancel.isEnabled = true
    cover.root.visibility = View.VISIBLE
    hideKeyboard()
    hidePageFromAccessibility()
    back.isEnabled = true
    answerWaiting()
    onChanged()
  }

  /**
   * 가림 화면의 뷰를 WebView 위에 붙여 돌려준다. 처음이면 만든다.
   *
   * 화면이 만들어질 때(`onCreate`) 붙여 두지 않는 까닭: wry 는 WebView 를 만들 때마다 `setContentView` 로
   * 화면의 내용을 통째로 간다. 그 전에 붙인 것은 떨어져 나간다. 나중에 그렇게 떨어졌으면 여기서 다시 붙인다.
   */
  private fun attached(): CoverViews {
    val cover = views ?: CoverViews(activity) { handle(CoverEvent.CancelPressed) }.also { views = it }
    if (cover.root.parent == null) {
      val fill = ViewGroup.LayoutParams.MATCH_PARENT
      activity.addContentView(cover.root, ViewGroup.LayoutParams(fill, fill))
    }
    cover.root.bringToFront()
    return cover
  }

  /**
   * 바로 숨기지 않는다. 방금 뜬 문서를 WebView 가 실제로 그리기 전에는 앞의 문서가 그대로 보일 수 있고,
   * 그것이 엔진의 오류 화면일 수 있다. 지금의 문서가 다음에 그려질 준비가 됐다는 알림을 기다린다.
   * 알림이 오지 않을 때(WebView 가 그리지 않는 동안)를 위해 시간도 같이 건다.
   */
  private fun startLowering() {
    disarm()
    val serial = state.serial
    val drawn = Runnable { handle(CoverEvent.PageDrawn(serial)) }
    val page = webView()
    if (page == null) {
      mainThread.post(drawn)
      return
    }
    mainThread.postDelayed(drawn, OpenCoverRule.PAGE_DRAWN_TIMEOUT_MS)
    val whenDrawn =
      object : WebView.VisualStateCallback() {
        override fun onComplete(requestId: Long) = handle(CoverEvent.PageDrawn(requestId.toInt()))
      }
    try {
      page.postVisualStateCallback(serial.toLong(), whenDrawn)
    } catch (e: RuntimeException) {
      // 이미 없어진 WebView 다. 위에 건 시간이 지나면 내려간다. 여기는 화면(UI) 스레드라 새면 앱이 죽는다.
      Log.w(TAG, "WebView 에 그려졌는지 물을 수 없음: ${e.javaClass.simpleName}")
    }
  }

  private fun hide() {
    disarm()
    views?.root?.visibility = View.GONE
    showPageToAccessibility()
    back.isEnabled = false
    answerWaiting()
    onChanged()
  }

  /** 버튼을 꺼서 받았다는 것을 보인다. 가림 화면은 셸이 목록 화면으로 되돌린 뒤에 내려간다. */
  private fun sendCancel() {
    views?.cancel?.isEnabled = false
    onCancelled()
  }

  private fun arm(step: FailSafeStep) {
    val serial = state.serial
    mainThread.postDelayed({ handle(CoverEvent.FailSafeDue(serial, step)) }, OpenCoverRule.delayOf(step))
  }

  /** 걸어 둔 타이머를 모두 거둔다. 이 처리기에는 가림 화면의 타이머만 있다. */
  private fun disarm() {
    mainThread.removeCallbacksAndMessages(null)
  }

  private fun answerWaiting() {
    val answers = waiting.toList()
    waiting.clear()
    answers.forEach { answer -> answer() }
  }

  /** 접속 코드를 넣다가 연결했으면 키보드가 떠 있다. 가림 화면 위에 남지 않게 내린다. */
  private fun hideKeyboard() {
    val window = activity.window
    WindowCompat.getInsetsController(window, window.decorView).hide(WindowInsetsCompat.Type.ime())
  }

  /** TalkBack 이 가림 화면 밑의 페이지를 읽거나 누르지 못하게 한다. */
  private fun hidePageFromAccessibility() {
    if (hiddenPage != null) return
    val page = webView() ?: return
    hiddenPage = page to page.importantForAccessibility
    page.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
  }

  private fun showPageToAccessibility() {
    val (page, before) = hiddenPage ?: return
    page.importantForAccessibility = before
    hiddenPage = null
  }

  private companion object {
    const val TAG = "TailPilot"
  }
}

/**
 * 가림 화면의 뷰들. 레이아웃 파일 없이 코드로 짓는다. 바탕이 늘 Viewer 의 어두운 색이라, 밝은·어두운 모드를
 * 따르는 테마의 색을 쓰지 않고 여기서 정한다.
 */
private class CoverViews(context: Context, onCancel: () -> Unit) {
  /**
   * 「…에 연결하는 중…」. 가림 화면의 글은 이것 하나다. 장치 이름이 이 문장에 들어 있으므로 이름을 따로 적지
   * 않는다. 한눈에 읽히게 크게 쓴다.
   */
  private val sentence =
    TextView(context).apply {
      setTextColor(TEXT_COLOR)
      setTextSize(TypedValue.COMPLEX_UNIT_SP, SENTENCE_TEXT_SP)
      gravity = Gravity.CENTER
      maxLines = SENTENCE_MAX_LINES
      ellipsize = TextUtils.TruncateAt.END
    }

  /** 「취소」. 테마의 버튼 모양을 받지 않게 기본 스타일 없이 만든다. */
  val cancel =
    Button(context, null, 0).apply {
      setText(R.string.open_cover_cancel)
      setTextColor(buttonTextColors())
      setTextSize(TypedValue.COMPLEX_UNIT_SP, BUTTON_TEXT_SP)
      gravity = Gravity.CENTER
      minHeight = context.dp(BUTTON_MIN_HEIGHT_DP)
      minWidth = context.dp(BUTTON_MIN_WIDTH_DP)
      setPadding(context.dp(BUTTON_SIDE_DP), 0, context.dp(BUTTON_SIDE_DP), 0)
      background = buttonBackground(context)
      isFocusable = true
      setOnClickListener { onCancel() }
    }

  val root: View =
    PointerBlockingLayout(context).apply {
      orientation = LinearLayout.VERTICAL
      gravity = Gravity.CENTER
      setBackgroundColor(ContextCompat.getColor(context, R.color.viewer_backdrop))
      val edge = context.dp(EDGE_DP)
      setPadding(edge, edge, edge, edge)
      visibility = View.GONE
      addView(spinner(context), below(context, 0))
      addView(sentence, below(context, SENTENCE_TOP_DP))
      addView(cancel, below(context, BUTTON_TOP_DP))
    }

  /**
   * 어느 장치에 연결하는 중인지 적는다. [connecting] 은 장치 이름이 든 문장이고, 이름을 모르면 `null` 이다.
   * 그때는 글 없이 도는 표시와 「취소」만 보인다.
   */
  fun describe(connecting: String?) {
    sentence.text = connecting.orEmpty()
    sentence.visibility = if (connecting == null) View.GONE else View.VISIBLE
    // 창 제목으로 두면 가림 화면이 뜰 때 TalkBack 이 읽는다.
    ViewCompat.setAccessibilityPaneTitle(root, connecting)
  }

  /** 끝을 모르는 진행 표시. 문장이 같은 뜻을 전하므로 TalkBack 에는 내지 않는다. */
  private fun spinner(context: Context): View =
    ProgressBar(context).apply {
      isIndeterminate = true
      indeterminateTintList = ColorStateList.valueOf(TEXT_COLOR)
      importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
    }

  private fun below(context: Context, topDp: Int): LinearLayout.LayoutParams {
    val wrap = ViewGroup.LayoutParams.WRAP_CONTENT
    return LinearLayout.LayoutParams(wrap, wrap).apply { topMargin = context.dp(topDp) }
  }

  private fun buttonTextColors(): ColorStateList =
    ColorStateList(
      arrayOf(intArrayOf(-android.R.attr.state_enabled), intArrayOf()),
      intArrayOf(DISABLED_TEXT_COLOR, TEXT_COLOR),
    )

  /** 테두리만 있는 둥근 버튼. 누르거나 키보드로 골랐을 때 안이 밝아진다. */
  private fun buttonBackground(context: Context): Drawable {
    val radius = context.dp(BUTTON_MIN_HEIGHT_DP) / 2f
    val outline =
      GradientDrawable().apply {
        cornerRadius = radius
        setColor(Color.TRANSPARENT)
        setStroke(context.dp(BUTTON_STROKE_DP), OUTLINE_COLOR)
      }
    val mask =
      GradientDrawable().apply {
        cornerRadius = radius
        setColor(Color.WHITE)
      }
    return RippleDrawable(ColorStateList.valueOf(PRESSED_COLOR), outline, mask)
  }

  private companion object {
    const val TEXT_COLOR = Color.WHITE

    // 흰색에 투명도만 준 값들이다(앞의 두 자리가 투명도).
    const val DISABLED_TEXT_COLOR = 0x61FFFFFF
    const val OUTLINE_COLOR = 0x61FFFFFF
    const val PRESSED_COLOR = 0x33FFFFFF

    /** 가림 화면의 하나뿐인 글이라 본문보다 크게 쓴다. 긴 장치 이름은 줄을 바꿔 세 줄까지 보인다. */
    const val SENTENCE_TEXT_SP = 18f
    const val SENTENCE_MAX_LINES = 3
    const val BUTTON_TEXT_SP = 14f

    const val EDGE_DP = 24
    const val SENTENCE_TOP_DP = 20
    const val BUTTON_TOP_DP = 28

    /** 손가락으로 누르기에 모자라지 않은 크기. */
    const val BUTTON_MIN_HEIGHT_DP = 48
    const val BUTTON_MIN_WIDTH_DP = 96
    const val BUTTON_SIDE_DP = 24
    const val BUTTON_STROKE_DP = 1
  }
}

/**
 * 닿는 것과 마우스의 휠·움직임을 모두 받아 밑의 WebView 로 내려가지 않게 하는 틀.
 *
 * 안의 버튼이 먼저 받는다. 버튼이 받지 않은 것만 여기로 온다.
 */
private class PointerBlockingLayout(context: Context) : LinearLayout(context) {
  // 누를 수 있는 뷰가 아니다. 막기만 하므로 `performClick` 을 부를 일이 없다.
  @SuppressLint("ClickableViewAccessibility")
  override fun onTouchEvent(event: MotionEvent): Boolean = true

  /**
   * 마우스의 휠과 버튼을 누르지 않은 움직임(호버)은 닿은 것으로 오지 않고 이리로 온다. 받았다고 하지 않으면
   * 그 자리의 밑에 있는 뷰로 넘어가, 보이지 않는 페이지가 넘어가거나 거기에 마우스가 올라간 것이 된다.
   */
  override fun onGenericMotionEvent(event: MotionEvent): Boolean = true
}

private fun Context.dp(value: Int): Int = (value * resources.displayMetrics.density).roundToInt()
