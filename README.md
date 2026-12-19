# Cristal · Calendario de escritorio

App de calendario para Windows hecha en Rust (`tao` + `wry`, los mismos componentes que usa Tauri), con ventana sin bordes y desenfoque acrílico nativo. Incluye agenda, tareas, notas, widgets, importación `.ics`, cuentas con sincronización entre PCs y actualizaciones automáticas.

## Descargar
Descarga `Cristal.exe` de la última [release](../../releases/latest). Es un único archivo portable (≈1,5 MB) que no necesita instalación; usa WebView2, que ya viene con Windows 10/11.
Como no está firmado, la primera vez Windows SmartScreen puede avisar: «Más información» → «Ejecutar de todas formas».

Los datos se guardan en `%APPDATA%\Cristal\datos.json`.

## Cuentas y sincronización (Supabase, gratis)
1. Crea una cuenta y un proyecto en [supabase.com](https://supabase.com) (plan Free).
2. En el proyecto: **SQL Editor → New query**, pega `supabase/schema.sql` y pulsa **Run**.
3. En **Project Settings → API Keys** copia la **URL del proyecto** y la **clave pública** (`anon` o `publishable`).
4. En Cristal: **Ajustes → Cuenta**, pega los dos datos y crea tu cuenta con correo y contraseña.

Opcional: en **Authentication → Sign In / Providers → Email** puedes desactivar *Confirm email* para no tener que confirmar el correo al registrarte.

Para que la app venga ya configurada, añade en GitHub (**Settings → Secrets and variables → Actions → Variables**) `CRISTAL_SUPABASE_URL` y `CRISTAL_SUPABASE_KEY`. La clave pública está pensada para ir dentro de la app: la tabla está protegida por reglas que solo dejan a cada cuenta ver sus propios datos.

**Qué se sincroniza:** eventos, tareas, notas, calendarios, perfil y colores. El tamaño, el zoom y el material de la ventana son de cada PC. Los cambios hechos en dos PCs a la vez se combinan elemento a elemento.

## Publicar una versión nueva
1. Sube el número en `Cargo.toml` (`version = "0.3.0"`).
2. Haz commit y crea la etiqueta: `git tag -a v0.3.0 -m "Novedades…"` y `git push --follow-tags`.
3. GitHub Actions compila `Cristal.exe` y crea la release. Las copias instaladas la detectan al abrirse (Ajustes → App y datos) y se actualizan con un clic, comprobando el SHA-256 de la descarga.

## Compilar
Requisitos: Rust (toolchain MSVC, fijado en `rust-toolchain.toml`) y Visual Studio Build Tools con C++.

```powershell
$env:CARGO_TARGET_DIR = "C:\cristal-target"   # ruta corta: evita el límite de 260 caracteres de Windows
cargo build --release
```

## Estructura
- `src/main.rs`: ventana, material acrílico/Mica, mover y redimensionar, guardado en disco, copias de seguridad.
- `src/net.rs`: peticiones HTTPS para la sincronización y descarga e instalación de actualizaciones.
- `src/icon.rs`: el icono, dibujado por código (ventana y .exe).
- `ui/index.html`: toda la interfaz.
- `supabase/schema.sql`: la tabla y sus reglas de seguridad.
- `.github/workflows/release.yml`: compila y publica las versiones.

Licencia MIT.
