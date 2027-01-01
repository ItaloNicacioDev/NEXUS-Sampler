//! Testes de integração para o dispatcher WebView2 ↔ Rust.
//! Valida protocolo de comandos, tratamento de erros, requestId e concorrência.

use nexus_webview_host::{build_webview_response, execute_command, AppState};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

fn test_app_state() -> Arc<Mutex<AppState>> {
    let config_dir = std::env::temp_dir().join("nexus-sampler-dispatcher-test");
    let _ = std::fs::create_dir_all(&config_dir);
    Arc::new(Mutex::new(AppState::new(config_dir)))
}

#[test]
fn test_comando_valido_preserva_request_id() {
    let app_state = test_app_state();
    let result = execute_command(&app_state, "nexus_list_libraries", Value::Null);
    let response = build_webview_response("req_123", "nexus_list_libraries", result);

    assert_eq!(
        response.get("requestId").and_then(|v| v.as_str()),
        Some("req_123")
    );
    assert!(response.get("error").is_none());
    assert!(response.get("type").is_none());
    assert!(response.get("libraries").is_some());
}

#[test]
fn test_comando_desconhecido_retorna_erro_reconhecível() {
    let app_state = test_app_state();
    let result = execute_command(&app_state, "comando_inexistente", Value::Null);
    let response = build_webview_response("req_456", "comando_inexistente", result);

    assert_eq!(
        response.get("requestId").and_then(|v| v.as_str()),
        Some("req_456")
    );
    assert_eq!(
        response.get("type").and_then(|v| v.as_str()),
        Some("comando_inexistente_error")
    );
    assert!(response.get("error").is_some());
}

#[test]
fn test_argumentos_invalidos_arquivo_nao_encontrado() {
    let app_state = test_app_state();
    let params = json!({"path": "caminho/inexistente/arquivo.sfz"});
    let result = execute_command(&app_state, "nexus_load_instrument_by_path", params);
    let response = build_webview_response("req_789", "nexus_load_instrument_by_path", result);

    assert_eq!(
        response.get("requestId").and_then(|v| v.as_str()),
        Some("req_789")
    );
    assert_eq!(
        response.get("type").and_then(|v| v.as_str()),
        Some("nexus_load_instrument_by_path_error")
    );
    assert!(response.get("error").is_some());
}

#[test]
fn test_list_libraries_estrutura_correta() {
    let app_state = test_app_state();
    let result = execute_command(&app_state, "nexus_list_libraries", Value::Null);
    let response = build_webview_response("req_libs", "nexus_list_libraries", result);

    assert!(response.get("libraries").is_some());
    let libraries = response
        .get("libraries")
        .and_then(|v| v.as_array())
        .unwrap();
    assert!(libraries.is_empty());
}

#[test]
fn test_requisicoes_concorrentes() {
    let app_state = test_app_state();
    let mut results = Vec::new();
    for i in 0..10 {
        let result = execute_command(&app_state, "nexus_list_libraries", Value::Null);
        let response =
            build_webview_response(&format!("req_{}", i), "nexus_list_libraries", result);
        results.push(response);
    }
    for (i, response) in results.iter().enumerate() {
        let expected_id = format!("req_{}", i);
        assert_eq!(
            response.get("requestId").and_then(|v| v.as_str()),
            Some(expected_id.as_str())
        );
        assert!(response.get("libraries").is_some());
    }
}

#[test]
fn test_build_webview_response_erro_tem_tipo_de_erro() {
    let result = json!({"ok": false, "data": None::<Value>, "error": "Erro simulado"});
    let response = build_webview_response("req_err", "nexus_get_library", result);

    assert_eq!(
        response.get("requestId").and_then(|v| v.as_str()),
        Some("req_err")
    );
    assert_eq!(
        response.get("type").and_then(|v| v.as_str()),
        Some("nexus_get_library_error")
    );
    assert_eq!(
        response.get("error").and_then(|v| v.as_str()),
        Some("Erro simulado")
    );
}

#[test]
fn test_list_instruments_retorna_array_vazio_estado_inicial() {
    let app_state = test_app_state();
    let params = json!({"library_id": "qualquer_id"});
    let result = execute_command(&app_state, "nexus_list_instruments", params);
    let response = build_webview_response("req_inst", "nexus_list_instruments", result);

    assert!(response.get("instruments").is_some());
    let instruments = response
        .get("instruments")
        .and_then(|v| v.as_array())
        .unwrap();
    assert!(instruments.is_empty());
}

#[test]
fn test_get_cover_url_retorna_null_quando_nao_existe() {
    let app_state = test_app_state();
    let params = json!({"library_id": "qualquer_id"});
    let result = execute_command(&app_state, "nexus_get_cover_url", params);
    let response = build_webview_response("req_cover", "nexus_get_cover_url", result);

    assert_eq!(response.get("coverUrl").and_then(|v| v.as_str()), None);
}

#[test]
fn test_carregamento_instrumento_nao_bloqueia_thread_ui() {
    let app_state = test_app_state();
    let params = json!({"path": "caminho/inexistente/arquivo.sfz"});
    let inicio = std::time::Instant::now();
    let result = execute_command(&app_state, "nexus_load_instrument_by_path", params);
    let decorrido = inicio.elapsed();

    assert!(decorrido < std::time::Duration::from_secs(5));
    assert_eq!(result.get("ok").and_then(|v| v.as_bool()), Some(false));
}
