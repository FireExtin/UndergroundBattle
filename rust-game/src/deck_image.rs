use crate::{
    catalog::{self, CardDefinition, DeckEntry},
    deck::is_player_card,
    society::SocietyDeckConstraint,
};
use serde::Serialize;
use serde_json::Value;

pub const PROMPT: &str = "识别《隐秘世界》牌组截图（微信小程序列表或 UWPro 缩略图网格）。逐行逐格读取所有可见卡名或清晰印刷编号。列表读取 x2、×3 等数量，忽略费用；网格读角标，没有角标时每格算一张。同一张牌的不同格可以分别列出。秘社单独提取，未出现则填 null。不要把套牌标题、地区、界面文字当成卡牌，不要猜测不可见的牌。仅输出单行紧凑 JSON 对象：{\"society\":null,\"cards\":[{\"name\":\"卡名或编号\",\"count\":2}]}。";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageImport {
    society_id: Option<String>,
    cards: Vec<DeckEntry>,
    warnings: Vec<String>,
}

fn normalized(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            '！'..='～' => char::from_u32(c as u32 - 0xfee0).unwrap(),
            _ => c,
        })
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn distance(a: &str, b: &str) -> usize {
    let b: Vec<_> = b.chars().collect();
    let mut row: Vec<_> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, &y) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (row[j] + 1)
                .min(above + 1)
                .min(diagonal + usize::from(x != y));
            diagonal = above;
        }
    }
    row[b.len()]
}

fn match_name<'a>(name: &str, cards: &[&'a CardDefinition]) -> Option<(&'a CardDefinition, bool)> {
    if name.chars().count() > 80 {
        return None;
    }
    let query = normalized(name);
    let length = query.chars().count();
    if length == 0 {
        return None;
    }
    for by_id in [true, false] {
        let mut exact = cards.iter().copied().filter(|card| {
            if by_id {
                name.eq_ignore_ascii_case(&card.id)
            } else {
                name == card.name
            }
        });
        if let Some(card) = exact.next() {
            return exact.next().is_none().then_some((card, false));
        }
    }
    let max_edits = if length >= 5 { 2 } else { 1 };
    let mut hits = cards
        .iter()
        .filter_map(|&card| {
            let title = normalized(&card.name);
            let gap = title.chars().count().abs_diff(length);
            let rank = if query == normalized(&card.id) || query == title {
                (0, 0)
            } else if length >= 3 && gap <= 3 && (title.contains(&query) || query.contains(&title))
            {
                (1, gap)
            } else if length >= 3 && gap <= max_edits {
                let edits = distance(&query, &title);
                if edits > max_edits {
                    return None;
                }
                (2, edits)
            } else {
                return None;
            };
            Some((rank, card))
        })
        .collect::<Vec<_>>();
    hits.sort_unstable_by_key(|(rank, _)| *rank);
    let &(rank, card) = hits.first()?;
    if hits.get(1).is_some_and(|(other, _)| *other == rank) {
        return None;
    }
    Some((card, rank.0 > 0))
}

pub fn match_output(text: &str) -> Option<ImageImport> {
    let text = text.trim();
    let text = text
        .strip_prefix("```json")
        .or_else(|| text.strip_prefix("```"))
        .and_then(|text| text.strip_suffix("```"))
        .unwrap_or(text);
    let result: Value = serde_json::from_str(text).ok()?;
    let rows = result.get("cards")?.as_array()?;
    if rows.len() > 250 {
        return None;
    }
    let catalog = catalog::catalog();
    let deck_cards = catalog
        .cards
        .iter()
        .filter(|card| is_player_card(card))
        .collect::<Vec<_>>();
    let societies = catalog
        .societies
        .iter()
        .filter(|s| {
            s.card.supported
                && !s
                    .deck_constraints
                    .iter()
                    .any(|c| matches!(c, SocietyDeckConstraint::NotStartingSociety))
        })
        .map(|s| &s.card)
        .collect::<Vec<_>>();
    let mut warnings = Vec::new();
    let mut resolve = |name: &str, cards: &[&CardDefinition]| match match_name(name.trim(), cards) {
        Some((card, fuzzy)) => {
            if fuzzy {
                warnings.push(format!(
                    "「{name}」近似匹配为「{}」（{}），请核对。",
                    card.name, card.id
                ));
            }
            Some(card.id.clone())
        }
        None => {
            warnings.push(format!(
                "「{}」未匹配到唯一的可用卡牌。",
                name.chars().take(80).collect::<String>()
            ));
            None
        }
    };
    let society_id = result
        .get("society")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .and_then(|name| resolve(name, &societies));
    let mut cards: Vec<DeckEntry> = Vec::new();
    let mut invalid = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let Some((name, count)) = row
            .get("name")
            .and_then(Value::as_str)
            .zip(row.get("count").and_then(Value::as_u64))
            .filter(|(name, count)| !name.trim().is_empty() && (1..=200).contains(count))
        else {
            invalid.push(format!("第 {} 项缺少有效卡名或张数。", index + 1));
            continue;
        };
        if let Some(card_id) = resolve(name, &deck_cards) {
            if let Some(entry) = cards.iter_mut().find(|card| card.card_id == card_id) {
                entry.count += count as usize;
            } else {
                cards.push(DeckEntry {
                    card_id,
                    count: count as usize,
                });
            }
        }
    }
    warnings.extend(invalid);
    Some(ImageImport {
        society_id,
        cards,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnail_ocr_errors_return_candidates_for_review() {
        let output = match_output(
            r#"{"cards":[{"name":"威达的巴巴西","count":2},{"name":"巨型的珍珠","count":3}]}"#,
        )
        .unwrap();
        assert_eq!(
            output.cards,
            [
                DeckEntry {
                    card_id: "JC094".into(),
                    count: 2
                },
                DeckEntry {
                    card_id: "WM023".into(),
                    count: 3
                }
            ]
        );
        assert_eq!(output.warnings.len(), 2);
    }

    #[test]
    fn matches_ids_normalized_names_and_unambiguous_typos() {
        let card = catalog::catalog()
            .cards
            .iter()
            .find(|c| c.id == "JC001")
            .unwrap();
        let candidates = [card];
        assert_eq!(
            match_name("ＪＣ００１", &candidates).map(|(c, fuzzy)| (&*c.id, fuzzy)),
            Some(("JC001", false))
        );
        assert_eq!(
            match_name(&format!("【{}】", card.name), &candidates).map(|(_, fuzzy)| fuzzy),
            Some(false)
        );
        let mut other = card.clone();
        other.name = "深海遗迹".into();
        assert_eq!(
            match_name("深海遗谜", &[&other]).map(|(_, fuzzy)| fuzzy),
            Some(true)
        );
        let mut tie = other.clone();
        tie.name = "深海遗物".into();
        assert!(match_name("深海遗谜", &[&other, &tie]).is_none());
        let result = match_output(r#"{"cards":[{"name":"JC001","count":1},{"name":"ＪＣ００１","count":2},{"name":"？？","count":1},{"name":"JC002","count":0}]}"#).unwrap();
        assert_eq!(
            result.cards,
            [DeckEntry {
                card_id: "JC001".into(),
                count: 3
            }]
        );
        assert_eq!(result.warnings.len(), 2);
    }
}
