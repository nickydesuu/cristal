#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod icon;
mod net;

use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};
use tao::{
    dpi::{LogicalSize, PhysicalPosition},
    event::{Event, StartCause, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Icon, ResizeDirection, UserAttentionType, Window, WindowBuilder},
};
#[cfg(windows)]
use tao::platform::windows::WindowBuilderExtWindows;
use wry::WebViewBuilder;

const HTML: &str = include_str!("../ui/index.html");

pub enum AppEvent {
    Ipc(String),
    /// JavaScript que hay que ejecutar en la vista (desde otros hilos).
    Js(String),
    Exit,
}

fn data_dir() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("Cristal")
}

fn data_file() -> PathBuf {
    data_dir().join("datos.json")
}

fn load_data() -> Value {
    fs::read_to_string(data_file())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null)
}

/// Escritura atómica: primero a .tmp y luego se reemplaza el archivo.
fn save_data(v: &Value) -> std::io::Result<()> {
    fs::create_dir_all(data_dir())?;
    let tmp = data_dir().join("datos.json.tmp");
    fs::write(&tmp, serde_json::to_vec(v).map_err(std::io::Error::other)?)?;
    fs::rename(&tmp, data_file())
}

fn apply_material(w: &Window, m: &str) {
    #[cfg(windows)]
    {
        let _ = window_vibrancy::clear_acrylic(w);
        let _ = window_vibrancy::clear_mica(w);
        let _ = window_vibrancy::clear_blur(w);
        match m {
            "none" => {}
            "mica" => {
                let _ = window_vibrancy::apply_mica(w, Some(true));
            }
            _ => {
                if window_vibrancy::apply_acrylic(w, Some((10, 14, 38, 90))).is_err() {
                    let _ = window_vibrancy::apply_blur(w, Some((10, 14, 38, 90)));
                }
            }
        }
    }
    #[cfg(not(windows))]
    let _ = (w, m);
}

fn resize_dir(d: &str) -> Option<ResizeDirection> {
    Some(match d {
        "n" => ResizeDirection::North,
        "s" => ResizeDirection::South,
        "e" => ResizeDirection::East,
        "w" => ResizeDirection::West,
        "ne" => ResizeDirection::NorthEast,
        "nw" => ResizeDirection::NorthWest,
        "se" => ResizeDirection::SouthEast,
        "sw" => ResizeDirection::SouthWest,
        _ => return None,
    })
}

fn spawn_js(proxy: &EventLoopProxy<AppEvent>, f: impl FnOnce(&EventLoopProxy<AppEvent>) + Send + 'static) {
    let p = proxy.clone();
    std::thread::spawn(move || f(&p));
}

fn main() {
    net::cleanup_old_exe();
    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let ipc_proxy = event_loop.create_proxy();
    let proxy = event_loop.create_proxy();
    let data = load_data();

    let monitor = event_loop.primary_monitor();
    let (w, h) = monitor
        .as_ref()
        .map(|m| {
            let s = m.size().to_logical::<f64>(m.scale_factor());
            ((s.width * 0.86).min(1720.0), (s.height * 0.86).min(1080.0))
        })
        .unwrap_or((1400.0, 880.0));

    let icon = Icon::from_rgba(icon::icon_rgba(64), 64, 64).ok();
    let builder = WindowBuilder::new()
        .with_title("Cristal")
        .with_inner_size(LogicalSize::new(w, h))
        .with_min_inner_size(LogicalSize::new(900.0, 600.0))
        .with_decorations(false)
        .with_transparent(true)
        .with_visible(false)
        .with_window_icon(icon);
    #[cfg(windows)]
    let builder = builder.with_undecorated_shadow(true);
    let window = builder.build(&event_loop).expect("no se pudo crear la ventana");

    if let Some(m) = monitor {
        let ms = m.size();
        let ws = window.outer_size();
        let p = m.position();
        window.set_outer_position(PhysicalPosition::new(
            p.x + (ms.width as i32 - ws.width as i32) / 2,
            p.y + (ms.height as i32 - ws.height as i32) / 2,
        ));
    }

    let material = data["theme"]["mat"].as_str().unwrap_or("acrylic").to_string();
    apply_material(&window, &material);

    let init = format!(
        "window.__CRISTAL__={{desktop:true,version:{},repo:{},sbUrl:{},sbKey:{},dataPath:{},data:{}}};",
        json!(env!("CARGO_PKG_VERSION")),
        json!(net::repo_slug()),
        json!(option_env!("CRISTAL_SUPABASE_URL").unwrap_or("")),
        json!(option_env!("CRISTAL_SUPABASE_KEY").unwrap_or("")),
        json!(data_file().display().to_string()),
        data
    );

    let webview = WebViewBuilder::new()
        .with_transparent(true)
        .with_background_color((0, 0, 0, 0))
        .with_initialization_script(init)
        .with_html(HTML)
        .with_devtools(cfg!(debug_assertions))
        .with_ipc_handler(move |req| {
            let _ = ipc_proxy.send_event(AppEvent::Ipc(req.body().clone()));
        })
        .build(&window)
        .expect("no se pudo crear la vista web (¿está instalado WebView2?)");

    let deadline = Instant::now() + Duration::from_millis(2500);
    let mut shown = false;
    let mut was_max = false;

    event_loop.run(move |event, _, flow| {
        *flow = if shown { ControlFlow::Wait } else { ControlFlow::WaitUntil(deadline) };
        let toast = |msg: String| {
            let _ = webview.evaluate_script(&format!("window.__toast&&__toast({})", json!(msg)));
        };
        match event {
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) if !shown => {
                window.set_visible(true);
                shown = true;
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => *flow = ControlFlow::Exit,
            Event::WindowEvent { event: WindowEvent::Resized(_), .. } => {
                let m = window.is_maximized();
                if m != was_max {
                    was_max = m;
                    let _ = webview.evaluate_script(&format!("window.__win&&__win({m})"));
                }
            }
            Event::UserEvent(AppEvent::Exit) => *flow = ControlFlow::Exit,
            Event::UserEvent(AppEvent::Js(js)) => {
                let _ = webview.evaluate_script(&js);
            }
            Event::UserEvent(AppEvent::Ipc(body)) => {
                let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                match v["c"].as_str().unwrap_or("") {
                    "ready" => {
                        if !shown {
                            window.set_visible(true);
                            window.set_focus();
                            shown = true;
                        }
                    }
                    "save" => {
                        if let Err(e) = save_data(&v["d"]) {
                            toast(format!("No se pudo guardar: {e}"));
                        }
                    }
                    "drag" => {
                        let _ = window.drag_window();
                    }
                    "resize" => {
                        if let Some(d) = resize_dir(v["d"].as_str().unwrap_or("")) {
                            let _ = window.drag_resize_window(d);
                        }
                    }
                    "min" => window.set_minimized(true),
                    "max" => window.set_maximized(!window.is_maximized()),
                    "close" => *flow = ControlFlow::Exit,
                    "mat" => apply_material(&window, v["m"].as_str().unwrap_or("acrylic")),
                    "attention" => window.request_user_attention(Some(UserAttentionType::Informational)),
                    "folder" => {
                        let _ = fs::create_dir_all(data_dir());
                        let _ = std::process::Command::new("explorer").arg(data_dir()).spawn();
                    }
                    "open" => {
                        // Solo enlaces web, se abren en el navegador del sistema.
                        if let Some(u) = v["u"].as_str().filter(|u| u.starts_with("https://")) {
                            let _ = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", u]).spawn();
                        }
                    }
                    "backup" => {
                        let stamp: String = v["n"]
                            .as_str()
                            .unwrap_or("datos")
                            .chars()
                            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
                            .collect();
                        let dir = dirs::document_dir().unwrap_or_else(data_dir);
                        let path = dir.join(format!("Cristal-copia-{stamp}.json"));
                        let bytes = serde_json::to_vec_pretty(&v["d"]).unwrap_or_default();
                        match fs::write(&path, bytes) {
                            Ok(_) => toast(format!("Copia guardada en {}", path.display())),
                            Err(e) => toast(format!("No se pudo crear la copia: {e}")),
                        }
                    }
                    "http" => {
                        let req = v.clone();
                        spawn_js(&proxy, move |p| {
                            let res = net::http(&req);
                            let _ = p.send_event(AppEvent::Js(format!(
                                "window.__httpRes&&__httpRes({},{})",
                                json!(req["id"]),
                                res
                            )));
                        });
                    }
                    "upd-check" => {
                        spawn_js(&proxy, move |p| {
                            let res = net::check_update();
                            let _ = p.send_event(AppEvent::Js(format!("window.__upd&&__upd({res})")));
                        });
                    }
                    "upd-install" => {
                        let url = v["url"].as_str().unwrap_or("").to_string();
                        let digest = v["digest"].as_str().unwrap_or("").to_string();
                        spawn_js(&proxy, move |p| match net::install_update(&url, &digest, p) {
                            Ok(()) => {
                                let _ = p.send_event(AppEvent::Exit);
                            }
                            Err(e) => {
                                let _ = p.send_event(AppEvent::Js(format!(
                                    "window.__updErr&&__updErr({})",
                                    json!(e)
                                )));
                            }
                        });
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    });
}
