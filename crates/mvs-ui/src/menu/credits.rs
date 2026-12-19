//! (the fork's own) The credits (modal id `credits`, from the main menu sidebar's Credits button): each heading of
//! `custom_text::CREDITS` and its lines, in a list that scrolls. Drawn on the tree the leaderboard uses
//! (WBP_CustomGame: its header and its scroll box), in the same look; the page's own buttons are left out.

use std::any::Any;

use super::controller::{Controller, Cx, Handler};
use super::custom_text;
use super::list_look::{self, ACCENT, BODY_FACE, CREAM, TITLE_FACE, add, label, plain, set};
use super::manager::{Manager, Modal};
use super::view::MenuView;
use super::widgets::common::{ModalBase, fill_page, palette_entry};
use super::widgets::controls::interactor;
use super::widgets::controls::{find, slot_z_order};
use super::widgets::nav::{GlobalNav, live};
use super::widgets::social::SocialPanel;
use crate::slate::{HAlign, Justify, Margin, Vis, WidgetId};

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

const HEADING_FONT: f64 = 44.0;
const LINE_FONT: f64 = 32.0;
/// The gap above each heading but the first, and under each line.
const HEADING_GAP: f64 = 56.0;
const LINE_GAP: f64 = 10.0;

/// The credits screen.
#[derive(Debug, Default)]
pub struct CreditsScreen {
    base: ModalBase,
}

impl CreditsScreen {
    pub fn make(_cx: &mut Cx<'_>) -> Box<dyn Controller> {
        Box::new(CreditsScreen::default())
    }

    fn scroll(cx: &Cx<'_>) -> WidgetId {
        find(cx, "AddPlayerScrollContainer")
    }

    /// The headings and lines, centred, in the list.
    fn draw(cx: &mut Cx<'_>) {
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
            for line in *lines {
                let t = label(cx, "CreditsLine", BODY_FACE, LINE_FONT, CREAM);
                set(cx, t, |x| {
                    x.text = (*line).to_owned();
                    x.justify = Justify::Center;
                    x.h_align = HAlign::Center;
                    x.pad = Margin { b: LINE_GAP, ..Margin::default() };
                });
                add(cx, col, t);
            }
            MenuView::add_child(cx, s, col, None);
        }
    }

    pub fn update_context(&mut self, cx: &mut Cx<'_>, ctx: &str) {
        self.base.context = ctx.to_string();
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
        Self::draw(cx);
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
            assert!(!h.is_empty() && !lines.is_empty() && lines.iter().all(|l| !l.is_empty()), "{h}");
        }
    }
}
