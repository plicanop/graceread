use super::Result;
use glib::{
    Variant,
    variant::{ObjectPath, ToVariant},
};
use gtk::{gio, glib};
use std::{cell::RefCell, collections::HashMap, io::Read, time::Duration};

type Options = HashMap<String, Variant>;
const DESKTOP: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const SHORTCUTS: &str = "org.freedesktop.portal.GlobalShortcuts";
const ACTION: &str = "graceread-t03";

struct Portal(gio::DBusConnection);
impl Portal {
    fn call(&self, path: &str, interface: &str, method: &str, args: &Variant) -> Result<Variant> {
        Ok(self.0.call_sync(
            Some(DESKTOP),
            path,
            interface,
            method,
            Some(args),
            None,
            gio::DBusCallFlags::NONE,
            5000,
            gio::Cancellable::NONE,
        )?)
    }

    fn request(
        &self,
        interface: &str,
        method: &str,
        args: impl FnOnce(Options) -> Variant,
    ) -> Result<Options> {
        let token = format!("gr{}", glib::uuid_string_random().replace('-', ""));
        let sender = self.0.unique_name().ok_or("No D-Bus name")?;
        let path = format!("{PATH}/request/{}/{token}", sender[1..].replace('.', "_"));
        let (tx, rx) = tokio::sync::oneshot::channel();
        let tx = RefCell::new(Some(tx));
        let _sub = self.0.subscribe_to_signal(
            Some(DESKTOP),
            Some("org.freedesktop.portal.Request"),
            Some("Response"),
            Some(&path),
            None,
            gio::DBusSignalFlags::NONE,
            move |signal| {
                if let Some(sender) = tx.take() {
                    let _ = sender.send(signal.parameters.clone());
                }
            },
        );
        let args = args(Options::from([("handle_token".into(), token.to_variant())]));
        let handle = self.call(PATH, interface, method, &args)?;
        if handle.child_value(0).str() != Some(&path) {
            return Err("Unexpected request handle".into());
        }
        let result = glib::MainContext::default()
            .block_on(async { glib::future_with_timeout(Duration::from_secs(300), rx).await });
        let Ok(reply) = result else {
            self.call(
                &path,
                "org.freedesktop.portal.Request",
                "Close",
                &().to_variant(),
            )?;
            return Err("Portal response timed out".into());
        };
        let (code, values) = reply?.get::<(u32, Options)>().ok_or("Invalid response")?;
        println!("{method} response={code}");
        if code != 0 {
            return Err(format!("{method} cancelled or refused ({code})").into());
        }
        Ok(values)
    }

    fn shortcuts(&self, session: &ObjectPath) -> Result<()> {
        let expected = session.clone();
        let _events = self.0.subscribe_to_signal(
            Some(DESKTOP),
            Some(SHORTCUTS),
            None,
            Some(PATH),
            None,
            gio::DBusSignalFlags::NONE,
            move |signal| {
                let params = signal.parameters;
                if params.child_value(0).str() != Some(expected.as_str()) {
                    return;
                }
                match signal.signal_name {
                    "Activated" | "Deactivated" if params.child_value(1).str() == Some(ACTION) => {
                        println!("{} t={}", signal.signal_name, params.child_get::<u64>(2))
                    }
                    "ShortcutsChanged" => describe("ShortcutsChanged", &params.child_value(1)),
                    _ => {}
                }
            },
        );
        let data = self.request(SHORTCUTS, "BindShortcuts", |options| {
            let properties = Options::from([
                (
                    "description".into(),
                    "GraceRead T03 overlay test".to_variant(),
                ),
                ("preferred_trigger".into(), "CTRL+ALT+SHIFT+g".to_variant()),
            ]);
            (session, vec![(ACTION, properties)], "", options).to_variant()
        })?;
        describe("Bound", data.get("shortcuts").ok_or("Missing bindings")?);
        println!("Commands: configure, list, capture, quit");
        let context = glib::MainContext::default();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for line in std::io::stdin().lines().map_while(std::result::Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        loop {
            while context.pending() {
                context.iteration(false);
            }
            match rx.recv_timeout(Duration::from_millis(40)) {
                Ok(cmd) if cmd == "configure" => {
                    self.call(
                        PATH,
                        SHORTCUTS,
                        "ConfigureShortcuts",
                        &(session, "", Options::new()).to_variant(),
                    )?;
                }
                Ok(cmd) if cmd == "list" => {
                    let data = self.request(SHORTCUTS, "ListShortcuts", |options| {
                        (session, options).to_variant()
                    })?;
                    describe("List", data.get("shortcuts").ok_or("Missing list")?);
                }
                Ok(cmd) if cmd == "capture" => {
                    if let Err(e) = capture(self) {
                        eprintln!("{e}");
                    }
                }
                Ok(cmd) if cmd == "quit" => break,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                _ => {}
            }
        }
        Ok(())
    }
}

fn describe(event: &str, items: &Variant) {
    let entries = items.get::<Vec<(String, Options)>>().unwrap_or_default();
    let trigger = entries
        .iter()
        .find(|(id, _)| id == ACTION)
        .and_then(|(_, fields)| fields.get("trigger_description"))
        .and_then(Variant::str);
    println!("{event} trigger={trigger:?}");
}

fn dimensions(png: &[u8; 24]) -> Result<(u32, u32)> {
    if !png.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR") {
        return Err("Expected PNG".into());
    }
    Ok((
        u32::from_be_bytes(png[16..20].try_into()?),
        u32::from_be_bytes(png[20..24].try_into()?),
    ))
}

fn capture(bus: &Portal) -> Result<()> {
    let data = bus.request(
        "org.freedesktop.portal.Screenshot",
        "Screenshot",
        |mut options| {
            options.insert("interactive".into(), true.to_variant());
            ("", options).to_variant()
        },
    )?;
    let uri = data
        .get("uri")
        .and_then(Variant::str)
        .ok_or("Missing URI")?;
    let (path, host) = glib::filename_from_uri(uri).map_err(|_| "Expected local file")?;
    if host.is_some() {
        return Err("Remote screenshot refused".into());
    }
    let mut header = [0; 24];
    let mut file = std::fs::File::open(&path)?;
    file.read_exact(&mut header)?;
    println!("PNG dimensions={:?}", dimensions(&header)?);
    // KDE can return a normal file in Pictures. A portal URI grants no deletion authority.
    println!("Portal file left in place. Check for a new screenshot after this test.");
    Ok(())
}

pub fn run(mode: &str) -> Result<()> {
    let bus = Portal(gio::bus_get_sync(
        gio::BusType::Session,
        gio::Cancellable::NONE,
    )?);
    bus.call(
        PATH,
        "org.freedesktop.host.portal.Registry",
        "Register",
        &("com.graceread.T03", Options::new()).to_variant(),
    )?;
    if mode == "capture" {
        return capture(&bus);
    }
    let data = bus.request(SHORTCUTS, "CreateSession", |mut options| {
        options.insert(
            "session_handle_token".into(),
            options["handle_token"].clone(),
        );
        (options,).to_variant()
    })?;
    let session = ObjectPath::try_from(
        data.get("session_handle")
            .and_then(Variant::str)
            .ok_or("Missing session")?,
    )?;
    let result = bus.shortcuts(&session);
    bus.call(
        session.as_str(),
        "org.freedesktop.portal.Session",
        "Close",
        &().to_variant(),
    )?;
    println!("Closed shortcut session");
    result
}

#[test]
fn reads_pixels_only_from_png_header() {
    assert!(dimensions(&[0; 24]).is_err());
    let header = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x06\x90\0\0\x04\x1a";
    assert_eq!(dimensions(header).unwrap(), (1680, 1050));
}
