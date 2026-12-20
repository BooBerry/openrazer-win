"""The Razer Mouse Dock Pro (1532:00A4) as a receiver: its paired mouse, and pairing.

Upstream OpenRazer drives the dock's lighting already.  It can also be the
receiver of a wireless mouse -- the only way to give some mice 8000 Hz -- but
that is only in open pull requests, all in the kernel driver, which keeps state
between reads (the paired mouse, a pairing in progress) that the recipe
transpiler cannot follow.  So it is ported here by hand, from:

- openrazer/openrazer#2817 (karaktaka): commands for the paired mouse are sent
  to the dock with transaction id 0x1F, which the dock passes on over the
  radio; the slot query; the pairing sequence, from Synapse 4 captured with
  usbmon.
- openrazer/openrazer#2937 (Swivelgames), on top of #2817: polling rate on the
  "live slot", read back after a write; 2000 to 8000 Hz for the mice it lists.
  8000 Hz was seen to work on a Basilisk V3 Pro and a Basilisk V3 Pro 35K.
- openrazer/openrazer#3028 (Evolutionary): pairing as the HyperPolling dongle
  does it, with unpairing on transaction id 0xFF.  Not tried on a dock.

None of it has been tried on a dock through Windows.  Where the sources
differ, the one taken from a capture wins, and the other is the fallback.
"""
from __future__ import annotations

from typing import List, NamedTuple, Optional

from .chroma import (
    misc_get_polling_rate, misc_get_polling_rate2, misc_set_hyperpolling_wireless_dongle_pair_step1,
    misc_set_hyperpolling_wireless_dongle_pair_step2, misc_set_hyperpolling_wireless_dongle_unpair,
    misc_set_polling_rate, misc_set_polling_rate2,
)
from .report import RazerReport, get_razer_report

#: The dock's own product id.
DOCK_PID = 0x00A4

#: Commands for the paired mouse go to the dock with this transaction id; the
#: dock relays them over the radio (#2817, ``razer_dock_send_mouse_payload``).
RELAY_TRANSACTION_ID = 0x1F

#: The dock's firmware channel, which answers without the radio (#2817).
FIRMWARE_TRANSACTION_ID = 0x3F

#: What the dock answers its lighting on (issue #22, and upstream's effects).
#: The slot query and unpairing fall back to it when 0x3F is not answered.
SYSTEM_TRANSACTION_ID = 0xFF

#: Seconds between a relayed command and reading its reply: the mouse is
#: asked over the radio (#2817, ``RAZER_ACCESSORY_MOUSE_WAIT_MIN_US``).
RELAY_WAIT = 0.031

#: Sends of one relayed command that may come back busy before the radio is
#: taken to be busy (#2817, "retry busy replies on the relay path").
RELAY_BUSY_ATTEMPTS = 3

#: How often, and how far apart, the dock is told to keep scanning while a
#: mouse is being paired: about a second, the longest pairing seen (#2817).
PAIR_KEEPALIVES = 33
PAIR_KEEPALIVE_INTERVAL = 0.030

#: Polling rates of a docked mouse, by the product id of the mouse on its own
#: receiver, for the mice #2817 and #2937 give a class for.  Those with 8000
#: Hz are the ones #2937 offers it to: confirmed on both Basilisk V3 Pros,
#: untested on the Cobras ("I don't have those mice").  The rest keep the
#: three rates the plain command has.
HYPERPOLLING_RATES = (125, 500, 1000, 2000, 4000, 8000)
PLAIN_RATES = (125, 500, 1000)
DOCKED_MICE = {
    0x007B: PLAIN_RATES,          # Viper Ultimate
    0x007D: PLAIN_RATES,          # DeathAdder V2 Pro
    0x009F: PLAIN_RATES,          # Viper Mini Signature Edition
    0x00A6: PLAIN_RATES,          # Viper V2 Pro
    0x00A8: PLAIN_RATES,          # Naga V2 Pro
    0x00AB: HYPERPOLLING_RATES,   # Basilisk V3 Pro
    0x00B0: HYPERPOLLING_RATES,   # Cobra Pro
    0x00B7: PLAIN_RATES,          # DeathAdder V3 Pro
    0x00BF: PLAIN_RATES,          # DeathAdder V4 Pro
    0x00C1: PLAIN_RATES,          # Viper V3 Pro
    0x00C5: PLAIN_RATES,          # DeathAdder V3 HyperSpeed
    0x00CD: HYPERPOLLING_RATES,   # Basilisk V3 Pro 35K
    0x00D1: PLAIN_RATES,          # Pro Click V2
    0x00D7: HYPERPOLLING_RATES,   # Basilisk V3 Pro 35K Phantom Green Edition
    0x00DB: HYPERPOLLING_RATES,   # Cobra HyperSpeed
}

#: A slot with no mouse in it reads this product id (#2937).
EMPTY_PID = 0xFFFF

#: Polling rate codes of the plain command, as the dock relay reads them
#: (#2817, ``razer_dock_parse_poll_rate_plain``).
_PLAIN_CODES = {0x01: 1000, 0x02: 500, 0x08: 125}
#: ... and of the HyperPolling command (upstream ``razer_parse_poll_rate_hyperpolling``).
_HYPERPOLLING_CODES = {0x01: 8000, 0x02: 4000, 0x04: 2000, 0x08: 1000,
                       0x10: 500, 0x20: 250, 0x40: 125}


class Slot(NamedTuple):
    """One mouse the dock keeps: its place, whether it is linked now, and who."""

    number: int
    available: bool
    pid: int

    @property
    def empty(self) -> bool:
        return self.pid in (0, EMPTY_PID)


def slots_request() -> RazerReport:
    """Ask the dock which mice it keeps (#2817, ``razer_dock_pro_query_slots``).

    The dock answers from its firmware, with no radio traffic, so it can be
    asked as often as the daemon looks for devices.
    """
    report = get_razer_report(0x00, 0xBF, 0x1F)
    report.transaction_id = FIRMWARE_TRANSACTION_ID
    return report


def parse_slots(response: RazerReport) -> List[Slot]:
    """A count, then three bytes a slot: linked, PID high, PID low.

    The count is bounded by what fits in the reply and by what it says it
    carries, as upstream bounds it, so a bad reply reads as no slots.
    """
    args = response.arguments
    count = args[0]
    if count > (len(args) - 1) // 3 or response.data_size < 1 + 3 * count:
        return []
    slots = []
    for index in range(count):
        offset = 1 + 3 * index
        slots.append(Slot(index + 1, args[offset] == 1, (args[offset + 1] << 8) | args[offset + 2]))
    return slots


def paired_mouse(slots: List[Slot]) -> Optional[Slot]:
    """The mouse the relay reaches: slot 1, "the only characterized relay
    target" (#2937), if a mouse is in it."""
    first = slots[0] if slots else None
    return None if first is None or first.empty else first


def pair_requests(pid: int) -> List[RazerReport]:
    """What starts a pairing with the mouse `pid`, in order (#2817, from Synapse 4).

    "Begin RF discovery" twice, then the mouse's product id, all on the
    relay's transaction id: on 0xFF the dock acknowledges them but does not
    scan.  #3028 sends the first once; twice is what was captured.
    """
    requests = [misc_set_hyperpolling_wireless_dongle_pair_step1(pid),
                misc_set_hyperpolling_wireless_dongle_pair_step1(pid),
                misc_set_hyperpolling_wireless_dongle_pair_step2(pid)]
    for report in requests:
        report.transaction_id = RELAY_TRANSACTION_ID
    return requests


def pair_keepalive() -> RazerReport:
    """Keeps the dock scanning: busy while it is, successful once a mouse
    answered (#2817, "same pattern as Synapse")."""
    report = get_razer_report(0x00, 0x86, 0x03)
    report.transaction_id = SYSTEM_TRANSACTION_ID
    return report


def pair_finish() -> RazerReport:
    """Ends the pairing (#2817)."""
    report = get_razer_report(0x00, 0xB9, 0x01)
    report.transaction_id = RELAY_TRANSACTION_ID
    return report


def unpair_requests(pid: int) -> List[RazerReport]:
    """Forget the mouse `pid`: on 0x3F as #2817 sends it, then on 0xFF as #3028
    does, for a dock that does not answer the first."""
    requests = []
    for transaction_id in (FIRMWARE_TRANSACTION_ID, SYSTEM_TRANSACTION_ID):
        report = misc_set_hyperpolling_wireless_dongle_unpair(pid)
        report.transaction_id = transaction_id
        requests.append(report)
    return requests


def poll_rate_requests() -> List[RazerReport]:
    """Ask the docked mouse its polling rate: the HyperPolling command first,
    then the plain one, which is all a Naga V2 Pro takes (#2937)."""
    return [misc_get_polling_rate2(), misc_get_polling_rate()]


def parse_poll_rate(response: RazerReport) -> Optional[int]:
    """The rate in a reply to either of `poll_rate_requests`."""
    if response.command_id == 0xC0:
        return _HYPERPOLLING_CODES.get(response.arguments[1], 500)
    return _PLAIN_CODES.get(response.arguments[0])


def set_poll_rate_requests(rate: int) -> List[RazerReport]:
    """Give the docked mouse `rate`: HyperPolling on the live slot (argument
    0x00), else the plain command (#2937).  A rate a command cannot say is
    left out rather than sent as the 500 Hz its encoder falls back to."""
    requests = []
    if rate in _HYPERPOLLING_CODES.values():
        requests.append(misc_set_polling_rate2(rate, 0x00))
    if rate in _PLAIN_CODES.values():
        requests.append(misc_set_polling_rate(rate))
    return requests
