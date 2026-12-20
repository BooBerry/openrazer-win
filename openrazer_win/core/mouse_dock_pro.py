"""The Mouse Dock Pro as a mouse's receiver, and the mouse reached through it.

Experimental, and off unless switched on: see
:mod:`openrazer_win.protocol.mouse_dock_pro` for where each command comes from.
The dock stays the device it always was (its lighting); switched on, it also
lists what it is paired with and can pair and unpair, and the mouse in its
first slot is listed as a device of its own.  That mouse is driven by its own
recipes -- those of the mouse on its own receiver, so a Naga keeps its own
lighting commands -- sent through the dock on the relay's transaction id.
"""
from __future__ import annotations

import dataclasses
import logging
import threading
import time
from typing import Callable, List, Optional

from ..devices.database import DeviceInfo
from ..devices.recipes import NotSupported, RecipeTable
from ..protocol import mouse_dock_pro as dock_protocol
from ..protocol.report import RazerReport, RazerReportError, Status
from .device import DeviceError, RazerDevice
from .persistence import Persistence
from .transport import Transport

logger = logging.getLogger(__name__)

#: The daemon methods a docked mouse needs for its polling rate, whatever the
#: mouse on its own receiver declares.
_POLL_METHODS = frozenset({'get_poll_rate', 'set_poll_rate', 'get_supported_poll_rates'})

#: Statuses that mean "not on this transaction id", for a command the two
#: sources send on different ones.
_UNANSWERED = (Status.TIMEOUT, Status.NOT_SUPPORTED)


class RelayTransport:
    """Sends a mouse's commands through its dock, over the radio.

    Shares the dock's handle and lock: the dock answers one command at a
    time, its own and the mouse's alike.
    """

    argb_info = None
    kraken_info = None

    def __init__(self, dock: Transport):
        self.dock = dock
        self.info = dock.info
        self.wait = dock_protocol.RELAY_WAIT

    def send_payload(self, request: RazerReport,
                     want_response: bool = True) -> Optional[RazerReport]:
        # Whatever the recipe gave it: the dock relays only this one.
        request.transaction_id = dock_protocol.RELAY_TRANSACTION_ID
        response = None
        for attempt in range(dock_protocol.RELAY_BUSY_ATTEMPTS):
            if attempt:
                time.sleep(0.010)
            response = self.dock.send_payload(request, want_response, wait=self.wait)
            if response is None or response.status != Status.BUSY:
                return response
        # Upstream fails it too: a busy radio is not a mouse that took the command.
        raise RazerReportError('the dock is still busy talking to the mouse',
                               status=Status.BUSY)

    def send_argb(self, channel: int, colours: bytes) -> None:
        raise RazerReportError('a mouse in a dock has no addressable strips')

    def reset(self) -> None:
        self.dock.reset()

    def close(self) -> None:
        """The dock's handle is the dock's to close."""


def docked_info(info: DeviceInfo) -> DeviceInfo:
    """The record of the mouse `info` describes, as it is when on its dock.

    Its name is the model's alone: how it is connected is in its capabilities
    (``docked``), where a client can show it beside the name.
    """
    name = info.name
    if name.endswith(' (Wireless)'):
        name = name[:-len(' (Wireless)')]
    return dataclasses.replace(
        info, name=name,
        poll_rates=tuple(dock_protocol.DOCKED_MICE.get(info.pid, dock_protocol.PLAIN_RATES)),
        methods=frozenset(info.methods) | _POLL_METHODS)


class DockedMouse(RazerDevice):
    """A mouse paired with a Mouse Dock Pro, reached through the dock.

    It goes by the product id and serial it has on its own receiver, so it
    keeps the settings it has there, and the daemon tells the two apart as it
    does a mouse on its cable and its receiver.
    """

    def __init__(self, info: DeviceInfo, dock: 'MouseDockPro',
                 persistence: Optional[Persistence] = None,
                 recipes: Optional[RecipeTable] = None):
        super().__init__(docked_info(info), RelayTransport(dock.transport), persistence, recipes)
        self.dock = dock
        #: What Windows lists for it is the dock's; the dock is what has them.
        self.hid_collections: list = []

    def supports(self, attribute: str) -> bool:
        # The polling rate is asked the dock's way below, not by the recipe.
        if attribute in ('read:poll_rate', 'write:poll_rate'):
            return True
        return super().supports(attribute)

    def _relay(self, request: RazerReport) -> RazerReport:
        with self._lock:
            response = self.transport.send_payload(request)
        if response is None:
            raise DeviceError('the dock gave no reply')
        return response

    def get_poll_rate(self) -> int:
        """The HyperPolling command first, the plain one if the mouse says it
        does not have it (a Naga V2 Pro, #2937)."""
        last: Optional[Exception] = None
        for request in dock_protocol.poll_rate_requests():
            try:
                rate = dock_protocol.parse_poll_rate(self._relay(request))
            except RazerReportError as error:
                if error.status != Status.NOT_SUPPORTED:
                    raise DeviceError('reading the polling rate failed: {0}'.format(error),
                                      status=error.status) from error
                last = error
                continue
            if rate is not None:
                return rate
        raise NotSupported('{0} does not report its polling rate ({1})'.format(self.name, last))

    def set_poll_rate(self, rate: int) -> None:
        """Set `rate` and read it back, as #2937 does: the dock can take a
        command the mouse did not, and a rate saved that the mouse is not at
        would be put back for good."""
        rate = int(rate)
        if rate not in self.supported_poll_rates():
            raise ValueError('{0} takes {1} Hz through the dock, not {2}'.format(
                self.name, ', '.join(str(r) for r in self.supported_poll_rates()), rate))
        self._write_poll_rate(rate)
        self.persistence.set_device_value(self.serial, 'poll_rate', rate)

    def _write_poll_rate(self, rate: int) -> None:
        for request in dock_protocol.set_poll_rate_requests(rate):
            try:
                self._relay(request)
            except RazerReportError as error:
                if error.status == Status.NOT_SUPPORTED:
                    continue
                raise DeviceError('setting the polling rate failed: {0}'.format(error),
                                  status=error.status) from error
            actual = self.get_poll_rate()
            if actual != rate:
                raise DeviceError('the mouse stayed at {0} Hz'.format(actual))
            return
        raise NotSupported('{0} takes no {1} Hz through the dock'.format(self.name, rate))

    def restore_poll_rate(self) -> None:
        saved = self.persistence.get_device_value(self.serial, 'poll_rate', None)
        if not saved or saved not in self.supported_poll_rates():
            return
        try:
            if self.get_poll_rate() == saved:
                return
            self._write_poll_rate(saved)
            logger.info('%s: polling rate back to %d Hz', self.name, saved)
        except (NotSupported, DeviceError, RazerReportError):
            logger.debug('could not restore the polling rate of %s', self.name, exc_info=True)

    def capabilities(self) -> dict:
        capabilities = super().capabilities()
        capabilities['docked'] = {'dock': self.dock.serial}
        return capabilities

    def close(self) -> None:
        """The handle is the dock's."""


class MouseDockPro(RazerDevice):
    """The dock: its lighting as before, and, switched on, its paired mice.

    `enabled` says whether the experiment is switched on; it is asked each
    time, so switching it needs no new device.
    """

    def __init__(self, info: DeviceInfo, transport: Transport,
                 persistence: Optional[Persistence] = None,
                 recipes: Optional[RecipeTable] = None,
                 enabled: Callable[[], bool] = lambda: False,
                 database=None):
        super().__init__(info, transport, persistence, recipes)
        self.enabled = enabled
        self.database = database
        #: Set while a mouse is paired or unpaired: the slots say nothing true
        #: then, and asking over the radio would upset the dock (#2817).
        self.pairing = threading.Event()
        #: The transaction id the dock answered its slot query on.
        self._slots_transaction_id: Optional[int] = None

    def _send(self, request: RazerReport) -> RazerReport:
        with self._lock:
            response = self.transport.send_payload(request)
        if response is None:
            raise DeviceError('the dock gave no reply')
        return response

    def _require(self) -> None:
        if not self.enabled():
            raise NotSupported('the Mouse Dock Pro as a receiver is an experiment, and it is '
                               'switched off')

    # -- slots ---------------------------------------------------------------
    def slots(self) -> List[dock_protocol.Slot]:
        """The mice the dock keeps.  Asked on 0x3F as #2817 does; a dock that
        does not answer there is asked on 0xFF, which issue #22 found it
        answers its lighting on, and the one that worked is kept to."""
        order = [dock_protocol.FIRMWARE_TRANSACTION_ID, dock_protocol.SYSTEM_TRANSACTION_ID]
        if self._slots_transaction_id in order:
            order.remove(self._slots_transaction_id)
            order.insert(0, self._slots_transaction_id)
        last: Optional[RazerReportError] = None
        for transaction_id in order:
            request = dock_protocol.slots_request()
            request.transaction_id = transaction_id
            try:
                response = self._send(request)
            except RazerReportError as error:
                if error.status not in _UNANSWERED:
                    raise
                last = error
                continue
            if response.status != Status.SUCCESSFUL:
                raise DeviceError('the dock is busy')
            self._slots_transaction_id = transaction_id
            return dock_protocol.parse_slots(response)
        raise DeviceError('the dock does not say what it is paired with: {0}'.format(last))

    def paired_mouse(self) -> Optional[dock_protocol.Slot]:
        return dock_protocol.paired_mouse(self.slots())

    def _mouse_name(self, pid: int) -> Optional[str]:
        if self.database is None:
            return None
        info = self.database.get(self.info.vid, pid)
        return docked_info(info).name if info is not None else None

    def get_dock_slots(self) -> list:
        """The slots for a client: ``[{slot, available, pid, name, supported}]``."""
        self._require()
        if self.pairing.is_set():
            raise DeviceError('the dock is pairing')
        return [{'slot': slot.number, 'available': slot.available, 'pid': slot.pid,
                 'empty': slot.empty, 'name': None if slot.empty else self._mouse_name(slot.pid),
                 'supported': slot.pid in dock_protocol.DOCKED_MICE}
                for slot in self.slots()]

    # -- pairing ---------------------------------------------------------------
    def pair_mouse(self, pid: int) -> list:
        """Pair the mouse with product id `pid` (that of the mouse on its own
        receiver), as Synapse does it (#2817).  Put the mouse in pairing mode
        first.  Returns the slots after."""
        self._require()
        pid = int(pid)
        if not 0 < pid < 0xFFFF:
            raise ValueError('not a product id: {0}'.format(pid))
        self.pairing.set()
        try:
            for request in dock_protocol.pair_requests(pid):
                self._send(request)
            for _ in range(dock_protocol.PAIR_KEEPALIVES):
                time.sleep(dock_protocol.PAIR_KEEPALIVE_INTERVAL)
                try:
                    if self._send(dock_protocol.pair_keepalive()).status == Status.SUCCESSFUL:
                        break
                except RazerReportError:
                    # Upstream keeps going too: one lost keepalive is not a failed pairing.
                    logger.debug('pairing keepalive failed', exc_info=True)
            self._send(dock_protocol.pair_finish())
        except RazerReportError as error:
            raise DeviceError('pairing failed: {0}'.format(error), status=error.status) from error
        finally:
            self.pairing.clear()
        slots = self.get_dock_slots()
        first = slots[0] if slots else None
        if first is None or first['pid'] != pid or not first['available']:
            raise DeviceError('no {0:04x} answered: switch the mouse to pairing mode, then '
                              'pair again'.format(pid))
        logger.info('%s: paired with %04x', self.name, pid)
        return slots

    def unpair_mouse(self, pid: int) -> list:
        """Forget the mouse `pid`.  Returns the slots after."""
        self._require()
        pid = int(pid)
        self.pairing.set()
        try:
            last: Optional[RazerReportError] = None
            for request in dock_protocol.unpair_requests(pid):
                try:
                    self._send(request)
                    break
                except RazerReportError as error:
                    if error.status not in _UNANSWERED:
                        raise DeviceError('unpairing failed: {0}'.format(error),
                                          status=error.status) from error
                    last = error
            else:
                raise DeviceError('the dock did not take the unpairing: {0}'.format(last))
        finally:
            self.pairing.clear()
        logger.info('%s: unpaired %04x', self.name, pid)
        return self.get_dock_slots()

    def capabilities(self) -> dict:
        capabilities = dict(super().capabilities())
        # Asked afresh each time: the switch can change while the dock is listed.
        capabilities['mouse_dock'] = {
            'enabled': self.enabled(),
            'pairable': [{'pid': pid, 'name': self._mouse_name(pid)}
                         for pid in sorted(dock_protocol.DOCKED_MICE)
                         if self._mouse_name(pid) is not None],
        }
        return capabilities
