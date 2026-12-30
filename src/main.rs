use std::{fs, io};
use std::path::PathBuf;
use std::io::{Read};

use anyhow::{Context, Result};
use clap::Parser;
use log::info;
use picturs::diagram::parser::Diagram;
use picturs::init_logging;
use picturs::skia::A5;

#[derive(Debug, Parser)]
#[command(author, version, about, long_about = None)]
struct Args {
  #[arg(short, long)]
  input: Option<PathBuf>,
  #[arg(short, long)]
  output: PathBuf,
}

fn main() -> Result<()> {
  init_logging();
  let args = Args::parse();
  let mut string = String::new();
  let source = if let Some(path) = args.input {
    string = fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?;
    path.display().to_string()
  } else {
    io::stdin().read_to_string(&mut string).context("cannot read stdin")?;
    "stdin".to_string()
  };
  let mut diagram = Diagram::inset(A5, (32., 32.));
  diagram.parse_string(&string).map_err(|error| error.with_path(&source))?;

  diagram.shrink_to_file(&args.output, None)?;
  info!("Wrote diagram to {:?}", args.output);
  Ok(())
}
