//! Real answers from the AI for real files, to compare before a release:
//! `evaluate <fast|precise> <describe|brands> <files...>`
//! It costs money, so it runs only by hand. The note about each file comes from NOTE.
//! AI says whom to ask: `claude` (the usual one, with the key from ANTHROPIC_API_KEY), `ollama` for a free local model
//! from MODEL, or `chat` for the same model through the protocol that Gemini and OpenAI use.

use kadrigo_core::ai::{self, Notes, Quality};
use kadrigo_core::ask::{Ai, Chat, Maker};
use kadrigo_core::{brands, preview, scan::MediaFile, tools::Tools};
use std::path::{Path, PathBuf};

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [quality, task, files @ ..] = args.as_slice() else {
        panic!("evaluate <fast|precise> <describe|brands> <files...>");
    };
    let quality = if quality == "precise" { Quality::Precise } else { Quality::Fast };
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    let ai = match var("AI").as_str() {
        "ollama" => Ai::new(Maker::Local, "", &var("MODEL")),
        // Ollama has to know the model under the name that the app asks for, see .github/workflows/ai.yml.
        "chat" => Chat::new(Maker::OpenAi, "none", "http://127.0.0.1:11435/v1").map(Ai::Chat),
        _ => Ai::new(Maker::Claude, &var("ANTHROPIC_API_KEY"), ""),
    };
    let ai = ai.map_err(|error| error.message).expect("AI");
    let mut total = 0.0;
    let mut failed = 0;
    for path in files.iter().map(PathBuf::from) {
        println!("\n== {}", path.display());
        match one(&ai, quality, task, &path, files.len() > 4).await {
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

async fn one(ai: &Ai, quality: Quality, task: &str, path: &Path, many: bool) -> Result<f64, String> {
    let tools = Tools::locate(Path::new(""));
    let work = std::env::temp_dir().join("kadrigo-evaluate");
    let folder = path.parent().ok_or("No folder")?;
    let file = MediaFile::open(folder, path.file_name().ok_or("No name")?.into())?;
    if task == "brands" {
        let (duration, pictures) = preview::details(&tools, &file, &work)?;
        let got = brands::check(ai, quality, file.kind, duration, &pictures).await.map_err(|e| e.message)?;
        println!("{} pictures, ${:.5}", pictures.len(), got.cost);
        println!("brands: {:#?}\nclean: {:?} of {duration:.1} s", got.brands, got.check.clean);
        return Ok(got.cost);
    }
    let preview = preview::make(&tools, &file, &work)?;
    let note = std::env::var("NOTE").unwrap_or_default();
    let got = ai::describe(ai, quality, &file, &preview, Notes { all: "", file: &note }, None, many).await.map_err(|e| e.message)?;
    println!("title ({}): {}", got.meta.title.chars().count(), got.meta.title);
    println!("description ({}): {}", got.meta.description.chars().count(), got.meta.description);
    println!("keywords ({}): {}", got.meta.keywords.len(), got.meta.keywords.join(", "));
    println!("categories: {:?} {:?}\nbrands: {:?}, person: {}\n${:.5}", got.adobe, got.shutterstock, got.brands, got.person, got.cost);
    Ok(got.cost)
}
