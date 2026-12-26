//! Page history holds only the state needed to return to a view. The catalog,
//! images and playback queue keep their own lifetimes.
use super::{App, Page, widgets::ShelfPosition};
use std::collections::HashMap;
use crate::backend::SearchSection;
use crate::model::Target;
use crate::ytm::Scope;

/// One card per visit, without retaining its artwork, title or collection.
#[derive(Clone, Copy, Debug)]
struct Anchor {
    index: usize,
    key: egui::Id,
    width: f32,
    offset: f32,
    gap: f32,
}

/// Read the real card rectangles during layout. Only the first unobscured card
/// and the previous anchor need an ID, even in a very large library.
pub(super) struct GridLayout {
    previous: Option<Anchor>,
    first: Option<Anchor>,
    matched: Option<Anchor>,
    width: f32,
    offset: f32,
    top: f32,
    home: bool,
    refresh: bool,
    pub(super) partial: bool,
    reveal: Option<egui::Id>,
    selected: Option<(f32, f32)>,
    bottom: f32,
}

impl GridLayout {
    pub(super) fn new(history: &History, width: f32, offset: f32, top: f32) -> Self {
        let previous = history.anchor.filter(|a| (a.offset - offset).abs() < 0.5);
        Self {
            previous, first: None, matched: None, width, offset, top,
            home: false, refresh: history.restore_rows, partial: false, reveal: history.reveal, selected: None, bottom: f32::INFINITY,
        }
    }

    pub(super) fn set_bottom(&mut self, bottom: f32) {
        self.bottom = bottom;
    }

    /// Keep a section fixed even when cards above it wrap or a refresh reorders shelves.
    pub(super) fn shelf(&mut self, index: usize, key: egui::Id, y: f32, end: f32) {
        self.home = true;
        if self.offset <= 0.0 {
            return;
        }
        let card = Anchor { index, key, width: self.width, offset: self.offset, gap: y - self.top };
        if self.previous.is_some_and(|old| old.key == key) {
            self.matched = Some(card);
        }
        // A trailing caption and its bottom spacing do not anchor the next full shelf.
        if self.first.is_none() && end > self.top + 96.0 {
            self.first = Some(card);
        }
    }

    pub(super) fn card(&mut self, index: usize, target: &Target, rect: egui::Rect) {
        let gap = rect.top() - self.top;
        let first = self.first.is_none() && gap >= 0.0;
        if self.reveal.is_none() && (self.offset <= 0.0 || (!first && self.previous.is_none_or(|a| a.index != index))) {
            return;
        }
        let key = match target {
            Target::Album(id) | Target::Playlist(id) | Target::Artist(id) => egui::Id::unique(id),
            Target::Song(_) => return,
        };
        if self.reveal == Some(key) {
            self.selected = Some((rect.top(), rect.bottom()));
        }
        if self.offset <= 0.0 {
            return;
        }
        let card = Anchor { index, key, width: self.width, offset: self.offset, gap };
        if first {
            self.first = Some(card);
        }
        // A sort, filter or refresh may have replaced the item at this index.
        if self.previous.is_some_and(|a| a.index == index && a.key == key) {
            self.matched = Some(card);
        }
    }

    fn resolve(self, max: f32) -> (Option<Anchor>, Option<f32>) {
        // Only a return trip reveals a chosen card. Ordinary resizing keeps the grid anchor.
        if let Some((top, bottom)) = self.selected {
            let shift = (bottom - self.bottom).max(0.0).min(top - self.top);
            let offset = (self.offset + shift).clamp(0.0, max.max(0.0));
            return (self.first, ((offset - self.offset).abs() >= 0.5).then_some(offset));
        }
        if let (Some(old), Some(mut card)) = (self.previous, self.matched) {
            if old.width != self.width || (self.home && (self.refresh || old.index != card.index || (old.gap - card.gap).abs() > 2.0)) {
                let offset = (self.offset + card.gap - old.gap).clamp(0.0, max.max(0.0));
                if (offset - self.offset).abs() >= 0.5 {
                    card.offset = offset;
                    card.gap = old.gap;
                    return (Some(card), Some(offset));
                }
            }
            // Keep the same item on a round trip, even if it is now mid-row.
            if self.home || card.gap >= 0.0 {
                return (Some(card), None);
            }
        }
        (self.first, None)
    }
}

#[derive(Clone, Debug, Default)]
struct HomeVisit {
    filter: Option<String>,
    rows: HashMap<egui::Id, ShelfPosition>,
}

#[derive(Debug)]
struct Visit {
    page: Page,
    scope: Scope,
    section: Option<SearchSection>,
    filter: String,
    offset: f32,
    anchor: Option<Anchor>,
    opened: Option<egui::Id>,
    home: HomeVisit,
}

impl Visit {
    fn opening(&mut self, destination: &Page) {
        if matches!(self.page, Page::Search(_)) && self.section.is_some()
            && let Page::Album(id) | Page::Artist(id) | Page::Playlist(id) = destination
        {
            self.opened = Some(egui::Id::unique(id));
        }
    }

    fn same_view(&self, other: &Self) -> bool {
        self.page == other.page && self.scope == other.scope && self.section == other.section && self.home.filter == other.home.filter
    }
}

#[derive(Default)]
struct SearchPositions {
    query: String,
    // At most six categories per source, even when the history branches.
    tabs: std::collections::HashMap<(Scope, Option<SearchSection>), (f32, Option<Anchor>)>,
}

impl SearchPositions {
    fn remember(&mut self, visit: &Visit) {
        let Page::Search(q) = &visit.page else { return };
        if self.query != *q {
            self.query.clone_from(q);
            self.tabs.clear();
        }
        self.tabs.insert((visit.scope, visit.section), (visit.offset, visit.anchor));
    }
}

#[derive(Default)]
pub(super) struct History {
    back: Vec<Visit>,
    forward: Vec<Visit>,
    search: SearchPositions,
    /// A loading placeholder can be much shorter than the page being restored.
    pub(super) restore_y: Option<f32>,
    anchor: Option<Anchor>,
    reveal: Option<egui::Id>,
    home: HomeVisit,
    pub(super) restore_rows: bool,
    // Home may arrive two shelves at a time. Remember a clamped position only
    // until the next batch or until the user moves away from that boundary.
    awaiting_more: Option<(Anchor, f32)>,
}

impl History {
    pub(super) fn home_filter(&self) -> Option<&str> {
        self.home.filter.as_deref()
    }

    pub(super) fn take_rows(&mut self) -> HashMap<egui::Id, ShelfPosition> {
        std::mem::take(&mut self.home.rows)
    }

    pub(super) fn moved_columns(&self) -> Vec<usize> {
        let mut columns: Vec<_> = self.home.rows.values().map(|pos| pos.column).collect();
        columns.sort_unstable();
        columns
    }

    pub(super) fn remember_row(&mut self, key: egui::Id, pos: ShelfPosition) {
        if pos == ShelfPosition::default() {
            self.home.rows.remove(&key);
        } else {
            self.home.rows.insert(key, pos);
        }
    }

    fn defer_if_partial(&mut self, grid: &GridLayout, max: f32) {
        if self.awaiting_more.is_some_and(|(_, boundary)| (grid.offset - boundary).abs() >= 0.5) {
            self.awaiting_more = None;
        }
        if grid.home && grid.partial && grid.refresh && let Some(old) = grid.previous {
            let target = grid.matched.map_or(old.offset, |row| grid.offset + row.gap - old.gap);
            self.awaiting_more = (target > max + 0.5 || grid.matched.is_none())
                .then_some((old, target.clamp(0.0, max.max(0.0))));
        }
    }

    pub(super) fn more_home_arrived(&mut self, offset: f32) {
        if let Some((old, boundary)) = self.awaiting_more.take()
            && self.restore_y.is_none() && (boundary - offset).abs() < 0.5
        {
            self.anchor = Some(old);
            self.restore_y = Some(old.offset);
            self.restore_rows = true;
        }
    }

    pub(super) fn finish_grid(&mut self, grid: GridLayout, max: f32, ctx: &egui::Context) {
        self.defer_if_partial(&grid, max);
        // Apply the new limit immediately. Otherwise the overscroll spring can
        // move the viewport on its own and look like fresh input during loading.
        let clamp = (grid.home && grid.refresh && grid.offset > max.max(0.0) + 0.5).then_some(max.max(0.0));
        let (anchor, correction) = grid.resolve(max);
        self.reveal = None;
        self.anchor = anchor;
        if let Some(y) = correction.or(clamp) {
            self.restore_y = Some(y);
            ctx.request_discard("preserve the visible card on grid reflow");
        }
    }

    pub(super) fn anchor_index(&self) -> Option<usize> {
        self.anchor.map(|a| a.index)
    }

    fn push(&mut self, current: Visit) {
        self.search.remember(&current);
        self.back.push(current);
        self.forward.clear();
        self.awaiting_more = None;
        self.restore_y = None;
        self.anchor = None;
        self.reveal = None;
    }

    // A branch discards Forward, but not the most recent position in each
    // tab of this query. Older queries can still be found in the history.
    fn search_position(&self, page: &Page, scope: Scope, section: Option<SearchSection>) -> (f32, Option<Anchor>) {
        if matches!(page, Page::Search(q) if *q == self.search.query)
            && let Some(position) = self.search.tabs.get(&(scope, section))
        {
            return *position;
        }
        self.back.iter().rev().chain(self.forward.iter().rev())
            .find(|v| v.page == *page && v.scope == scope && v.section == section)
            .map_or((0.0, None), |v| (v.offset, v.anchor))
    }

    fn previous(&mut self, current: Visit) -> Option<Visit> {
        let visit = self.back.pop()?;
        self.search.remember(&current);
        self.forward.push(current);
        Some(visit)
    }

    fn next(&mut self, mut current: Visit) -> Option<Visit> {
        let visit = self.forward.pop()?;
        current.opening(&visit.page);
        self.search.remember(&current);
        self.back.push(current);
        Some(visit)
    }

    pub(super) fn returns_home(&self) -> bool {
        self.back.last().is_some_and(|visit| visit.page == Page::Home)
    }

    pub(super) fn forget(&mut self, page: &Page) {
        if matches!(page, Page::Search(q) if *q == self.search.query) {
            self.search = SearchPositions::default();
        }
        for stack in [&mut self.back, &mut self.forward] {
            stack.retain(|v| &v.page != page);
            stack.dedup_by(|a, b| a.same_view(b));
        }
    }

    pub(super) fn reset_account(&mut self) {
        self.search = SearchPositions::default();
        self.home = HomeVisit::default();
        self.restore_rows = true;
        for stack in [&mut self.back, &mut self.forward] {
            for visit in stack.iter_mut() {
                visit.filter.clear();
                visit.home = HomeVisit::default();
                visit.opened = None;
                visit.anchor = None;
                if visit.page == Page::Home {
                    visit.offset = 0.0;
                }
                if visit.scope != Scope::Everywhere {
                    visit.scope = Scope::Everywhere;
                    visit.section = None;
                    visit.offset = 0.0;
                }
            }
            stack.dedup_by(|a, b| a.same_view(b));
        }
        self.awaiting_more = None;
        self.restore_y = None;
        self.anchor = None;
        self.reveal = None;
    }
}

impl App {
    fn current_visit(&self) -> Visit {
        Visit {
            page: self.page.clone(),
            scope: match &self.page {
                Page::Search(q) => self.scope_for(q),
                _ => Scope::Everywhere,
            },
            section: self.search_all_shown(),
            filter: self.find.filter_for(&self.page).to_owned(),
            offset: self.navigation.restore_y.unwrap_or(self.page_scrolled),
            anchor: self.navigation.anchor,
            opened: None,
            home: if self.page == Page::Home { self.navigation.home.clone() } else { HomeVisit::default() },
        }
    }

    pub(super) fn remember_page(&mut self) {
        self.remember_destination(None);
    }

    pub(super) fn remember_destination(&mut self, destination: Option<&Page>) {
        let mut visit = self.current_visit();
        if let Some(page) = destination {
            visit.opening(page);
        }
        self.navigation.push(visit);
        self.search_all = None;
        self.page_scrolled = 0.0;
    }

    pub(super) fn select_search_category(&mut self, section: Option<SearchSection>) {
        let Page::Search(q) = &self.page else { return };
        if section == self.search_all_shown() {
            return;
        }
        let scope = self.scope_for(q);
        let expanded = section.map(|s| (q.clone(), scope, s));
        let (offset, anchor) = self.navigation.search_position(&self.page, scope, section);
        self.remember_page();
        self.navigation.restore_y = Some(offset);
        self.navigation.anchor = anchor;
        self.search_all = expanded;
        self.autoscroll.cancel();
        self.reset_search();
        self.page_changed = -1.0;
    }

    pub(super) fn submit_search(&mut self, q: String, scope: Scope) {
        if q.is_empty() || (scope != Scope::Everywhere && !self.logged_in
            && !(self.search_sources() && self.scoped.iter().any(|r| r.query == q && r.scope == scope))) {
            return;
        }
        let same_term = matches!(&self.page, Page::Search(term) if term == &q);
        if same_term && self.scope_for(&q) == scope {
            self.go(Page::Search(q));
            return;
        }
        let section = if same_term { self.search_all_shown() } else { None };
        let page = Page::Search(q.clone());
        let (offset, anchor) = self.navigation.search_position(&page, scope, section);
        self.remember_page();
        self.settings_open = false;
        self.np_open = false;
        self.navigation.restore_y = Some(offset);
        self.navigation.anchor = anchor;
        self.page = page;
        self.search_scope = (q.clone(), scope);
        self.search_all = section.map(|s| (q, scope, s));
        self.page_loaded();
    }

    /// A filter is part of a Home visit. Its parameters, not its localized title,
    /// are what the service needs when revisiting or reloading it.
    pub(super) fn select_home_filter(&mut self, filter: Option<String>) {
        if self.page != Page::Home || filter == self.navigation.home.filter {
            return;
        }
        self.remember_page();
        self.navigation.restore_y = Some(0.0);
        self.show_home_visit(HomeVisit { filter, ..HomeVisit::default() });
        self.autoscroll.cancel();
        self.load_failed = false;
        self.offline = false;
        self.request_home();
    }

    fn show_home_visit(&mut self, home: HomeVisit) {
        if self.navigation.home.filter != home.filter {
            // The old continuation, rows and backdrop belong to another feed.
            if let Some(h) = &mut self.home {
                h.shelves.clear();
                h.continuation = None;
                h.loading_more = None;
                h.picks_loading = false;
                for c in &mut h.chips {
                    c.selected = home.filter.is_some() && home.filter == c.params;
                }
            }
            self.home_loading = false;
            self.home_stale = true;
        }
        self.navigation.home = home;
        self.navigation.restore_rows = true;
    }

    fn restore_visit(&mut self, visit: Visit) {
        let same_search = matches!(&visit.page, Page::Search(q) if self.scope_for(q) == visit.scope) && visit.page == self.page;
        self.page = visit.page;
        self.search_all = None;
        if let Page::Search(q) = &self.page {
            self.search_scope = (q.clone(), visit.scope);
            self.search_all = visit.section.map(|section| (q.clone(), visit.scope, section));
        }
        self.find.restore_filter(&self.page, visit.filter);
        self.navigation.awaiting_more = None;
        self.navigation.restore_y = Some(visit.offset);
        self.navigation.anchor = visit.anchor;
        self.navigation.reveal = visit.opened;
        if self.page == Page::Home {
            self.show_home_visit(visit.home);
        }
        if same_search {
            // Moving between the results and their sections needs no new request.
            self.reset_search();
            self.page_changed = -1.0;
        } else {
            self.page_loaded();
        }
    }

    pub(super) fn can_nav_back(&self) -> bool {
        self.fullscreen || self.np_open || self.settings_open || !self.navigation.back.is_empty()
    }

    pub(super) fn can_nav_forward(&self) -> bool {
        !self.fullscreen && !self.np_open && !self.settings_open && !self.navigation.forward.is_empty()
    }

    pub(super) fn previous_page(&mut self) {
        if !self.navigation.back.is_empty() && let Some(visit) = self.navigation.previous(self.current_visit()) {
            self.restore_visit(visit);
        }
    }

    pub(super) fn nav_forward(&mut self) {
        if self.can_nav_forward() && let Some(visit) = self.navigation.next(self.current_visit()) {
            self.restore_visit(visit);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visit(page: Page) -> Visit {
        Visit { page, scope: Scope::Everywhere, section: None, filter: String::new(), offset: 0.0, anchor: None, opened: None, home: HomeVisit::default() }
    }

    fn rect(y: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(0.0, y), egui::Vec2::splat(180.0))
    }

    #[test]
    fn a_reflow_keeps_the_same_card_across_a_partial_row_and_back() {
        let album = Target::Album("anchor".into());
        let mut history = History::default();
        let mut wide = GridLayout::new(&history, 956.0, 770.0, 64.0);
        wide.card(8, &Target::Album("clipped".into()), rect(-120.0));
        wide.card(12, &album, rect(140.0));
        (history.anchor, _) = wide.resolve(2000.0);
        assert_eq!(history.anchor_index(), Some(12));
        let mut narrow = GridLayout::new(&history, 600.0, 770.0, 64.0);
        narrow.card(9, &Target::Album("other".into()), rect(140.0));
        narrow.card(12, &album, rect(400.0));
        let (anchor, y) = narrow.resolve(2200.0);
        assert_eq!(y, Some(1030.0));
        history.anchor = anchor;
        let mut wider = GridLayout::new(&history, 1080.0, 1030.0, 64.0);
        wider.card(10, &Target::Album("start".into()), rect(-380.0));
        wider.card(12, &album, rect(-380.0));
        let (anchor, y) = wider.resolve(1500.0);
        assert_eq!(y, Some(510.0));
        history.anchor = anchor;
        let mut stable = GridLayout::new(&history, 1080.0, 510.0, 64.0);
        stable.card(10, &Target::Album("start".into()), rect(140.0));
        stable.card(12, &album, rect(140.0));
        let (anchor, y) = stable.resolve(1500.0);
        assert_eq!(y, None);
        assert_eq!(anchor.unwrap().index, 12);
        history.anchor = anchor;
        let mut back = GridLayout::new(&history, 956.0, 510.0, 64.0);
        back.card(12, &album, rect(400.0));
        assert_eq!(back.resolve(2000.0).1, Some(770.0));
    }

    #[test]
    fn reflow_respects_scroll_changes_missing_cards_and_content_limits() {
        let album = Target::Album("anchor".into());
        let mut history = History::default();
        let mut grid = GridLayout::new(&history, 900.0, 500.0, 60.0);
        grid.card(8, &album, rect(100.0));
        (history.anchor, _) = grid.resolve(900.0);
        for (offset, width, target, expected) in [
            (500.0, 600.0, &album, Some(650.0)),
            (500.0, 900.0, &album, None),
            (505.0, 600.0, &album, None),
            (500.0, 600.0, &Target::Album("new".into()), None),
            (0.0, 600.0, &album, None),
        ] {
            let mut next = GridLayout::new(&history, width, offset, 60.0);
            next.card(8, target, rect(360.0));
            assert_eq!(next.resolve(650.0).1, expected);
        }
        history.reset_account();
        assert!(history.anchor.is_none());
    }

    #[test]
    fn discover_is_a_separate_stop_and_a_new_trip_replaces_forward() {
        let mut history = History::default();
        history.push(visit(Page::Explore));
        history.push(visit(Page::Home));
        assert!(history.returns_home());
        let home = history.previous(visit(Page::Discover)).unwrap();
        assert_eq!(home.page, Page::Home);
        assert_eq!(history.next(home).unwrap().page, Page::Discover);
        let home = history.previous(visit(Page::Discover)).unwrap();
        history.push(home);
        assert!(history.next(visit(Page::Explore)).is_none());
    }

    #[test]
    fn home_keeps_the_section_when_a_row_folds_and_releases_it_on_manual_scroll() {
        let releases = egui::Id::unique("releases");
        let albums = egui::Id::unique("albums");
        let mut history = History::default();
        let mut initial = GridLayout::new(&history, 956.0, 630.0, 64.0);
        initial.shelf(0, releases, -300.0, 128.0);
        initial.shelf(1, albums, 96.0, 418.0);
        (history.anchor, _) = initial.resolve(1400.0);
        let mut folded = GridLayout::new(&history, 1092.0, 630.0, 64.0);
        folded.shelf(1, albums, -160.0, 162.0);
        folded.shelf(2, releases, 162.0, 484.0);
        let (anchor, y) = folded.resolve(1100.0);
        assert_eq!(y, Some(374.0));
        history.anchor = anchor;
        // A refresh can insert a different section before the old one.
        let mut reordered = GridLayout::new(&history, 1092.0, 374.0, 64.0);
        reordered.shelf(0, releases, -100.0, 222.0);
        reordered.shelf(2, albums, 222.0, 544.0);
        assert_eq!(reordered.resolve(1100.0).1, Some(500.0));
        let mut moved = GridLayout::new(&history, 1092.0, 390.0, 64.0);
        moved.shelf(2, albums, 222.0, 544.0);
        assert_eq!(moved.resolve(1100.0).1, None);
        let mut gone = GridLayout::new(&history, 1092.0, 374.0, 64.0);
        gone.shelf(0, releases, -100.0, 222.0);
        let (next, y) = gone.resolve(1100.0);
        assert_eq!((next.unwrap().key, y), (releases, None));
    }

    #[test]
    fn a_partial_home_may_resume_at_the_next_batch_unless_the_user_moved() {
        let key = egui::Id::unique("recents");
        let anchor = Anchor { key, index: 1, gap: 16.0, offset: 420.0, width: 956.0 };
        for offset in [187.0, 130.0] {
            let mut history = History { anchor: Some(anchor), restore_rows: true, ..Default::default() };
            let mut first = GridLayout::new(&history, 956.0, 420.0, 64.0);
            first.partial = true;
            first.shelf(0, egui::Id::unique("new"), -240.0, 80.0);
            history.defer_if_partial(&first, 187.0);
            history.more_home_arrived(offset);
            if offset == 187.0 {
                assert_eq!(history.restore_y, Some(420.0));
                let mut next = GridLayout::new(&history, 956.0, 420.0, 64.0);
                next.shelf(2, key, 408.0, 735.0);
                assert_eq!(next.resolve(940.0).1, Some(748.0));
            } else {
                assert_eq!(history.restore_y, None);
            }
        }
    }

    #[test]
    fn a_return_reveals_only_the_selected_card_when_clipped() {
        let album = Target::Album("selected".into());
        let history = History { reveal: Some(egui::Id::unique("selected")), ..Default::default() };
        for (y, offset, expected) in [(240.0, 400.0, None), (600.0, 400.0, Some(580.0)),
                                     (700.0, 0.0, Some(280.0)), (40.0, 400.0, Some(360.0))] {
            let mut grid = GridLayout::new(&history, 720.0, offset, 80.0);
            grid.set_bottom(600.0);
            grid.card(0, &Target::Album("other".into()), rect(92.0));
            grid.card(13, &album, rect(y));
            assert_eq!(grid.resolve(800.0).1, expected);
        }
        let mut missing = GridLayout::new(&history, 720.0, 400.0, 80.0);
        missing.card(13, &Target::Album("new".into()), rect(800.0));
        assert_eq!(missing.resolve(900.0).1, None);
    }

    #[test]
    fn forwarding_to_the_album_remembers_the_selection_for_the_next_return() {
        let mut history = History::default();
        let mut results = visit(Page::Search("a".into()));
        results.section = Some(SearchSection::Albums);
        history.forward.push(visit(Page::Album("choice".into())));
        let album = history.next(results).unwrap();
        assert_eq!(history.previous(album).unwrap().opened, Some(egui::Id::unique("choice")));
    }

    #[test]
    fn distinct_home_filters_restore_in_order_and_clear_on_account_change() {
        let mut history = History::default();
        let filtered = |name: &str| Visit {
            home: HomeVisit { filter: Some(name.into()), ..HomeVisit::default() }, ..visit(Page::Home)
        };
        history.push(visit(Page::Explore));
        history.push(visit(Page::Home));
        history.push(filtered("relax"));
        history.forget(&Page::Discover);
        let relax = history.previous(filtered("focus")).unwrap();
        assert_eq!(relax.home.filter.as_deref(), Some("relax"));
        let general = history.previous(relax).unwrap();
        assert_eq!(general.home.filter, None);
        let relax = history.next(general).unwrap();
        assert_eq!(relax.home.filter.as_deref(), Some("relax"));
        let focus = history.next(relax).unwrap();
        assert_eq!(focus.home.filter.as_deref(), Some("focus"));
        history.push(focus);
        history.home.filter = Some("new".into());
        history.reset_account();
        assert_eq!(history.home_filter(), None);
        assert!(history.back.iter().all(|v| v.home.filter.is_none()));
        assert_eq!(history.back.len(), 2);
    }

    #[test]
    fn switching_categories_only_reuses_the_matching_query_scope_and_section() {
        let mut history = History::default();
        let q = Page::Search("piano".into());
        let albums = Some(SearchSection::Albums);
        history.push(Visit { offset: 75.0, ..visit(q.clone()) });
        history.push(Visit { offset: 500.0, section: albums, ..visit(q.clone()) });
        history.push(Visit { offset: 240.0, section: albums, scope: Scope::Library, ..visit(q.clone()) });
        history.push(Visit { offset: 830.0, section: albums, ..visit(q.clone()) });
        assert_eq!(history.search_position(&q, Scope::Everywhere, None).0, 75.0);
        assert_eq!(history.search_position(&q, Scope::Everywhere, albums).0, 830.0);
        assert_eq!(history.search_position(&q, Scope::Library, albums).0, 240.0);
        assert_eq!(history.search_position(&q, Scope::Uploads, albums).0, 0.0);
        assert_eq!(history.search_position(&Page::Search("guitar".into()), Scope::Everywhere, albums).0, 0.0);
        history.reset_account();
        assert_eq!(history.search_position(&q, Scope::Library, albums).0, 0.0);
    }

    #[test]
    fn switching_directly_after_back_can_restore_a_tab_from_forward() {
        let mut history = History::default();
        let q = Page::Search("piano".into());
        let songs = Some(SearchSection::Songs);
        history.push(Visit { offset: 75.0, section: songs, ..visit(q.clone()) });
        history.push(visit(q.clone()));
        history.previous(Visit { offset: 320.0, section: songs, ..visit(q.clone()) }).unwrap();
        assert_eq!(history.search_position(&q, Scope::Everywhere, songs).0, 320.0);
        history.push(visit(q.clone()));
        assert!(history.forward.is_empty());
        assert_eq!(history.search_position(&q, Scope::Everywhere, songs).0, 320.0);
        history.forget(&q);
        assert_eq!(history.search_position(&q, Scope::Everywhere, songs).0, 0.0);
    }

    #[test]
    fn an_expanded_search_and_filtered_album_survive_both_directions() {
        let mut history = History::default();
        let results = Page::Search("artist".into());
        history.push(visit(results.clone()));
        history.push(Visit { section: Some(SearchSection::Albums), offset: 770.0, ..visit(results) });
        let album = Visit { filter: "lucky".into(), ..visit(Page::Album("first".into())) };
        let grid = history.previous(album).unwrap();
        let all = history.previous(grid).unwrap();
        assert_eq!(all.section, None);
        let grid = history.next(all).unwrap();
        assert_eq!(grid.section, Some(SearchSection::Albums));
        assert_eq!(grid.offset, 770.0);
        assert_eq!(history.next(grid).unwrap().filter, "lucky");
    }

    #[test]
    fn account_switch_discards_private_filters_and_scopes() {
        let mut history = History::default();
        history.push(Visit { filter: "private".into(), ..visit(Page::Album("a".into())) });
        history.push(Visit { scope: Scope::Library, section: Some(SearchSection::Songs), ..visit(Page::Search("q".into())) });
        history.reset_account();
        assert_eq!(history.back[0].filter, "");
        assert_eq!(history.back[1].scope, Scope::Everywhere);
        assert_eq!(history.back[1].section, None);
    }
}
