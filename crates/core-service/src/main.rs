fn main() {
    let run_id = std::env::args().nth(1).unwrap_or_default();
    let rt = tokio::runtime::Runtime::new().expect("运行时初始化失败");
    let result = rt.block_on(phonebox_core::runtime::run(run_id.clone()));
    rt.shutdown_timeout(std::time::Duration::from_millis(500));
    if result.is_err() {
        println!(
            "{}",
            serde_json::json!({"event":"failed","runId":run_id,"reason":"startupOrPipe"})
        );
        std::process::exit(1);
    }
}
