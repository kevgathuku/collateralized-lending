//! Each test checks every scoped Rule after every attempted action.
//! Replay: LENDING_FUZZ_SEED=<reported seed> cargo test --test test_lifecycle_fuzz
mod common;

use common::lifecycle::sequence_fuzz;

macro_rules! rule_sequence_test {
    ($name:ident) => {
        #[test]
        fn $name() {
            sequence_fuzz();
        }
    };
}
rule_sequence_test!(req_29_fuzz_failed_domain_actions_preserve_state);
rule_sequence_test!(req_36_fuzz_only_specified_transitions_succeed);
rule_sequence_test!(req_38_fuzz_drawdown_and_refund_never_overlap);
rule_sequence_test!(req_39_fuzz_active_loans_never_return_to_origination);
rule_sequence_test!(req_40_fuzz_repayment_and_default_are_exclusive);
rule_sequence_test!(req_41_fuzz_terminal_loans_never_reopen);
