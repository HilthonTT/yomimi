mod parse;
mod scan;
mod similarity;

pub use parse::{ParsedAnime, ParsedManga, parse_anime, parse_manga, series_key};
pub use scan::{ScannedFile, is_image, scan_dir};
pub use similarity::{best_match, similarity};

#[cfg(test)]
mod tests;
