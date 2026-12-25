package app.tailpilot

import android.content.BroadcastReceiver
import android.content.Context
import android.net.ConnectivityManager
import android.util.Log
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean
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

  /** 장치를 확인하는 중이거나 확인하려고 줄 서 있는가. 한 번에 하나만 돌린다. */
  private val isChecking = AtomicBoolean(false)

  val isBusy: Boolean
    get() = pending.get() > 0

  /**
   * Tailscale 상태를 다시 읽어 그리고, 장치를 다시 확인한다. 확인은 [WidgetModels.CHECK_LIMIT_MILLIS] 안에 끝난다.
   * 이미 확인하는 중이면 그리기만 한다. 쓸 수 있는 네트워크가 없으면 확인하지 못했다고 적는다.
   */
  fun refresh(context: Context, held: BroadcastReceiver.PendingResult?) {
    val app = context.applicationContext
    val alreadyChecking = isChecking.get()
    if (!WidgetModels.shouldCheck(hasNetwork(app), alreadyChecking)) {
      // 네트워크가 없어 돌리지 못한 것이면 그렇게 적는다. 이미 도는 확인이 있으면 그 결과를 기다린다.
      if (!alreadyChecking) noteCheckFailed(app)
      WidgetRenderer.renderAll(app)
      held?.finish()
      return
    }
    isChecking.set(true)
    run(app, held) {
      try {
        check(app)
      } finally {
        isChecking.set(false)
      }
    }
  }

  /** 확인하지 못했다고만 적는다. 앞서 알던 목록과 그 시각은 그대로 둔다. */
  private fun noteCheckFailed(app: Context) {
    val store = WidgetStore(app)
    store.save(WidgetModels.afterCheck(store.load(), WidgetReply.Failed(REASON_NO_NETWORK)))
  }

  /**
   * 위젯의 버튼으로 Tailscale 앱에 연결을 요청한 뒤에 부른다. 목록 화면처럼 VPN 이 켜지는지 15초까지 지켜보고,
   * 켜졌으면 장치를 다시 확인하게 한다(새 브로드캐스트로 넘긴다. 한 리시버를 오래 붙잡지 않으려는 것이다).
   */
  fun awaitTailscale(context: Context, held: BroadcastReceiver.PendingResult?) {
    val app = context.applicationContext
    run(app, held) {
      val tailscale = TailscaleApp(app)
      val state =
        TailscaleWait.untilConnected(
          read = { TailscaleState.of(tailscale.factsOrNull()) },
          sleep = Thread::sleep,
        )
      if (state == TailscaleState.CONNECTED) app.sendBroadcast(WidgetIntents.refreshIntent(app))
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
   * 기본 네트워크가 없다고 답한다. `ACCESS_NETWORK_STATE` 가 없으면(매니페스트에 있다) 있는 것으로 보고 해 본다.
   */
  private fun hasNetwork(app: Context): Boolean =
    try {
      val manager = app.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
      manager.activeNetwork != null
    } catch (_: SecurityException) {
      true
    }

  private const val REASON_NO_LIBRARY = "library"
  private const val REASON_NO_NETWORK = "network"
}
