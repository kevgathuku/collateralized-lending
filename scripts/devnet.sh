#!/usr/bin/env bash
set -euo pipefail
umask 077
cd "$(dirname "$0")/.."

usage() {
    echo 'Usage: scripts/devnet.sh {keys|build|local-test|deploy|run|refund} [profile-name]' >&2
    echo '       scripts/devnet.sh quote <profile-name> <collateral-units> <principal-units> <term-rate-bps> <duration-seconds>' >&2
    exit 2
}

action=${1:-}
name=${2:-default}
[[ "$name" =~ ^[a-zA-Z0-9][a-zA-Z0-9_-]*$ ]] || usage
if [[ "$action" == quote ]]; then
    [[ $# == 6 ]] || usage
    export DEVNET_QUOTE_ARGS="$3 $4 $5 $6"
else
    [[ $# -le 2 ]] || usage
fi

# Without a profile, exercise the CI artifacts and bootstrap key.
if [[ "$action" == local-test && $# == 1 ]]; then
    exec cargo test --locked -p collateralized-lending --test test_devnet -- --exact req_18_req_25_req_26_req_27_req_30_req_42_req_52_local_profile
fi

profile="$PWD/tmp/devnet/$name"
case "$action" in
    keys)
        mkdir -p "$profile"
        for role in operator borrower lender lending-program swap-program mock-spcx mock-usdc; do
            file="$profile/$role.json"
            if [[ ! -e "$file" ]]; then
                solana-keygen new --no-bip39-passphrase --silent --outfile "$file" >/dev/null
            fi
            public_key=$(solana-keygen pubkey "$file")
            printf '%s %s\n' "$role" "$public_key"
        done
        exit
        ;;
    build|local-test|deploy|run|refund|quote) ;;
    *) usage ;;
esac

export DEVNET_PROFILE="$profile"
export DEVNET_RPC_URL=${DEVNET_RPC_URL:-https://api.devnet.solana.com}
run_profile() {
    if [[ "$1" == quote ]]; then
        DEVNET_ACTION=quote cargo test --locked -p collateralized-lending --test test_devnet -- \
            --ignored --nocapture --exact req_18_req_22_req_25_req_26_req_30_req_42_live_devnet_profile
        return
    fi
    DEVNET_ACTION="$1" cargo test --locked -p collateralized-lending --test test_devnet -- \
        --ignored --nocapture --exact req_18_req_22_req_25_req_26_req_30_req_42_live_devnet_profile \
        2>&1 | tee -a "$profile/runtime.log"
}

if [[ "$action" == quote ]]; then
    run_profile quote
    exit
fi
export BOOTSTRAP_KEYPAIR_PATH="$profile/operator.json"
export BOOTSTRAP_AUTHORITY
BOOTSTRAP_AUTHORITY=$(solana-keygen pubkey "$BOOTSTRAP_KEYPAIR_PATH")
export LENDING_PROGRAM_ID TEST_SWAP_PROGRAM_ID
LENDING_PROGRAM_ID=$(solana-keygen pubkey "$profile/lending-program.json")
TEST_SWAP_PROGRAM_ID=$(solana-keygen pubkey "$profile/swap-program.json")

if [[ "$action" == local-test ]]; then
    exec cargo test --locked -p collateralized-lending --test test_devnet -- --exact req_18_req_25_req_26_req_27_req_30_req_42_req_52_local_profile
fi

if [[ "$action" != build ]]; then
    solana_cmd=(solana --url "$DEVNET_RPC_URL" --commitment confirmed --keypair "$BOOTSTRAP_KEYPAIR_PATH")
    devnet_genesis=EtWTRABZaYq6iMfeYKouRu166VU2xqa1wcaWoxPkrZBG
    [[ "$("${solana_cmd[@]}" genesis-hash)" == "$devnet_genesis" ]] || {
        echo 'Could not verify the Solana devnet genesis hash' >&2
        exit 1
    }
fi


if [[ "$action" == build || "$action" == deploy ]]; then
    [[ "$(solana --version)" == "solana-cli 4.1.2 "* ]] || {
        echo 'The devnet profile requires Solana CLI 4.1.2' >&2
        exit 1
    }
    [[ "$(cargo build-sbf --version)" == $'cargo-build-sbf 4.1.0\n'* ]] || {
        echo 'The devnet profile requires cargo-build-sbf 4.1.0' >&2
        exit 1
    }
    mkdir -p "$profile/sbf"
    for program in test-swap collateralized-lending; do
        cargo build-sbf --manifest-path "programs/$program/Cargo.toml" --arch v3 \
            --tools-version v1.57 --sbf-out-dir "$profile/sbf" -- --locked
    done
    [[ "$action" == deploy ]] || exit 0
    run_profile manifest
    for role in swap lending; do
        program=test_swap
        [[ "$role" == swap ]] || program=collateralized_lending
        key="$profile/$role-program.json"
        address=$(solana-keygen pubkey "$key")
        binary="$profile/sbf/$program.so"
        if ! "${solana_cmd[@]}" program dump "$address" "$profile/$program.on-chain.so"; then
            [[ "$("${solana_cmd[@]}" balance --lamports)" != "0 lamports" ]] || {
                echo "Fund the profile's operator with devnet SOL before deploying: $BOOTSTRAP_AUTHORITY" >&2
                exit 1
            }
            "${solana_cmd[@]}" program deploy --use-tpu-client --program-id "$key" "$binary"
            "${solana_cmd[@]}" program dump "$address" "$profile/$program.on-chain.so"
        fi
        python3 - "$binary" "$profile/$program.on-chain.so" <<'PY'
from pathlib import Path
import sys

built, deployed = (Path(path).read_bytes() for path in sys.argv[1:])
if not deployed.startswith(built) or any(deployed[len(built):]):
    sys.exit("Deployed program bytes differ from this profile's build")
PY
    done
fi

run_profile "$action"
