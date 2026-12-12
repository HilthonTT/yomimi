use serde::{Deserialize, Serialize};

use crate::{MediaKind, MediaSummary};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LocalFile {
    pub path: String,
    pub kind: MediaKind,
    pub series_key: String,
    pub title: String,
    pub media_id: Option<i64>,
    pub unit: Option<f64>,
    pub volume: Option<f64>,
    pub size: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LocalSeries {
    pub kind: MediaKind,
    pub series_key: String,
    pub title: String,
    pub media: Option<MediaSummary>,
    pub files: usize,
    pub units: Vec<f64>,
    pub missing: Vec<f64>,
    pub progress: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ScanSummary {
    pub files: usize,
    pub series: usize,
    pub matched: usize,
    pub unmatched: usize,
    pub removed: usize,
    #[serde(default)]
    pub not_searched: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScanProgress {
    pub stage: String,
    pub done: usize,
    pub total: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BookTocEntry {
    pub title: String,
    pub chapter: usize,
    pub depth: usize,
    #[serde(default)]
    pub anchor: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct BookPosition {
    pub chapter: usize,
    pub offset: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BookInfo {
    pub key: String,
    pub title: Option<String>,
    pub author: Option<String>,
    pub language: Option<String>,
    pub toc: Vec<BookTocEntry>,
    pub chapters: usize,
    pub fixed_layout: bool,
    pub cover: Option<String>,
    pub position: Option<BookPosition>,
}
