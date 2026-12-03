//! Open the local IC DB Explorer in a desktop window.
#[derive(clap::Parser)]
#[command(about = "Open the local IC DB Explorer in a desktop window")]
struct Args {
    /// Loopback port of the running explorer.
    port: Option<u16>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut context = tauri::generate_context!();
    if let Some(port) = <Args as clap::Parser>::parse().port {
        context.config_mut().app.windows[0].url =
            tauri::WebviewUrl::External(format!("http://127.0.0.1:{port}").parse()?);
    }
    tauri::Builder::default().run(context)?;
    Ok(())
}
