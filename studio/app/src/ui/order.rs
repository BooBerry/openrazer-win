//! The order devices are listed in, on Home and in the navigation column: the
//! daemon's, until the user drags one to another place. Kept by key (as the
//! tray's names are), so a device keeps its place while it is away.

use crate::worker::Snapshot;

/// What a device being dragged carries: its place in the list as shown.
#[derive(Clone, Copy, Debug)]
pub struct Dragged(pub usize);

/// Put `snap.devices` in the order `order` gives; a device not in it goes
/// after those that are, in the daemon's order.
pub fn sort(snap: &mut Snapshot, order: &[String]) {
    if order.is_empty() {
        return;
    }
    let keys: Vec<String> = snap.devices.iter().map(|d| super::battery::key(snap, d)).collect();
    let place = |key: &String| order.iter().position(|k| k == key).unwrap_or(usize::MAX);
    let mut devices: Vec<_> = std::mem::take(&mut snap.devices).into_iter().zip(keys).collect();
    // Stable: devices with no place, and a mouse listed on both its cable and
    // its receiver, stay as the daemon has them.
    devices.sort_by_key(|(_, key)| place(key));
    snap.devices = devices.into_iter().map(|(device, _)| device).collect();
}

/// The order to keep once the device at `from` in `listed` (the keys as
/// shown) is dropped before the one at `to` (`listed.len()` for the end).
/// Devices not listed now keep their places among the rest.
pub fn moved(saved: &[String], listed: &[String], from: usize, to: usize) -> Vec<String> {
    let mut shown = listed.to_vec();
    if from < shown.len() && to <= shown.len() {
        let key = shown.remove(from);
        shown.insert(if to > from { to - 1 } else { to }, key);
    }
    let shown = unique(shown);
    let mut next = shown.iter();
    let mut order: Vec<String> = unique(saved.to_vec())
        .into_iter()
        .filter_map(|key| if shown.contains(&key) { next.next().cloned() } else { Some(key) })
        .collect();
    order.extend(next.cloned());
    order
}

fn unique(keys: Vec<String>) -> Vec<String> {
    let mut seen = Vec::new();
    for key in keys {
        if !seen.contains(&key) {
            seen.push(key);
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worker::Device;

    fn keys(list: &[&str]) -> Vec<String> {
        list.iter().map(|k| k.to_string()).collect()
    }

    #[test]
    fn a_device_dragged_down_lands_before_the_one_it_was_dropped_on() {
        assert_eq!(moved(&[], &keys(&["A", "B", "C", "D"]), 0, 3), keys(&["B", "C", "A", "D"]));
        assert_eq!(moved(&[], &keys(&["A", "B", "C", "D"]), 3, 0), keys(&["D", "A", "B", "C"]));
        assert_eq!(moved(&[], &keys(&["A", "B", "C"]), 0, 3), keys(&["B", "C", "A"]));
        // Dropped where it was: nothing moves.
        assert_eq!(moved(&[], &keys(&["A", "B"]), 0, 1), keys(&["A", "B"]));
    }

    #[test]
    fn a_device_that_is_away_keeps_its_place() {
        // X is unplugged; C is moved to the front of what is shown.
        let order = moved(&keys(&["A", "X", "B", "C"]), &keys(&["A", "B", "C"]), 2, 0);
        assert_eq!(order, keys(&["C", "X", "A", "B"]));
        // A new device goes after the rest.
        assert_eq!(moved(&keys(&["A", "B"]), &keys(&["A", "B", "N"]), 0, 2), keys(&["B", "A", "N"]));
    }

    #[test]
    fn a_mouse_on_cable_and_receiver_is_one_place() {
        assert_eq!(moved(&[], &keys(&["A", "M", "M", "B"]), 3, 0), keys(&["B", "A", "M"]));
    }

    #[test]
    fn the_list_follows_the_saved_order_and_new_devices_come_last() {
        let device = |serial: &str| Device { serial: serial.into(), ..Default::default() };
        let mut snap = Snapshot { devices: vec![device("A"), device("N"), device("B")], ..Default::default() };
        sort(&mut snap, &keys(&["B", "X", "A"]));
        let serials: Vec<&str> = snap.devices.iter().map(|d| d.serial.as_str()).collect();
        assert_eq!(serials, ["B", "A", "N"]);
    }
}
