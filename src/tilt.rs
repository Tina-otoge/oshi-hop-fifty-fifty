//! TILT steering (DESIGN §13.2). Android reads the NDK sensor queue (the fused gravity
//! sensor, else the raw accelerometer); other targets report no sensor.

/// Sideways tilt (m/s² along the screen's x axis) that steers at full speed with
/// sensitivity 1.0: about 24 degrees.
const FULL_TILT: f32 = 4.0;
/// Tilt below this reads as level, so a hand-held phone does not drift.
const DEAD_ZONE: f32 = 0.35;

/// Steering in -1..1 from the sensor's x reading. Android's x axis points to the right
/// edge, which reads negative while that edge is lowered, so negative x steers right.
pub fn steer_from_accel(ax: f32, sensitivity: f32) -> f32 {
    let lean = -ax;
    let past_dead_zone = (lean.abs() - DEAD_ZONE).max(0.0);
    (lean.signum() * past_dead_zone * sensitivity / (FULL_TILT - DEAD_ZONE)).clamp(-1.0, 1.0)
}

/// True when the device has a usable tilt sensor.
pub fn available() -> bool {
    platform::available()
}

/// Current steering from the tilt sensor, switching it on if needed. `None` until the
/// first reading arrives, or without a sensor.
pub fn steer(sensitivity: f32) -> Option<f32> {
    platform::read_x().map(|ax| steer_from_accel(ax, sensitivity))
}

/// Switch the sensor off (pause, game over) to save battery; `steer` turns it back on.
pub fn stop() {
    platform::stop();
}

#[cfg(target_os = "android")]
mod platform {
    use std::cell::RefCell;

    use macroquad::miniquad::native::android::ndk_sys as sys;

    /// Requested delivery interval, one reading per 60 Hz frame.
    const EVENT_US: i32 = 16_667;
    /// Low-pass weight of each new reading; hand jitter and steps show up in raw x.
    const SMOOTHING: f32 = 0.3;

    struct Sensor {
        queue: *mut sys::ASensorEventQueue,
        sensor: *const sys::ASensor,
        enabled: bool,
        x: Option<f32>,
    }

    thread_local! {
        /// `None` until the first call opens it; `Some(None)` on a device without one.
        static SENSOR: RefCell<Option<Option<Sensor>>> = const { RefCell::new(None) };
    }

    fn open() -> Option<Sensor> {
        // SAFETY: plain NDK calls on the game thread; every pointer is null-checked
        // before use and the queue lives for the rest of the process.
        unsafe {
            let manager = sys::ASensorManager_getInstance();
            if manager.is_null() {
                return None;
            }
            let mut sensor =
                sys::ASensorManager_getDefaultSensor(manager, sys::ASENSOR_TYPE_GRAVITY as _);
            if sensor.is_null() {
                sensor = sys::ASensorManager_getDefaultSensor(
                    manager,
                    sys::ASENSOR_TYPE_ACCELEROMETER as _,
                );
            }
            if sensor.is_null() {
                return None;
            }
            let looper = sys::ALooper_prepare(sys::ALOOPER_PREPARE_ALLOW_NON_CALLBACKS as _);
            if looper.is_null() {
                return None;
            }
            let queue = sys::ASensorManager_createEventQueue(
                manager,
                looper,
                1,
                None,
                std::ptr::null_mut(),
            );
            if queue.is_null() {
                return None;
            }
            Some(Sensor {
                queue,
                sensor,
                enabled: false,
                x: None,
            })
        }
    }

    fn with<R>(f: impl FnOnce(&mut Sensor) -> R) -> Option<R> {
        SENSOR.with(|cell| {
            let mut slot = cell.borrow_mut();
            slot.get_or_insert_with(open).as_mut().map(f)
        })
    }

    pub fn available() -> bool {
        with(|_| ()).is_some()
    }

    pub fn read_x() -> Option<f32> {
        with(|s| {
            // SAFETY: queue and sensor come from `open` and stay valid; the event buffer
            // is plain data the NDK fills in up to the returned count.
            unsafe {
                if !s.enabled {
                    sys::ASensorEventQueue_enableSensor(s.queue, s.sensor);
                    sys::ASensorEventQueue_setEventRate(s.queue, s.sensor, EVENT_US);
                    s.enabled = true;
                }
                let mut events: [sys::ASensorEvent; 8] = std::mem::zeroed();
                loop {
                    let n = sys::ASensorEventQueue_getEvents(
                        s.queue,
                        events.as_mut_ptr(),
                        events.len() as _,
                    );
                    if n <= 0 {
                        break;
                    }
                    for e in &events[..n as usize] {
                        let x = e.__bindgen_anon_1.__bindgen_anon_1.data[0];
                        s.x = Some(s.x.map_or(x, |old| old + (x - old) * SMOOTHING));
                    }
                }
            }
            s.x
        })
        .flatten()
    }

    pub fn stop() {
        with(|s| {
            if s.enabled {
                // SAFETY: as in `read_x`.
                unsafe {
                    sys::ASensorEventQueue_disableSensor(s.queue, s.sensor);
                }
                s.enabled = false;
                s.x = None;
            }
        });
    }
}

#[cfg(not(target_os = "android"))]
mod platform {
    pub fn available() -> bool {
        false
    }

    pub fn read_x() -> Option<f32> {
        None
    }

    pub fn stop() {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tilt_steers_toward_the_lowered_edge_with_a_dead_zone() {
        assert_eq!(steer_from_accel(0.0, 1.0), 0.0);
        assert_eq!(steer_from_accel(0.2, 1.0), 0.0);
        assert!(
            steer_from_accel(-2.0, 1.0) > 0.3,
            "right edge down steers right"
        );
        assert!(steer_from_accel(2.0, 1.0) < -0.3);
        assert_eq!(steer_from_accel(-FULL_TILT, 1.0), 1.0);
        assert_eq!(steer_from_accel(9.8, 1.0), -1.0);
        assert!(steer_from_accel(-2.0, 1.6) > steer_from_accel(-2.0, 0.6));
    }
}
