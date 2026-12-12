use std::process::ExitCode;

use clap::Parser;
use fgbudget_server::Cli;

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() == Some(std::ffi::OsStr::new(fgbudget_reference_pdf::CHILD_ARG)) {
        let chars = args.next().and_then(|a| a.to_str()?.parse().ok());
        return fgbudget_reference_pdf::run_child(chars);
    }
    run_server()
}

#[tokio::main]
async fn run_server() -> ExitCode {
    let cli = Cli::parse();
    fgbudget_logging::init();
    match fgbudget_server::run(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!("{error:#}");
            ExitCode::FAILURE
        }
    }
}
