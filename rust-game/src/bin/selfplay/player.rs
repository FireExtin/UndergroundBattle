use super::setup::Rng;
use hegemony_server::{
    catalog,
    model::{Action, Choice, View},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};

fn choice_menu(view: &View, choice: &Choice, rng: &mut Rng) -> Vec<Action> {
    let base = Action {
        choice_id: Some(choice.id.clone()),
        ..Action::new("choose")
    };
    let mut options = choice.options.iter().collect::<Vec<_>>();
    let min = choice.min.unwrap_or(0);
    let max = choice.max.unwrap_or(options.len());
    if matches!(choice.kind.as_str(), "import20-xg20-number" | "guessCost") {
        return [0, 1, rng.next() as u32, u32::MAX]
            .into_iter()
            .map(|n| if choice.kind == "guessCost" {
                Action { option: Some(n.to_string()), ..base.clone() }
            } else {
                Action { amount: Some(n), ..base.clone() }
            })
            .collect();
    }
    if choice.kind == "showHand" {
        // Revealing the whole hand pays every available discount, including when only one card qualifies.
        return vec![Action { selected: Some(options.iter().map(|o| o.id.clone()).collect()), ..base }];
    }
    if max <= 1 && !matches!(choice.kind.as_str(), "order" | "investigation" | "damage") {
        if max == 0 {
            options.clear();
        }
        return (min == 0)
            .then(Vec::new)
            .into_iter()
            .chain(options.iter().map(|o| vec![o.id.clone()]))
            .map(|ids| Action {
                selected: Some(ids),
                ..base.clone()
            })
            .collect();
    }
    // The index protocol offers complete commands. Sample compound choices
    // without enumerating every hand subset, damage partition or deck permutation.
    let mut actions = vec![];
    for i in 0..8 {
        rng.shuffle(&mut options);
        let mut ids: Vec<_> = options.iter().map(|o| o.id.clone()).collect();
        let mut a = base.clone();
        match choice.kind.as_str() {
            "order" | "investigation" => {
                a.bottom = Some(ids.split_off(rng.index(ids.len() + 1)));
                a.top = Some(ids);
            }
            "damage" => {
                let mut left = choice.amount.unwrap();
                let mut amounts = BTreeMap::new();
                for o in &options {
                    let c = o.card.as_ref().unwrap();
                    let guard = match c.card_id.as_deref() {
                        Some(_) if c.face_down || c.text.as_deref() == Some("") => 0,
                        Some("XG26") => u32::from(
                            view.society_zones
                                .iter()
                                .any(|z| z.player_id == c.controller && z.secrecy > 0),
                        ),
                        Some(id) => c.current_guard.unwrap_or_else(|| catalog::card(id).rule_traits.guard),
                        None => 0,
                    };
                    let paid = left.min(guard);
                    if paid > 0 {
                        amounts.insert(o.id.clone(), paid);
                        left -= paid;
                    }
                }
                for _ in 0..left {
                    *amounts
                        .entry(ids[rng.index(ids.len())].clone())
                        .or_default() += 1;
                }
                a.allocations = Some(amounts);
            }
            _ => {
                let n = match i {
                    0 => min,
                    1 => max,
                    _ => min + rng.index(max - min + 1),
                };
                ids.truncate(n);
                a.selected = Some(ids);
            }
        }
        if !actions.contains(&a) {
            actions.push(a);
        }
    }
    actions
}

pub fn menu(view: &View, rng: &mut Rng) -> Vec<Action> {
    if let Some(c) = &view.pending_choice {
        return choice_menu(view, c, rng);
    }
    view.legal_actions
        .iter()
        .map(|a| a.action.clone())
        .collect()
}

pub struct Process {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Process {
    pub fn start(command: &str) -> Result<Self, String> {
        let mut child = Command::new("sh")
            .arg("-c")
            .arg(command)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            input: child.stdin.take().unwrap(),
            output: BufReader::new(child.stdout.take().unwrap()),
            child,
        })
    }
    pub fn query(
        &mut self,
        seat: usize,
        view: &hegemony_server::room::RoomView,
        actions: &[Action],
    ) -> Result<String, String> {
        writeln!(
            self.input,
            "{}",
            json!({"seat":seat,"view":view,"legal":actions})
        )
        .and_then(|()| self.input.flush())
        .map_err(|e| e.to_string())?;
        let mut line = String::new();
        self.output
            .read_line(&mut line)
            .map_err(|e| e.to_string())?;
        Ok(line)
    }
}

#[derive(Deserialize, Serialize)]
pub struct Answer {
    pub seat: usize,
    pub legal_count: usize,
    pub line: String,
}

impl Answer {
    pub fn index(&self) -> Result<usize, String> {
        #[derive(Deserialize)]
        struct Reply {
            index: usize,
        }
        let Reply { index } = serde_json::from_str(&self.line)
            .map_err(|e| format!("player p{} reply {:?}: {e}", self.seat, self.line))?;
        if index >= self.legal_count {
            return Err(format!(
                "player p{} index {index} outside 0..{}",
                self.seat, self.legal_count
            ));
        }
        Ok(index)
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hand_reveal_for_payment_includes_every_offered_card() {
        let view = crate::setup::opening("duel", 0).unwrap().view(0);
        for ids in [vec!["first"], vec!["first", "second"]] {
            let options: Vec<_> = ids.iter().map(|id| json!({"id": id, "label": id})).collect();
            let choice: Choice = serde_json::from_value(json!({
                "id": "pay", "kind": "showHand", "playerId": "p0", "title": "展示手牌",
                "description": "", "options": options, "min": 0, "max": ids.len()
            })).unwrap();
            let menu = choice_menu(&view, &choice, &mut Rng(0));
            assert_eq!(menu.len(), 1);
            assert_eq!(menu[0].selected.as_ref().unwrap(), &ids);
        }
    }
}
