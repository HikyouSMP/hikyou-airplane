fn main() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let root = args.next().ok_or("missing Airplane root")?;
    let id = args
        .next()
        .and_then(|v| v.into_string().ok())
        .ok_or("missing server id")?;
    hikyou_airplane_lib::register_copy(root.into(), &id)
}
