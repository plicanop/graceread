use super::{
    Result,
    layer::{self, Layer},
};
use gtk::{gdk, glib, prelude::*};
use std::borrow::Cow;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use webkit2gtk::{
    PermissionRequestExt, SettingsExt, UserMediaPermissionRequest, UserMediaPermissionRequestExt,
    WebViewExt,
};
use wry::{WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix};

const URL: &str = "t03://localhost/";
type Message = (&'static str, String);

struct View {
    window: gtk::Window,
    web: wry::WebView,
}

impl View {
    fn new(
        name: &'static str,
        layer: Option<&Layer>,
        tx: UnboundedSender<Message>,
    ) -> Result<Self> {
        let (width, height) = match name {
            "Overlay" => (680, 68),
            "Pin" => (260, 60),
            _ => (440, 240),
        };
        let window = gtk::Window::builder()
            .title(format!("GraceRead T03 · {name}"))
            .visible(false)
            .default_width(width)
            .default_height(height)
            .decorated(layer.is_none())
            .build();
        if let Some(shell) = layer {
            window.set_size_request(width, height);
            shell.prepare(&window, name == "Pin", if name == "Pin" { 210 } else { 18 });
            window.set_app_paintable(true);
            window.set_visual(
                WidgetExt::screen(&window)
                    .and_then(|s| s.rgba_visual())
                    .as_ref(),
            );
            window.connect_size_allocate(move |w, rect| {
                let (width, height) = (rect.width(), rect.height());
                if width >= height && height > 1 {
                    w.input_shape_combine_region(Some(&layer::pill(width, height)));
                    println!("{name} shape={width}x{height}");
                }
            });
        }
        window.connect_is_active_notify(move |w| println!("{name} active={}", w.is_active()));
        window.connect_window_state_event(move |_, event| {
            println!("{name} state={:?}", event.new_window_state());
            glib::Propagation::Proceed
        });
        window.connect_delete_event(|_, _| {
            gtk::main_quit();
            glib::Propagation::Stop
        });
        let html = include_str!("probe.html")
            .replace(
                "/* TOKENS */",
                include_str!("../../../src/styles/tokens.css"),
            )
            .replace("SURFACE", name);
        let web = WebViewBuilder::new()
            .with_incognito(true)
            .with_transparent(layer.is_some())
            .with_custom_protocol("t03".into(), move |_, _| {
                wry::http::Response::builder()
                    .header("Content-Type", "text/html; charset=utf-8")
                    .body(Cow::Owned(html.as_bytes().to_vec()))
                    .unwrap()
            })
            .with_navigation_handler(|url| url == URL)
            .with_url(URL)
            .with_ipc_handler(move |request| {
                let _ = tx.send((name, request.into_body()));
            })
            .build_gtk(&window)?;
        Ok(Self { window, web })
    }

    fn render(&self, count: u32) -> Result<()> {
        self.web.evaluate_script(&format!("render({count})"))?;
        Ok(())
    }

    fn material(&self, on: bool) -> Result<bool> {
        let glass = layer::blur(&self.window, on);
        self.web.evaluate_script(&format!("frost({glass})"))?;
        Ok(glass)
    }
}

fn permission_for(url: Option<&str>, audio: bool, video: bool) -> bool {
    url == Some(URL) && audio && !video
}

#[test]
fn permission_is_local_and_audio_only() {
    assert!(permission_for(Some(URL), true, false));
    assert!(!permission_for(
        Some("t03://localhost.invalid/"),
        true,
        false
    ));
    assert!(!permission_for(Some(URL), true, true));
    assert!(!permission_for(None, true, false));
    assert!(!permission_for(Some(URL), false, false));
}

pub fn native() -> Result<()> {
    gtk::init()?;
    let (tx, mut rx) = unbounded_channel();
    let view = View::new("Headphones", None, tx)?;
    view.window.show_all();
    glib::MainContext::default().spawn_local(async move {
        while let Some((_, msg)) = rx.recv().await {
            match msg.as_str() {
                "quit" => {
                    gtk::main_quit();
                    break;
                }
                "record" => {
                    let (send, done) = tokio::sync::oneshot::channel();
                    std::thread::spawn(move || {
                        let _ = send.send(super::audio::playback().map_err(|e| e.to_string()));
                    });
                    let result = tokio::select! {
                        result=done=>result,
                        _=rx.recv()=>{gtk::main_quit();break;}
                    };
                    println!("Local test {result:?}");
                    let status = if matches!(result, Ok(Ok(()))) {
                        "Finished"
                    } else {
                        "Device error"
                    };
                    let _ = view
                        .web
                        .evaluate_script(&format!("status.value='{status}'"));
                    if let Some((_, msg)) = rx.recv().await
                        && msg == "quit"
                    {
                        gtk::main_quit();
                    }
                    break;
                }
                _ => {}
            }
        }
    });
    gtk::main();
    Ok(())
}

pub fn media(wired: bool) -> Result<()> {
    gtk::init()?;
    let (tx, mut rx) = unbounded_channel();
    let view = View::new(if wired { "Wired" } else { "Default" }, None, tx)?;
    let wk = view.web.webview();
    let settings = WebViewExt::settings(&wk).ok_or("No WebKit settings")?;
    println!("default media-stream={}", settings.enables_media_stream());
    if wired {
        settings.set_enable_media_stream(true);
        let used = std::cell::Cell::new(false);
        wk.connect_permission_request(move |page, request| {
            let grant = request
                .downcast_ref::<UserMediaPermissionRequest>()
                .is_some_and(|media| {
                    permission_for(
                        page.uri().as_deref(),
                        media.is_for_audio_device(),
                        media.is_for_video_device(),
                    )
                })
                && !used.replace(true);
            println!("permission-request allow={grant}");
            if grant {
                request.allow()
            } else {
                request.deny()
            }
            true
        });
    }
    glib::MainContext::default().spawn_local(async move {
        while let Some((name, msg)) = rx.recv().await {
            println!("{name} {msg}");
            if msg == "quit" {
                gtk::main_quit();
                break;
            }
        }
    });
    view.window.show_all();
    gtk::main();
    Ok(())
}

pub fn overlay(compare: bool) -> Result<()> {
    gtk::init()?;
    let shell = match Layer::load() {
        Ok(api) => api,
        Err(e) => {
            eprintln!("Overlay unavailable, use ordinary window controls: {e}");
            return Ok(());
        }
    };
    let (tx, mut rx) = unbounded_channel();
    let desk = View::new("Desk", None, tx.clone())?;
    let overlay = View::new("Overlay", Some(&shell), tx.clone())?;
    let pin = View::new("Pin", Some(&shell), tx.clone())?;
    let mut count = 0u32;
    let mut wide = false;
    let mut right = false;
    let mut glass = false;
    let control = gtk::Window::builder()
        .title("T03 GTK")
        .decorated(false)
        .visible(false)
        .build();
    if compare {
        control.set_size_request(680, 68);
        shell.prepare(&control, false, 110);
        control.add(&gtk::Label::new(Some("Native GTK · 680 × 68")));
        let tx = tx.clone();
        glib::timeout_add_local_once(std::time::Duration::from_secs(2), move || {
            let _ = tx.send(("Desk", "minimise".into()));
        });
    }
    desk.window.show_all();
    glib::MainContext::default().spawn_local(async move {
        while let Some((name, msg)) = rx.recv().await {
            let minimized = desk
                .window
                .window()
                .is_some_and(|w| w.state().contains(gdk::WindowState::ICONIFIED));
            println!("{name} {msg} desk-minimised={minimized}");
            let result: Result<()> = (|| {
                match msg.as_str() {
                    "ready" | "add" => {
                        if msg == "add" {
                            count += 1
                        }
                        desk.render(count)?;
                        overlay.render(count)?;
                        pin.render(count)?;
                    }
                    "minimise" => {
                        desk.window.iconify();
                        overlay.window.show_all();
                        if compare {
                            control.show_all();
                            overlay.web.evaluate_script(
                                "material.disabled=true;material.textContent='Solid'",
                            )?;
                            let tx = tx.clone();
                            glib::timeout_add_local_once(
                                std::time::Duration::from_secs(1),
                                move || {
                                    let _ = tx.send(("Overlay", "add".into()));
                                },
                            );
                        } else {
                            glass = overlay.material(true)?;
                        }
                    }
                    "keys" => shell.keyboard(&overlay.window, true),
                    "resize" => {
                        wide = !wide;
                        overlay
                            .window
                            .set_size_request(if wide { 840 } else { 680 }, 68);
                        overlay.window.resize(1, 1);
                        if glass {
                            let tx = tx.clone();
                            glib::timeout_add_local_once(
                                std::time::Duration::from_millis(250),
                                move || {
                                    let _ = tx.send(("Overlay", "refresh".into()));
                                },
                            );
                        }
                    }
                    "refresh" if glass => glass = overlay.material(true)?,
                    "material" if !compare => glass = overlay.material(!glass)?,
                    "pin" => pin.window.show_all(),
                    "move" => {
                        right = !right;
                        shell.shift(&pin.window, right);
                    }
                    "unpin" => pin.window.hide(),
                    "dismiss" | "escape" | "quit" => {
                        if glass {
                            overlay.material(false)?;
                        }
                        pin.window.hide();
                        control.hide();
                        overlay.window.hide();
                        println!("Dismissed both surfaces");
                        gtk::main_quit();
                    }
                    _ => {}
                }
                Ok(())
            })();
            if let Err(e) = result {
                eprintln!("Surface error: {e}");
            }
        }
    });
    gtk::main();
    Ok(())
}
