package app.tailpilot

import java.net.InetAddress
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TailscaleFactsTest {
  /** 숫자로 적은 주소만 넘긴다. 이름 풀이(DNS 조회)는 일어나지 않는다. */
  private fun ip(literal: String): InetAddress = InetAddress.getByName(literal)

  private fun link(address: String) = VpnLink(listOf(ip(address)), emptyList(), null)

  private val tailscaleVpn = link("100.101.102.103")
  private val otherVpn = link("10.8.0.2")

  private fun state(
    isInstalled: Boolean = true,
    links: List<VpnLink> = emptyList(),
  ): TailscaleState = TailscaleState.of(TailscaleFacts.from(isInstalled, VERSION, links))

  @Test
  fun noVpnMeansNothingIsOn() {
    val facts = TailscaleFacts.from(isInstalled = true, versionName = VERSION, links = emptyList())

    assertEquals(TailscaleFacts(installed = true, versionName = VERSION, vpnActive = false, vpnLooksLikeTailscale = false), facts)
  }

  @Test
  fun anyVpnCountsAsActiveButOnlyATailscaleLookingOneCountsAsTailscale() {
    val other = TailscaleFacts.from(isInstalled = true, versionName = VERSION, links = listOf(otherVpn))
    assertTrue(other.vpnActive)
    assertFalse(other.vpnLooksLikeTailscale)

    // 여럿이 켜져 있으면 그 가운데 하나만 Tailscale 로 보여도 된다.
    val both = TailscaleFacts.from(isInstalled = true, versionName = VERSION, links = listOf(otherVpn, tailscaleVpn))
    assertTrue(both.vpnActive)
    assertTrue(both.vpnLooksLikeTailscale)
  }

  @Test
  fun theVersionIsKeptOnlyForAnInstalledApp() {
    assertEquals(VERSION, TailscaleFacts.from(isInstalled = true, versionName = VERSION, links = emptyList()).versionName)
    assertEquals(null, TailscaleFacts.from(isInstalled = false, versionName = VERSION, links = emptyList()).versionName)
  }

  @Test
  fun aTailscaleLookingVpnMeansConnected() {
    assertEquals(TailscaleState.CONNECTED, state(links = listOf(tailscaleVpn)))
    // 앱이 보이지 않아도(다른 프로필에 설치) VPN 이 Tailscale 로 보이면 연결된 것으로 본다. 목록 화면과 같다.
    assertEquals(TailscaleState.CONNECTED, state(isInstalled = false, links = listOf(tailscaleVpn)))
  }

  @Test
  fun noVpnOrAnotherVpnMeansOffWhenTheAppIsInstalled() {
    assertEquals(TailscaleState.OFF, state())
    assertEquals(TailscaleState.OFF, state(links = listOf(otherVpn)))
  }

  @Test
  fun aMissingAppIsReportedBeforeTheVpn() {
    // 앱이 없는데 「연결」을 내면 할 수 있는 일이 없다. 설치부터 안내한다.
    assertEquals(TailscaleState.NOT_INSTALLED, state(isInstalled = false))
    assertEquals(TailscaleState.NOT_INSTALLED, state(isInstalled = false, links = listOf(otherVpn)))
  }

  @Test
  fun factsThatCouldNotBeReadMeanUnknown() {
    assertEquals(TailscaleState.UNKNOWN, TailscaleState.of(null))
  }

  private companion object {
    const val VERSION = "1.106.3"
  }
}
