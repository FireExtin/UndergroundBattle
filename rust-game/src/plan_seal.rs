use crate::{
    effect_plan::{Entity, PlanRef, SealFrom},
    engine::RuleResult,
    model::{ChoiceOption, ChoiceResolution, FrameChoice, Game, ResolutionFrame},
};

impl Game {
    pub(crate) fn plan_seal(
        &mut self,
        frame: ResolutionFrame,
        from: SealFrom,
        host: Entity,
        control_subtype: Option<String>,
    ) -> RuleResult<()> {
        let actor = frame.actor;
        let host = host.id(&frame).to_owned();
        let from_hand = crate::plan_exec::hand_ability(&frame.source.card.definition, &frame.ability_key);
        let card = match from {
            SealFrom::DeckTop => {
                let deck = &mut self.players[actor].deck;
                (!deck.is_empty()).then(|| deck.remove(0))
            }
            SealFrom::Source if from_hand => Some(frame.source.card.clone()),
            SealFrom::Source => self.leave_board(&frame.source.card.id).map(|(_, c)| c),
            SealFrom::Graveyard => {
                let options = self
                    .bq095_reference_cards(&frame.source.card)
                    .iter()
                    .map(|c| self.option(c, actor, None, None))
                    .collect::<Vec<_>>();
                if !options.is_empty() {
                    self.choice(
                        actor,
                        "graveSeal",
                        "选择一张本人墓地牌封印在目标上".into(),
                        options,
                        1,
                        1,
                        None,
                        ChoiceResolution::Frame {
                            frame: Box::new(frame),
                            choice: FrameChoice::PlanGraveSeal { host, control_subtype },
                        },
                    );
                    return Ok(());
                }
                None
            }
        };
        if let Some(c) = card {
            self.seal_card_on_valid_host(c, actor, &host);
            // A character can seal itself on itself. Its departure releases those seals.
            if matches!(from, SealFrom::Source) && !from_hand && !self.seal_host_valid(&host) {
                self.return_sealed_cards(&host);
            }
        }
        self.resolve_frame(frame)
    }

    pub(crate) fn offer_plan_payment(
        &mut self,
        frame: ResolutionFrame,
        reference: PlanRef,
        assets: u32,
    ) -> RuleResult<()> {
        if self.resources(frame.actor) < assets {
            return self.resolve_frame(frame);
        }
        let option = ChoiceOption { id: "pay".into(), label: format!("支付{assets}"), card: None };
        self.choice(
            frame.actor,
            "payAssets",
            format!("可支付{assets}发动效果"),
            vec![option],
            0,
            1,
            None,
            ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::PlanPayment { reference, assets } },
        );
        Ok(())
    }

    pub(crate) fn offer_host_readiness(&mut self, frame: ResolutionFrame) -> RuleResult<()> {
        let options = [("exhaust", "横置"), ("ready", "重置")]
            .into_iter()
            .map(|(id, label)| ChoiceOption { id: id.into(), label: label.into(), card: None })
            .collect();
        self.choice(
            frame.actor,
            "hostReadiness",
            "可横置或重置原宿主".into(),
            options,
            0,
            1,
            None,
            ChoiceResolution::Frame { frame: Box::new(frame), choice: FrameChoice::HostReadiness },
        );
        Ok(())
    }
}
