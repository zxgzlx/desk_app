use clap::Parser;
use desk_app::core::config::Cli;
use desk_app::services::llm::OllamaClient;
use desk_app::ui::{cli, repl};
use time::macros::offset;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::fmt::time::OffsetTime;
use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let file_appender = RollingFileAppender::new(Rotation::NEVER, ".", "desk_app.log");
    let (non_blocking, _guard) = tracing_appender::non_blocking(file_appender);

    let timer = OffsetTime::new(
        offset!(+8),
        time::format_description::parse("[year]-[month]-[day] [hour]:[minute]:[second]")?,
    );

    tracing_subscriber::registry()
        .with(
            fmt::layer()
                .with_writer(non_blocking)
                .with_ansi(false)
                .with_timer(timer),
        )
        .init();

    let cli_args = Cli::parse();

    let client = OllamaClient::new(cli_args.host, cli_args.model);

    match cli_args.command {
        Some(cmd) => cli::run_command(client, cmd).await?,
        None => repl::run(client).await?,
    }

    Ok(())
}
