use super::*;

#[component]
pub(super) fn ReaderSection() -> impl IntoView {
    let prefs = setting(|s| s.default_reader);
    view! {
        <Card title=t("settings.reader") hint=t("settings.reader_hint")>
            <Row label=t("settings.layout")>
                <select class=SELECT on:change=move |e| {
                    let m = match event_target_value(&e).as_str() { "double" => ReaderMode::Double, "strip" => ReaderMode::Strip, _ => ReaderMode::Paged };
                    update_settings(move |s| s.default_reader.mode = m)
                }>
                    <option value="paged" selected=move || prefs.get().mode == ReaderMode::Paged>{t("reader.paged")}</option>
                    <option value="double" selected=move || prefs.get().mode == ReaderMode::Double>{t("reader.double")}</option>
                    <option value="strip" selected=move || prefs.get().mode == ReaderMode::Strip>{t("reader.strip")}</option>
                </select>
            </Row>
            <Row label=t("settings.fit")>
                <select class=SELECT on:change=move |e| {
                    let f = match event_target_value(&e).as_str() { "width" => ReaderFit::Width, "original" => ReaderFit::Original, _ => ReaderFit::Height };
                    update_settings(move |s| s.default_reader.fit = f)
                }>
                    <option value="height" selected=move || prefs.get().fit == ReaderFit::Height>{t("reader.fit_height")}</option>
                    <option value="width" selected=move || prefs.get().fit == ReaderFit::Width>{t("reader.fit_width")}</option>
                    <option value="original" selected=move || prefs.get().fit == ReaderFit::Original>{t("reader.original")}</option>
                </select>
            </Row>
            <Row label=t("settings.reading_direction")>
                <select class=SELECT on:change=move |e| {
                    let d = if event_target_value(&e) == "ltr" { ReadingDirection::Ltr } else { ReadingDirection::Rtl };
                    update_settings(move |s| s.default_reader.direction = d)
                }>
                    <option value="rtl" selected=move || prefs.get().direction == ReadingDirection::Rtl>{t("reader.rtl")}</option>
                    <option value="ltr" selected=move || prefs.get().direction == ReadingDirection::Ltr>{t("reader.ltr")}</option>
                </select>
            </Row>
            <SwitchRow label=t("settings.auto_next") hint=t("settings.auto_next_hint") value=setting(|s| s.default_reader.auto_next) set=|s, v| s.default_reader.auto_next = v/>
            <Row label=t("settings.scroll_speed") hint=t("settings.scroll_speed_hint")>
                <span class="w-10 text-right text-xs tabular-nums text-muted">{move || format!("{} / 10", prefs.get().scroll_speed)}</span>
                <input type="range" min="1" max="10" class="w-40 accent-[var(--accent-9)]" prop:value=move || prefs.get().scroll_speed.to_string()
                    on:change=move |e| {
                        let v = event_target_value(&e).parse::<u8>().unwrap_or(4).clamp(1, 10);
                        update_settings(move |s| s.default_reader.scroll_speed = v)
                    }/>
            </Row>
        </Card>
    }
}
