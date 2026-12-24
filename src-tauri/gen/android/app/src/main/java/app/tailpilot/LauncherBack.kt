package app.tailpilot

import android.os.Handler
import android.os.Looper
import android.webkit.WebView
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback

/**
 * 목록 화면에서 뒤로 가기가 눌리면 화면에 떠 있는 것(대화상자, 열린 메뉴)이 먼저 닫히게 한다.
 *
 * 목록 화면이 떠 있을 때만 뒤로 가기를 받아, 페이지에 받았는지 묻는다(`src/lib/backButton.ts` 의
 * `window.__TAILPILOT_BACK__`). 받았으면 거기서 끝이고, 아니면 평소 처리(앱에서 나가기)로 넘긴다.
 *
 * 호스트의 페이지가 떠 있을 때는 꺼져 있어서 관여하지 않는다. 그때의 뒤로 가기(기록에서 한 칸 뒤,
 * 곧 목록 화면)는 Tauri 가 처리한다. Tauri 의 `back-button` 이벤트를 쓰지 않는 까닭이 이것이다.
 * 그 이벤트는 듣는 쪽이 하나라도 등록돼 있으면 Tauri 가 뒤로 가기를 스스로 처리하지 않는데, 목록 화면이
 * 걸어 둔 등록이 호스트의 페이지로 넘어간 뒤에도 남으면 뒤로 가기가 먹히지 않게 된다.
 *
 * Tauri 의 뒤로 가기 처리(`app.tauri.AppPlugin`)와는 어느 쪽이 먼저 등록되든 겹치지 않는다. Tauri 것은
 * 기록에 돌아갈 곳이 있을 때만 켜지는데, 목록 화면은 늘 기록의 처음이다(`MainActivity` 가 비운다).
 */
internal class LauncherBack(private val activity: ComponentActivity) {
  private val mainThread = Handler(Looper.getMainLooper())
  private var webView: WebView? = null

  /** 페이지의 답을 기다리는 동안 걸려 있는 제한 시간. 기다리는 중이 아니면 `null`. */
  private var waiting: Runnable? = null

  private val callback =
    object : OnBackPressedCallback(false) {
      override fun handleOnBackPressed() = askPage()
    }

  init {
    activity.onBackPressedDispatcher.addCallback(activity, callback)
  }

  /** WebView 의 페이지가 바뀔 때마다 부른다. 목록 화면에서만 뒤로 가기를 받는다. */
  fun onPageChanged(webView: WebView, page: WebPage) {
    this.webView = webView
    callback.isEnabled = page == WebPage.LAUNCHER
  }

  private fun askPage() {
    val view = webView
    if (view == null || !showsLauncher(view)) {
      passOn()
      return
    }
    // 답을 기다리는 동안 또 눌린 것은 버린다. 한 번 누른 것이 두 번 처리되지 않게 한다.
    if (waiting != null) return
    val timeout = Runnable { answer(isHandled = false) }
    waiting = timeout
    mainThread.postDelayed(timeout, ANSWER_TIMEOUT_MS)
    view.evaluateJavascript(ASK_SCRIPT) { result ->
      // 제한 시간이 먼저 지나 이미 넘긴 뒤라면 늦게 온 답은 버린다.
      if (waiting === timeout) answer(isHandled = result == JS_TRUE)
    }
  }

  private fun answer(isHandled: Boolean) {
    waiting?.let(mainThread::removeCallbacks)
    waiting = null
    if (!isHandled) passOn()
  }

  /**
   * 이 처리기를 잠깐 끄고 뒤로 가기를 다시 보낸다. 다음 처리기나 시스템(앱에서 나가기)이 받는다.
   * 답을 기다리는 사이에 화면이 닫혔으면 보낼 곳이 없으므로 버린다.
   */
  private fun passOn() {
    if (activity.isFinishing || activity.isDestroyed) return
    callback.isEnabled = false
    activity.onBackPressedDispatcher.onBackPressed()
    callback.isEnabled = webView?.let(::showsLauncher) == true
  }

  private fun showsLauncher(view: WebView): Boolean = WebPage.of(view.url) == WebPage.LAUNCHER

  private companion object {
    /**
     * 페이지가 답하지 않을 때(멈췄거나 렌더러가 죽었을 때) 기다리는 시간. 지나면 평소대로 넘겨서
     * 뒤로 가기가 먹통이 되지 않게 한다.
     */
    const val ANSWER_TIMEOUT_MS = 700L

    /** `evaluateJavascript` 가 돌려주는 값은 JSON 글자다. */
    const val JS_TRUE = "true"

    /**
     * 페이지가 뒤로 가기를 받았으면 `true`. 함수 이름은 `src/lib/backButton.ts` 의 `BACK_HOOK_NAME` 과 같아야 한다.
     *
     * 묻는 사이에 호스트의 페이지로 넘어갔을 수 있다. 그 페이지가 같은 이름의 함수를 만들어 뒤로 가기를
     * 삼키지 못하게, 목록 화면일 때만 부른다.
     */
    const val ASK_SCRIPT =
      "(function(){try{" +
        "if(location.hostname!=='${WebPage.LAUNCHER_HOST}')return false;" +
        "var back=window.__TAILPILOT_BACK__;" +
        "return typeof back==='function'&&back()===true" +
        "}catch(e){return false}})()"
  }
}
