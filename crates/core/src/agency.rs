//! Agencies, their categories and the CSV files that they import. The other rules are in src/agencies.ts.

use crate::history::{Entry, License};
use crate::scan::Kind;
use deunicode::deunicode;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Agency {
    Adobe,
    Shutterstock,
    IStock,
    Pond5,
    Depositphotos,
    #[serde(rename = "123rf")]
    Rf123,
    Dreamstime,
    Vecteezy,
    /// Freepik until 2026.
    Magnific,
    Alamy,
}

/// Adobe Stock identifies a category by its position on this list, counted from 1.
pub const ADOBE: [&str; 21] = [
    "Animals", "Buildings and Architecture", "Business", "Drinks", "The Environment", "States of Mind", "Food",
    "Graphic Resources", "Hobbies and Leisure", "Industry", "Landscapes", "Lifestyle", "People", "Plants and Flowers",
    "Culture and Religion", "Science", "Social Issues", "Sports", "Technology", "Transport", "Travel",
];

pub const SHUTTERSTOCK_PHOTO: [&str; 26] = [
    "Abstract", "Animals/Wildlife", "Arts", "Backgrounds/Textures", "Beauty/Fashion", "Buildings/Landmarks",
    "Business/Finance", "Celebrities", "Education", "Food and drink", "Healthcare/Medical", "Holidays", "Industrial",
    "Interiors", "Miscellaneous", "Nature", "Objects", "Parks/Outdoor", "People", "Religion", "Science",
    "Signs/Symbols", "Sports/Recreation", "Technology", "Transportation", "Vintage",
];

/// Shutterstock has a shorter list for clips, with two names spelled differently.
pub const SHUTTERSTOCK_VIDEO: [&str; 19] = [
    "Animals/Wildlife", "Art", "Backgrounds/Textures", "Buildings/Landmarks", "Business/Finance", "Education",
    "Food and drink", "Health care", "Holidays", "Industrial", "Nature", "Objects", "People", "Religion", "Science",
    "Signs/Symbols", "Sports/Recreation", "Technology", "Transportation",
];

pub fn shutterstock(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::Photo => &SHUTTERSTOCK_PHOTO,
        Kind::Video => &SHUTTERSTOCK_VIDEO,
    }
}

pub fn adobe_number(name: &str) -> Option<u8> {
    ADOBE.iter().position(|known| known.eq_ignore_ascii_case(name.trim())).map(|i| i as u8 + 1)
}

/// Keeps up to two categories that Shutterstock accepts for this kind of file.
pub fn shutterstock_known(names: &[String], kind: Kind) -> Vec<String> {
    let mut known: Vec<String> = Vec::new();
    for name in names {
        if let Some(found) = shutterstock(kind).iter().find(|k| k.eq_ignore_ascii_case(name.trim()))
            && !known.iter().any(|k| k == found)
        {
            known.push(found.to_string());
        }
    }
    known.truncate(2);
    known
}

/// Writes the CSV files of the chosen agencies into the folder with finished files.
pub fn write_csv(output: &Path, entries: &[Entry], agencies: &[Agency]) -> Result<(), String> {
    if entries.is_empty() {
        return Ok(());
    }
    for (name, text) in agencies.iter().filter_map(|agency| agency.csv(entries)) {
        fs::write(output.join(name), text)
            .map_err(|e| format!("Could not write {name}. If it is open in Excel, close it and save again. ({e})"))?;
    }
    Ok(())
}

impl Agency {
    /// Name and content of the CSV file. Dreamstime and Alamy have none: they read the texts from inside the files.
    fn csv(self, entries: &[Entry]) -> Option<(&'static str, String)> {
        let table = |header: &str, cells: fn(&Entry) -> Vec<String>| {
            entries.iter().fold(format!("{header}\r\n"), |csv, entry| csv + &row(&cells(entry)))
        };
        Some(match self {
            Self::Adobe => ("adobe-stock.csv", table("Filename,Title,Keywords,Category,Releases", |entry| {
                // Adobe asks for titles without commas in this file.
                let title = entry.meta.title.replace(',', "");
                vec![entry.file_name(), title, keywords(entry), entry.adobe.map(|n| n.to_string()).unwrap_or_default(), String::new()]
            })),
            Self::Shutterstock => ("shutterstock.csv", table("Filename,Description,Keywords,Categories,Illustration,Mature Content,Editorial", |entry| {
                let categories = entry.shutterstock.join(",");
                let editorial = if is_editorial(entry) { "Yes" } else { "No" };
                vec![entry.file_name(), entry.full_description(), keywords(entry), categories, "No".into(), "No".into(), editorial.into()]
            })),
            Self::IStock => ("istock.csv", table("file name,created date,title,description,country,brief code,keywords", |entry| {
                // MM/DD/YYYY
                let date = entry.date.split_once('-').map(|(year, day)| format!("{}/{year}", day.replace('-', "/"))).unwrap_or_default();
                let (title, country) = (entry.meta.title.clone(), entry.country.clone());
                vec![entry.file_name(), date, title, entry.full_description(), country, String::new(), keywords(entry)]
            })),
            Self::Pond5 => ("pond5.csv", table("OriginalFilename,Title,Description,Keywords,City,Country,Editorial", |entry| {
                let editorial = if is_editorial(entry) { "yes" } else { "no" };
                let (title, city, country) = (entry.meta.title.clone(), entry.city.clone(), entry.country.clone());
                vec![entry.file_name(), title, entry.full_description(), keywords(entry), city, country, editorial.into()]
            })),
            Self::Depositphotos => ("depositphotos.csv", table("Filename,Description,Keywords,Editorial,Nudity", |entry| {
                let editorial = if is_editorial(entry) { "yes" } else { "no" };
                vec![entry.file_name(), plain(&entry.full_description()), plain(&keywords(entry)), editorial.into(), "no".into()]
            })),
            // The country has to be a code of two letters, which the app does not know. It can stay empty.
            Self::Rf123 => ("123rf.csv", table("oldfilename,123rf_filename,description,keywords,country", |entry| {
                vec![entry.file_name(), String::new(), plain(&entry.full_description()), plain(&keywords(entry)), String::new()]
            })),
            Self::Vecteezy => ("vecteezy.csv", table("Filename,Title,Description,Keywords,License", |entry| {
                // Names go without the extension. An empty license means the one from the upload settings: free or pro.
                let name = entry.file_name();
                let name = name.rsplit_once('.').map_or(name.as_str(), |(stem, _)| stem).to_string();
                let license = if is_editorial(entry) { "editorial" } else { "" };
                vec![name, entry.meta.title.clone(), entry.full_description(), keywords(entry), license.into()]
            })),
            // No row with names of columns, semicolons between them and every value in single quotes.
            Self::Magnific => ("magnific.csv", entries.iter().map(|entry| {
                let cell = |text: &str| format!("'{}'", text.replace('\'', "’"));
                format!("{};{};{}\r\n", cell(&entry.file_name()), cell(&entry.meta.title), cell(&entry.meta.keywords.join(",")))
            }).collect()),
            Self::Dreamstime | Self::Alamy => return None,
        })
    }
}

fn is_editorial(entry: &Entry) -> bool {
    entry.license == License::Editorial
}

fn keywords(entry: &Entry) -> String {
    entry.meta.keywords.join(", ")
}

/// Some agencies drop letters with accents, so `Kraków` would become `Krakw`.
fn plain(text: &str) -> String {
    deunicode(text)
}

fn row(cells: &[String]) -> String {
    let cell = |cell: &String| {
        if cell.contains([',', '"', '\n', '\r']) { format!("\"{}\"", cell.replace('"', "\"\"")) } else { cell.clone() }
    };
    cells.iter().map(cell).collect::<Vec<_>>().join(",") + "\r\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meta::Metadata;

    fn entry() -> Entry {
        Entry {
            name: "trip/market with a very long name.jpg".into(),
            saved: Some("out/trip/market.jpg".into()),
            meta: Metadata {
                title: "Farmer's stall, winter".into(),
                description: "A vendor sells \"smoked\" cheese.".into(),
                keywords: vec!["market".into(), "cheese".into()],
            },
            dateline: "KRAKÓW, POLAND – DECEMBER 23, 2026: ".into(),
            license: License::Editorial,
            city: "Kraków".into(),
            country: "Poland".into(),
            date: "2026-12-23".into(),
            adobe: Some(7),
            shutterstock: vec!["Food and drink".into(), "People".into()],
            ..Entry::default()
        }
    }

    #[test]
    fn csv_rows_match_the_agency_templates() {
        let csv = |agency: Agency| agency.csv(&[entry()]).unwrap().1;
        let text = "\"KRAKÓW, POLAND – DECEMBER 23, 2026: A vendor sells \"\"smoked\"\" cheese.\"";
        let simple = "\"KRAKOW, POLAND - DECEMBER 23, 2026: A vendor sells \"\"smoked\"\" cheese.\"";
        let rows = [
            (Agency::Adobe, "Filename,Title,Keywords,Category,Releases", "market.jpg,Farmer's stall winter,\"market, cheese\",7,".into()),
            (
                Agency::Shutterstock,
                "Filename,Description,Keywords,Categories,Illustration,Mature Content,Editorial",
                format!("market.jpg,{text},\"market, cheese\",\"Food and drink,People\",No,No,Yes"),
            ),
            (
                Agency::IStock,
                "file name,created date,title,description,country,brief code,keywords",
                format!("market.jpg,12/23/2026,\"Farmer's stall, winter\",{text},Poland,,\"market, cheese\""),
            ),
            (
                Agency::Pond5,
                "OriginalFilename,Title,Description,Keywords,City,Country,Editorial",
                format!("market.jpg,\"Farmer's stall, winter\",{text},\"market, cheese\",Kraków,Poland,yes"),
            ),
            (Agency::Depositphotos, "Filename,Description,Keywords,Editorial,Nudity", format!("market.jpg,{simple},\"market, cheese\",yes,no")),
            (Agency::Rf123, "oldfilename,123rf_filename,description,keywords,country", format!("market.jpg,,{simple},\"market, cheese\",")),
            (
                Agency::Vecteezy,
                "Filename,Title,Description,Keywords,License",
                format!("market,\"Farmer's stall, winter\",{text},\"market, cheese\",editorial"),
            ),
        ];
        for (agency, header, row) in rows {
            assert_eq!(csv(agency), format!("{header}\r\n{row}\r\n"), "{agency:?}");
        }
        assert_eq!(csv(Agency::Magnific), "'market.jpg';'Farmer’s stall, winter';'market,cheese'\r\n");
    }

    #[test]
    fn only_the_chosen_agencies_get_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let chosen: Vec<Agency> = serde_json::from_str(r#"["istock","123rf","alamy"]"#).unwrap();
        write_csv(dir.path(), &[entry()], &chosen).unwrap();
        let mut names: Vec<_> = fs::read_dir(dir.path()).unwrap().map(|file| file.unwrap().file_name()).collect();
        names.sort();
        assert_eq!(names, ["123rf.csv", "istock.csv"]);
    }

    #[test]
    fn only_known_categories_are_kept() {
        assert_eq!(adobe_number("travel"), Some(21));
        assert_eq!(adobe_number("Cats"), None);
        let names = ["Vintage", "nature", "Nature", "People", "Science"].map(String::from);
        assert_eq!(shutterstock_known(&names, Kind::Video), ["Nature", "People"]);
        assert_eq!(shutterstock_known(&names, Kind::Photo), ["Vintage", "Nature"]);
    }
}
