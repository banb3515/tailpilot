package app.tailpilot

import java.io.File
import javax.xml.parsers.DocumentBuilderFactory
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assert.assertFalse
import org.junit.Test
import org.w3c.dom.Element

/**
 * 이 앱이 다른 앱에 내보이는 것과 기기 밖으로 내보내는 것을 고정한다.
 *
 * `tauri android init` 을 다시 돌리면 틀(template)의 값이 돌아오므로, 넓어지면 여기서 걸리게 한다.
 * 이 모듈의 `src/main` 에 적은 것만 본다. 라이브러리가 덧붙이는 항목(androidx 의 것)은 보지 않는다.
 */
class AppManifestTest {
  private val manifest = parse("src/main/AndroidManifest.xml")
  private val application = manifest.children("application").single()

  /** 앱의 화면. 액티비티는 이것과, 위젯의 버튼이 거치는 화면 없는 것 하나뿐이다. */
  private val screen = application.children("activity").single { it.android("name") == ".MainActivity" }

  @Test
  fun onlyNetworkPermissionsAreRequested() {
    // 위젯이 VPN 이 켜질 때의 알림을 시스템에 거는 데도 ACCESS_NETWORK_STATE 면 된다. 권한을 더하지 않는다.
    val permissions = manifest.children("uses-permission").map { it.android("name") }
    assertEquals(
      setOf("android.permission.INTERNET", "android.permission.ACCESS_NETWORK_STATE"),
      permissions.toSet(),
    )
  }

  @Test
  fun onlyTheTailscaleAppIsLookedUp() {
    val queries = manifest.children("queries").single()
    assertEquals(listOf("com.tailscale.ipn"), queries.children("package").map { it.android("name") })
    assertEquals(emptyList<Element>(), queries.children("intent"))
  }

  @Test
  fun theOnlyComponentOpenToOtherAppsIsTheLauncherEntry() {
    val components = listOf("activity", "activity-alias", "service", "receiver", "provider")
    val exported =
      components
        .flatMap { application.children(it) }
        .filter { it.android("exported") != "false" }
    assertEquals(listOf(".MainActivity"), exported.map { it.android("name") })

    val filter = exported.single().children("intent-filter").single()
    assertEquals(listOf("android.intent.action.MAIN"), filter.children("action").map { it.android("name") })
    // TV 실행 화면(LEANBACK_LAUNCHER)에는 올리지 않는다. TV 는 지원 대상이 아니고 그 화면에 쓸 배너도 없다.
    assertEquals(
      listOf("android.intent.category.LAUNCHER"),
      filter.children("category").map { it.android("name") },
    )
    assertEquals(emptyList<Element>(), filter.children("data"))
    assertEquals(emptyList<Element>(), manifest.children("uses-feature"))
  }

  @Test
  fun theScreenHandlesEveryConfigurationChangeItCanDeclare() {
    // 하나라도 빠지면 그 변경 때 액티비티가 다시 만들어져 보고 있던 원격 화면이 끊긴다.
    val handled = screen.android("configChanges").orEmpty().split('|').toSet()
    assertEquals(DECLARABLE_CONFIG_CHANGES, handled)
  }

  @Test
  fun theScreenCanShrinkToASmallWindowWithoutBeingRecreated() {
    assertEquals("true", screen.android("supportsPictureInPicture"))
    // 작은 창(PIP)으로 바뀔 때 오는 구성 변경들. 하나라도 빠지면 그때 액티비티가 다시 만들어져
    // 보고 있던 원격 화면이 끊긴다.
    val handled = screen.android("configChanges").orEmpty().split('|').toSet()
    assertEquals(
      emptySet<String>(),
      setOf("screenSize", "smallestScreenSize", "screenLayout", "orientation") - handled,
    )
  }

  @Test
  fun aShortcutReachesTheRunningScreenInsteadOfStartingASecondOne() {
    // 앱 바로 가기와 위젯의 줄이 보내는 인텐트는 떠 있는 화면의 onNewIntent 로 와야 한다. 화면이 새로
    // 만들어지면 WebView 가 목록 화면부터 다시 뜬다.
    assertEquals("singleTask", screen.android("launchMode"))
  }

  @Test
  fun theWidgetIsReachedOnlyByTheSystemAndThisApp() {
    val widget = application.children("receiver").single()
    assertEquals(".DevicesWidget", widget.android("name"))
    assertEquals("false", widget.android("exported"))
    // 시스템이 위젯을 찾는 표시 하나뿐이다. 내보내지 않으므로 다른 앱이 같은 동작을 보내도 닿지 않는다.
    val filter = widget.children("intent-filter").single()
    assertEquals(
      listOf("android.appwidget.action.APPWIDGET_UPDATE"),
      filter.children("action").map { it.android("name") },
    )
    assertEquals(emptyList<Element>(), filter.children("category") + filter.children("data"))
    val info = widget.children("meta-data").single()
    assertEquals("android.appwidget.provider", info.android("name"))
    assertEquals("@xml/devices_widget_info", info.android("resource"))
  }

  @Test
  fun theWidgetRowsAreServedToTheSystemOnly() {
    val rows = application.children("service").single()
    assertEquals(".WidgetRowsService", rows.android("name"))
    assertEquals("false", rows.android("exported"))
    assertEquals("android.permission.BIND_REMOTEVIEWS", rows.android("permission"))
    assertEquals(emptyList<Element>(), rows.children("intent-filter"))
  }

  @Test
  fun theTailscaleButtonGoesThroughAnInvisibleScreenOfItsOwnTask() {
    val trampoline = application.children("activity").single { it != screen }
    assertEquals(".TailscaleRequestActivity", trampoline.android("name"))
    assertEquals("false", trampoline.android("exported"))
    assertEquals(emptyList<Element>(), trampoline.children("intent-filter"))
    assertEquals("@android:style/Theme.NoDisplay", trampoline.android("theme"))
    // 앱의 화면과 다른 태스크라야 보고 있던 원격 화면(작은 창 포함)을 앞으로 끌어오지 않는다.
    assertEquals("", trampoline.android("taskAffinity"))
    assertEquals("true", trampoline.android("excludeFromRecents"))
    assertEquals("true", trampoline.android("noHistory"))
  }

  @Test
  fun theWidgetRefreshesItselfNoMoreOftenThanThePlatformAllows() {
    val info = parse("src/main/res/xml/devices_widget_info.xml")
    // 30분이 플랫폼의 하한이다. 더 짧게 적어도 30분으로 돈다.
    assertEquals(HALF_AN_HOUR_MILLIS, info.android("updatePeriodMillis"))
    assertEquals("@layout/widget_panel", info.android("initialLayout"))
    assertEquals("@layout/widget_preview", info.android("previewLayout"))
    assertEquals("horizontal|vertical", info.android("resizeMode"))
    assertEquals("home_screen", info.android("widgetCategory"))
    assertEquals(listOf("4", "2"), listOf(info.android("targetCellWidth"), info.android("targetCellHeight")))
  }

  @Test
  fun theWidgetCanBeShrunkToTwoCellsByOne() {
    val info = parse("src/main/res/xml/devices_widget_info.xml")
    val dp = { name: String -> info.android(name).orEmpty().removeSuffix("dp").toInt() }

    // 기본은 4x2 칸이고, 2x1 칸까지 줄일 수 있다. 칸의 수는 홈 화면이 dp 에서 셈한다(n칸은 70n - 30dp 쯤).
    assertEquals(TWO_CELLS_DP, dp("minResizeWidth"))
    assertEquals(ONE_CELL_DP, dp("minResizeHeight"))
    assertTrue(dp("minResizeWidth") < dp("minWidth") && dp("minResizeHeight") < dp("minHeight"))
    // 가장 작은 크기에서도 그릴 짜임이 있다. 잘라 내는 것이 아니라 덜 보이는 짜임이다.
    val smallest = WidgetSize(dp("minResizeWidth"), dp("minResizeHeight"))
    assertEquals(WidgetSizeClass.TINY, WidgetSizes.classOf(smallest))
  }

  @Test
  fun fileProviderSharesOnlyTheCameraCaptureFolder() {
    val provider = application.children("provider").single()
    assertEquals("androidx.core.content.FileProvider", provider.android("name"))
    assertEquals("false", provider.android("exported"))

    // wry 의 파일 선택기(RustWebChromeClient.createImageFile)가 사진을 임시로 두는 곳 하나뿐이다.
    val paths = parse("src/main/res/xml/file_paths.xml").children()
    assertEquals(listOf("external-files-path"), paths.map { it.tagName })
    assertEquals("Pictures/", paths.single().getAttribute("path"))
  }

  @Test
  fun appDataStaysOnTheDevice() {
    // 호스트가 심은 쿠키(LAN 모드의 접속 허가)와 Viewer 의 기기 식별자가 WebView 저장소에 있다.
    assertEquals("false", application.android("allowBackup"))
    assertEquals("false", application.android("fullBackupContent"))
    assertEquals("@xml/data_extraction_rules", application.android("dataExtractionRules"))

    val rules = parse("src/main/res/xml/data_extraction_rules.xml")
    for (section in listOf("cloud-backup", "device-transfer")) {
      val excluded = rules.children(section).single().children("exclude")
      assertEquals(section, BACKUP_DOMAINS, excluded.map { it.getAttribute("domain") }.toSet())
      assertFalse(section, excluded.any { it.getAttribute("path") != "." })
      assertEquals(section, emptyList<Element>(), rules.children(section).single().children("include"))
    }
  }

  private fun parse(path: String): Element {
    val factory = DocumentBuilderFactory.newInstance().apply { isNamespaceAware = true }
    return factory.newDocumentBuilder().parse(File(path)).documentElement
  }

  private fun Element.children(tag: String? = null): List<Element> =
    (0 until childNodes.length)
      .map(childNodes::item)
      .filterIsInstance<Element>()
      .filter { tag == null || it.tagName == tag }

  /** `android:` 속성 값. 적혀 있지 않으면 `null`. */
  private fun Element.android(name: String): String? =
    if (hasAttributeNS(ANDROID_NS, name)) getAttributeNS(ANDROID_NS, name) else null

  private companion object {
    /** 홈 화면의 칸 수를 dp 로 적는 Android 의 어림(n칸은 70n - 30dp). */
    const val TWO_CELLS_DP = 110
    const val ONE_CELL_DP = 40
    const val ANDROID_NS = "http://schemas.android.com/apk/res/android"
    const val HALF_AN_HOUR_MILLIS = "1800000"

    /** 앱의 내부 저장소와 외부 저장소 전부. */
    val BACKUP_DOMAINS = setOf("root", "file", "database", "sharedpref", "external")

    /**
     * Android SDK 36 의 `android:configChanges` 에 적을 수 있는 값 가운데 `resourcesUnused` 를 뺀 전부.
     * `resourcesUnused` 는 앞으로 생길 변경까지 한꺼번에 막는 값이라 SDK 문서가 쓰지 말라고 한다.
     */
    val DECLARABLE_CONFIG_CHANGES =
      setOf(
        "mcc",
        "mnc",
        "locale",
        "touchscreen",
        "keyboard",
        "keyboardHidden",
        "navigation",
        "orientation",
        "screenLayout",
        "uiMode",
        "screenSize",
        "smallestScreenSize",
        "density",
        "layoutDirection",
        "colorMode",
        "grammaticalGender",
        "fontScale",
        "fontWeightAdjustment",
        "assetsPaths",
      )
  }
}
