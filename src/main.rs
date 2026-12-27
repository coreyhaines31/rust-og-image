use std::io;
use std::process::ExitCode;

fn main() -> ExitCode {
    let code =
        og_image::cli::main_with(std::env::args_os().skip(1), &mut io::stdout().lock(), &mut io::stderr().lock());
    ExitCode::from(code)
}
