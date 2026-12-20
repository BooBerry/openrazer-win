"""The Mouse Dock Pro as a mouse's receiver (experimental), on the emulator.

The bytes checked here are those of the upstream pull requests the port
follows: openrazer/openrazer#2817 and #2937 (the relay, the slots, pairing,
the polling rate) and #3028 (unpairing on 0xFF).
"""
from __future__ import annotations

import pytest

from openrazer_win.core.device import DeviceError
from openrazer_win.core.manager import DeviceManager
from openrazer_win.core.mouse_dock_pro import DockedMouse, MouseDockPro
from openrazer_win.core.persistence import Persistence
from openrazer_win.daemon.demo import build_demo_backend
from openrazer_win.daemon.experimental import ExperimentalSettings
from openrazer_win.daemon.protocol import RpcError
from openrazer_win.daemon.server import DaemonService
from openrazer_win.devices.recipes import NotSupported
from openrazer_win.hid.fake import FakeHidBackend, FakeMouseDockPro, FakeRazerDevice
from openrazer_win.protocol import mouse_dock_pro as dock_protocol
from openrazer_win.protocol.report import RazerReport, Status

BASILISK_V3_PRO = 0x00AB
NAGA_V2_PRO = 0x00A8


@pytest.fixture(autouse=True)
def _quick_radio(monkeypatch):
    """The real dock is given 31 ms a relayed command; the emulator needs none."""
    monkeypatch.setattr(dock_protocol, 'RELAY_WAIT', 0.0)
    monkeypatch.setattr(dock_protocol, 'PAIR_KEEPALIVE_INTERVAL', 0.0)


def _dock(pid=BASILISK_V3_PRO, serial='MOUSE0001'):
    mouse = FakeRazerDevice(pid, 'mouse', serial=serial) if pid else None
    return FakeMouseDockPro(mouse, serial='DOCK0001')


def _manager(tmp_path, dock, on=True):
    state = {'on': on}
    manager = DeviceManager(backend=FakeHidBackend([dock]), bluetooth=False,
                            persistence=Persistence(str(tmp_path / 'p.json')),
                            dock_relay=lambda: state['on'])
    return manager, state


def _docked(manager):
    return [d for d in manager.scan() if isinstance(d, DockedMouse)]


# -- the protocol --------------------------------------------------------------

def test_the_slot_query_is_0xbf_on_the_firmware_channel():
    request = dock_protocol.slots_request()
    assert (request.command_class, request.command_id, request.data_size) == (0x00, 0xBF, 0x1F)
    assert request.transaction_id == 0x3F


def test_slots_are_a_count_then_three_bytes_each_and_ffff_is_empty():
    response = RazerReport(0x00, 0xBF, 0x1F)
    response.set_arguments(0, (2, 1, 0x00, 0xAB, 0, 0xFF, 0xFF))
    slots = dock_protocol.parse_slots(response)
    assert slots == [dock_protocol.Slot(1, True, 0x00AB), dock_protocol.Slot(2, False, 0xFFFF)]
    assert slots[1].empty and not slots[0].empty
    assert dock_protocol.paired_mouse(slots).pid == 0x00AB


def test_a_slot_count_that_cannot_fit_reads_as_no_slots():
    response = RazerReport(0x00, 0xBF, 0x1F)
    response.set_argument(0, 200)
    assert dock_protocol.parse_slots(response) == []


def test_pairing_starts_discovery_twice_then_names_the_mouse_on_the_relay():
    requests = dock_protocol.pair_requests(0x00AB)
    assert [(r.command_class, r.command_id) for r in requests] == [
        (0x00, 0x46), (0x00, 0x46), (0x00, 0x41)]
    assert all(r.transaction_id == 0x1F for r in requests)
    assert bytes(requests[2].arguments[:3]) == bytes((0x01, 0x00, 0xAB))
    keepalive, finish = dock_protocol.pair_keepalive(), dock_protocol.pair_finish()
    assert (keepalive.command_id, keepalive.data_size, keepalive.transaction_id) == (0x86, 3, 0xFF)
    assert (finish.command_id, finish.transaction_id) == (0xB9, 0x1F)


def test_unpairing_tries_0x3f_then_0xff():
    requests = dock_protocol.unpair_requests(0x00AB)
    assert [r.transaction_id for r in requests] == [0x3F, 0xFF]
    assert all((r.command_id, bytes(r.arguments[:2])) == (0x42, b'\x00\xab') for r in requests)


def test_8000_hz_goes_on_the_live_slot_and_is_never_sent_as_500():
    (request,) = dock_protocol.set_poll_rate_requests(8000)
    assert (request.command_id, request.arguments[0], request.arguments[1]) == (0x40, 0x00, 0x01)
    assert [r.command_id for r in dock_protocol.set_poll_rate_requests(1000)] == [0x40, 0x05]
    assert dock_protocol.set_poll_rate_requests(3000) == []


# -- the docked mouse ------------------------------------------------------------

def test_switched_off_the_dock_lists_no_mouse_and_refuses_pairing(tmp_path):
    manager, _ = _manager(tmp_path, _dock(), on=False)
    devices = manager.scan()
    assert [type(d) for d in devices] == [MouseDockPro]
    assert devices[0].capabilities()['mouse_dock']['enabled'] is False
    with pytest.raises(NotSupported):
        devices[0].get_dock_slots()


def test_switched_on_the_paired_mouse_is_listed_with_its_own_serial(tmp_path):
    dock = _dock()
    manager, _ = _manager(tmp_path, dock)
    (mouse,) = _docked(manager)
    assert mouse.name == 'Razer Basilisk V3 Pro (Mouse Dock Pro)'
    assert mouse.pid == BASILISK_V3_PRO
    assert mouse.serial == 'MOUSE0001'
    # Asked through the dock on the relay's transaction id, and nothing else.
    assert dock.relayed and all(r.transaction_id == 0x1F for r in dock.relayed)
    assert mouse.capabilities()['docked'] == {'dock': 'DOCK0001'}


def test_switching_off_takes_the_mouse_away_again(tmp_path):
    manager, state = _manager(tmp_path, _dock())
    assert _docked(manager)
    state['on'] = False
    assert _docked(manager) == []


def test_a_mouse_not_linked_or_not_known_is_not_listed(tmp_path):
    dock = _dock()
    manager, _ = _manager(tmp_path, dock)
    dock.linked = False
    assert _docked(manager) == []
    other = _dock(pid=0x0078)          # a Viper: no class for it through the dock upstream
    manager, _ = _manager(tmp_path, other)
    assert _docked(manager) == []


def test_unplugging_the_dock_takes_its_mouse_too(tmp_path):
    dock = _dock()
    manager, _ = _manager(tmp_path, dock)
    assert _docked(manager)
    manager.backend.remove(dock)
    assert manager.scan() == []


def test_8000_hz_on_a_docked_basilisk_is_set_and_read_back(tmp_path):
    dock = _dock()
    manager, _ = _manager(tmp_path, dock)
    (mouse,) = _docked(manager)
    assert mouse.capabilities()['supported_poll_rates'] == [125, 500, 1000, 2000, 4000, 8000]
    assert mouse.capabilities()['poll_rate'] is True
    mouse.set_poll_rate(8000)
    assert dock.mouse.state.poll_rate == 8000
    assert mouse.get_poll_rate() == 8000
    assert manager.persistence.get_device_value('MOUSE0001', 'poll_rate') == 8000
    with pytest.raises(ValueError):
        mouse.set_poll_rate(3000)


def test_a_naga_v2_pro_falls_back_to_the_plain_command_and_stops_at_1000(tmp_path):
    dock = _dock(pid=NAGA_V2_PRO)
    dock.plain_polling_only = True
    manager, _ = _manager(tmp_path, dock)
    (mouse,) = _docked(manager)
    assert mouse.supported_poll_rates() == [125, 500, 1000]
    mouse.set_poll_rate(125)
    assert dock.mouse.state.poll_rate == 125
    assert mouse.get_poll_rate() == 125
    # The HyperPolling write is refused, the plain one taken, then read back the same way.
    ids = [r.command_id for r in dock.relayed]
    start = ids.index(0x40)
    assert ids[start:start + 4] == [0x40, 0x05, 0xC0, 0x85]


def test_a_rate_the_mouse_did_not_take_is_an_error_and_not_saved(tmp_path, monkeypatch):
    dock = _dock()
    manager, _ = _manager(tmp_path, dock)
    (mouse,) = _docked(manager)
    monkeypatch.setattr(mouse, 'get_poll_rate', lambda: 1000)
    with pytest.raises(DeviceError):
        mouse.set_poll_rate(8000)
    assert manager.persistence.get_device_value('MOUSE0001', 'poll_rate') is None


def test_the_docked_mouse_runs_its_own_recipes_through_the_dock(tmp_path):
    dock = _dock()
    manager, _ = _manager(tmp_path, dock)
    (mouse,) = _docked(manager)
    mouse.set_dpi(4200, 4200)
    assert dock.mouse.state.dpi == (4200, 4200)
    assert mouse.get_battery_level() == pytest.approx(55.0, abs=0.5)
    # The dock itself was given nothing of it.
    assert dock.state.dpi == (1800, 1800)


def test_a_busy_radio_is_an_error_not_a_success(tmp_path):
    dock = _dock()
    manager, _ = _manager(tmp_path, dock)
    (mouse,) = _docked(manager)
    dock.mouse.force_status = Status.BUSY
    with pytest.raises(DeviceError):
        mouse.set_dpi(800, 800)


def test_a_dock_that_times_out_0x3f_is_asked_on_0xff_from_then_on(tmp_path):
    dock = _dock()
    dock.firmware_transaction_ids = {0xFF}
    manager, _ = _manager(tmp_path, dock)
    assert _docked(manager)
    first = [r.transaction_id for r in dock.sent_reports if r.command_id == 0xBF]
    # 0x3F is tried as often as the transport tries anything that times out.
    assert set(first[:-1]) == {0x3F} and first[-1] == 0xFF
    _docked(manager)
    again = [r.transaction_id for r in dock.sent_reports if r.command_id == 0xBF]
    assert again[len(first):] == [0xFF]


# -- pairing --------------------------------------------------------------------

def test_pairing_a_mouse_in_pairing_mode_lists_it(tmp_path):
    dock = _dock(pid=None)
    manager, _ = _manager(tmp_path, dock)
    assert _docked(manager) == []
    (dock_device,) = manager.scan()
    assert dock_device.get_dock_slots()[0]['empty'] is True
    dock.nearby[0x00CD] = FakeRazerDevice(0x00CD, 'mouse', serial='MOUSE35K')
    slots = dock_device.pair_mouse(0x00CD)
    assert slots[0]['pid'] == 0x00CD and slots[0]['available'] is True
    assert slots[0]['name'] == 'Razer Basilisk V3 Pro 35K (Mouse Dock Pro)'
    sent = [(r.command_id, r.transaction_id) for r in dock.sent_reports
            if r.command_id in (0x46, 0x41, 0x86, 0xB9)]
    assert sent == [(0x46, 0x1F), (0x46, 0x1F), (0x41, 0x1F),
                    (0x86, 0xFF), (0x86, 0xFF), (0x86, 0xFF), (0xB9, 0x1F)]
    (mouse,) = _docked(manager)
    assert mouse.serial == 'MOUSE35K'


def test_pairing_with_no_mouse_in_pairing_mode_says_so(tmp_path):
    manager, _ = _manager(tmp_path, _dock(pid=None))
    (dock_device,) = manager.scan()
    with pytest.raises(DeviceError, match='pairing mode'):
        dock_device.pair_mouse(0x00AB)
    assert not dock_device.pairing.is_set()


def test_unpairing_takes_the_mouse_away(tmp_path):
    dock = _dock()
    manager, _ = _manager(tmp_path, dock)
    assert _docked(manager)
    dock_device = next(d for d in manager.devices if isinstance(d, MouseDockPro))
    slots = dock_device.unpair_mouse(BASILISK_V3_PRO)
    assert slots[0]['empty'] is True
    assert _docked(manager) == []


def test_unpairing_falls_back_to_0xff(tmp_path):
    dock = _dock()
    dock.firmware_transaction_ids = {0xFF}
    manager, _ = _manager(tmp_path, dock)
    dock_device = next(d for d in manager.scan() if isinstance(d, MouseDockPro))
    dock_device.unpair_mouse(BASILISK_V3_PRO)
    unpairs = [r.transaction_id for r in dock.sent_reports if r.command_id == 0x42]
    assert unpairs[0] == 0x3F and unpairs[-1] == 0xFF
    assert dock.paired_pid is None


def test_while_pairing_the_listed_mouse_stays(tmp_path):
    manager, _ = _manager(tmp_path, _dock())
    (mouse,) = _docked(manager)
    dock_device = mouse.dock
    dock_device.pairing.set()
    try:
        assert _docked(manager) == [mouse]
    finally:
        dock_device.pairing.clear()


# -- the daemon --------------------------------------------------------------------

@pytest.fixture
def service(tmp_path):
    service = DaemonService(backend=build_demo_backend((dock_protocol.DOCK_PID,)),
                            persistence=Persistence(str(tmp_path / 'p.json')),
                            experimental=ExperimentalSettings(str(tmp_path / 'e.json')),
                            enable_effects=False, chroma_port=0)
    service.start()
    yield service
    service.stop()


def test_the_switch_is_off_until_turned_on_and_is_remembered(service, tmp_path):
    assert service.rpc_experimental_status() == {'mouse_dock_pro': False}
    assert [d['name'] for d in service.rpc_list_devices()] == ['Razer Mouse Dock Pro']
    status = service.rpc_experimental_set('mouse_dock_pro', True)
    assert status == {'mouse_dock_pro': True}
    names = sorted(d['name'] for d in service.rpc_list_devices())
    assert names == ['Razer Basilisk V3 Pro (Mouse Dock Pro)', 'Razer Mouse Dock Pro']
    assert ExperimentalSettings(str(tmp_path / 'e.json')).enabled('mouse_dock_pro')


def test_pairing_over_rpc_lists_and_unlists_the_mouse_at_once(service):
    service.rpc_experimental_set('mouse_dock_pro', True)
    dock = next(d['serial'] for d in service.rpc_list_devices()
                if d['name'] == 'Razer Mouse Dock Pro')
    service.rpc_call(dock, 'unpair_mouse', [BASILISK_V3_PRO])
    assert len(service.rpc_list_devices()) == 1
    service.rpc_call(dock, 'pair_mouse', [BASILISK_V3_PRO])
    assert len(service.rpc_list_devices()) == 2


def test_an_unknown_experiment_is_refused(service):
    with pytest.raises(RpcError):
        service.rpc_experimental_set('warp_drive', True)


def test_the_dock_slots_and_8000_hz_over_rpc(service):
    service.rpc_experimental_set('mouse_dock_pro', True)
    rows = {d['name']: d['serial'] for d in service.rpc_list_devices()}
    slots = service.rpc_call(rows['Razer Mouse Dock Pro'], 'get_dock_slots')
    assert slots[0]['pid'] == BASILISK_V3_PRO and slots[0]['supported'] is True
    mouse = rows['Razer Basilisk V3 Pro (Mouse Dock Pro)']
    service.rpc_call(mouse, 'set_poll_rate', [8000])
    assert service.rpc_call(mouse, 'get_poll_rate') == 8000
