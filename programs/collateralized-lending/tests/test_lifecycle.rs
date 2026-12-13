//! Requirement examples and deadline boundaries for the lifecycle domain module.
//! Token CPIs and account constraints require separate LiteSVM instruction tests.
mod common;

use common::lifecycle::*;

#[test]
fn req_36_request_transitions_are_explicit_and_terminal() {
    assert_eq!(R::Open.transition(RequestAction::Accept), Ok(R::Accepted));
    assert_eq!(R::Open.transition(RequestAction::Cancel), Ok(R::Cancelled));
    assert_eq!(
        R::Accepted.transition(RequestAction::Cancel),
        Ok(R::Cancelled)
    );
    assert_eq!(
        R::Accepted.transition(RequestAction::Accept),
        Err(E::InvalidState)
    );
    for action in [RequestAction::Accept, RequestAction::Cancel] {
        assert_eq!(R::Cancelled.transition(action), Err(E::InvalidState));
    }
}

#[test]
fn req_36_funding_expires_at_seven_days_and_cannot_repeat() {
    let loan = accepted();
    assert_eq!(loan.funding_deadline(), 100 + 7 * 86400);
    assert!(loan
        .transition(Action::Fund, loan.funding_deadline() - 1)
        .is_ok());
    for now in [loan.funding_deadline(), loan.funding_deadline() + 1] {
        assert_eq!(loan.transition(Action::Fund, now), Err(E::FundingExpired));
    }
    assert_eq!(funded().transition(Action::Fund, 201), Err(E::InvalidState));
    assert_eq!(
        loan.transition(Action::Cancel, i64::MAX).unwrap().state(),
        S::Cancelled
    );
}

#[test]
fn req_37_only_drawdown_activates_and_sets_maturity_from_draw_time() {
    let loan = funded();
    assert_eq!(loan.state(), S::Funded);
    assert_eq!(loan.drawn_at(), None);
    assert_eq!(loan.maturity(), None);
    let next = loan.transition(Action::DrawDown, 300).unwrap();
    assert_eq!(next.state(), S::Active);
    assert_eq!(next.drawn_at(), Some(300));
    assert_eq!(next.maturity(), Some(3900));
    // Proposed transition is a value; the original is unchanged until the caller persists it.
    assert_eq!(loan.state(), S::Funded);
    assert_eq!(loan.drawn_at(), None);
}

#[test]
fn req_38_drawdown_and_refund_have_disjoint_deadline_boundaries() {
    let loan = funded();
    let deadline = loan.draw_deadline().unwrap();
    assert_eq!(deadline, 200 + 86400);
    assert!(loan.transition(Action::DrawDown, deadline - 1).is_ok());
    assert_eq!(
        loan.transition(Action::Refund, deadline - 1),
        Err(E::DrawdownWindowOpen)
    );
    for now in [deadline, deadline + 1] {
        assert_eq!(
            loan.transition(Action::DrawDown, now),
            Err(E::DrawdownExpired)
        );
        assert_eq!(
            loan.transition(Action::Refund, now).unwrap().state(),
            S::Refunded
        );
    }
    assert_eq!(
        active().transition(Action::DrawDown, 301),
        Err(E::InvalidState)
    );
    assert_eq!(
        active().transition(Action::Refund, deadline),
        Err(E::InvalidState)
    );
}

#[test]
fn req_20_undrawn_and_repaid_loans_cannot_default() {
    for loan in [
        accepted(),
        funded(),
        active().transition(Action::Repay, 300).unwrap(),
    ] {
        assert_eq!(
            loan.transition(Action::MarkDefault, i64::MAX),
            Err(E::InvalidState)
        );
    }
    let loan = active();
    let due = loan.maturity().unwrap();
    for now in [due - 1, due] {
        assert_eq!(
            loan.transition(Action::MarkDefault, now),
            Err(E::LoanNotMatured)
        );
    }
    assert_eq!(
        loan.transition(Action::MarkDefault, due + 1)
            .unwrap()
            .state(),
        S::Defaulted
    );
}

#[test]
fn req_40_repayment_includes_maturity_and_excludes_default_window() {
    let loan = active();
    let due = loan.maturity().unwrap();
    for now in [300, due - 1, due] {
        let repaid = loan.transition(Action::Repay, now).unwrap();
        assert_eq!(repaid.state(), S::Repaid);
        assert_eq!(
            repaid.transition(Action::MarkDefault, due + 1),
            Err(E::InvalidState)
        );
        assert_eq!(repaid.transition(Action::Repay, now), Err(E::InvalidState));
    }
    assert_eq!(
        loan.transition(Action::Repay, due + 1),
        Err(E::RepaymentExpired)
    );
    let defaulted = loan.transition(Action::MarkDefault, due + 1).unwrap();
    assert_eq!(
        defaulted.transition(Action::Repay, due + 1),
        Err(E::InvalidState)
    );
}

#[test]
fn req_39_active_loan_cannot_return_to_origination_or_refund() {
    for action in [
        Action::Cancel,
        Action::Fund,
        Action::DrawDown,
        Action::Refund,
    ] {
        assert_eq!(active().transition(action, 301), Err(E::InvalidState));
    }
}

#[test]
fn req_41_terminal_states_do_not_reopen_and_pending_claims_can_resolve() {
    let repaid = active().transition(Action::Repay, 300).unwrap();
    assert_eq!(
        repaid
            .transition(
                Action::ResolveClaims {
                    claims_pending: true
                },
                400
            )
            .unwrap()
            .state(),
        S::Repaid
    );
    let defaulted = active().transition(Action::MarkDefault, 4000).unwrap();
    let liquidated = defaulted
        .transition(
            Action::Liquidate {
                claims_pending: true,
            },
            4001,
        )
        .unwrap();
    assert_eq!(liquidated.state(), S::Liquidated);
    assert_eq!(
        liquidated
            .transition(
                Action::ResolveClaims {
                    claims_pending: true
                },
                4002
            )
            .unwrap()
            .state(),
        S::Liquidated
    );
    assert_eq!(
        defaulted
            .transition(
                Action::Liquidate {
                    claims_pending: false
                },
                4001
            )
            .unwrap()
            .state(),
        S::Settled
    );
    let terminals = [
        accepted().transition(Action::Cancel, 100).unwrap(),
        funded().transition(Action::Refund, 86600).unwrap(),
        repaid
            .transition(
                Action::ResolveClaims {
                    claims_pending: false,
                },
                400,
            )
            .unwrap(),
        liquidated
            .transition(
                Action::ResolveClaims {
                    claims_pending: false,
                },
                4002,
            )
            .unwrap(),
    ];
    for loan in terminals {
        for action in actions() {
            assert_eq!(loan.transition(action, i64::MAX), Err(E::InvalidState));
        }
    }
}

#[test]
fn req_29_checked_timestamp_arithmetic_refuses_overflow_without_mutation() {
    assert_eq!(Loan::accepted(0, 0), Err(E::InvalidDuration));
    assert_eq!(Loan::accepted(0, u64::MAX), Err(E::ArithmeticOverflow));
    assert_eq!(Loan::accepted(i64::MAX, 1), Err(E::ArithmeticOverflow));
    let loan = Loan::accepted(i64::MAX - 604800, 1).unwrap();
    assert_eq!(
        loan.transition(Action::Fund, i64::MAX - 1),
        Err(E::ArithmeticOverflow)
    );
    assert_eq!(loan.state(), S::Accepted);
    let funded = Loan::accepted(i64::MAX - 604800, 86401)
        .unwrap()
        .transition(Action::Fund, i64::MAX - 86400)
        .unwrap();
    assert_eq!(
        funded.transition(Action::DrawDown, i64::MAX - 1),
        Err(E::ArithmeticOverflow)
    );
    assert_eq!(funded.state(), S::Funded);
}
