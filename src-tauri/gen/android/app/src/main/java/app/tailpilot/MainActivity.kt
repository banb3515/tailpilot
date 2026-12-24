package app.tailpilot

import android.content.res.Configuration
import android.graphics.drawable.ColorDrawable
import android.os.Bundle
import android.view.View
import android.view.WindowManager
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.core.content.ContextCompat
import androidx.core.graphics.Insets
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  /** 지금 WebView 에 보이는 페이지. 시스템 막대 자리의 색을 여기에 맞춘다. */
  private var page = WebPage.LAUNCHER

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    fitInsideSystemUi(findViewById(android.R.id.content))
    paintSystemBarArea()
  }

  /** WebView 의 페이지가 바뀔 때마다 불린다(이동, 뒤로 가기, 주소만 바뀌는 경우 포함). */
  override fun onWebViewHistoryChanged(webView: WebView) {
    page = WebPage.of(webView.url)
    keepScreenOn(page == WebPage.VIEWER)
    paintSystemBarArea()
    // 목록 화면은 언제나 기록의 처음이다. Viewer 가 스스로 목록으로 돌아온 경우(viewer_exit)에는
    // 기록에 Viewer 가 남는데, 그대로 두면 목록에서 뒤로 가기가 닫은 Viewer 를 다시 연다.
    if (page == WebPage.LAUNCHER && (webView.canGoBack() || webView.canGoForward())) {
      webView.clearHistory()
    }
    // 뒤로 가기 처리(Tauri)가 위에서 정리한 기록을 보고 판단하도록 마지막에 넘긴다.
    super.onWebViewHistoryChanged(webView)
  }

  /** 밝은·어두운 모드가 바뀌어도 액티비티를 다시 만들지 않으므로(매니페스트의 `uiMode`) 색을 여기서 다시 맞춘다. */
  override fun onConfigurationChanged(newConfig: Configuration) {
    super.onConfigurationChanged(newConfig)
    paintSystemBarArea()
  }

  /**
   * 상태 막대·내비게이션 막대·카메라 구멍·키보드가 차지한 만큼 화면을 안으로 들인다.
   *
   * Android 15 부터 앱 화면은 시스템 막대 밑까지 깔린다. 그 자리를 웹 페이지가 CSS `safe-area-inset-*` 로
   * 피하게 맡기면 WebView 버전마다 결과가 다르다. 136 미만은 카메라 구멍만 알려 줘서 가로 화면에서
   * 상태 막대가 머리글을 덮고, 139 미만은 키보드가 입력란을 덮는다(에뮬레이터의 133 에서 확인했다).
   * 여기서 직접 비우면 어느 버전에서나 같다.
   *
   * 비운 종류는 0 으로 바꿔 내려보낸다. 그대로 내려보내면 새 WebView 가 같은 자리를 한 번 더 비운다.
   */
  private fun fitInsideSystemUi(container: View) {
    ViewCompat.setOnApplyWindowInsetsListener(container) { view, windowInsets ->
      val occupied = windowInsets.getInsets(OCCUPIED_BY_SYSTEM)
      view.setPadding(occupied.left, occupied.top, occupied.right, occupied.bottom)
      WindowInsetsCompat.Builder(windowInsets).setInsets(OCCUPIED_BY_SYSTEM, Insets.NONE).build()
    }
  }

  /**
   * 안으로 들여 생긴 여백(시스템 막대 자리)을 지금 페이지의 바탕색으로 칠하고, 막대 아이콘이 그 위에서
   * 보이게 밝기를 맞춘다. 호스트의 Viewer 는 시스템 설정과 상관없이 늘 어둡다.
   */
  private fun paintSystemBarArea() {
    val isViewer = page == WebPage.VIEWER
    val background = if (isViewer) R.color.viewer_backdrop else R.color.launcher_background
    window.setBackgroundDrawable(ColorDrawable(ContextCompat.getColor(this, background)))
    val isDark = isViewer || isNightMode()
    WindowCompat.getInsetsController(window, window.decorView).run {
      isAppearanceLightStatusBars = !isDark
      isAppearanceLightNavigationBars = !isDark
    }
  }

  private fun isNightMode(): Boolean {
    val night = resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK
    return night == Configuration.UI_MODE_NIGHT_YES
  }

  /**
   * 호스트의 페이지를 보는 동안에는 손대지 않아도 화면이 꺼지지 않게 한다. 권한은 필요 없고,
   * 목록 화면으로 돌아오거나 앱이 뒤로 가면 풀린다.
   *
   * WebView 가 아니라 창에 건다. WebView(Chromium)는 영상 재생에 맞춰 자기 뷰의 `keepScreenOn` 을
   * 스스로 켜고 끈다. 같은 값을 우리가 켜 두면 재생이 멈출 때 같이 꺼진다(에뮬레이터에서 접속 코드
   * 화면이 뜬 지 10초 안에 풀리는 것을 확인했다). 창에 건 표시는 뷰의 값과 따로 남는다.
   */
  private fun keepScreenOn(on: Boolean) {
    if (on) {
      window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    } else {
      window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    }
  }

  private companion object {
    /** 앱 화면을 가리는 시스템 화면 요소들. */
    val OCCUPIED_BY_SYSTEM =
      WindowInsetsCompat.Type.systemBars() or
        WindowInsetsCompat.Type.displayCutout() or
        WindowInsetsCompat.Type.ime()
  }
}
