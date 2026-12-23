//! cargo run --example fabric_stage -- 26.3 <new-directory>
#[tokio::main]
async fn main() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let version = args
        .next()
        .and_then(|v| v.into_string().ok())
        .ok_or("missing version")?;
    let root = args.next().ok_or("missing stage directory")?;
    if args.next().is_some() {
        return Err("unexpected argument".into());
    }
    hikyou_airplane_lib::stage_fabric_mods(&version, std::path::Path::new(&root)).await?;
    Ok(())
}
