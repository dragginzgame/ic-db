//! Open the local IC DB Explorer in a desktop window.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut context = tauri::generate_context!();
    if let Some(port) = std::env::args().nth(1) {
        let port: u16 = port.parse()?;
        context.config_mut().app.windows[0].url =
            tauri::WebviewUrl::External(format!("http://127.0.0.1:{port}").parse()?);
    }
    tauri::Builder::default().run(context)?;
    Ok(())
}
