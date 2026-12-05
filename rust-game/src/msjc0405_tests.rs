//! Complete printed MSJC04/MSJC05 bodies, using only admitted real cards.
use crate::msjc06_tests::*;
const RED: Spec = Spec {
    id: "MSJC04", search: "search-red-unique", color: "红",
    name: ("鸣钟教派", "末日钟的侍奉者"), subtypes: &["秘密教派"],
    cards: &["JC042", "JC049", "JC047", "XQ17", "JZ31", "JC045", "JC050", "XQ18",
        "JZ30", "WM038", "JZ35", "JC052", "JC046", "JC054", "JC044"],
    full: 45, color_count: 39, uniques: &["JC052", "WM034", "JC051", "JC055", "JZ34"],
    hits: ["JC052", "JC052", "JC042", "LC23"],
};
const GRAY: Spec = Spec {
    id: "MSJC05", search: "search-gray-unique", color: "灰",
    name: ("国家机构", "政府权力"), subtypes: &["机构"],
    cards: &["JC056", "JC058", "JC059", "JC063", "JC069", "JZ43", "XQ27", "JZ44",
        "JZ45", "XQ24", "JC061", "XQ25", "JC060", "JZ46", "JC057"],
    full: 45, color_count: 40, uniques: &["JC066", "JC067", "JC068", "CQ17"],
    hits: ["JC060", "JZ46", "JC056", "LC23"],
};
#[test] fn msjc04_whole_original_and_real_red_unique_program() { original(&RED); }
#[test] fn msjc05_whole_original_and_gray_unique_program() { original(&GRAY); }
#[test] fn msjc04_construction_24_25_45_and_society_outside_50() { construction(&RED); }
#[test] fn msjc05_construction_24_25_45_and_society_outside_50() { construction(&GRAY); }
#[test] fn msjc04_four_personal_searches_private_choice_public_reveal_and_restore() { four_searches(&RED); }
#[test] fn msjc05_no_gray_unique_in_deck_still_pays_consumes_quota_and_shuffles_all_seats() { no_unique_in_deck(&GRAY); }
#[test] fn msjc04_atomic_rejections_wrong_source_cost_ability_and_exhaustion() { rejections(&RED); }
#[test] fn msjc05_atomic_rejections_wrong_source_cost_ability_and_exhaustion() { rejections(&GRAY); }
#[test] fn msjc04_initiative_draw_and_rear_paid_no_draw() { initiative_draw(&RED); }
#[test] fn msjc05_initiative_draw_and_rear_paid_no_draw() { initiative_draw(&GRAY); }
#[test] fn msjc04_empty_search_shuffles_and_empty_deck_is_not_draw_elimination() { empty_search(&RED); }
#[test] fn msjc05_empty_search_shuffles_and_empty_deck_is_not_draw_elimination() { empty_search(&GRAY); }
#[test] fn msjc04_cancelled_paid_frame_keeps_payment_exhaustion_and_quota() { cancelled_frame(&RED); }
#[test] fn msjc05_cancelled_paid_frame_keeps_payment_exhaustion_and_quota() { cancelled_frame(&GRAY); }
#[test] fn msjc04_ready_turn_new_instance_restore_and_restart_quota() { quota_lifecycle(&RED); }
#[test] fn msjc05_ready_turn_new_instance_restore_and_restart_quota() { quota_lifecycle(&GRAY); }
