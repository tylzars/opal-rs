//! Logs every change in the cameras on USB: state, speed, and on Windows the driver and whether Windows has started
//! it, with millisecond times. A boot hands the camera between three USB devices in seconds; this shows each step.

use std::time::Duration;

use nusb::MaybeFuture;

use crate::platform;

/// How often the cameras are listed.
const PERIOD: Duration = Duration::from_millis(100);

/// Starts the watcher for the life of the service.
pub fn start() {
    let _ = std::thread::Builder::new().name("usb-watch".into()).spawn(|| {
        let mut last = String::new();
        loop {
            let now = snapshot();
            if now != last {
                println!("{} usb: {now}", platform::log_time());
                last = now;
            }
            std::thread::sleep(PERIOD);
        }
    });
}

/// Every camera device, in one line.
fn snapshot() -> String {
    let Ok(list) = nusb::list_devices().wait() else {
        return "listing failed".into();
    };
    let mut parts: Vec<String> = list
        .filter(|d| d.vendor_id() == opal_xlink::VID)
        .map(|d| describe(&d))
        .collect();
    parts.sort();
    if parts.is_empty() {
        "no camera".into()
    } else {
        parts.join(" | ")
    }
}

fn describe(d: &nusb::DeviceInfo) -> String {
    let state = opal_xlink::State::from_pid(d.product_id()).map_or("other".to_owned(), |s| format!("{s:?}"));
    let speed = d.speed().map_or("-".to_owned(), |s| format!("{s:?}"));
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut text = format!("{:04x} {state} {speed}", d.product_id());
    #[cfg(windows)]
    {
        let id = d.instance_id().to_string_lossy();
        text.push_str(&format!(" {} {}", d.driver().unwrap_or("no-driver"), node_status(&id)));
        text.push_str(&format!(" [{id}]"));
    }
    text
}

/// Whether Windows has started the device's driver, and its problem code if any.
#[cfg(windows)]
fn node_status(instance_id: &str) -> String {
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
        CM_Get_DevNode_Status, CM_LOCATE_DEVNODE_NORMAL, CM_Locate_DevNodeW, CR_SUCCESS, DN_STARTED,
    };
    let wide: Vec<u16> = instance_id.encode_utf16().chain([0]).collect();
    let mut node = 0u32;
    if unsafe { CM_Locate_DevNodeW(&mut node, wide.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) } != CR_SUCCESS {
        return "not-located".into();
    }
    let (mut status, mut problem) = (0u32, 0u32);
    let r = unsafe { CM_Get_DevNode_Status(&mut status, &mut problem, node, 0) };
    if r != CR_SUCCESS {
        return format!("status-error-{r}");
    }
    match (status & DN_STARTED != 0, problem) {
        (true, _) => "started".into(),
        (false, 0) => "not-started".into(),
        (false, p) => format!("not-started-problem-{p}"),
    }
}
