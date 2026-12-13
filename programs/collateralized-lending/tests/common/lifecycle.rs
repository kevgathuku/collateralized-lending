#![allow(dead_code)]

pub use collateralized_lending::lifecycle::{
    Action, LifecycleError as E, LoanLifecycle as Loan, LoanState as S, RequestAction,
    RequestState as R,
};

pub fn accepted() -> Loan {
    Loan::accepted(100, 3600).unwrap()
}
pub fn funded() -> Loan {
    accepted().transition(Action::Fund, 200).unwrap()
}
pub fn active() -> Loan {
    funded().transition(Action::DrawDown, 300).unwrap()
}

pub fn actions() -> [Action; 9] {
    [
        Action::Fund,
        Action::DrawDown,
        Action::Refund,
        Action::Cancel,
        Action::Repay,
        Action::MarkDefault,
        Action::Liquidate {
            claims_pending: false,
        },
        Action::Liquidate {
            claims_pending: true,
        },
        Action::ResolveClaims {
            claims_pending: false,
        },
    ]
}

// Independent specification oracle: valid action/state pairs, plus separate timing predicates.
fn permitted(loan: &Loan, action: Action, now: i64) -> bool {
    let pair = matches!(
        (loan.state(), action),
        (S::Accepted, Action::Fund | Action::Cancel)
            | (S::Funded, Action::DrawDown | Action::Refund)
            | (S::Active, Action::Repay | Action::MarkDefault)
            | (S::Defaulted, Action::Liquidate { .. })
            | (S::Repaid | S::Liquidated, Action::ResolveClaims { .. })
    );
    pair && match action {
        Action::Fund => now < loan.funding_deadline() && now.checked_add(86400).is_some(),
        Action::DrawDown => {
            loan.draw_deadline().is_some_and(|d| now < d) && now.checked_add(3600).is_some()
        }
        Action::Refund => loan.draw_deadline().is_some_and(|d| now >= d),
        Action::Repay => loan.maturity().is_some_and(|d| now <= d),
        Action::MarkDefault => loan.maturity().is_some_and(|d| now > d),
        _ => true,
    }
}

fn random(seed: &mut u64) -> u64 {
    // Fixed algorithm makes failing seeds portable and reproducible.
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *seed
}

pub fn sequence_fuzz() {
    let seeds: Vec<u64> = match std::env::var("LENDING_FUZZ_SEED") {
        Ok(s) => vec![s.parse().expect("LENDING_FUZZ_SEED must be a u64")],
        Err(_) => (1..=256).collect(),
    };
    let check_coverage = seeds.len() > 1;
    let mut visited_states = 0u16;
    let mut attempted_actions = 0u16;
    for seed in seeds {
        let mut rng = seed;
        let mut loan = accepted();
        let mut request = R::Open;
        for step in 0..256 {
            let action = if (random(&mut rng) >> 32) % 10 == 9 {
                Action::ResolveClaims {
                    claims_pending: true,
                }
            } else {
                actions()[((random(&mut rng) >> 32) % 9) as usize]
            };
            let boundary = match loan.state() {
                S::Accepted => loan.funding_deadline(),
                S::Funded => loan.draw_deadline().unwrap(),
                _ => loan.maturity().unwrap_or(100),
            };
            let now = match (random(&mut rng) >> 32) % 6 {
                0 => boundary - 1,
                1 => boundary,
                2 => boundary + 1,
                3 => 300,
                4 => i64::MAX,
                _ => (random(&mut rng) % 700000) as i64,
            };
            visited_states |= 1 << (loan.state() as u16);
            attempted_actions |= 1
                << match action {
                    Action::Fund => 0,
                    Action::DrawDown => 1,
                    Action::Refund => 2,
                    Action::Cancel => 3,
                    Action::Repay => 4,
                    Action::MarkDefault => 5,
                    Action::Liquidate {
                        claims_pending: false,
                    } => 6,
                    Action::Liquidate {
                        claims_pending: true,
                    } => 7,
                    Action::ResolveClaims {
                        claims_pending: false,
                    } => 8,
                    Action::ResolveClaims {
                        claims_pending: true,
                    } => 9,
                };
            let before = loan;
            let result = loan.transition(action, now);
            let context = format!("seed={seed} step={step} before={before:?} action={action:?} now={now}; replay with LENDING_FUZZ_SEED={seed}");
            // Every scoped Rule is checked after every attempted action, not just successes.
            assert_eq!(
                result.is_ok(),
                permitted(&before, action, now),
                "REQ-36 {context}"
            );
            if let Ok(next) = result {
                loan = next;
            } else {
                assert_eq!(loan, before, "REQ-29 {context}");
            }
            if result.is_ok() {
                let expected = match action {
                    Action::Fund => S::Funded,
                    Action::DrawDown => S::Active,
                    Action::Refund => S::Refunded,
                    Action::Cancel => S::Cancelled,
                    Action::Repay => S::Repaid,
                    Action::MarkDefault => S::Defaulted,
                    Action::Liquidate { claims_pending } => {
                        if claims_pending {
                            S::Liquidated
                        } else {
                            S::Settled
                        }
                    }
                    Action::ResolveClaims { claims_pending } => {
                        if claims_pending {
                            before.state()
                        } else {
                            S::Settled
                        }
                    }
                };
                assert_eq!(loan.state(), expected, "REQ-36 {context}");
            }
            if matches!(action, Action::DrawDown | Action::Refund) && result.is_ok() {
                let d = before.draw_deadline().unwrap();
                assert_eq!(
                    matches!(action, Action::DrawDown),
                    now < d,
                    "REQ-38 {context}"
                );
            }
            if before.state() == S::Active {
                assert!(
                    !matches!(
                        loan.state(),
                        S::Accepted | S::Funded | S::Cancelled | S::Refunded
                    ),
                    "REQ-39 {context}"
                );
            }
            if before.state() == S::Active
                && result.is_ok()
                && matches!(action, Action::Repay | Action::MarkDefault)
            {
                assert_eq!(
                    matches!(action, Action::Repay),
                    now <= before.maturity().unwrap(),
                    "REQ-40 {context}"
                );
            }
            if matches!(before.state(), S::Cancelled | S::Refunded | S::Settled) {
                assert_eq!(result, Err(E::InvalidState), "REQ-41 {context}");
            }
            // Request rules are also checked through randomized attempted instructions.
            let request_action = if (random(&mut rng) >> 32) & 1 == 0 {
                RequestAction::Accept
            } else {
                RequestAction::Cancel
            };
            let expected = match (request, request_action) {
                (R::Open, RequestAction::Accept) => Ok(R::Accepted),
                (R::Open | R::Accepted, RequestAction::Cancel) => Ok(R::Cancelled),
                _ => Err(E::InvalidState),
            };
            let request_result = request.transition(request_action);
            assert_eq!(request_result, expected, "REQ-36 request {context}");
            if let Ok(next) = request_result {
                request = next;
            }
            // Start a fresh independent loan periodically so terminal states don't dominate exploration.
            if step % 16 == 15 {
                loan = match (random(&mut rng) >> 32) % 9 {
                    0 => accepted(),
                    1 => funded(),
                    2 => active(),
                    3 => active().transition(Action::Repay, 300).unwrap(),
                    4 => active().transition(Action::MarkDefault, 4000).unwrap(),
                    5 => active()
                        .transition(Action::MarkDefault, 4000)
                        .unwrap()
                        .transition(
                            Action::Liquidate {
                                claims_pending: true,
                            },
                            4001,
                        )
                        .unwrap(),
                    6 => accepted().transition(Action::Cancel, 100).unwrap(),
                    7 => funded().transition(Action::Refund, 86600).unwrap(),
                    _ => active()
                        .transition(Action::Repay, 300)
                        .unwrap()
                        .transition(
                            Action::ResolveClaims {
                                claims_pending: false,
                            },
                            301,
                        )
                        .unwrap(),
                };
                request = R::Open;
            }
        }
    }
    if check_coverage {
        assert_eq!(
            visited_states,
            (1 << 9) - 1,
            "REQ-36 fuzz must exercise every state"
        );
        assert_eq!(
            attempted_actions,
            (1 << 10) - 1,
            "REQ-36 fuzz must attempt every action"
        );
    }
}
