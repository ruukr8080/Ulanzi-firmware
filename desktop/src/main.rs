use anyhow::{bail, Result};
use neuzot_dial_desktop::{device, gui, profile, runtime, studio};
use std::{env, path::Path, process::ExitCode};

const HELP: &str = "neuzot-dial-desktop [--version | --devices | --status | --check-profile | --check-ipc | --inspect-studio FILE | --print-service | --daemon | --stop]";

fn inspect(file: &Path) -> Result<()> {
    for (i, page) in studio::read(file)?.iter().enumerate() {
        println!("페이지 {} · 항목 {}개", i + 1, page.rows.len());
        for row in &page.rows {
            let key = row.key.as_deref().unwrap_or("미확인");
            let action = row
                .action
                .as_ref()
                .map(|a| a.label())
                .unwrap_or_else(|| "변환 보류".into());
            println!(
                "{key} → {action} · {}",
                row.reason.as_deref().unwrap_or("후보")
            );
        }
    }
    Ok(())
}

fn run() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => gui::run()?,
        [flag] if flag == "--version" => {
            println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"))
        }
        [flag] if flag == "--print-service" => print!("{}", runtime::service_unit()?),
        [flag] if flag == "--daemon" => runtime::daemon()?,
        [flag] if flag == "--status" => println!("{}", runtime::status()),
        [flag] if flag == "--devices" => {
            let devices = device::discover()?;
            if devices.is_empty() {
                println!("연결된 Ulanzi Dial이 없습니다");
            }
            for device in devices {
                println!("{}", device.name);
            }
        }
        [flag] if flag == "--check-profile" => {
            let p = profile::load()?;
            p.validate()?;
            let selected = if p.device.is_some() {
                "선택됨"
            } else {
                "미선택"
            };
            println!("레이어 {}개 · 장치 {selected}", p.layers.len());
        }
        [flag] if flag == "--check-ipc" => {
            let app = runtime::current_app()?;
            println!(
                "Neuzot IPC 연결됨 · 잠금 해제 확인 · 앱 ID {}",
                if app.is_empty() { "없음" } else { "수신" }
            );
        }
        [flag] if flag == "--stop" => {
            runtime::stop()?;
            println!("PC 제어와 자동 시작을 해제했습니다");
        }
        [flag, file] if flag == "--inspect-studio" => inspect(Path::new(file))?,
        [flag] if flag == "--help" => println!("{HELP}"),
        _ => bail!("{HELP}"),
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e:#}");
            ExitCode::from(2)
        }
    }
}
