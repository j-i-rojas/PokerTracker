use leptos::prelude::*;
use poker_core::{
    Action, CashGame, Cents, Id, MAX_BUY_IN, RuleError, check_new_buy_in, quick_amounts,
    smallest_chip,
};
use uuid::Uuid;

use crate::{
    components::{Actions, Button, ButtonKind, MoneyInput, Sheet, SheetHandle},
    state::AppState,
    text,
};

/// Records money received. With the usual amount it takes one more tap.
#[component]
pub fn BuyInSheet(
    game: Memo<CashGame>,
    player: Id,
    #[prop(into)] on_close: Callback<()>,
) -> impl IntoView {
    let state = expect_context::<AppState>();
    // One per opened sheet: sent again after a failure, it is the same buy-in.
    let buy_in = Uuid::new_v4();
    let (id, chips, usual) =
        game.with_untracked(|game| (game.id, game.chip_set.clone(), game.usual_buy_in));
    let amount = RwSignal::new(Some(usual));

    let quick = quick_amounts(&chips, usual).into_iter().map(|quick| {
        view! {
            <Button kind=ButtonKind::Plain small=true on_click=move |_| amount.set(Some(quick))>
                {move || state.money(quick)}
            </Button>
        }
    });
    let quick = quick.collect_view();
    let check = move |amount: Cents| {
        let game = game.read();
        match check_new_buy_in(&game, amount).err()? {
            RuleError::NotAChipMultiple => {
                let smallest = state.money(smallest_chip(&game.chip_set)?);
                Some(text::not_a_multiple(&smallest))
            }
            RuleError::BadAmount => Some(text::amount_up_to(&state.money(MAX_BUY_IN))),
            error => Some(text::rule_message(&error, &state.currency())),
        }
    };
    // The amount to add, in words, unless it is not a good one.
    let good = Memo::new(move |_| {
        let amount = amount.get()?;
        check(amount).is_none().then(|| state.money(amount))
    });

    let read = move || {
        let amount = amount.get_untracked().ok_or(RuleError::BadAmount)?;
        check_new_buy_in(&game.read_untracked(), amount)?;
        Ok(amount)
    };
    let add = move |sheet: SheetHandle| match read() {
        Ok(amount) => sheet.save(Action::AddBuyIn {
            game: id,
            player,
            buy_in,
            amount,
        }),
        Err(error) => sheet.refuse(error),
    };
    view! {
        <Sheet
            title=Signal::derive(move || text::adds_money(&state.player_name(player)))
            on_close
            on_submit=add
            let:_sheet
        >
            <MoneyInput
                label=Signal::derive(move || text::money_received(&state.currency()))
                value=amount
                check
            />
            <div class="quick">{quick}</div>
            <p class="hand-over" aria-live="polite">
                {move || good.get().map(|amount| text::hand_over(&amount))}
            </p>
            <Actions>
                <Button>
                    {move || good.get().map_or(text::ADD_MONEY.into(), |amount| text::add_amount(&amount))}
                </Button>
            </Actions>
        </Sheet>
    }
}
