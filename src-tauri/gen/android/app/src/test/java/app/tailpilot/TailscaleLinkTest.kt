package app.tailpilot

import java.net.InetAddress
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TailscaleLinkTest {
  /** 숫자로 적은 주소만 넘긴다. 이름 풀이(DNS 조회)는 일어나지 않는다. */
  private fun ip(literal: String): InetAddress = InetAddress.getByName(literal)

  private fun link(
    addresses: List<String> = emptyList(),
    dnsServers: List<String> = emptyList(),
    searchDomains: String? = null,
  ) = VpnLink(addresses.map(::ip), dnsServers.map(::ip), searchDomains)

  @Test
  fun addressesInsideTheTailscaleIpv4RangeMatch() {
    assertTrue(TailscaleLink.isTailscaleAddress(ip("100.64.0.0")))
    assertTrue(TailscaleLink.isTailscaleAddress(ip("100.101.102.103")))
    assertTrue(TailscaleLink.isTailscaleAddress(ip("100.127.255.255")))
  }

  @Test
  fun addressesJustOutsideTheTailscaleIpv4RangeDoNotMatch() {
    assertFalse(TailscaleLink.isTailscaleAddress(ip("100.63.255.255")))
    assertFalse(TailscaleLink.isTailscaleAddress(ip("100.128.0.0")))
    assertFalse(TailscaleLink.isTailscaleAddress(ip("101.64.0.1")))
    assertFalse(TailscaleLink.isTailscaleAddress(ip("10.8.0.2")))
    assertFalse(TailscaleLink.isTailscaleAddress(ip("192.168.0.10")))
  }

  @Test
  fun addressesInsideTheTailscaleIpv6RangeMatch() {
    assertTrue(TailscaleLink.isTailscaleAddress(ip("fd7a:115c:a1e0::1")))
    assertTrue(TailscaleLink.isTailscaleAddress(ip("fd7a:115c:a1e0:ab12:4843:cd96:6265:6667")))
  }

  @Test
  fun otherIpv6AddressesDoNotMatch() {
    assertFalse(TailscaleLink.isTailscaleAddress(ip("fd7a:115c:a1e1::1")))
    assertFalse(TailscaleLink.isTailscaleAddress(ip("fd00::1")))
    assertFalse(TailscaleLink.isTailscaleAddress(ip("fe80::1")))
    assertFalse(TailscaleLink.isTailscaleAddress(ip("2001:db8::1")))
  }

  @Test
  fun onlyTheMagicDnsAddressCountsAsTailscaleDns() {
    assertTrue(TailscaleLink.isMagicDns(ip("100.100.100.100")))
    assertFalse(TailscaleLink.isMagicDns(ip("100.100.100.101")))
    assertFalse(TailscaleLink.isMagicDns(ip("8.8.8.8")))
    assertFalse(TailscaleLink.isMagicDns(ip("2001:4860:4860::8888")))
  }

  @Test
  fun searchDomainsEndingInTsNetMatch() {
    assertTrue(TailscaleLink.hasTailnetDomain("tail1234.ts.net"))
    assertTrue(TailscaleLink.hasTailnetDomain("example.com,tail1234.ts.net"))
    assertTrue(TailscaleLink.hasTailnetDomain("example.com, Tail1234.TS.NET."))
    assertTrue(TailscaleLink.hasTailnetDomain("ts.net"))
  }

  @Test
  fun otherSearchDomainsDoNotMatch() {
    assertFalse(TailscaleLink.hasTailnetDomain(null))
    assertFalse(TailscaleLink.hasTailnetDomain(""))
    assertFalse(TailscaleLink.hasTailnetDomain("example.com,corp.example.org"))
    assertFalse(TailscaleLink.hasTailnetDomain("nots.net"))
    assertFalse(TailscaleLink.hasTailnetDomain("ts.net.example.com"))
  }

  @Test
  fun anyOneSignIsEnough() {
    assertTrue(TailscaleLink.looksLikeTailscale(link(addresses = listOf("100.101.102.103"))))
    assertTrue(TailscaleLink.looksLikeTailscale(link(addresses = listOf("fd7a:115c:a1e0::1"))))
    assertTrue(
      TailscaleLink.looksLikeTailscale(
        link(addresses = listOf("10.8.0.2"), dnsServers = listOf("100.100.100.100"))
      )
    )
    assertTrue(
      TailscaleLink.looksLikeTailscale(
        link(addresses = listOf("10.8.0.2"), searchDomains = "tail1234.ts.net")
      )
    )
  }

  @Test
  fun anotherVpnDoesNotLookLikeTailscale() {
    val other =
      link(
        addresses = listOf("10.8.0.2", "fd00::2"),
        dnsServers = listOf("10.8.0.1", "1.1.1.1"),
        searchDomains = "corp.example.com",
      )
    assertFalse(TailscaleLink.looksLikeTailscale(other))
  }

  @Test
  fun aVpnWithNothingReadableDoesNotLookLikeTailscale() {
    assertFalse(TailscaleLink.looksLikeTailscale(link()))
  }
}
