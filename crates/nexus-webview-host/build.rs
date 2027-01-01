//! build.rs — Baixa automaticamente o WebView2Loader.dll da fonte oficial
//! da Microsoft (NuGet) durante a compilação.
//!
//! O WebView2Loader.dll é uma DLL redistribuída pela Microsoft e NÃO pode
//! ser vinculada estaticamente. Este script de build baixa o pacote NuGet
//! oficial, extrai a DLL para a arquitetura alvo e a coloca ao lado do
//! executável, eliminando a necessidade de cópia manual pelo usuário.

use std::env;
use std::fs;
use std::io::copy;
use std::path::PathBuf;
use zip::ZipArchive;

/// Versão do WebView2 a ser baixada do NuGet oficial da Microsoft.
/// Esta é uma versão estável do WebView2 Runtime.
const WEBVIEW2_VERSION: &str = "1.0.4443.33";

fn main() {
    let target = env::var("TARGET").expect("TARGET environment variable not set");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR environment variable not set"));

    // Determina a arquitetura alvo para baixar o DLL correto
    let arch = if target.contains("x86_64") {
        "x64"
    } else if target.contains("i686") {
        "x86"
    } else if target.contains("aarch64") {
        "arm64"
    } else {
        // Fallback para x64 (arquitetura do NEXUS Sampler)
        "x64"
    };

    println!("cargo:rerun-if-changed=build.rs");
    println!(
        "cargo:warning=Baixando WebView2Loader.dll (versão {}) para arquitetura {}…",
        WEBVIEW2_VERSION, arch
    );

    // URL do pacote NuGet oficial da Microsoft
    let nuget_url = format!(
        "https://www.nuget.org/api/v2/package/Microsoft.Web.WebView2/{}",
        WEBVIEW2_VERSION
    );

    // Baixa o pacote NuGet
    let response = ureq::get(&nuget_url)
        .call()
        .expect("Falha ao baixar pacote NuGet do WebView2 da Microsoft");

    let mut reader = response.into_reader();

    // Salva o pacote NuGet temporariamente
    let temp_nupkg = out_dir.join("webview2.nupkg");
    {
        let mut file = fs::File::create(&temp_nupkg).expect("Falha ao criar arquivo temporário");
        copy(&mut reader, &mut file).expect("Falha ao gravar pacote NuGet temporário");
    }

    // Extrai o WebView2Loader.dll do pacote NuGet
    let file = fs::File::open(&temp_nupkg).expect("Falha ao abrir pacote NuGet");
    let mut archive = ZipArchive::new(file).expect("Falha ao abrir arquivo ZIP do NuGet");

    let dll_entry_name = format!("runtimes/win-{}/native/WebView2Loader.dll", arch);
    let mut extracted = false;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).expect("Falha ao ler entrada do ZIP");
        if entry.name() == dll_entry_name {
            let target_path = out_dir.join("WebView2Loader.dll");
            let mut out_file =
                fs::File::create(&target_path).expect("Falha ao criar arquivo de saída");
            std::io::copy(&mut entry, &mut out_file).expect("Falha ao gravar WebView2Loader.dll");
            extracted = true;
            println!(
                "cargo:warning=WebView2Loader.dll extraído para {:?}",
                target_path
            );
            break;
        }
    }

    if !extracted {
        panic!(
            "WebView2Loader.dll não encontrado no pacote NuGet para arquitetura {} (esperado: {})",
            arch, dll_entry_name
        );
    }

    // Remove o arquivo temporário
    let _ = fs::remove_file(&temp_nupkg);

    // Copia a DLL para o diretório do executável (target/release/ ou target/debug/)
    // OUT_DIR = target/<profile>/build/<crate_name>/<hash>/out
    // Precisamos subir 4 níveis para chegar em target/<profile>/
    let mut release_dir = out_dir.clone();
    release_dir.pop(); // remove "out"
    release_dir.pop(); // remove "<hash>"
    release_dir.pop(); // remove "<crate_name>"
    release_dir.pop(); // remove "build"
                       // Agora release_dir = target/<profile>/
    fs::create_dir_all(&release_dir).ok();

    let dll_src = out_dir.join("WebView2Loader.dll");
    let dll_dst = release_dir.join("WebView2Loader.dll");

    fs::copy(&dll_src, &dll_dst)
        .expect("Falha ao copiar WebView2Loader.dll para o diretório de release");

    println!(
        "cargo:warning=WebView2Loader.dll copiado para {:?}",
        dll_dst
    );

    // Informa ao cargo sobre o diretório de saída
    println!("cargo:rustc-link-search={}", out_dir.display());
}
