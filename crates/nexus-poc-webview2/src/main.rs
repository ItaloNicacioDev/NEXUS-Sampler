mod webview;

use std::process;

fn main() {
    env_logger::init();
    if let Err(e) = webview::run() {
        eprintln!("POC WebView2 falhou: {e}");
        process::exit(1);
    }
}
