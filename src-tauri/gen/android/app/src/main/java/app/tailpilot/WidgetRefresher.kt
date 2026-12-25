package app.tailpilot

import android.appwidget.AppWidgetManager
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.net.ConnectivityManager
import android.os.SystemClock
import android.util.Log
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicInteger

/**
 * 앱이 떠 있지 않아도 위젯의 내용을 새로 맞추는 일꾼(docs/ARCHITECTURE.md 8절의 「홈 화면 위젯」).
 *
 * 일은 위젯의 리시버가 받은 브로드캐스트에서 시작하고, 리시버가 붙잡아 둔 동안([BroadcastReceiver.goAsync])에
 * 스레드 하나에서 차례로 돈다. 화면(액티비티)을 띄우지 않고, 앱(Tauri)도 시작하지 않는다.
 * 일이 끝나면 반드시 붙잡아 둔 것을 놓는다. 놓지 않으면 시스템이 앱을 응답 없음으로 죽인다.
 */
internal object WidgetRefresher {
  private const val TAG = "TailPilotWidget"

  private val worker: ExecutorService =
    Executors.newSingleThreadExecutor { task -> Thread(task, "tailpilot-widget").apply { isDaemon = true } }

  /** 맡아 둔 일의 수. 0 보다 크면 위젯의 새로 고침 단추가 도는 표시로 바뀐다. */
  private val pending = AtomicInteger(0)

  /** 장치 확인의 차례. 한 번에 하나만 돌리고, VPN 이 켜졌다는 알림을 어떻게 할지도 이것으로 정한다. */
  private val turn = WidgetCheckTurn()

  val isBusy: Boolean
    get() = pending.get() > 0

  /**
   * Tailscale 상태를 다시 읽어 그리고, 장치를 다시 확인한다. 확인은 [WidgetModels.CHECK_LIMIT_MILLIS] 안에 끝난다.
   * 이미 확인하는 중이면 그리기만 한다. 쓸 수 있는 네트워크가 없으면 확인하지 못했다고 적는다.
   *
   * 위젯의 갱신(놓였을 때, 기기를 켰을 때, 30분마다)과 새로 고침 단추가 부른다. 그때 켜진 VPN 이 보이지 않으면
   * VPN 이 켜질 때 알려 달라고 시스템에 걸어 둔다. 기기를 다시 켜면 건 것이 사라지므로 갱신마다 다시 건다.
   */
  fun refresh(context: Context, held: BroadcastReceiver.PendingResult?) {
    val app = context.applicationContext
    val facts = look(app)
    keepWatch(app) { facts?.vpnActive }
    checkOrDraw(app, held, facts)
  }

  /**
   * 놓인 위젯이 있고 켜진 VPN 이 보이지 않으면, VPN 이 켜질 때 알려 달라고 시스템에 걸어 둔다([WidgetVpnRules.shouldWatch]).
   * 앱이 목록을 넘겨 위젯을 다시 그렸을 때 부른다. 그렇게 그린 「꺼짐」도 Tailscale 이 켜지면 바로 바뀌게 하려는 것이다.
   */
  fun keepWatch(context: Context) {
    val app = context.applicationContext
    keepWatch(app) { TailscaleApp(app).factsOrNull()?.vpnActive }
  }

  /**
   * VPN 이 켜졌다는 알림이 왔다. 장치를 다시 확인하되, 같은 VPN 에 거듭 온 알림으로는 다시 확인하지 않는다
   * ([WidgetCheckTurn.onVpnUp]). 확인은 [refresh] 와 같은 길로 돈다.
   *
   * 여기서는 알림을 다시 걸지 않는다. VPN 이 켜져 있는 동안에 걸면 시스템이 바로 알림을 보내고,
   * 그 알림이 다시 여기로 와서 끝없이 돈다. VPN 이 그새 꺼졌더라도 여기서 건 것은 남지 않는다. 시스템은 이 알림을
   * 받은 리시버가 일을 마치고 5초쯤 뒤에 인텐트가 같은 것을 거둔다([WidgetVpnRules]).
   */
  fun onVpnUp(context: Context, held: BroadcastReceiver.PendingResult?) {
    val app = context.applicationContext
    val step =
      WidgetWork.valueOrNull(::noteFailure) { turn.onVpnUp(placedWidgets(app), SystemClock.elapsedRealtime()) }
    if (step == VpnUpStep.CHECK) checkOrDraw(app, held, look(app)) else held?.finish()
  }

  /** [facts] 는 방금 읽은 Tailscale 의 사실이다. 확인을 시작하거나, 시작하지 못하면 그리기만 하고 [held] 를 놓는다. */
  private fun checkOrDraw(app: Context, held: BroadcastReceiver.PendingResult?, facts: TailscaleFacts?) {
    val isConnected = TailscaleState.of(facts) == TailscaleState.CONNECTED
    val alreadyChecking = turn.isRunning
    if (!WidgetModels.shouldCheck(hasNetwork(app), alreadyChecking)) {
      if (!isConnected) turn.sawDisconnected()
      // 네트워크가 없어 돌리지 못한 것이면 그렇게 적는다. 이미 도는 확인이 있으면 그 결과를 기다린다.
      // 여기는 리시버의 화면(UI) 스레드다. 적지 못해도 다시 그리고, 붙잡아 둔 것은 놓는다.
      WidgetWork.runAll(
        ::noteFailure,
        { if (!alreadyChecking) noteCheckFailed(app) },
        { WidgetRenderer.renderAll(app) },
        { held?.finish() },
      )
      return
    }
    turn.begin(isConnected)
    run(app, held) {
      try {
        check(app)
      } finally {
        // 도는 사이에 VPN 이 켜졌으면 한 번 더 확인한다. 방금 끝난 확인은 VPN 없이 시작했다.
        if (turn.end(SystemClock.elapsedRealtime())) app.sendBroadcast(WidgetIntents.vpnUpIntent(app))
      }
    }
  }

  /**
   * [vpnVisible] 은 켜진 VPN 이 보이는지를 읽는다. 놓인 위젯이 없으면 부르지 않는다(앱은 위젯이 없어도 목록을 넘긴다).
   * 걸 때는 앞선 확인이 본 Tailscale 도 옛일로 친다([WidgetCheckTurn.onLook]). 건 뒤의 첫 알림을 버리지 않으려는 것이다.
   */
  private fun keepWatch(app: Context, vpnVisible: () -> Boolean?) {
    WidgetWork.runAll(::noteFailure, {
      val placed = placedWidgets(app)
      val visible = if (placed > 0) vpnVisible() else null
      if (turn.onLook(placed, visible)) WidgetVpnWatch.arm(app)
    })
  }

  /** 지금의 Tailscale 사실. 읽지 못했으면 `null` 이다. */
  private fun look(app: Context): TailscaleFacts? =
    WidgetWork.valueOrNull(::noteFailure) { TailscaleApp(app).factsOrNull() }

  /** 홈 화면에 놓여 있는 이 위젯의 수. */
  private fun placedWidgets(app: Context): Int {
    val manager = AppWidgetManager.getInstance(app) ?: return 0
    return manager.getAppWidgetIds(ComponentName(app, DevicesWidget::class.java)).size
  }

  /** 확인하지 못했다고만 적는다. 앞서 알던 목록과 그 시각은 그대로 둔다. */
  private fun noteCheckFailed(app: Context) {
    val store = WidgetStore(app)
    store.save(WidgetModels.afterCheck(store.load(), WidgetReply.Failed(REASON_NO_NETWORK)))
  }

  /**
   * 위젯의 버튼으로 Tailscale 앱에 연결을 요청한 뒤에 부른다. 목록 화면처럼 VPN 이 켜지는지 15초까지 지켜보고,
   * 켜졌으면 장치를 다시 확인하게 한다(새 브로드캐스트로 넘긴다. 한 리시버를 오래 붙잡지 않으려는 것이다).
   * 그 브로드캐스트는 시스템에 걸어 둔 알림과 같은 것이다([onVpnUp]). 둘이 다 와도 확인은 한 번만 돈다.
   */
  fun awaitTailscale(context: Context, held: BroadcastReceiver.PendingResult?) {
    val app = context.applicationContext
    // 「연결」은 Tailscale 이 꺼져 보일 때만 누를 수 있다. 앞선 확인이 본 Tailscale 은 옛일이다.
    turn.sawDisconnected()
    run(app, held) {
      val tailscale = TailscaleApp(app)
      val state =
        TailscaleWait.untilConnected(
          read = { TailscaleState.of(tailscale.factsOrNull()) },
          sleep = Thread::sleep,
        )
      if (state == TailscaleState.CONNECTED) app.sendBroadcast(WidgetIntents.vpnUpIntent(app))
    }
  }

  /**
   * [job] 을 일꾼 스레드에서 돌린다. 도는 동안 단추는 도는 표시가 되고, 끝나면 다시 그리고 [held] 를 놓는다.
   * 일이 실패해도, 다시 그리지 못해도 뒤의 단계는 돈다([WidgetWork.runAll]). 위젯의 일로 앱의 다른 일
   * (보고 있던 원격 화면)이 죽지 않게 하고, 붙잡아 둔 것은 반드시 놓으려는 것이다.
   */
  private fun run(app: Context, held: BroadcastReceiver.PendingResult?, job: () -> Unit) {
    pending.incrementAndGet()
    WidgetRenderer.renderAll(app)
    worker.execute {
      WidgetWork.runAll(
        ::noteFailure,
        job,
        { pending.decrementAndGet() },
        { WidgetRenderer.renderAll(app) },
        { held?.finish() },
      )
    }
  }

  /** 위젯의 일이 실패했다고 기록한다. 종류만 적는다. 오류의 문구에는 주소나 이름이 들어 있을 수 있다. */
  fun noteFailure(failure: Throwable) {
    Log.w(TAG, "widget work failed: ${failure.javaClass.simpleName}")
  }

  private fun check(app: Context) {
    val reply =
      try {
        WidgetReplies.parse(WidgetNative.refresh(app.dataDir.absolutePath, WidgetModels.CHECK_LIMIT_MILLIS))
      } catch (e: LinkageError) {
        // 네이티브 라이브러리가 없거나 함수 이름이 어긋난 빌드다. 읽어 들이다 실패한 뒤에 다시 부른 경우도 여기로 온다.
        WidgetReply.Failed(REASON_NO_LIBRARY)
      }
    val store = WidgetStore(app)
    store.save(WidgetModels.afterCheck(store.load(), reply))
    when (reply) {
      is WidgetReply.Checked -> Log.i(TAG, "devices checked without the app: ${reply.rows.size} connectable")
      WidgetReply.TimedOut -> Log.w(TAG, "device check timed out")
      is WidgetReply.Failed -> Log.w(TAG, "device check failed: ${reply.reason}")
    }
  }

  /**
   * 이 앱이 지금 쓸 수 있는 네트워크가 있는가. 절전 모드 등으로 이 앱의 네트워크가 막혀 있으면 시스템은
   * 기본 네트워크가 없다고 답한다. 읽지 못하면(`ACCESS_NETWORK_STATE` 가 없다. 매니페스트에는 있다. 또는 시스템이
   * 답하지 못했다) 종류만 기록하고, 있는 것으로 보고 해 본다. 리시버의 화면(UI) 스레드에서 부르므로 예외를 내보내지 않는다.
   */
  private fun hasNetwork(app: Context): Boolean =
    WidgetWork.valueOrNull(::noteFailure) {
      val manager = app.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
      manager.activeNetwork != null
    } ?: true

  private const val REASON_NO_LIBRARY = "library"
  private const val REASON_NO_NETWORK = "network"
}
