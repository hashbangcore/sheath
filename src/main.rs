use std::process::ExitCode;

fn main() -> ExitCode {
    match sheath::run() {
        Ok(code) => code,
        Err(err) => {
            eprintln!("sheath: {err}");
            ExitCode::from(1)
        }
    }
}
