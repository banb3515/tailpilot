package app.tailpilot

import android.content.Intent
import android.content.res.Configuration
import android.graphics.drawable.ColorDrawable
import android.os.Build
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
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.Lifecycle

class MainActivity : TauriActivity() {
  /** 지금 WebView 에 보이는 페이지. 시스템 막대 자리의 색을 여기에 맞춘다. */
  private var page = WebPage.LAUNCHER

  /** Viewer 가 전체 화면을 켜서 시스템 막대를 숨겨 둔 상태인가. */
  private var isViewerFullscreen = false

  private lateinit var launcherBack: LauncherBack

  /** 이 화면의 WebView. 작은 창(PIP)인 동안 멈추지 않게 하고, 페이지에 작은 창임을 알리는 데 쓴다. */
  private var webView: WebView? = null

  /** 원격 화면을 보다가 앱을 벗어나면 작은 창으로 남기는 쪽. 처음 쓸 때 만든다. */
  private val pip by lazy { ViewerPip(this) }

  /** 작은 창에서 나왔을 때 화면 전체로 돌아온 것인지 닫힌 것인지 가린다. */
  private val pipLifecycle = PipLifecycle()

  /** 연결하는 동안 WebView 를 가리는 화면. 처음 올릴 때 만든다([setOpenCover]). */
  private var openCover: OpenCover? = null

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    current.attach(this)
    launcherBack = LauncherBack(this)
    fitInsideSystemUi(findViewById(android.R.id.content))
    paintSystemBarArea()
    // 시스템이 화면을 되살린 것이면 처음의 인텐트가 그대로 다시 온다. 그 요청은 이미 처리한 것이다.
    if (savedInstanceState == null) forwardConnectRequest(intent)
  }

  /** 화면이 떠 있는 채로 앱 바로 가기를 누르면 그 인텐트가 여기로 온다(매니페스트의 `singleTask`). */
  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    forwardConnectRequest(intent)
  }

  /**
   * 앱 바로 가기의 연결 요청이면 셸에 넘긴다. 셸이 아직 듣고 있지 않으면(앱을 막 켠 참) [events] 가 들고 있는다.
   * 이 화면은 다른 앱에도 열려 있으므로 인텐트의 내용은 믿지 않는다. 읽을 수 없는 꾸러미는 버린다.
   * 꾸러미를 풀다 나는 예외는 Android 13 부터 `BadParcelableException` 이고, 그 전에는 모르는 종류의 값을
   * 만나면 그냥 `RuntimeException` 이다. 떠 있는 화면(보고 있던 원격 화면)이 그것으로 죽지 않게 둘 다 받는다.
   */
  private fun forwardConnectRequest(intent: Intent?) {
    intent ?: return
    val isFromHistory = intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0
    val extra =
      try {
        intent.getStringExtra(QuickShortcuts.EXTRA_DEVICE_ID)
      } catch (_: RuntimeException) {
        null
      }
    val deviceId = QuickShortcuts.requestedDevice(intent.action, extra, isFromHistory) ?: return
    events.send(ShellEvent.Connect(deviceId))
  }

  override fun onDestroy() {
    // 걸어 둔 타이머가 사라진 화면을 건드리지 않게 거두고, 기다리던 셸에 답한다.
    openCover?.dispose()
    openCover = null
    current.detach(this)
    super.onDestroy()
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    this.webView = webView
    refuseLocalAddresses(webView)
    webView.setDownloadListener(ViewerDownloads(this, webView))
  }

  /**
   * WebView 가 `content://` 와 `file://` 주소를 열지 못하게 한다.
   *
   * 이 앱의 WebView 는 웹 주소만 연다(목록 화면은 `tauri.localhost`, Viewer 는 호스트의 주소).
   * 쓰지 않는 길이라 닫아 둔다. `content://` 는 WebView 의 기본값이 허용이고, 그 요청은 이 앱의 자격으로
   * 나가므로 다른 앱에 내보내지 않은 FileProvider 에도 닿는다.
   * 파일 선택기로 고른 파일을 올리는 것은 주소를 여는 것이 아니라서 이 설정과 상관없다.
   */
  private fun refuseLocalAddresses(webView: WebView) {
    webView.settings.allowContentAccess = false
    webView.settings.allowFileAccess = false
  }

  /** WebView 의 페이지가 바뀔 때마다 불린다(이동, 뒤로 가기, 주소만 바뀌는 경우 포함). */
  override fun onWebViewHistoryChanged(webView: WebView) {
    page = WebPage.of(webView.url)
    updateKeepScreenOn()
    // 전체 화면은 호스트의 페이지에서만 쓴다. 목록 화면으로 돌아오면 시스템 막대를 되돌린다.
    if (page != WebPage.VIEWER) hideSystemBars(false)
    paintSystemBarArea()
    // 목록 화면은 언제나 기록의 처음이다. Viewer 가 스스로 목록으로 돌아온 경우(viewer_exit)에는
    // 기록에 Viewer 가 남는데, 그대로 두면 목록에서 뒤로 가기가 닫은 Viewer 를 다시 연다.
    if (page == WebPage.LAUNCHER && (webView.canGoBack() || webView.canGoForward())) {
      webView.clearHistory()
    }
    launcherBack.onPageChanged(webView, page)
    pip.onPageChanged(page)
    // 작은 창인 채로 호스트의 새 문서가 떴다(인증 뒤 이동 등). 새 문서는 작은 창인 줄 모른다.
    if (pipLifecycle.isInPip) tellPageAboutPip(isInPip = true)
    // 뒤로 가기 처리(Tauri)가 위에서 정리한 기록을 보고 판단하도록 마지막에 넘긴다.
    super.onWebViewHistoryChanged(webView)
  }

  /**
   * 셸이 작은 창(PIP)에 필요한 지금 상태를 알려 왔다(`TailscalePlugin.setPictureInPicture`): 호스트의 문서가
   * 떴는가, 설정이 켜져 있는가, 원격 화면의 크기(모르면 0).
   */
  fun setPictureInPicture(isHostDocumentShown: Boolean, isSettingOn: Boolean, width: Int, height: Int) {
    pip.onShellState(isHostDocumentShown, isSettingOn, width, height)
  }

  /**
   * 셸이 연결하는 동안 WebView 를 가리라고, 또는 그만 가리라고 알려 왔다(`TailscalePlugin.setOpenCover`).
   * [name] 은 가림 화면에 보일 장치 이름이다. 올렸으면 가림 화면이 화면에 붙은 뒤에, 내렸으면 실제로
   * 사라진 뒤에 [onDone] 을 부른다.
   *
   * 가림 화면은 처음 올릴 때 만든다. 화면이 만들어질 때([onCreate]) 붙여 두면, 그 뒤에 wry 가 WebView 를
   * 만들면서 화면의 내용을 통째로 갈아(`setContentView`) 떨어져 나간다.
   */
  fun setOpenCover(shown: Boolean, name: String?, onDone: () -> Unit) {
    val cover = openCover
    if (cover == null && !shown) {
      onDone()
      return
    }
    (cover ?: newOpenCover()).request(shown, name, onDone)
  }

  private fun newOpenCover(): OpenCover =
    OpenCover(
      activity = this,
      webView = { webView },
      onCancelled = { events.send(ShellEvent.OpenCancelled) },
      onChanged = ::paintSystemBarArea,
    ).also { openCover = it }

  /**
   * 가림 화면을 올리거나 내리다 예외가 났을 때 플러그인이 부른다. 반쯤 올라간 채로 남으면 그 밑의 화면을
   * 쓸 수 없으므로 통째로 치운다. 다음에 올릴 때 새로 만든다.
   */
  fun dropOpenCover() {
    openCover?.dispose()
    openCover = null
    paintSystemBarArea()
  }

  /** 사용자가 홈이나 최근 앱으로 벗어나려 한다. Android 11 까지는 여기서 작은 창으로 바꾼다([ViewerPip]). */
  override fun onUserLeaveHint() {
    super.onUserLeaveHint()
    pip.onUserLeaveHint()
  }

  /**
   * 작은 창이 되면 액티비티는 「멈춤」 상태가 되고, Tauri 의 화면 틀(`WryActivity`)은 그때 WebView 도 멈춘다.
   * 멈춘 WebView 는 그리기를 그만두므로 작은 창에 굳은 그림만 남는다. 작은 창인 동안에는 다시 깨워 둔다.
   * 작은 창 알림이 이보다 늦게 오는 기기에서는 [onPictureInPictureModeChanged] 가 깨운다.
   */
  override fun onPause() {
    super.onPause()
    if (isInPictureInPictureMode) webView?.onResume()
  }

  override fun onResume() {
    super.onResume()
    pipLifecycle.onResumed()
  }

  override fun onStop() {
    super.onStop()
    if (pipLifecycle.onStopped()) endViewerSession()
  }

  /**
   * 작은 창이 되거나 작은 창에서 나왔다. 나온 것이 화면 전체로 키운 것인지 치운 것인지는 [PipLifecycle] 이 가린다.
   *
   * 키웠으면 앞서의 상태(숨긴 시스템 막대, 화면 켜 두기)로 돌아간다. 막대는 창이 바뀌는 사이에
   * 다시 보일 수 있어 한 번 더 숨기고, 화면 켜 두기는 작은 창인 동안 풀어 두었다가 다시 건다.
   * 치웠으면 원격 화면을 끝낸다([endViewerSession]).
   */
  override fun onPictureInPictureModeChanged(
    isInPictureInPictureMode: Boolean,
    newConfig: Configuration,
  ) {
    super.onPictureInPictureModeChanged(isInPictureInPictureMode, newConfig)
    val state = lifecycle.currentState
    val isStarted = state.isAtLeast(Lifecycle.State.STARTED)
    val isResumed = state.isAtLeast(Lifecycle.State.RESUMED)
    when (pipLifecycle.onModeChanged(isInPictureInPictureMode, isStarted, isResumed)) {
      PipChange.ENTERED -> {
        webView?.onResume()
        tellPageAboutPip(isInPip = true)
      }
      PipChange.EXPANDED -> {
        tellPageAboutPip(isInPip = false)
        if (isViewerFullscreen) applySystemBarVisibility()
      }
      PipChange.CLOSED -> {
        tellPageAboutPip(isInPip = false)
        endViewerSession()
      }
      PipChange.NONE -> Unit
    }
    updateKeepScreenOn()
  }

  /**
   * 호스트의 페이지(shim)에 작은 창이 됐는지 알린다. shim 은 그동안 원격 화면 위에 겹쳐 뜨는 것들을 가린다
   * (`shim/README.md`). shim 이 없는 문서(목록 화면, 오류 화면)에서는 아무 일도 일어나지 않는다.
   */
  private fun tellPageAboutPip(isInPip: Boolean) {
    if (page != WebPage.VIEWER) return
    webView?.evaluateJavascript(if (isInPip) PIP_ENTERED_SCRIPT else PIP_LEFT_SCRIPT, null)
  }

  /**
   * 사용자가 작은 창을 치웠다. 앱은 뒤에 남지만 원격 화면은 끝낸다. 셸이 목록 화면으로 되돌리면
   * 호스트와의 연결도 끊긴다. 화면을 앞으로 가져오지 않는다.
   */
  private fun endViewerSession() {
    // 작은 창인 동안 깨워 둔 WebView 를, 뒤에 있는 화면답게 다시 멈춘다.
    webView?.onPause()
    events.send(ShellEvent.PipClosed)
  }

  /**
   * 밝은·어두운 모드가 바뀌어도 액티비티를 다시 만들지 않으므로(매니페스트의 `uiMode`) 색을 여기서 다시 맞춘다.
   * 분할 화면에 들어가거나 나올 때도 여기로 오므로 여백도 다시 맞춘다([staysClearOf]).
   */
  override fun onConfigurationChanged(newConfig: Configuration) {
    super.onConfigurationChanged(newConfig)
    paintSystemBarArea()
    refitInsideSystemUi()
  }

  /** 다른 창(알림 창, 음량 조절)이 떴다 사라지면 오래된 Android 는 숨긴 막대를 다시 보인다. 다시 숨긴다. */
  override fun onWindowFocusChanged(hasFocus: Boolean) {
    super.onWindowFocusChanged(hasFocus)
    if (hasFocus && isViewerFullscreen) applySystemBarVisibility()
  }

  /**
   * Viewer 의 전체 화면 단추가 눌렸을 때 플러그인(`TailscalePlugin.setViewerFullscreen`)이 부른다.
   * 켜면 상태 막대와 내비게이션 막대를 숨긴다. 숨긴 막대는 화면 가장자리를 쓸면 잠깐 나왔다 들어간다.
   *
   * 실제로 적용된 값을 돌려준다. 호스트의 페이지가 떠 있지 않으면 켜지지 않는다(목록 화면으로 돌아온 뒤에
   * 늦게 도착한 요청).
   */
  fun setViewerFullscreen(on: Boolean): Boolean {
    hideSystemBars(on && page == WebPage.VIEWER)
    return isViewerFullscreen
  }

  private fun hideSystemBars(hide: Boolean) {
    if (hide == isViewerFullscreen) return
    isViewerFullscreen = hide
    applySystemBarVisibility()
  }

  /**
   * 막대가 숨겨지면 그 자리의 여백도 같이 사라진다. [fitInsideSystemUi] 가 보이는 막대만큼만 들이기
   * 때문이다. 카메라 구멍 자리는 막대와 상관없이 늘 비워 둔다.
   */
  private fun applySystemBarVisibility() {
    val bars = WindowInsetsCompat.Type.systemBars()
    WindowCompat.getInsetsController(window, window.decorView).run {
      if (isViewerFullscreen) {
        systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        hide(bars)
      } else {
        show(bars)
      }
    }
    refitInsideSystemUi()
  }

  /**
   * 여백을 지금 상태로 다시 계산하게 한다. Android 10 까지는 막대를 숨기거나 되돌려도 시스템이 알려 주는
   * 여백이 달라지지 않아([staysClearOf]) 저절로 다시 계산되지 않는다.
   */
  private fun refitInsideSystemUi() {
    ViewCompat.requestApplyInsets(findViewById(android.R.id.content))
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
      val occupied = windowInsets.getInsets(staysClearOf())
      view.setPadding(occupied.left, occupied.top, occupied.right, occupied.bottom)
      WindowInsetsCompat.Builder(windowInsets).setInsets(OCCUPIED_BY_SYSTEM, Insets.NONE).build()
    }
  }

  /**
   * 화면을 들일 때 피하는 것들. Android 11 부터는 숨긴 막대의 여백이 0 으로 오므로 늘 [OCCUPIED_BY_SYSTEM] 이다.
   *
   * Android 10 까지는 화면이 막대 밑까지 깔리는 창에 막대가 보일 때의 여백을 늘 알려 준다
   * (`enableEdgeToEdge` 가 켜는 `SYSTEM_UI_FLAG_LAYOUT_STABLE`). 그대로 들이면 전체 화면에서도 막대
   * 자리가 빈 띠로 남으므로, 막대를 숨긴 동안에는 막대 몫을 뺀다. 분할 화면에서는 앱이 상태 막대를 숨길
   * 수 없으므로 빼지 않는다.
   */
  private fun staysClearOf(): Int {
    val reportsHiddenBars = Build.VERSION.SDK_INT < Build.VERSION_CODES.R
    val hasHiddenBars = isViewerFullscreen && !isInMultiWindowMode
    return if (reportsHiddenBars && hasHiddenBars) OCCUPIED_BESIDES_BARS else OCCUPIED_BY_SYSTEM
  }

  /**
   * 안으로 들여 생긴 여백(시스템 막대 자리)을 지금 페이지의 바탕색으로 칠하고, 막대 아이콘이 그 위에서
   * 보이게 밝기를 맞춘다. 호스트의 Viewer 는 시스템 설정과 상관없이 늘 어둡다. 연결하는 동안의 가림 화면도
   * 같은 색이라, 올라와 있는 동안에는 밑의 페이지와 상관없이 Viewer 처럼 칠한다.
   */
  private fun paintSystemBarArea() {
    val isViewer = OpenCoverRule.paintsViewerBars(page, isCoverUp = openCover?.isUp == true)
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

  /** 지금 페이지와 작은 창 여부에 맞춰 화면 켜 두기를 걸거나 푼다([PipPolicy.keepsScreenOn]). */
  private fun updateKeepScreenOn() {
    keepScreenOn(PipPolicy.keepsScreenOn(page, pipLifecycle.isInPip))
  }

  /**
   * 호스트의 페이지를 보는 동안에는 손대지 않아도 화면이 꺼지지 않게 한다. 권한은 필요 없고,
   * 목록 화면으로 돌아오거나 앱이 뒤로 가거나 작은 창(PIP)이 되면 이 표시를 푼다.
   * 영상이 나오는 작은 창은 그래도 화면을 켜 둔다(실제 기기에서 확인). 아래의 WebView 쪽 값이 남아서로 본다.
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

  internal companion object {
    /** 지금 떠 있는 화면. 플러그인이 창을 건드릴 때 여기서 찾는다([CurrentScreen]). */
    val current = CurrentScreen<MainActivity>()

    /** 화면에서 생긴 일을 셸로 보내는 길. 플러그인이 듣는 쪽을 붙인다(`TailscalePlugin.setEventHandler`). */
    val events = HeldEvents<ShellEvent>()

    // shim 의 `window.__tailpilot.onPictureInPicture(on)` 을 부른다. 없으면 아무것도 하지 않는다.
    private const val PIP_SCRIPT_HEAD =
      "(function(){try{var t=window.__tailpilot;" +
        "if(t&&typeof t.onPictureInPicture==='function')t.onPictureInPicture("
    private const val PIP_SCRIPT_TAIL = ")}catch(e){}})()"
    private const val PIP_ENTERED_SCRIPT = PIP_SCRIPT_HEAD + "true" + PIP_SCRIPT_TAIL
    private const val PIP_LEFT_SCRIPT = PIP_SCRIPT_HEAD + "false" + PIP_SCRIPT_TAIL

    /** 시스템 막대 말고 앱 화면을 가리는 것들. */
    private val OCCUPIED_BESIDES_BARS =
      WindowInsetsCompat.Type.displayCutout() or WindowInsetsCompat.Type.ime()

    /** 앱 화면을 가리는 시스템 화면 요소들. */
    private val OCCUPIED_BY_SYSTEM = WindowInsetsCompat.Type.systemBars() or OCCUPIED_BESIDES_BARS
  }
}
