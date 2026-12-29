//! Keeps the screen on while a film plays. On Windows mpv does this through its
//! window; on Linux it has none, so the desktop is asked over D-Bus.

use std::sync::mpsc::{channel, Sender};
use zbus::blocking::Connection;

pub struct Awake {
    wishes: Sender<bool>,
    wanted: bool,
}

impl Awake {
    pub fn new() -> Self {
        let (wishes, coming) = channel::<bool>();
        // On a thread of its own: a desktop that answers late must not hold up the film.
        std::thread::spawn(move || {
            let mut kept: Option<(Connection, u32)> = None;
            for on in coming {
                if on && kept.is_none() {
                    kept = ask().inspect_err(|e| eprintln!("the desktop does not keep the screen on: {e}")).ok();
                } else if !on {
                    if let Some((desktop, cookie)) = kept.take() {
                        let _ = desktop.call_method(Some(NAME), PATH, Some(NAME), "UnInhibit", &(cookie,));
                    }
                }
            }
        });
        Awake { wishes, wanted: false }
    }

    pub fn set(&mut self, on: bool) {
        if std::mem::replace(&mut self.wanted, on) != on {
            let _ = self.wishes.send(on);
        }
    }
}

const NAME: &str = "org.freedesktop.ScreenSaver";
const PATH: &str = "/org/freedesktop/ScreenSaver";

/// The wish lasts as long as the connection, so it cannot outlive Binge.
fn ask() -> zbus::Result<(Connection, u32)> {
    let desktop = Connection::session()?;
    let cookie = desktop.call_method(Some(NAME), PATH, Some(NAME), "Inhibit", &("Binge", "Playing a video"))?.body().deserialize()?;
    Ok((desktop, cookie))
}
