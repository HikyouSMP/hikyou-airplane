#[path = "../src/core/media/skin_head.rs"]
mod skin_head;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::io::{Read, Write};
    let mut input = Vec::new();
    std::io::stdin().take(65537).read_to_end(&mut input)?;
    let output = match std::env::args().nth(1).as_deref() {
        None => skin_head::render(&input)?,
        Some("--ticket") => skin_head::ticket(&input)?.into_bytes(),
        Some(_) => return Err("usage: render_head [--ticket]".into()),
    };
    std::io::stdout().write_all(&output)?;
    Ok(())
}
