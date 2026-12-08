// Sends alerts for readings above a threshold; the notifier only has Net.
use argot_std::prelude::*;

struct Reading {
    sensor: String,
    value: i32,
}

fn alert_text(r: &Reading, limit: i32) -> Option<String> {
    if r.value > limit {
        Some(format!("ALERT {} = {} (limit {})", r.sensor, r.value, limit))
    } else {
        None
    }
}

fn notify(net: &Net, readings: &[Reading], limit: i32) -> usize {
    let mut sent = 0;
    for r in readings {
        if let Some(msg) = alert_text(r, limit) {
            if net.send("pager.internal", msg.as_bytes()).is_ok() {
                sent += 1;
            }
        }
    }
    sent
}

fn main() {
    let root = root();
    let readings = vec![
        Reading { sensor: String::from("boiler"), value: 97 },
        Reading { sensor: String::from("attic"), value: 31 },
        Reading { sensor: String::from("kiln"), value: 840 },
    ];
    let sent = notify(&root.net, &readings, 90);
    root.console.println(&format!("{} alerts sent", sent));
}
