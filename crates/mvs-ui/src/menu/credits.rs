//! (the fork's own) The credits (modal id `credits`, from the main menu sidebar's Credits button): each heading of
//! `custom_text::CREDITS` and its lines, in a list that scrolls; a line with a web address ends in the link icon
//! (`LINK_ICON`), whose click asks, then has the program open the address in the browser (`Session::open_address`). Drawn on the tree the leaderboard uses
//! (WBP_CustomGame: its header and its scroll box), in the same look; the page's own buttons are left out.

use std::any::Any;

use super::controller::{Controller, Cx, Handler};
use super::custom_text;
use super::list_look::{self, ACCENT, BODY_FACE, CREAM, TITLE_FACE, add, label, plain, set, sized};
use super::manager::{Manager, Modal};
use super::screens::stage_select::tree as keys;
use super::view::MenuView;
use super::widgets::common::{ModalBase, fill_page, palette_entry};
use super::widgets::controls::interactor::{self, batch_set_context};
use super::widgets::controls::{bind, find, slot_z_order};
use super::widgets::nav::{GlobalNav, live};
use super::widgets::social::SocialPanel;
use crate::slate::{HAlign, Justify, Margin, VAlign, Vis, WidgetId};

/// The screen's class (drawn on WBP_CustomGame's tree, `view.rs` TREE_OF) and its modal id.
pub const CLASS: &str = "CreditsScreen";
pub const MODAL_ID: &str = "credits";

/// The build page's parts the screen leaves out (the leaderboard's, and the status line).
const LEFT_OUT: [&str; 8] = [
    "SizeBox_4",
    "Image",
    "WBP_CustomGameTeam_ffa",
    "HorizontalBox_408",
    "SpectatorDivider",
    "AddSpectatorsBox",
    "LoadingIndicator",
    "ErrorInfoText",
];

const H_SCROLL: u32 = 1;
/// The question's Open.
const H_LINK_YES: u32 = 2;
/// A link icon's click: this plus its index in `links`.
const H_LINK: u32 = 100;

/// The link icon (the menu bundle's) and its side, about a line's height.
const LINK_ICON: &str = "ui_icons_hyperlink";
const LINK_SIDE: f64 = 34.0;
/// The room between a line's words and its icon.
const LINK_GAP: f64 = 14.0;

const HEADING_FONT: f64 = 44.0;
const LINE_FONT: f64 = 32.0;
/// The gap above each heading but the first, and under each line.
const HEADING_GAP: f64 = 56.0;
const LINE_GAP: f64 = 10.0;

/// The credits screen.
#[derive(Debug, Default)]
pub struct CreditsScreen {
    base: ModalBase,
    /// The link icons' interactors and their addresses, in the page's order.
    links: Vec<(WidgetId, &'static str)>,
    /// The address the question asks about.
    asked: Option<&'static str>,
}

impl CreditsScreen {
    pub fn make(_cx: &mut Cx<'_>) -> Box<dyn Controller> {
        Box::new(CreditsScreen::default())
    }

    fn scroll(cx: &Cx<'_>) -> WidgetId {
        find(cx, "AddPlayerScrollContainer")
    }

    /// The headings and lines, centred, in the list.
    fn draw(&mut self, cx: &mut Cx<'_>) {
        let accent = palette_entry(cx, ACCENT);
        let s = Self::scroll(cx);
        for (i, (heading, lines)) in custom_text::CREDITS.iter().enumerate() {
            let col = plain(cx, "VerticalBox", "CreditsBlock");
            set(cx, col, |x| {
                x.pad = Margin { t: if i == 0 { 0.0 } else { HEADING_GAP }, ..Margin::default() };
                x.h_align = HAlign::Center;
            });
            let h = label(cx, "CreditsHeading", TITLE_FACE, HEADING_FONT, accent);
            set(cx, h, |x| {
                x.text = (*heading).to_owned();
                x.upper = true;
                x.justify = Justify::Center;
                x.h_align = HAlign::Center;
                x.pad = Margin { b: LINE_GAP * 2.0, ..Margin::default() };
            });
            add(cx, col, h);
            for &(line, link) in *lines {
                let t = label(cx, "CreditsLine", BODY_FACE, LINE_FONT, CREAM);
                set(cx, t, |x| {
                    x.text = line.to_owned();
                    x.justify = Justify::Center;
                    x.h_align = HAlign::Center;
                    x.v_align = VAlign::Center;
                });
                let Some(address) = link else {
                    set(cx, t, |x| x.pad = Margin { b: LINE_GAP, ..Margin::default() });
                    add(cx, col, t);
                    continue;
                };
                // (a linked line: its words and the icon in a row, centred together)
                let row = plain(cx, "HorizontalBox", "CreditsLinkRow");
                set(cx, row, |x| {
                    x.h_align = HAlign::Center;
                    x.pad = Margin { b: LINE_GAP, ..Margin::default() };
                });
                add(cx, row, t);
                let spot = sized(cx, "CreditsLink", LINK_SIDE, LINK_SIDE);
                set(cx, spot, |x| {
                    x.v_align = VAlign::Center;
                    x.pad = Margin { l: LINK_GAP, ..Margin::default() };
                });
                add(cx, row, spot);
                let ov = plain(cx, "Overlay", "CreditsLinkOverlay");
                add(cx, spot, ov);
                cx.view.load_texture(LINK_ICON);
                let img = plain(cx, "Image", "CreditsLinkIcon");
                set(cx, img, |x| {
                    x.tex = Some(LINK_ICON.to_owned());
                    x.brush_w = LINK_SIDE;
                    x.brush_h = LINK_SIDE;
                    x.brush_tint = [1.0; 4];
                    x.color = accent;
                });
                add(cx, ov, img);
                let i = keys::interactor(cx, ov, true);
                bind(cx, i, |s| &mut s.on_click, H_LINK + self.links.len() as u32);
                self.links.push((i, address));
                add(cx, col, row);
            }
            MenuView::add_child(cx, s, col, None);
        }
    }

    /// A link icon clicked: the question, whose Open hands its address to the program.
    fn ask_link(&mut self, cx: &mut Cx<'_>, address: &'static str) {
        use custom_text as t;
        self.asked = Some(address);
        let params = super::manager::DialogParams {
            title: t::CREDITS_LINK_TITLE.to_string(),
            body: format!("{}\n{address}", t::CREDITS_LINK_BODY),
            button_left_label: t::CREDITS_LINK_OPEN.to_string(),
            button_right_label: t::CREDITS_LINK_CANCEL.to_string(),
            ..Default::default()
        };
        let d = Manager::show_dialog(cx, params);
        let h = Handler { owner: cx.w, id: H_LINK_YES };
        if let Some(d) = cx.view.dialog(d) {
            d.button_left_clicked().add(h);
        }
    }

    pub fn update_context(&mut self, cx: &mut Cx<'_>, ctx: &str) {
        self.base.context = ctx.to_string();
        let links: Vec<WidgetId> = self.links.iter().map(|(i, _)| *i).collect();
        batch_set_context(cx, &links, ctx);
        let social = find(cx, "UI_SocialPanel_CustomGame");
        cx.visit::<SocialPanel, _>(social, |p, cx| p.update_context(cx, ctx));
        let nav = find(cx, "WBP_GlobalNav_CustomGame");
        cx.visit::<GlobalNav, _>(nav, |n, cx| n.update_context_global_nav(cx, ctx, true, false));
        for other in live(cx, "WBP_GlobalNav").into_iter().filter(|&o| o != nav) {
            cx.visit::<GlobalNav, _>(other, |n, _| n.refresh_context_paused = true);
        }
    }
}

impl Modal for CreditsScreen {
    fn pre_show(&mut self, cx: &mut Cx<'_>, id: &str) {
        self.base.pre_show(cx, id);
        let me = cx.w;
        cx.view.manager.on_scroll.add(Handler { owner: me, id: H_SCROLL });
        let s = Self::scroll(cx);
        cx.view.manager.register_scrollbox(s);
    }

    fn post_show(&mut self, cx: &mut Cx<'_>, _instructions: &str, _extra_data: &str) {
        // (the page's orange button and BACK left out: the nav bar's back arrow and the cancel leave)
        for n in ["Btn_StartMatch", "CancelCustomGameButton"] {
            let b = find(cx, n);
            set(cx, b, |x| x.vis = Vis::Collapsed);
            let i = cx.view.tree().find_in(b, "UI_Interactor");
            interactor::set_interactable(cx, i, false);
        }
        list_look::header_colors(cx, list_look::NAVY_BANNER);
        let guid = cx.view.manager.new_guid();
        self.update_context(cx, &guid);
    }

    fn pre_dismiss(&mut self, cx: &mut Cx<'_>) {
        self.base.pre_dismiss(cx);
    }

    fn post_dismiss(&mut self, cx: &mut Cx<'_>) {
        for n in live(cx, "WBP_GlobalNav") {
            cx.visit::<GlobalNav, _>(n, |n, _| n.refresh_context_paused = false);
        }
        let s = Self::scroll(cx);
        cx.view.manager.unregister_scrollbox(s);
    }

    fn request_dismiss(&mut self, cx: &mut Cx<'_>, _reason: &str, _from_cancel: bool) {
        let id = self.base.modal_id.clone();
        Manager::dismiss_modal(cx, &id);
    }

    fn get_modal_context(&self) -> String {
        self.base.get_modal_context()
    }
}

impl Controller for CreditsScreen {
    fn on_initialized(&mut self, cx: &mut Cx<'_>) {
        for n in LEFT_OUT {
            if let Some(w) = cx.view.tree().find_opt(cx.w, n) {
                cx.view.tree_mut().remove(w);
            }
        }
        list_look::header(cx, custom_text::CREDITS_TITLE);
        let list = find(cx, "VerticalBox_0");
        set(cx, list, |x| x.fill = 1.0);
        self.draw(cx);
    }

    fn construct(&mut self, cx: &mut Cx<'_>) {
        slot_z_order(cx, &["WBP_GlobalNav_CustomGame", "UI_SocialPanel_CustomGame"], 1);
        let b = find(cx, "SizeBox_242");
        fill_page(cx, b);
    }

    fn tick(&mut self, cx: &mut Cx<'_>, _dt: f64) {
        let b = find(cx, "SizeBox_242");
        fill_page(cx, b);
    }

    fn destruct(&mut self, cx: &mut Cx<'_>) {
        let me = cx.w;
        cx.view.manager.on_scroll.remove(Handler { owner: me, id: H_SCROLL });
    }

    fn handle(&mut self, cx: &mut Cx<'_>, id: u32, arg: &dyn Any) {
        if id == H_LINK_YES {
            if let Some(a) = self.asked.take() {
                cx.view.session.open_address = Some(a.to_owned());
            }
            return;
        }
        if id >= H_LINK {
            if let Some(&(_, a)) = self.links.get((id - H_LINK) as usize) {
                self.ask_link(cx, a);
            }
            return;
        }
        if id == H_SCROLL {
            let Some((p, _, amount)) = arg.downcast_ref::<(i32, i32, f64)>() else { return };
            if cx.view.manager.get_current_context(*p) != self.base.context {
                return;
            }
            let s = Self::scroll(cx);
            crate::menu::scroll::scroll_list(cx.view.tree_mut(), s, *amount);
        }
    }

    fn as_modal(&mut self) -> Option<&mut dyn Modal> {
        Some(self)
    }
}

/// Opens the credits (the sidebar's Credits button).
pub fn open(cx: &mut Cx<'_>) {
    if cx.view.manager.get_modal(MODAL_ID).is_none() {
        Manager::show_modal(cx, CLASS, MODAL_ID, "", "");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_credits_heading_has_lines() {
        assert!(!custom_text::CREDITS.is_empty());
        for (h, lines) in custom_text::CREDITS {
            assert!(!h.is_empty() && !lines.is_empty() && lines.iter().all(|(l, _)| !l.is_empty()), "{h}");
            for (_, link) in *lines {
                assert!(link.is_none_or(|a| a.starts_with("https://")), "{h}: {link:?}");
            }
        }
    }
}
