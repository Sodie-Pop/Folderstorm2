//! Folderstorm: Simple view's switch, first group of Preferences › Aurora
//! (`folderstorm/simple_view`, folderstorm/plans/new-user-mode.md). The view
//! is the account's own, kept in its folder and not in the settings: the
//! rows read what the app publishes and leave it a request.

use super::super::cx::{Cx, Nothing};
use super::folderstorm_search::words;
use crate::folderstorm::simple_view::{self, Request, pay, store::PAY_LIMIT};

const SEARCH: &str = "fs-search-simple-view";

pub(super) fn group(cx: &mut Cx) {
    use aurora_i18n::tr;
    let p = cx.p;
    let shown = simple_view::shown(cx.ui.ctx());
    cx.group(tr!("fs-simple-view"), |cx| {
        if shown.unavailable {
            cx.note(tr!("fs-simple-view-unavailable"));
        } else if !shown.account {
            cx.note(tr!("fs-simple-view-log-in"));
        }
        cx.greyed(!shown.account);
        cx.link_as("folderstorm_simple_view.on");
        words(cx, &[SEARCH])
            .unfolded()
            .row_with(tr!("fs-simple-view"), tr!("fs-simple-view-help"), &Nothing, |ui, _, _, _| {
                let mut on = shown.simple;
                if super::super::toggle(ui, &p, &mut on) {
                    simple_view::request(ui.ctx(), Request::Simple(on));
                }
                false
            });
        cx.subs(!shown.simple, |cx| {
            cx.link_as("folderstorm_simple_view.pay_small");
            words(cx, &[SEARCH]).row_with(
                tr!("fs-simple-view-pay-small"),
                tr!("fs-simple-view-pay-small-help"),
                &Nothing,
                |ui, _, _, _| {
                    let mut on = shown.pay_limit.is_some();
                    if super::super::toggle(ui, &p, &mut on) {
                        simple_view::request(ui.ctx(), Request::PayLimit(on.then_some(PAY_LIMIT)));
                    }
                    false
                },
            );
            cx.also_greyed(shown.pay_limit.is_none());
            cx.link_as("folderstorm_simple_view.pay_limit");
            words(cx, &[SEARCH]).row_with(tr!("fs-simple-view-pay-limit"), "", &Nothing, |ui, _, _, _| {
                let mut limit = shown.pay_limit.unwrap_or(PAY_LIMIT);
                if pay::amount(ui, &mut limit).changed() {
                    simple_view::request(ui.ctx(), Request::PayLimit(Some(limit)));
                }
                false
            });
        });
        cx.greyed(false);
    });
}
