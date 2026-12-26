//! Search controls that stay above the scrolling results.
use super::{Action, App, Color32, Scope, SearchSection, Ui, icon, named, onda, theme, vec2, widgets};

#[derive(Clone, Copy)]
pub(super) struct Top<'a> {
    pub width: f32,
    pub height: f32,
    pub accent: Color32,
    pub artist: Option<&'a crate::backend::SearchArtist>,
    pub busy: bool,
}

impl Top<'_> {
    pub(super) fn draw_artist(self, ui: &mut Ui, rect: egui::Rect, id: &str, card: &super::Card, acts: &mut Vec<Action>) {
        if !ui.is_rect_visible(rect) {
            return;
        }
        let artist = self.artist.filter(|a| a.id == id);
        if let Some(a) = artist.filter(|a| !a.banner.is_empty()) {
            onda::photo(ui, rect, &a.banner, self.accent, 0.26);
        } else {
            onda::portrait(ui, rect, card, self.accent);
        }
        let compact = rect.height() < 190.0;
        let inner = rect.shrink(if compact { 12.0 } else { 22.0 });
        let buttons = inner.bottom() - 40.0;
        let detail = artist.and_then(|a| a.subscribers).map(|s| crate::tr!("status-subscribers", count = s, shown = crate::i18n::count(s)));
        let line = detail.as_deref().unwrap_or_else(|| card.subtitle.split_once(" • ").map_or(&card.subtitle, |(_, audience)| audience));
        let has_line = !compact && !line.is_empty() && !line.eq_ignore_ascii_case(tr!("ui-artist"));
        let size = if compact { 26.0 } else { (rect.width() * 0.105).clamp(30.0, 46.0) };
        let title = widgets::galley(ui, &card.title, theme::bold(size), Color32::WHITE, inner.width());
        let left = inner.left();
        let y = (buttons - title.size().y - if has_line { 46.0 } else { 15.0 }).max(inner.top() + 18.0);
        let dim = Color32::from_rgb(227, 227, 241);
        widgets::text_at(ui, egui::pos2(left, y - 18.0), tr!("ui-artist"), theme::semibold(14.0), dim, inner.width());
        widgets::galley_tipped(ui, egui::pos2(left, y), title, Color32::WHITE, &card.title);
        if has_line {
            widgets::text_at(ui, egui::pos2(left, buttons - 38.0), line, theme::regular(14.0), dim, inner.width());
        }
        onda::padded(ui, inner.with_min_y(buttons), |ui| {
            ui.horizontal(|ui| {
                super::play_pill(ui, acts, &card.target, || Some(Action::PlayCollection(card.target.clone(), false)));
                if let Some(a) = artist.filter(|a| a.channel_id.is_some())
                    && ui.available_width() > 84.0
                {
                    let label = if a.subscribed { tr!("ui-subscribed") } else { tr!("ui-subscribe") };
                    let glyph = if a.subscribed { icon::CHECK } else { icon::USER };
                    let small = ui.available_width() < widgets::pill_width(ui, label, Some(glyph)) + 48.0;
                    if ui.add_enabled_ui(!self.busy, |ui| onda::compact_action(ui, label, glyph, small)).inner {
                        acts.push(Action::SubscribeFromSearch(id.to_owned(), !a.subscribed));
                    }
                }
                if ui.available_width() >= 38.0 {
                    let more = widgets::more_pill(ui, tr!("ui-more-options"));
                    widgets::menu_popup(&more).show(|ui| widgets::card_menu_contents(ui, card, false, None, acts));
                }
            });
        });
    }
}

pub(super) fn preview_rows(ui: &Ui) -> crate::preset::RowLook {
    let mut look = crate::preset::active().app.row_look.clone();
    look.height = ((ui.ctx().content_rect().height() - 760.0) * 0.06 + 45.0).clamp(44.0, 56.0);
    look.thumb_px = (look.height - 8.0).min(42.0);
    look.separator = 0.065;
    look
}

/// Keep the query when broadening a search. Only a new search clears it.
pub(super) fn empty(app: &mut App, ui: &mut Ui, q: &str, scope: Scope) {
    let room = ui.clip_rect().bottom() - app.page_insets[1] - ui.cursor().top();
    ui.add_space(((room - 146.0) / 2.0).max(8.0));
    ui.vertical_centered(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(32.0, 32.0), egui::Sense::hover());
        widgets::icon_at(ui, r.center(), icon::SEARCH, 27.0, theme::text_dim());
        let heading = crate::tr!("nav-search-empty", query = q);
        ui.add(egui::Label::new(egui::RichText::new(heading).font(theme::bold(22.0))).truncate());
        ui.label(egui::RichText::new(tr!("nav-search-try-again")).color(theme::text_dim()));
        ui.add_space(10.0);
        let label = if scope != Scope::Everywhere {
            tr!("nav-search-all-music")
        } else if app.search_all_shown().is_some() {
            tr!("nav-search-all-categories")
        } else if app.logged_in {
            tr!("nav-search-recent")
        } else {
            tr!("nav-clear-search")
        };
        if widgets::pill(ui, label, None, false).clicked() {
            if scope != Scope::Everywhere {
                app.actions.push(Action::SearchIn(q.to_owned(), Scope::Everywhere));
            } else if app.search_all_shown().is_some() {
                app.actions.push(Action::SearchCategory(None));
            } else {
                app.reset_search();
                app.search_text.clear();
                app.search_refocus = true;
            }
        }
    });
}

pub(super) fn show_all(ui: &mut Ui) -> bool {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let label = tr!("nav-show-all");
        let text = widgets::galley(ui, label, theme::semibold(13.5), Color32::PLACEHOLDER, ui.available_width() - 26.0);
        let (r, resp) = ui.allocate_exact_size(vec2(text.size().x + 24.0, 32.0), egui::Sense::click());
        let resp = named(resp, label).on_hover_cursor(egui::CursorIcon::PointingHand);
        let fg = if resp.hovered() { theme::text() } else { theme::text_dim() };
        widgets::icon_at(ui, r.right_center() - vec2(8.0, 0.0), icon::CHEVRON_RIGHT, 14.0, fg);
        ui.painter().galley(r.left_center() - vec2(0.0, text.size().y / 2.0), text, fg);
        widgets::focus_ring(ui, &resp, r, 8.0);
        resp.clicked()
    })
    .inner
}

/// Keep the service's ranking and fill gaps from the already loaded albums.
pub(super) fn albums(ui: &mut Ui, id: &str, results: &super::SearchResults, acts: &mut Vec<Action>) -> bool {
    let width = ui.available_width();
    let (n, side) = onda::columns(width, if width > 880.0 { 166.0 } else { 132.0 }, 7);
    let mut cards: Vec<_> = results.albums.iter().collect();
    for extra in &results.all_albums {
        if cards.len() >= n {
            break;
        }
        if let super::Target::Album(id) = &extra.target
            && !cards.iter().any(|card| matches!(&card.target, super::Target::Album(a) if a == id))
        {
            cards.push(extra);
        }
    }
    ui.add_space(11.0);
    let clicked = ui
        .horizontal(|ui| {
            onda::heading(ui, tr!("nav-albums-singles"));
            show_all(ui)
        })
        .inner;
    ui.add_space(4.0);
    widgets::h_scroll(ui, id, 0, cards.len(), side, onda::GAP, |ui| {
        ui.spacing_mut().item_spacing.x = onda::GAP;
        for card in cards {
            widgets::card(ui, card, side, false, None, acts);
        }
    });
    clicked
}

pub(super) fn categories(app: &mut App, ui: &mut Ui, q: &str, scope: Scope, selected: Option<SearchSection>) {
    let accent = theme::lerp_color(Color32::from_rgb(193, 176, 255), app.accent_color(), 0.21);
    ui.scope(|ui| {
        ui.set_max_width((ui.available_width() - f32::from(crate::preset::rubioh::INSET)).max(0.0));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
            for (section, label) in [
                (None, tr!("nav-all-results")),
                (Some(SearchSection::Songs), tr!("nav-songs")),
                (Some(SearchSection::Artists), tr!("nav-artists")),
                (Some(SearchSection::Albums), tr!("nav-albums")),
                (Some(SearchSection::Playlists), tr!("nav-playlists")),
                (Some(SearchSection::Videos), tr!("nav-videos")),
            ] {
                if section == Some(SearchSection::Videos) && app.hide_search_videos {
                    continue;
                }
                let active = selected == section;
                let fg = if active { theme::on_fill(accent) } else { theme::text() };
                let text = egui::RichText::new(label).font(theme::semibold(13.5)).color(fg);
                let button = egui::Button::new(text)
                    .min_size(vec2(46.0, 34.0))
                    .corner_radius(17)
                    .selected(active)
                    .fill(if active { accent } else { theme::glass(0.065) })
                    .stroke((1.0, theme::glass(if active { 0.25 } else { 0.09 })));
                ui.spacing_mut().button_padding.x = 14.0;
                if ui.add(button).clicked() && !active {
                    app.actions.push(Action::SearchCategory(section));
                }
            }
            let (glyph, name) = match scope {
                Scope::Everywhere => return,
                Scope::Library => (icon::LIBRARY, tr!("nav-library")),
                Scope::Uploads => (icon::UPLOAD, tr!("nav-uploads")),
            };
            let title = crate::tr!("nav-search-remove-scope", scope = name);
            let text = widgets::galley(ui, name, theme::semibold(13.0), theme::text(), ui.max_rect().width() - 66.0);
            let width = text.size().x + 62.0;
            let remaining = ui.available_size_before_wrap().x;
            ui.add_space((remaining - width - 1.0).max(0.0));
            let (r, resp) = ui.allocate_exact_size(vec2(width, 34.0), egui::Sense::click());
            let resp = named(resp, &title).on_hover_text(title).on_hover_cursor(egui::CursorIcon::PointingHand);
            ui.painter().rect_filled(r, 17.0, theme::with_alpha(accent, if resp.hovered() { 0.32 } else { 0.19 }));
            onda::outline(ui, r, 17.0);
            widgets::icon_at(ui, r.left_center() + vec2(16.0, 0.0), glyph, 15.0, theme::text());
            ui.painter().galley(r.center() - text.size() / 2.0, text, theme::text());
            widgets::icon_at(ui, r.right_center() - vec2(16.0, 0.0), icon::X, 14.0, theme::text());
            widgets::focus_ring(ui, &resp, r, 17.0);
            if resp.clicked() {
                app.actions.push(Action::SearchIn(q.to_owned(), Scope::Everywhere));
            }
        });
    });
    ui.add_space(if onda::short_window(ui) { 2.0 } else { 8.0 });
}
