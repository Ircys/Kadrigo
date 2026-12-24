//! Real answers from the AI for real files, to compare before a release:
//! `evaluate <fast|precise> <describe|brands> <files...>`
//! It costs money, so it runs only by hand. The key comes from ANTHROPIC_API_KEY, the note about each file from NOTE.

use kadrigo_core::ai::{self, Notes, Quality};
use kadrigo_core::{brands, preview, scan::MediaFile, tools::Tools};
use std::path::{Path, PathBuf};

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [quality, task, files @ ..] = args.as_slice() else {
        panic!("evaluate <fast|precise> <describe|brands> <files...>");
    };
    let quality = if quality == "precise" { Quality::Precise } else { Quality::Fast };
    let client = ai::client(&std::env::var("ANTHROPIC_API_KEY").expect("ANTHROPIC_API_KEY")).expect("key");
    let mut total = 0.0;
    let mut failed = 0;
    for path in files.iter().map(PathBuf::from) {
        println!("\n== {}", path.display());
        match one(&client, quality, task, &path, files.len() > 4).await {
            Ok(cost) => total += cost,
            Err(error) => {
                println!("FAILED: {error}");
                failed += 1;
            }
        }
    }
    println!("\n{} files, {failed} failed, ${total:.4}", files.len());
    std::process::exit(i32::from(failed > 0));
}

async fn one(client: &anthropic::Client, quality: Quality, task: &str, path: &Path, many: bool) -> Result<f64, String> {
    let tools = Tools::locate(Path::new(""));
    let work = std::env::temp_dir().join("kadrigo-evaluate");
    let folder = path.parent().ok_or("No folder")?;
    let file = MediaFile::open(folder, path.file_name().ok_or("No name")?.into())?;
    if task == "brands" {
        let (duration, pictures) = preview::details(&tools, &file, &work)?;
        let got = brands::check(client, quality, file.kind, duration, &pictures).await.map_err(|e| e.message)?;
        println!("{} pictures, ${:.5}", pictures.len(), got.cost);
        println!("brands: {:#?}\nclean: {:?} of {duration:.1} s", got.brands, got.check.clean);
        return Ok(got.cost);
    }
    let preview = preview::make(&tools, &file, &work)?;
    let note = std::env::var("NOTE").unwrap_or_default();
    let got = ai::describe(client, quality, &file, &preview, Notes { all: "", file: &note }, None, many).await.map_err(|e| e.message)?;
    println!("title ({}): {}", got.meta.title.chars().count(), got.meta.title);
    println!("description ({}): {}", got.meta.description.chars().count(), got.meta.description);
    println!("keywords ({}): {}", got.meta.keywords.len(), got.meta.keywords.join(", "));
    println!("categories: {:?} {:?}\nbrands: {:?}, person: {}\n${:.5}", got.adobe, got.shutterstock, got.brands, got.person, got.cost);
    Ok(got.cost)
}
