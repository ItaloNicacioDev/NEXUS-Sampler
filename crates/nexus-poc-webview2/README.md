# nexus-poc-webview2 — Prova de conceito: hospedagem WebView2 em HWND (Windows)

Este crate é uma POC ISOLADA. Não modifica o VST3 nem o desktop app existentes.
Objetivo: validar que WebView2 pode ser hospedado em um HWND Win32 a partir do Rust,
carregando um HTML estático e fazendo comunicação bidirecional Rust <-> JS.
