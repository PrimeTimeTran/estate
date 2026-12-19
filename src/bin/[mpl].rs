// How to use?
// mpl ABC-111 https://www.foobar.m3u8 
// 
use std::{
	env,
	path::{Path, PathBuf},
	process::Command,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// ## Build and install `mpl` locally
///
/// From the project root—the directory containing `Cargo.toml`—run:
///
/// ```sh
/// cargo install --path . --bin mpl --force
/// or
/// TOOLCHAINS=com.apple.dt.toolchain.XcodeDefault cargo install --path . --bin mpl --force
/// or
/// ```
///
/// Confirm the installed binary and check that `~/.cargo/bin` is on your `PATH`:
///
/// ```sh
/// which mpl
/// mpl
/// ```
///
/// `which mpl` should print a path like `/Users/you/.cargo/bin/mpl`.
/// Once installed and on your `PATH`, you can invoke `mpl` from any directory.
/// The output directory configured in the program must also exist (or be
/// created by the program) for downloads to work from any directory.
/// 
fn main() -> Result<()> {
	let mut args = env::args().skip(1);
	let input_name = args.next().ok_or("usage: mpl <name> <url>")?;
	let url = args.next().ok_or("usage: mpl <name> <url>")?;

	let filename = normalize_filename(&input_name);
	let output = PathBuf::from(format!("/Users/future/consultants/[tmp]/{filename}.mp4"));

	println!("filename: {filename}");
	println!("url: {url}");
	println!("output: {}", output.display());

	let strategies: [(&str, fn(&str, &Path) -> Result<bool>); 3] = [
		("yt-dlp", try1),
		("yt-dlp with headers", try2),
		("ffmpeg", try3),
	];

	for (name, strategy) in strategies {
		println!("Trying {name}...");

		match strategy(&url, &output) {
			Ok(true) => {
				println!("Download succeeded with {name}");
				post_process(&output)?;
				return Ok(());
			}
			Ok(false) => {
				eprintln!("{name} failed; trying the next strategy.");
			}
			Err(error) => {
				eprintln!("{name} returned an error: {error}; trying the next strategy.");
			}
		}
	}

	Err("all download strategies failed".into())
}

/// Normalize a human-readable name into a filename.
///
/// "Hello world"       -> "hello.world"
/// "My Cool File"      -> "my.cool.file"
/// "  Multiple   Words " -> "multiple.words"
fn normalize_filename(input: &str) -> String {
	input
		.split_whitespace()
		.map(|word| word.to_lowercase())
		.collect::<Vec<_>>()
		.join(".")
}

/// First download strategy.
///
/// Returns true only if the command exits successfully.
/// First download strategy.
/// Plain yt-dlp download, matching `dls2`.
fn try1(url: &str, output: &Path) -> Result<bool> {
	let status = Command::new("yt-dlp")
		.arg("-o")
		.arg(output)
		.arg("-c")
		.arg(url)
		.status()?;
	Ok(status.success())
}

/// yt-dlp download with browser-like headers, matching `dls1`.
fn try2(url: &str, output: &Path) -> Result<bool> {
	let status = Command::new("yt-dlp")
        .args([
            "--add-header",
            "sec-fetch-mode: cors",
            "--add-header",
            "sec-fetch-site: cross-site",
            "--add-header",
            "accept: */*",
            "--add-header",
            "referer: https://missav.ws/dm26/en/ntk-217",
            "--add-header",
            "user-agent: Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/151.0.0.0 Safari/537.36",
        ])
        .arg("-c")
        .arg(url)
        .arg("-o")
        .arg(output)
        .status()?;
	Ok(status.success())
}

/// ffmpeg fallback. This does not correspond to either shell command.
fn try3(url: &str, output: &Path) -> Result<bool> {
	let status = Command::new("ffmpeg")
		.args(["-i", url, "-c", "copy"])
		.arg(output)
		.status()?;
	Ok(status.success())
}

fn post_process(path: &Path) -> Result<()> {
	fn validate_file(_path: &Path) -> Result<()> {
		todo!("validate_file");
	}
	fn repair_container(_path: &Path) -> Result<()> {
		todo!("repair_container");
	}
	fn validate_media(_path: &Path) -> Result<()> {
		todo!("validate_media");
	}
	fn refresh_quicklook(_path: &Path) -> Result<()> {
		todo!("refresh_quicklook");
	}
	println!("Post-processing: {}", path.display());

	// Step 1: Validate the file exists and isn't empty.
	validate_file(path)?;

	// Step 2: Repair / normalize the media container.
	repair_container(path)?;

	// Step 3: Validate that the resulting file is readable.
	validate_media(path)?;

	// Step 4: Ask macOS Quick Look to generate / refresh its preview.
	refresh_quicklook(path)?;
	Ok(())
}
