//! Red: proxy HTTPS para la sincronización y actualizaciones desde GitHub Releases.

use crate::AppEvent;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::PathBuf,
    time::Duration,
};
use tao::event_loop::EventLoopProxy;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

const UA: &str = concat!("Cristal/", env!("CARGO_PKG_VERSION"));

fn agent(timeout: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(timeout)))
        .user_agent(UA)
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                // Certificados de Windows (los mismos que usa el navegador).
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}

/// "owner/repo" a partir del campo `repository` de Cargo.toml.
pub fn repo_slug() -> String {
    env!("CARGO_PKG_REPOSITORY")
        .trim_end_matches('/')
        .trim_end_matches(".git")
        .trim_start_matches("https://github.com/")
        .to_string()
}

/// Petición HTTPS pedida por la interfaz: {m, url, h:{...}, b}. Devuelve {s, b} o {e}.
pub fn http(v: &Value) -> Value {
    let url = v["url"].as_str().unwrap_or("");
    if !url.starts_with("https://") {
        return json!({"e": "Solo se permiten direcciones https"});
    }
    let a = agent(30);
    let headers: Vec<(String, String)> = v["h"]
        .as_object()
        .map(|o| {
            o.iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                .collect()
        })
        .unwrap_or_default();
    let body = v["b"].as_str().map(|s| s.to_string());
    let method = v["m"].as_str().unwrap_or("GET").to_uppercase();
    let result = match method.as_str() {
        "GET" | "DELETE" => {
            let mut r = if method == "GET" { a.get(url) } else { a.delete(url) };
            for (k, val) in &headers {
                r = r.header(k.as_str(), val.as_str());
            }
            r.call()
        }
        _ => {
            let mut r = match method.as_str() {
                "PATCH" => a.patch(url),
                "PUT" => a.put(url),
                _ => a.post(url),
            };
            for (k, val) in &headers {
                r = r.header(k.as_str(), val.as_str());
            }
            r.send(body.unwrap_or_default().as_str())
        }
    };
    match result {
        Ok(mut res) => {
            let s = res.status().as_u16();
            let b = res.body_mut().read_to_string().unwrap_or_default();
            json!({"s": s, "b": b})
        }
        Err(e) => json!({"e": format!("Sin conexión con el servidor ({e})")}),
    }
}

fn parse_ver(s: &str) -> (u64, u64, u64) {
    let mut it = s
        .trim_start_matches(['v', 'V'])
        .split(['.', '-', '+'])
        .map(|x| x.parse::<u64>().unwrap_or(0));
    (it.next().unwrap_or(0), it.next().unwrap_or(0), it.next().unwrap_or(0))
}

/// Consulta la última release de GitHub y dice si es más nueva.
pub fn check_update() -> Value {
    let slug = repo_slug();
    if slug.is_empty() || !slug.contains('/') {
        return json!({"e": "Esta copia no tiene repositorio de actualizaciones configurado"});
    }
    let url = format!("https://api.github.com/repos/{slug}/releases/latest");
    let res = agent(20)
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .call();
    let mut res = match res {
        Ok(r) => r,
        Err(e) => return json!({"e": format!("Sin conexión ({e})")}),
    };
    let status = res.status().as_u16();
    if status == 404 {
        return json!({"current": env!("CARGO_PKG_VERSION"), "available": false, "none": true});
    }
    if status != 200 {
        return json!({"e": format!("GitHub respondió {status}")});
    }
    let j: Value = match res.body_mut().read_to_string().ok().and_then(|s| serde_json::from_str(&s).ok()) {
        Some(j) => j,
        None => return json!({"e": "Respuesta de GitHub no válida"}),
    };
    let tag = j["tag_name"].as_str().unwrap_or("");
    let asset = j["assets"].as_array().and_then(|a| {
        a.iter().find(|x| {
            x["name"].as_str().map(|n| n.to_lowercase().ends_with(".exe")).unwrap_or(false)
        })
    });
    let newer = parse_ver(tag) > parse_ver(env!("CARGO_PKG_VERSION"));
    json!({
        "current": env!("CARGO_PKG_VERSION"),
        "latest": tag.trim_start_matches(['v', 'V']),
        "available": newer && asset.is_some(),
        "notes": j["body"].as_str().unwrap_or(""),
        "page": j["html_url"].as_str().unwrap_or(""),
        "url": asset.and_then(|a| a["browser_download_url"].as_str()).unwrap_or(""),
        "size": asset.and_then(|a| a["size"].as_u64()).unwrap_or(0),
        "digest": asset.and_then(|a| a["digest"].as_str()).unwrap_or(""),
    })
}

fn exe_path() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|e| e.to_string())
}

/// Borra el ejecutable antiguo que deja una actualización.
pub fn cleanup_old_exe() {
    if let Ok(p) = exe_path() {
        let _ = fs::remove_file(p.with_extension("exe.old"));
        let _ = fs::remove_file(p.with_extension("exe.new"));
    }
}

/// Descarga la nueva versión, comprueba su SHA-256 si GitHub lo da,
/// reemplaza el .exe en uso y abre la nueva versión.
pub fn install_update(url: &str, digest: &str, proxy: &EventLoopProxy<AppEvent>) -> Result<(), String> {
    let prefix = format!("https://github.com/{}/releases/download/", repo_slug());
    if !url.starts_with(&prefix) {
        return Err("La descarga no viene del repositorio de Cristal".into());
    }
    let exe = exe_path()?;
    let new_path = exe.with_extension("exe.new");
    let old_path = exe.with_extension("exe.old");

    let mut res = agent(600).get(url).call().map_err(|e| format!("No se pudo descargar: {e}"))?;
    if res.status().as_u16() != 200 {
        return Err(format!("La descarga respondió {}", res.status().as_u16()));
    }
    let total: u64 = res
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let mut reader = res.body_mut().as_reader();
    let mut file = fs::File::create(&new_path).map_err(|e| format!("No se pudo escribir: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut done: u64 = 0;
    let mut last_pct = u64::MAX;
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("Descarga interrumpida: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        hasher.update(&buf[..n]);
        done += n as u64;
        let pct = if total > 0 { done * 100 / total } else { 0 };
        if pct != last_pct {
            last_pct = pct;
            let _ = proxy.send_event(AppEvent::Js(format!(
                "window.__updProg&&__updProg({done},{total})"
            )));
        }
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);

    let hex: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if let Some(expected) = digest.strip_prefix("sha256:") {
        if !expected.eq_ignore_ascii_case(&hex) {
            let _ = fs::remove_file(&new_path);
            return Err("La descarga está dañada (la suma SHA-256 no coincide)".into());
        }
    }
    if done < 100_000 {
        let _ = fs::remove_file(&new_path);
        return Err("El archivo descargado no parece una versión de Cristal".into());
    }

    let _ = fs::remove_file(&old_path);
    fs::rename(&exe, &old_path).map_err(|e| format!("No se pudo reemplazar la app: {e}"))?;
    if let Err(e) = fs::rename(&new_path, &exe) {
        let _ = fs::rename(&old_path, &exe);
        return Err(format!("No se pudo instalar: {e}"));
    }
    std::process::Command::new(&exe)
        .spawn()
        .map_err(|e| format!("Instalada, pero no se pudo abrir: {e}"))?;
    Ok(())
}
