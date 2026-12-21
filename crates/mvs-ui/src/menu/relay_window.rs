//! (the fork's own) The relay window (modal id `relays`, from the home screen's relay switch), in the look of the
//! leaderboard's (`window_look`): a row a relay the player saved in the launcher (and the release's own when it is not
//! saved), its name, address and, on the one in use, the connection's line. The one in use is marked in yellow.
//! Picking another (a click, or the keys' and the pad's confirm) hands it to the program, which writes it to the
//! settings file; the game then moves to it (`relay_pick`). While a lobby, queue or party holds the relay, the note
//! under the list says so and nothing changes. (the fork's own) Two rows follow the relays: No relay (online play
//! off), and Add a relay, which asks for an address, then a name, and hands them to the program to save; relays are
//! removed in the launcher only.

use std::any::Any;

use super::controller::{Controller, Cx, Handler};
use super::custom_text;
use super::list_look::{add, set, sized};
use super::manager::{Manager, Modal};
use super::online_line;
use super::relay_pick::{RelayChoice, held_by};
use super::view::MenuView;
use super::widgets::common::{ModalBase, fill_page};
use super::widgets::controls::interactor::{batch_set_context, batch_set_scroll_box, set_focused};
use super::widgets::controls::{bind, find};
use super::widgets::dialogs::SetUsername;
use super::widgets::nav::{GlobalNav, live};
use super::widgets::social::SocialPanel;
use super::window_look::{
    self as look, Column, FACE, GREY, HEAD_FACE, Row, WHITE, Window, YELLOW, cell, fill_words, words,
};
use crate::slate::{HAlign, WidgetId};

/// The screen's class (drawn on WBP_CustomGame's tree, `view.rs` TREE_OF) and its modal id.
pub const CLASS: &str = "RelayScreen";
pub const MODAL_ID: &str = "relays";

const H_CLOSE: u32 = 1;
const H_SCROLL: u32 = 2;
/// The boxes' answers: the address typed, then the name.
const H_ADD_ADDRESS: u32 = 3;
const H_ADD_NAME: u32 = 4;
/// A row's click, focus and focus lost: these plus its index.
const H_ROW_CLICK: u32 = 100;
const H_ROW_FOCUS: u32 = 200;
const H_ROW_UNFOCUS: u32 = 300;
/// The most rows (the launcher's 50 and the release's own).
const MOST_ROWS: usize = 60;

/// The room before a row's name, and the address's and the status's columns.
const NAME_LEFT: f64 = 60.0;
const ADDRESS_W: f64 = 360.0;
const STATUS_W: f64 = 340.0;
/// The words' sizes.
const NAME_FONT: f64 = 23.0;
const DETAIL_FONT: f64 = 20.0;

/// What a row is: a relay, (the fork's own) no relay, or adding one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    Relay,
    None,
    Add,
}

/// What a row shows: the relay, whether it is the one in use, and its status ('' none).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowView {
    pub choice: RelayChoice,
    pub in_use: bool,
    pub status: String,
    pub kind: RowKind,
}

/// The rows the window shows: each choice in its order, the one in use with the connection's `line`; then No relay
/// (in use when none is) and Add a relay.
pub fn row_views(list: &[RelayChoice], in_use: Option<&str>, line: &str) -> Vec<RowView> {
    let mut rows: Vec<RowView> = list
        .iter()
        .take(MOST_ROWS)
        .map(|c| {
            let on = in_use == Some(c.address.as_str());
            let status = if on { line.to_owned() } else { String::new() };
            RowView { choice: c.clone(), in_use: on, status, kind: RowKind::Relay }
        })
        .collect();
    let extra = |name: &str, line: &str| RelayChoice { name: name.to_owned(), address: line.to_owned() };
    rows.push(RowView {
        choice: extra(custom_text::RELAY_NONE_NAME, custom_text::RELAY_NONE_LINE),
        in_use: in_use.is_none(),
        status: String::new(),
        kind: RowKind::None,
    });
    rows.push(RowView {
        choice: extra(custom_text::RELAY_ADD_NAME, custom_text::RELAY_ADD_LINE),
        in_use: false,
        status: String::new(),
        kind: RowKind::Add,
    });
    rows
}

/// The host of an address typed (`host:port`, `[v6]:port`, or a host alone): the name the name's box starts with.
fn host_of(address: &str) -> &str {
    let a = address.trim();
    if let Some(rest) = a.strip_prefix('[') {
        return rest.split(']').next().unwrap_or(rest);
    }
    match a.rsplit_once(':') {
        Some((h, p)) if !h.contains(':') && p.chars().all(|c| c.is_ascii_digit()) => h,
        _ => a,
    }
}

/// The relay window.
#[derive(Debug, Default)]
pub struct RelayScreen {
    base: ModalBase,
    shown: bool,
    window: Option<Window>,
    /// The rows drawn, their interactors and their frames.
    drawn: Option<Vec<RowView>>,
    rows: Vec<(Row, WidgetId)>,
    /// Why the last pick changed nothing (shown in the note while it holds).
    held: Option<&'static str>,
    /// (the fork's own) The address typed in the first box, while its name is asked.
    adding: Option<String>,
    /// The focus goes to the row in use at the first rows drawn.
    focus_first: bool,
}

impl RelayScreen {
    pub fn make(_cx: &mut Cx<'_>) -> Box<dyn Controller> {
        Box::new(RelayScreen::default())
    }

    /// The rows the session's list and connection make now.
    fn views(cx: &Cx<'_>) -> Vec<RowView> {
        let r = &cx.view.session.relays;
        let line = online_line::headline(&cx.view.session.online.line);
        row_views(&r.list, r.in_use.as_deref(), &line)
    }

    /// The rows drawn anew when the list, the one in use or its line changed; the focus kept on the row it was on.
    fn follow(&mut self, cx: &mut Cx<'_>) {
        if !self.shown {
            return;
        }
        let views = Self::views(cx);
        if self.drawn.as_ref() == Some(&views) {
            return;
        }
        let Some(list) = self.window.as_ref().map(|w| w.list) else { return };
        let focused = self.rows.iter().position(|(_, i)| cx.view.manager.interactor(*i).is_some_and(|s| s.is_focused));
        for (r, _) in std::mem::take(&mut self.rows) {
            MenuView::discard(cx, r.root);
        }
        if let Some(w) = &self.window {
            w.status(cx, "");
        }
        for (k, v) in views.iter().enumerate() {
            let row = Row::new(cx, list, v.in_use, true, 0.0);
            let lead = sized(cx, "NameLead", NAME_LEFT, f64::NAN);
            add(cx, row.columns, lead);
            let name = words(cx, "RowName", FACE, NAME_FONT, if v.in_use { YELLOW } else { WHITE }, &v.choice.name);
            set(cx, name, |x| x.upper = false);
            let f = fill_words(cx, name);
            add(cx, row.columns, f);
            let a = words(cx, "RowAddress", HEAD_FACE, DETAIL_FONT, GREY, &v.choice.address);
            set(cx, a, |x| x.upper = false);
            let c = cell(cx, ADDRESS_W, a, HAlign::Left);
            add(cx, row.columns, c);
            let s = words(cx, "RowStatus", HEAD_FACE, DETAIL_FONT, WHITE, &v.status);
            set(cx, s, |x| x.upper = false);
            let c = cell(cx, STATUS_W, s, HAlign::Left);
            add(cx, row.columns, c);
            let i = super::screens::stage_select::tree::interactor(cx, row.over, true);
            let k = u32::try_from(k).unwrap_or(0);
            bind(cx, i, |s| &mut s.on_click, H_ROW_CLICK + k);
            bind(cx, i, |s| &mut s.on_focus, H_ROW_FOCUS + k);
            bind(cx, i, |s| &mut s.on_unfocus, H_ROW_UNFOCUS + k);
            batch_set_scroll_box(cx, &[i], list);
            self.rows.push((row, i));
        }
        let ctx = self.base.context.clone();
        let list: Vec<WidgetId> = self.rows.iter().map(|(_, i)| *i).collect();
        batch_set_context(cx, &list, &ctx);
        let first = std::mem::take(&mut self.focus_first).then(|| views.iter().position(|v| v.in_use).unwrap_or(0));
        if let Some(&(_, i)) = focused.or(first).and_then(|k| self.rows.get(k)) {
            set_focused(cx, i, false);
        }
        self.drawn = Some(views);
        self.note(cx);
    }

    /// The note under the list: why the relay cannot change, else how the window works (none with no relay listed:
    /// the line in the list's place says it).
    fn note(&mut self, cx: &mut Cx<'_>) {
        if self.held.is_some() && held_by(&cx.view.session.online).is_none() {
            self.held = None;
        }
        let said = cx.view.session.relays.said.clone();
        let text = self.held.map(str::to_owned).or(said).unwrap_or_else(|| custom_text::RELAY_WINDOW_NOTE.to_owned());
        if let Some(w) = &self.window {
            w.note(cx, &text);
        }
    }

    /// (the fork's own) A box of the relay to add: its title, the text in it, the answer's handler. Each step's box
    /// has its own modal id: the address's box is still open (it closes once its GO returns) when the name's opens.
    fn ask(&mut self, cx: &mut Cx<'_>, title: &str, current: &str, answer: u32) {
        let extra = format!("text:{current}");
        let id = if answer == H_ADD_NAME { "addRelayName" } else { "addRelayAddress" };
        let Some(b) = Manager::show_modal(cx, "UI_SetUsername", id, title, &extra) else { return };
        let me = cx.w;
        cx.visit::<SetUsername, _>(b, |b, _| b.code_entered.add(Handler { owner: me, id: answer }));
    }

    /// Row `k` picked: handed to the program, or (a lobby, queue or party holds the relay) the note says why not.
    fn pick(&mut self, cx: &mut Cx<'_>, k: usize) {
        let Some(v) = self.drawn.as_ref().and_then(|v| v.get(k)).cloned() else { return };
        if v.kind == RowKind::Add {
            self.adding = None;
            self.ask(cx, custom_text::RELAY_ADD_ADDRESS, "", H_ADD_ADDRESS);
            return;
        }
        if v.in_use {
            return;
        }
        self.held = held_by(&cx.view.session.online);
        if self.held.is_none() {
            let r = &mut cx.view.session.relays;
            r.said = None;
            if v.kind == RowKind::None {
                r.in_use = None;
                r.pick = Some(String::new());
            } else {
                r.in_use = Some(v.choice.address.clone());
                r.pick = Some(v.choice.address);
            }
        }
        self.note(cx);
    }

    pub fn update_context(&mut self, cx: &mut Cx<'_>, ctx: &str) {
        self.base.context = ctx.to_string();
        let mut list: Vec<WidgetId> = self.rows.iter().map(|(_, i)| *i).collect();
        list.extend(self.window.as_ref().map(|w| w.close));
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

impl Modal for RelayScreen {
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
        self.held = None;
        self.adding = None;
        cx.view.session.relays.said = None;
        self.drawn = None;
        self.focus_first = true;
        // (the program fills the list again at the frame's end: a relay saved in the launcher meanwhile shows)
        cx.view.session.relays.wanted = true;
        let guid = cx.view.manager.new_guid();
        self.update_context(cx, &guid);
        self.follow(cx);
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

impl Controller for RelayScreen {
    fn on_initialized(&mut self, cx: &mut Cx<'_>) {
        let [address, status] = custom_text::RELAY_WINDOW_COLUMNS;
        let columns = [
            Column { title: address, width: ADDRESS_W, align: HAlign::Left },
            Column { title: status, width: STATUS_W, align: HAlign::Left },
        ];
        self.window = Some(look::build(
            cx,
            &look::Frame {
                title: custom_text::RELAY_WINDOW_TITLE,
                close_id: H_CLOSE,
                left: NAME_LEFT,
                top: custom_text::RELAY_WINDOW_TOP,
                columns: &columns,
                note: true,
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
        self.follow(cx);
        // (the held line goes when it no longer holds; the program's word on a relay added shows when it comes)
        self.note(cx);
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
            H_ADD_ADDRESS => {
                let Some(address) = arg.downcast_ref::<String>().filter(|a| !a.is_empty()) else { return };
                self.adding = Some(address.clone());
                let host = host_of(address).to_owned();
                self.ask(cx, custom_text::RELAY_ADD_NAMED, &host, H_ADD_NAME);
            }
            H_ADD_NAME => {
                let (Some(name), Some(address)) = (arg.downcast_ref::<String>(), self.adding.take()) else { return };
                let r = &mut cx.view.session.relays;
                r.add = Some((name.clone(), address));
                r.wanted = true;
            }
            _ if (H_ROW_CLICK..H_ROW_FOCUS).contains(&id) => self.pick(cx, (id - H_ROW_CLICK) as usize),
            _ if (H_ROW_FOCUS..H_ROW_UNFOCUS).contains(&id) => {
                if let Some((r, _)) = self.rows.get((id - H_ROW_FOCUS) as usize) {
                    r.focus(cx, true);
                }
            }
            _ if (H_ROW_UNFOCUS..H_ROW_UNFOCUS + 100).contains(&id) => {
                if let Some((r, _)) = self.rows.get((id - H_ROW_UNFOCUS) as usize) {
                    r.focus(cx, false);
                }
            }
            _ => {}
        }
    }

    fn as_modal(&mut self) -> Option<&mut dyn Modal> {
        Some(self)
    }
}

/// Opens the relay window (the home screen's relay switch).
pub fn open(cx: &mut Cx<'_>) {
    if cx.view.manager.get_modal(MODAL_ID).is_none() {
        Manager::show_modal(cx, CLASS, MODAL_ID, "", "");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_row_in_use_carries_the_line() {
        let list: Vec<RelayChoice> =
            (0..3).map(|i| RelayChoice { name: format!("R{i}"), address: format!("10.0.0.{i}:7777") }).collect();
        let v = row_views(&list, Some("10.0.0.1:7777"), "Online");
        assert_eq!(v.iter().map(|r| r.in_use).collect::<Vec<_>>(), [false, true, false, false, false]);
        assert_eq!(v[1].status, "Online");
        assert!(v[0].status.is_empty());
        assert_eq!(v.iter().map(|r| r.kind).collect::<Vec<_>>()[3..], [RowKind::None, RowKind::Add]);
        // (no relay in use: the No relay row is)
        let off = row_views(&list, None, "Online");
        assert_eq!(off.iter().map(|r| r.in_use).collect::<Vec<_>>(), [false, false, false, true, false]);
        assert!(off.iter().all(|r| r.status.is_empty()));
    }

    #[test]
    fn the_name_box_starts_with_the_address_host() {
        assert_eq!(host_of("relay.example.org:7000"), "relay.example.org");
        assert_eq!(host_of(" 203.0.113.5 "), "203.0.113.5");
        assert_eq!(host_of("[2001:db8::1]:7777"), "2001:db8::1");
        assert_eq!(host_of("2001:db8::1"), "2001:db8::1");
    }
}
