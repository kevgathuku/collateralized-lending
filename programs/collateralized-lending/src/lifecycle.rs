//! Loan lifecycle decisions without accounts, token transfers or oracle access.
//!
//! `transition` returns a proposed next value. A Solana handler must validate all
//! authorization/account/financial preconditions, execute its CPIs, and persist
//! this value atomically with success. These actions must never be exposed as an
//! unrestricted instruction that lets callers assert a successful sale or claim.
//! `claims_pending` is computed by the handler from recorded entitlements, never
//! trusted from transaction arguments. `now` comes from the on-chain Clock.

const FUNDING_WINDOW_SECONDS: i64 = 7 * 86_400;
const DRAWDOWN_WINDOW_SECONDS: i64 = 86_400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestState {
    Open,
    Accepted,
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestAction {
    Accept,
    /// Cancelling an accepted request additionally requires its loan to remain
    /// unfunded; the caller must enforce this loan/request relationship.
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoanState {
    Accepted,
    Funded,
    Active,
    Repaid,
    Defaulted,
    Liquidated,
    Cancelled,
    Refunded,
    Settled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Fund,
    DrawDown,
    Refund,
    Cancel,
    Repay,
    MarkDefault,
    Liquidate { claims_pending: bool },
    ResolveClaims { claims_pending: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifecycleError {
    InvalidState,
    InvalidDuration,
    ArithmeticOverflow,
    FundingExpired,
    DrawdownExpired,
    DrawdownWindowOpen,
    RepaymentExpired,
    LoanNotMatured,
}

/// Private fields prevent callers from constructing inconsistent lifecycle values.
/// This is a domain value, not the serialized on-chain Loan account layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoanLifecycle {
    state: LoanState,
    duration: i64,
    funding_deadline: i64,
    draw_deadline: Option<i64>,
    drawn_at: Option<i64>,
    maturity: Option<i64>,
}

impl RequestState {
    pub fn transition(self, action: RequestAction) -> Result<Self, LifecycleError> {
        match (self, action) {
            (Self::Open, RequestAction::Accept) => Ok(Self::Accepted),
            (Self::Open | Self::Accepted, RequestAction::Cancel) => Ok(Self::Cancelled),
            _ => Err(LifecycleError::InvalidState),
        }
    }
}

impl LoanLifecycle {
    /// Rebuild the domain value from recorded loan fields. Stored states
    /// are always coherent because only handlers write them, but the
    /// coherence check keeps a corrupted account from driving transitions.
    pub fn resume(
        state: LoanState,
        duration_seconds: u64,
        funding_deadline: i64,
        draw_deadline: Option<i64>,
        drawn_at: Option<i64>,
        maturity: Option<i64>,
    ) -> Result<Self, LifecycleError> {
        let duration =
            i64::try_from(duration_seconds).map_err(|_| LifecycleError::ArithmeticOverflow)?;
        let coherent = match state {
            LoanState::Accepted => {
                draw_deadline.is_none() && drawn_at.is_none() && maturity.is_none()
            }
            LoanState::Funded => {
                draw_deadline.is_some() && drawn_at.is_none() && maturity.is_none()
            }
            LoanState::Active => {
                draw_deadline.is_some() && drawn_at.is_some() && maturity.is_some()
            }
            _ => true,
        };
        if duration == 0 || !coherent {
            return Err(LifecycleError::InvalidState);
        }
        Ok(Self {
            state,
            duration,
            funding_deadline,
            draw_deadline,
            drawn_at,
            maturity,
        })
    }
    pub fn accepted(now: i64, duration_seconds: u64) -> Result<Self, LifecycleError> {
        if duration_seconds == 0 {
            return Err(LifecycleError::InvalidDuration);
        }
        let duration =
            i64::try_from(duration_seconds).map_err(|_| LifecycleError::ArithmeticOverflow)?;
        let funding_deadline = now
            .checked_add(FUNDING_WINDOW_SECONDS)
            .ok_or(LifecycleError::ArithmeticOverflow)?;
        Ok(Self {
            state: LoanState::Accepted,
            duration,
            funding_deadline,
            draw_deadline: None,
            drawn_at: None,
            maturity: None,
        })
    }

    pub fn transition(&self, action: Action, now: i64) -> Result<Self, LifecycleError> {
        use LifecycleError as E;
        use LoanState as S;
        let mut next = *self;
        next.state = match (self.state, action) {
            (S::Accepted, Action::Cancel) => S::Cancelled,
            (S::Accepted, Action::Fund) => {
                if now >= self.funding_deadline {
                    return Err(E::FundingExpired);
                }
                next.draw_deadline = Some(
                    now.checked_add(DRAWDOWN_WINDOW_SECONDS)
                        .ok_or(E::ArithmeticOverflow)?,
                );
                S::Funded
            }
            (S::Funded, Action::DrawDown) => {
                if now >= self.draw_deadline.ok_or(E::InvalidState)? {
                    return Err(E::DrawdownExpired);
                }
                next.maturity = Some(
                    now.checked_add(self.duration)
                        .ok_or(E::ArithmeticOverflow)?,
                );
                next.drawn_at = Some(now);
                S::Active
            }
            (S::Funded, Action::Refund) => {
                if now < self.draw_deadline.ok_or(E::InvalidState)? {
                    return Err(E::DrawdownWindowOpen);
                }
                S::Refunded
            }
            (S::Active, Action::Repay) => {
                if now > self.maturity.ok_or(E::InvalidState)? {
                    return Err(E::RepaymentExpired);
                }
                S::Repaid
            }
            (S::Active, Action::MarkDefault) => {
                if now <= self.maturity.ok_or(E::InvalidState)? {
                    return Err(E::LoanNotMatured);
                }
                S::Defaulted
            }
            (S::Defaulted, Action::Liquidate { claims_pending }) => {
                if claims_pending {
                    S::Liquidated
                } else {
                    S::Settled
                }
            }
            (S::Repaid | S::Liquidated, Action::ResolveClaims { claims_pending }) => {
                if claims_pending {
                    self.state
                } else {
                    S::Settled
                }
            }
            _ => return Err(E::InvalidState),
        };
        Ok(next)
    }

    pub fn state(&self) -> LoanState {
        self.state
    }
    pub fn funding_deadline(&self) -> i64 {
        self.funding_deadline
    }
    pub fn draw_deadline(&self) -> Option<i64> {
        self.draw_deadline
    }
    pub fn drawn_at(&self) -> Option<i64> {
        self.drawn_at
    }
    pub fn maturity(&self) -> Option<i64> {
        self.maturity
    }
}
