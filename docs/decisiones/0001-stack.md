# 0001 · Stack

Fecha: 2026-12-11/12. Estado: aceptada.

- Núcleo Rust sin interfaz; escritorio gpui; móvil Compose Multiplatform + UniFFI.
- Medido (Windows 11, mismo prototipo de editor con 10 000 bloques): gpui ~70–76 MB; Compose Desktop
  ~365–384 MB; Tauri/WebView2 de 150 MB a ~1 GB. Latencia al teclear equivalente.
- Go, Tauri y Compose Desktop descartados para escritorio.
- Licencias permisivas únicamente (ver `deny.toml`).
