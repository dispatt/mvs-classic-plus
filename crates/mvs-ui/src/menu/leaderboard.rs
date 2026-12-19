//! (the fork's own) The relay's leaderboard (modal id `leaderboard`, from the profile's LEADERBOARDS button), a window
//! in the look of the live game's leaderboards (`window_look`): the list's heading ("Top 100" and the stat columns'
//! titles), then a row a player: place, the portrait of the fighter they played most, name, and wins, losses, win
//! rate and ring-outs where the live game showed a fighter and MMR. This player's own row is marked in yellow, and
//! shown under the list when it is not in it. The relay's order (mvs-relay `board`): win rate, then wins, ring-outs,
//! damage (kept for the order, not shown). One table: no Teams and 1v1 tabs. The cross, the cancel (Esc, the pad's
//! back) and the corner's hint close it.
//!
//! The menus ask through the online hub (`OnlineCmd::Board`) when the window opens, and draw each new answer
//! (`OnlineView::board`). A relay without a leaderboard (the official one, an older one) says so.

use std::any::Any;

use mvs_protocol::relay_wire::{BoardAnswer, BoardRow, LEADERBOARD_LIMIT};

use super::controller::{Controller, Cx, Handler};
use super::custom_text;
use super::list_look::{add, block, plain, set, sized};
use super::manager::{Manager, Modal};
use super::online::{BoardView, BrowseNote, OnlineCmd};
use super::screens::stage_select::tree::col;
use super::widgets::badges::int_text;
use super::widgets::common::{ModalBase, fill_page};
use super::widgets::controls::find;
use super::widgets::controls::interactor::batch_set_context;
use super::widgets::nav::{GlobalNav, live};
use super::widgets::profile::character_of;
use super::widgets::social::SocialPanel;
use super::window_look::{self as look, Column, FACE, Row, WHITE, Window, YELLOW, cell, fill_words, words};
use crate::slate::{HAlign, Margin, VAlign, WidgetId};
use mvs_net::service::api::BrowseWhy;

/// The screen's class (drawn on WBP_CustomGame's tree, `view.rs` TREE_OF) and its modal id.
pub const CLASS: &str = "LeaderboardScreen";
pub const MODAL_ID: &str = "leaderboard";

const H_CLOSE: u32 = 1;
const H_SCROLL: u32 = 2;

/// A row's room before the place's right edge, the gaps around the fighter's tile and the tile.
const PLACE_W: f64 = 140.0;
const TILE_GAP: f64 = 16.0;
const TILE: f64 = 89.0;
const NAME_GAP: f64 = 15.0;
/// A stat column's width (its words at its right).
const STAT_W: f64 = 160.0;
/// The gap before this player's own row under the list.
const MINE_GAP: f64 = 26.0;
/// The words' sizes.
const PLACE_FONT: f64 = 21.0;
const NAME_FONT: f64 = 23.0;
const STAT_FONT: f64 = 22.0;
/// The fighter's tile behind the portrait.
const TILE_BG: u32 = 0x30357a;

/// The words of a row's columns: place, name, wins, losses, win rate, ring-outs.
pub fn row_words(r: &BoardRow) -> [String; 6] {
    let name = if r.name.is_empty() { custom_text::LEADERBOARD_NO_NAME.to_owned() } else { r.name.clone() };
    [
        format!("{}.", r.place),
        name,
        int_text(r.wins as f64),
        int_text(r.losses as f64),
        format!("{:.0}%", r.win_rate() * 100.0),
        int_text(r.ringouts as f64),
    ]
}

/// The line the window shows in place of the list (None: the list).
pub fn status_line(v: &BoardView) -> Option<&'static str> {
    match (&v.board, &v.why) {
        (Some(b), _) if b.rows.is_empty() => Some(custom_text::LEADERBOARD_EMPTY),
        (Some(_), _) => None,
        (None, Some(BrowseNote::Net(BrowseWhy::Offline { .. } | BrowseWhy::ListOff { .. }) | BrowseNote::NoApp)) => {
            Some(custom_text::LEADERBOARD_OFFLINE)
        }
        (None, Some(BrowseNote::NoAnswer)) => Some(custom_text::LEADERBOARD_NO_ANSWER),
        (None, Some(_)) => Some(custom_text::LEADERBOARD_NONE),
        (None, None) => Some(custom_text::LEADERBOARD_LOADING),
    }
}

/// The leaderboard screen.
#[derive(Debug, Default)]
pub struct LeaderboardScreen {
    base: ModalBase,
    shown: bool,
    /// The answer drawn (None: none yet).
    drawn: Option<BoardView>,
    rows: Vec<WidgetId>,
    /// The window, made at the screen's start.
    window: Option<Window>,
}

impl LeaderboardScreen {
    pub fn make(_cx: &mut Cx<'_>) -> Box<dyn Controller> {
        Box::new(LeaderboardScreen::default())
    }

    fn ask(cx: &mut Cx<'_>) {
        cx.online(OnlineCmd::Board);
    }

    /// The fighter `key`'s portrait on its tile (a mod's the roster lacks, or none: the tile alone).
    fn tile(cx: &mut Cx<'_>, key: &str) -> WidgetId {
        let b = sized(cx, "FighterTile", TILE, TILE);
        set(cx, b, |x| {
            x.v_align = VAlign::Center;
            x.pad = Margin { l: TILE_GAP, r: NAME_GAP, ..Margin::default() };
        });
        let ov = plain(cx, "Overlay", "TileOverlay");
        add(cx, b, ov);
        let bg = block(cx, "TileBack", col(TILE_BG));
        add(cx, ov, bg);
        let tex = character_of(cx.view, key).map(|c| c.portrait).filter(|p| !p.is_empty());
        if let Some(tex) = tex {
            cx.view.load_texture(&tex);
            let img = plain(cx, "Image", "FighterPortrait");
            set(cx, img, |x| {
                x.tex = Some(tex);
                x.mid = None;
                x.brush_w = TILE;
                x.brush_h = TILE;
                x.brush_tint = [1.0; 4];
                x.color = [1.0; 4];
                x.h_align = HAlign::Center;
                x.v_align = VAlign::Center;
            });
            add(cx, ov, img);
        }
        b
    }

    /// One player's row, marked when `mine`.
    fn add_row(&mut self, cx: &mut Cx<'_>, r: &BoardRow, mine: bool, gap_above: f64) {
        let Some(list) = self.window.as_ref().map(|w| w.list) else { return };
        let w = row_words(r);
        let row = Row::new(cx, list, mine, false, gap_above);
        let accent = if mine { YELLOW } else { WHITE };
        let place = words(cx, "RowPlace", FACE, PLACE_FONT, accent, &w[0]);
        let c = cell(cx, PLACE_W, place, HAlign::Right);
        add(cx, row.columns, c);
        let t = Self::tile(cx, &r.fighter);
        add(cx, row.columns, t);
        let name = words(cx, "RowName", FACE, NAME_FONT, accent, &w[1]);
        set(cx, name, |x| x.upper = false);
        let f = fill_words(cx, name);
        add(cx, row.columns, f);
        for v in &w[2..] {
            let t = words(cx, "RowStat", FACE, STAT_FONT, WHITE, v);
            let c = cell(cx, STAT_W, t, HAlign::Right);
            add(cx, row.columns, c);
        }
        self.rows.push(row.root);
    }

    /// The answer drawn anew: the rows, this player's own under them when not among them.
    fn draw(&mut self, cx: &mut Cx<'_>, v: &BoardView) {
        for r in std::mem::take(&mut self.rows) {
            super::view::MenuView::discard(cx, r);
        }
        let line = status_line(v);
        if let Some(w) = &self.window {
            w.status(cx, line.unwrap_or(""));
        }
        let Some(b) = v.board.as_ref().filter(|_| line.is_none()) else { return };
        let BoardAnswer { rows, me, .. } = b;
        let me_id = me.as_ref().map(|m| m.id.clone());
        for r in rows {
            let mine = me_id.as_deref() == Some(r.id.as_str());
            self.add_row(cx, r, mine, 0.0);
        }
        if let Some(m) = me.as_ref().filter(|m| !rows.iter().any(|r| r.id == m.id)) {
            self.add_row(cx, m, true, MINE_GAP);
        }
    }

    /// The hub's answer, when it is not the one drawn.
    fn take_board(&mut self, cx: &mut Cx<'_>) {
        if !self.shown {
            return;
        }
        let v = cx.view.session.online.board.clone();
        // (while an ask is out, the last answer stays drawn)
        if v.asking && self.drawn.as_ref().is_some_and(|d| d.board.is_some() || d.why.is_some()) {
            return;
        }
        if self.drawn.as_ref() == Some(&v) {
            return;
        }
        self.draw(cx, &v);
        self.drawn = Some(v);
    }

    pub fn update_context(&mut self, cx: &mut Cx<'_>, ctx: &str) {
        self.base.context = ctx.to_string();
        let list: Vec<WidgetId> = self.window.as_ref().map(|w| w.close).into_iter().collect();
        batch_set_context(cx, &list, ctx);
        let social = find(cx, "UI_SocialPanel_CustomGame");
        cx.visit::<SocialPanel, _>(social, |p, cx| p.update_context(cx, ctx));
        let nav = find(cx, "WBP_GlobalNav_CustomGame");
        cx.visit::<GlobalNav, _>(nav, |n, cx| n.update_context_global_nav(cx, ctx, true, false));
        for other in live(cx, "WBP_GlobalNav").into_iter().filter(|&o| o != nav) {
            cx.visit::<GlobalNav, _>(other, |n, _| n.refresh_context_paused = true);
        }
    }
}

impl Modal for LeaderboardScreen {
    fn pre_show(&mut self, cx: &mut Cx<'_>, id: &str) {
        self.base.pre_show(cx, id);
        let me = cx.w;
        cx.view.manager.on_scroll.add(Handler { owner: me, id: H_SCROLL });
        if let Some(w) = &self.window {
            cx.view.manager.register_scrollbox(w.list);
        }
    }

    fn post_show(&mut self, cx: &mut Cx<'_>, _instructions: &str, _extra_data: &str) {
        self.shown = true;
        let guid = cx.view.manager.new_guid();
        self.update_context(cx, &guid);
        self.drawn = None;
        Self::ask(cx);
        self.take_board(cx);
    }

    fn pre_dismiss(&mut self, cx: &mut Cx<'_>) {
        self.base.pre_dismiss(cx);
    }

    fn post_dismiss(&mut self, cx: &mut Cx<'_>) {
        self.shown = false;
        for n in live(cx, "WBP_GlobalNav") {
            cx.visit::<GlobalNav, _>(n, |n, _| n.refresh_context_paused = false);
        }
        if let Some(w) = &self.window {
            cx.view.manager.unregister_scrollbox(w.list);
        }
    }

    fn request_dismiss(&mut self, cx: &mut Cx<'_>, _reason: &str, _from_cancel: bool) {
        let id = self.base.modal_id.clone();
        Manager::dismiss_modal(cx, &id);
    }

    fn get_modal_context(&self) -> String {
        self.base.get_modal_context()
    }
}

impl Controller for LeaderboardScreen {
    fn on_initialized(&mut self, cx: &mut Cx<'_>) {
        let columns =
            custom_text::LEADERBOARD_COLUMNS.map(|title| Column { title, width: STAT_W, align: HAlign::Right });
        let top = custom_text::leaderboard_top(LEADERBOARD_LIMIT);
        self.window = Some(look::build(
            cx,
            &look::Frame {
                title: custom_text::LEADERBOARD_TITLE,
                close_id: H_CLOSE,
                left: PLACE_W + TILE_GAP,
                top: &top,
                columns: &columns,
                note: false,
                close_word: custom_text::WINDOW_CLOSE,
            },
        ));
    }

    fn construct(&mut self, cx: &mut Cx<'_>) {
        let b = find(cx, "SizeBox_242");
        fill_page(cx, b);
    }

    fn tick(&mut self, cx: &mut Cx<'_>, _dt: f64) {
        let b = find(cx, "SizeBox_242");
        fill_page(cx, b);
        if let Some(w) = self.window.as_mut() {
            w.glyphs_follow(cx);
        }
        self.take_board(cx);
    }

    fn destruct(&mut self, cx: &mut Cx<'_>) {
        self.shown = false;
        let me = cx.w;
        cx.view.manager.on_scroll.remove(Handler { owner: me, id: H_SCROLL });
    }

    fn handle(&mut self, cx: &mut Cx<'_>, id: u32, arg: &dyn Any) {
        match id {
            H_CLOSE => {
                let id = self.base.modal_id.clone();
                Manager::dismiss_modal(cx, &id);
            }
            H_SCROLL => {
                let Some((p, _, amount)) = arg.downcast_ref::<(i32, i32, f64)>() else { return };
                if cx.view.manager.get_current_context(*p) != self.base.context {
                    return;
                }
                let Some(s) = self.window.as_ref().map(|w| w.list) else { return };
                crate::menu::scroll::scroll_list(cx.view.tree_mut(), s, *amount);
            }
            _ => {}
        }
    }

    fn as_modal(&mut self) -> Option<&mut dyn Modal> {
        Some(self)
    }
}

/// Opens the leaderboard (the profile's LEADERBOARDS).
pub fn open(cx: &mut Cx<'_>) {
    if cx.view.manager.get_modal(MODAL_ID).is_none() {
        Manager::show_modal(cx, CLASS, MODAL_ID, "", "");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(place: u32, wins: u64, losses: u64) -> BoardRow {
        BoardRow { place, id: "r1".into(), name: "Amy".into(), wins, losses, ringouts: 1234, ..BoardRow::default() }
    }

    #[test]
    fn a_row_reads_as_its_columns() {
        let w = row_words(&row(3, 2, 1));
        assert_eq!(w, ["3.", "Amy", "2", "1", "67%", "1,234"].map(str::to_owned));
        let nameless = BoardRow { name: String::new(), ..row(1, 0, 0) };
        assert_eq!(row_words(&nameless)[1], custom_text::LEADERBOARD_NO_NAME);
        assert_eq!(row_words(&nameless)[4], "0%");
    }

    #[test]
    fn the_page_says_why_there_is_no_list() {
        let v = |board: Option<BoardAnswer>, why| BoardView { asking: false, board, why };
        assert_eq!(status_line(&v(None, None)), Some(custom_text::LEADERBOARD_LOADING));
        assert_eq!(status_line(&v(None, Some(BrowseNote::NoAnswer))), Some(custom_text::LEADERBOARD_NO_ANSWER));
        assert_eq!(status_line(&v(None, Some(BrowseNote::NoApp))), Some(custom_text::LEADERBOARD_OFFLINE));
        let failed = BrowseNote::Net(BrowseWhy::ListFailed { text: "bad request".into() });
        assert_eq!(status_line(&v(None, Some(failed))), Some(custom_text::LEADERBOARD_NONE));
        assert_eq!(status_line(&v(Some(BoardAnswer::default()), None)), Some(custom_text::LEADERBOARD_EMPTY));
        let one = BoardAnswer { rows: vec![row(1, 1, 0)], me: None, players: 1 };
        assert_eq!(status_line(&v(Some(one), None)), None);
    }
}
