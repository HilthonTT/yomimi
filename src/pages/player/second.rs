//! A second subtitle track, shown as plain text at the top of the video.
//!
//! JASSUB draws one track, with its styling. The second is for reading along in another language, so
//! only its text is kept, and the page draws it with the system's fonts.

use super::*;

/// What a track is recognised by in the next episode.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct TrackKey {
    language: Option<String>,
    title: Option<String>,
}

impl TrackKey {
    pub(super) fn of(tracks: &[SubtitleTrack], id: u64) -> Option<Self> {
        tracks.iter().find(|t| t.id == id).map(|t| Self { language: t.language.clone(), title: t.title.clone() })
    }

    fn find(&self, tracks: &[SubtitleTrack]) -> Option<u64> {
        let language = |t: &&SubtitleTrack| self.language.is_some() && t.language == self.language;
        tracks
            .iter()
            .find(|t| t.language == self.language && t.title == self.title)
            .or_else(|| tracks.iter().find(|t| language(t) && !t.forced))
            .or_else(|| tracks.iter().find(language))
            .map(|t| t.id)
    }
}

/// The main and second track, kept by [`Player`] so the next episode starts with both.
#[derive(Clone, Copy)]
pub(super) struct TrackPair(pub(super) RwSignal<Option<(Option<TrackKey>, TrackKey)>>);

impl TrackPair {
    /// The remembered tracks among these ones. None unless they're all there.
    pub(super) fn find(self, tracks: &[SubtitleTrack]) -> Option<(Option<u64>, u64)> {
        find_pair(self.0.get_untracked().as_ref()?, tracks)
    }
}

fn find_pair((main, second): &(Option<TrackKey>, TrackKey), tracks: &[SubtitleTrack]) -> Option<(Option<u64>, u64)> {
    let second = second.find(tracks)?;
    let main = match main {
        Some(key) => Some(key.find(tracks)?),
        None => None,
    };
    (main != Some(second)).then_some((main, second))
}

#[derive(Clone, Debug, PartialEq)]
struct Line {
    start: f64,
    end: f64,
    text: String,
    /// Placed somewhere on the picture, like the translation of a sign.
    placed: bool,
}

fn parse_time(s: &str) -> Option<f64> {
    s.trim().split(':').try_fold(0.0, |total, part| Some(total * 60.0 + part.parse::<f64>().ok()?))
}

fn is_drawing(tags: &str) -> bool {
    tags.split('\\').any(|t| t.strip_prefix('p').is_some_and(|n| n.starts_with(|c: char| ('1'..='9').contains(&c))))
}

/// The text of a `Dialogue:` line. None for drawings and empty lines.
fn parse_line(line: &str) -> Option<Line> {
    let mut fields = line.strip_prefix("Dialogue:")?.splitn(10, ',').skip(1);
    let (start, end) = (parse_time(fields.next()?)?, parse_time(fields.next()?)?);
    let mut rest = fields.nth(6)?;
    let mut text = String::with_capacity(rest.len());
    let mut placed = false;
    while let Some((before, after)) = rest.split_once('{') {
        let Some((tags, after)) = after.split_once('}') else { break };
        if is_drawing(tags) {
            return None;
        }
        placed |= tags.contains("\\pos(") || tags.contains("\\move(");
        text.push_str(before);
        rest = after;
    }
    text.push_str(rest);
    let text = text.replace("\\N", "\n").replace("\\n", " ").replace("\\h", " ");
    let text = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n");
    (!text.is_empty()).then_some(Line { start, end, text, placed })
}

/// Whether placed lines are extras to leave out. Subtitles made from TV captions place every line,
/// so there they are the dialogue.
fn placed_are_signs(lines: &[Line]) -> bool {
    let plain = lines.iter().filter(|l| !l.placed).count();
    plain >= 100 || plain * 2 >= lines.len()
}

/// The texts to show at a time, without the copies some tracks layer for effects.
fn shown_at(lines: &[Line], signs: bool, at: f64) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for l in lines.iter().filter(|l| l.start <= at && at < l.end && !(signs && l.placed)) {
        if !out.contains(&l.text) {
            out.push(l.text.clone());
        }
    }
    out
}

#[component]
pub(super) fn SecondSubs(
    video: NodeRef<html::Video>,
    /// Where the stream in the video element starts, in seconds.
    offset: RwSignal<f64>,
    controls: RwSignal<bool>,
    track: RwSignal<Option<u64>>,
    delay: RwSignal<f64>,
    subs_url: String,
) -> impl IntoView {
    let lines = StoredValue::new(Vec::<Line>::new());
    let signs = StoredValue::new(true);
    let cursor = StoredValue::new(0usize);
    let shown = RwSignal::new(Vec::<String>::new());

    let poll = move || {
        let Some(id) = track.get_untracked() else { return };
        let from = cursor.get_value();
        let url = format!("{subs_url}?track={id}&cursor={from}");
        leptos::task::spawn_local(async move {
            let Ok(snap) = ipc::fetch_json::<SubtitleSnapshot>(&url).await else { return };
            // Another track was chosen, or another answer came first.
            if track.try_get_untracked() != Some(Some(id)) || cursor.try_get_value() != Some(from) || snap.events.is_empty() {
                return;
            }
            cursor.set_value(snap.cursor);
            lines.update_value(|l| l.extend(snap.events.iter().filter_map(|e| parse_line(e))));
            signs.set_value(lines.with_value(|l| placed_are_signs(l)));
        });
    };
    let timer = set_interval_with_handle(poll.clone(), Duration::from_millis(1500)).ok();
    Effect::new(move |_| {
        track.track();
        cursor.set_value(0);
        lines.set_value(vec![]);
        shown.set(vec![]);
        poll();
    });
    // The video's own time events come too rarely to follow speech.
    let clock = set_interval_with_handle(
        move || {
            if track.get_untracked().is_none() {
                return;
            }
            let Some(v) = video.get_untracked() else { return };
            let at = offset.get_untracked() + v.current_time() - delay.get_untracked();
            let now = lines.with_value(|l| shown_at(l, signs.get_value(), at));
            if shown.with_untracked(|s| *s != now) {
                shown.set(now);
            }
        },
        Duration::from_millis(100),
    )
    .ok();
    on_cleanup(move || {
        for h in [timer, clock].into_iter().flatten() {
            h.clear();
        }
    });

    view! {
        <div
            class="pointer-events-none absolute inset-x-[8%] flex flex-col items-center gap-1 text-center leading-snug font-medium whitespace-pre-line text-white transition-[top] duration-150"
            style=move || format!(
                "top:{};font-size:clamp(16px,4.2vh,48px);text-shadow:0 0 3px #000,0 0 3px #000,0 0 6px #000,0 1px 4px #000",
                if controls.get() { "5rem" } else { "4vh" },
            )
            data-second-subs
        >
            {move || shown.get().into_iter().map(|s| view! { <p>{s}</p> }).collect_view()}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(lines: &[Line], t: f64) -> Vec<String> {
        shown_at(lines, placed_are_signs(lines), t)
    }

    #[test]
    fn keeps_only_the_text() {
        let l = parse_line(r"Dialogue: 0,0:01:02.50,1:00:04.00,Default,,0,0,0,,{\i1\an8}Well,{\i0} hello\Nthere\hyou {\pub}").unwrap();
        assert_eq!((l.start, l.end, l.text.as_str(), l.placed), (62.5, 3604.0, "Well, hello\nthere you", false));
        assert!(parse_line(r"Dialogue: 0,0:00:01.00,0:00:02.00,S,,0,0,0,,{\pos(1,2)}SHOP").unwrap().placed);
        assert_eq!(parse_line(r"Dialogue: 0,0:00:01.00,0:00:02.00,S,,0,0,0,,{\an7\p1}m 0 0 l 5 5"), None);
        assert_eq!(parse_line(r"Dialogue: 0,0:00:01.00,0:00:02.00,S,,0,0,0,,{\an7}\N "), None);
        assert_eq!(parse_line("Dialogue: 0,0:00:01.00"), None);
        assert_eq!(parse_line("Dialogue: 0,0:00:01.00,0:00:02.00,S,,0,0,0,,a { b").unwrap().text, "a { b");
    }

    fn line(start: f64, text: &str, placed: bool) -> Line {
        Line { start, end: start + 2.0, text: text.into(), placed }
    }

    #[test]
    fn shows_lines_once_and_only_while_they_last() {
        let lines = [line(1.0, "a", false), line(1.0, "a", false), line(2.0, "b", false)];
        assert_eq!(at(&lines, 0.9), Vec::<String>::new());
        assert_eq!(at(&lines, 1.0), ["a"]);
        assert_eq!(at(&lines, 2.5), ["a", "b"]);
        assert_eq!(at(&lines, 3.0), ["b"]);
    }

    #[test]
    fn leaves_out_signs_unless_every_line_is_placed() {
        assert_eq!(at(&[line(1.0, "talk", false), line(1.0, "SHOP", true)], 1.5), ["talk"]);
        assert_eq!(at(&[line(1.0, "caption", true), line(1.5, "caption 2", true), line(9.0, "x", true)], 1.5), ["caption", "caption 2"]);
    }

    #[test]
    fn finds_the_same_tracks_in_the_next_episode() {
        let track = |id, lang: &str, title: &str, forced| SubtitleTrack {
            id,
            codec: "ass".into(),
            language: Some(lang.into()),
            title: Some(title.into()),
            default: false,
            forced,
        };
        let one = [track(1, "eng", "Signs", true), track(2, "eng", "Full", false), track(3, "jpn", "JP", false)];
        let key = |id| TrackKey::of(&one, id).unwrap();
        assert_eq!(find_pair(&(Some(key(3)), key(2)), &one), Some((Some(3), 2)));
        let two = [track(5, "eng", "Signs", true), track(6, "eng", "Dialogue", false), track(7, "jpn", "JP", false)];
        assert_eq!(find_pair(&(Some(key(3)), key(2)), &two), Some((Some(7), 6)), "the title changed");
        assert_eq!(find_pair(&(None, key(3)), &two), Some((None, 7)));
        assert_eq!(find_pair(&(Some(key(3)), key(2)), &two[..2]), None, "the main track is missing");
    }
}
