//! Agency categories and the CSV files that Adobe Stock and Shutterstock import.

use crate::history::{Entry, License};
use crate::scan::Kind;
use std::fs;
use std::path::Path;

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

/// Writes both CSV files into the folder with finished files.
pub fn write_csv(output: &Path, entries: &[Entry]) -> Result<(), String> {
    if entries.is_empty() {
        return Ok(());
    }
    for (name, text) in [("adobe-stock.csv", adobe_csv(entries)), ("shutterstock.csv", shutterstock_csv(entries))] {
        fs::write(output.join(name), text)
            .map_err(|e| format!("Could not write {name}. If it is open in Excel, close it and save again. ({e})"))?;
    }
    Ok(())
}

fn adobe_csv(entries: &[Entry]) -> String {
    let mut csv = String::from("Filename,Title,Keywords,Category,Releases\r\n");
    for entry in entries {
        // Adobe asks for titles without commas in this file.
        let title = entry.meta.title.replace(',', "");
        let category = entry.adobe.map(|n| n.to_string()).unwrap_or_default();
        row(&mut csv, &[&entry.file_name(), &title, &entry.meta.keywords.join(", "), &category, ""]);
    }
    csv
}

fn shutterstock_csv(entries: &[Entry]) -> String {
    let mut csv = String::from("Filename,Description,Keywords,Categories,Illustration,Mature Content,Editorial\r\n");
    for entry in entries {
        let editorial = if entry.license == License::Editorial { "Yes" } else { "No" };
        row(
            &mut csv,
            &[
                &entry.file_name(),
                &entry.full_description(),
                &entry.meta.keywords.join(", "),
                &entry.shutterstock.join(","),
                "No",
                "No",
                editorial,
            ],
        );
    }
    csv
}

fn row(csv: &mut String, cells: &[&str]) {
    let cells: Vec<String> = cells
        .iter()
        .map(|cell| {
            if cell.contains([',', '"', '\n', '\r']) { format!("\"{}\"", cell.replace('"', "\"\"")) } else { cell.to_string() }
        })
        .collect();
    csv.push_str(&cells.join(","));
    csv.push_str("\r\n");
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
                title: "Market stall, winter".into(),
                description: "A vendor sells \"smoked\" cheese.".into(),
                keywords: vec!["market".into(), "cheese".into()],
            },
            dateline: "KRAKOW, POLAND – DECEMBER 23, 2026: ".into(),
            license: License::Editorial,
            adobe: Some(7),
            shutterstock: vec!["Food and drink".into(), "People".into()],
            ..Entry::default()
        }
    }

    #[test]
    fn csv_rows_match_the_agency_templates() {
        assert_eq!(
            adobe_csv(&[entry()]),
            "Filename,Title,Keywords,Category,Releases\r\nmarket.jpg,Market stall winter,\"market, cheese\",7,\r\n"
        );
        assert_eq!(
            shutterstock_csv(&[entry()]).lines().nth(1).unwrap(),
            "market.jpg,\"KRAKOW, POLAND – DECEMBER 23, 2026: A vendor sells \"\"smoked\"\" cheese.\",\
             \"market, cheese\",\"Food and drink,People\",No,No,Yes"
        );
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
