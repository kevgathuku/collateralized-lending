# Lending demo on Solana devnet

On December 14, 2026, the `demo` profile deployed both sBPF v3 programs and ran the transactions below on public Solana devnet. Open the Explorer links in order to show the instructions and token balance changes. All amounts use six-decimal test assets with no redemption value.

- [Lending program](https://explorer.solana.com/address/9bk7bPEL727Zf4rWmAz1EMDrd9FAJRfJVasikrejX4G3?cluster=devnet) and [Test-swap program](https://explorer.solana.com/address/zsvuHQTn7bQcmFLsqTpDLsNivWgJrLFuphKPxM2avX2?cluster=devnet)
- [Market](https://explorer.solana.com/address/EV2HUkqn76eCjbwVsXN5iwLT2uhitToHCEUoUGY6YTvD?cluster=devnet) and [Test oracle](https://explorer.solana.com/address/FZZR1UTMAbbaDUqwTx3AhHx1N8ceGh3t3SCkg2obv8oZ?cluster=devnet)
- [Mock SPCX mint](https://explorer.solana.com/address/HgSfCwHhoWxhkPUe2okrf4kkQnEF3FHCKDuiGZAK1Yes?cluster=devnet) and [Mock USDC mint](https://explorer.solana.com/address/98zkSQhw6SzWU4DSyt46WZ54SXEKuxypQHNeDqHLHMn5?cluster=devnet)

The [demo operator](https://explorer.solana.com/address/7a94CTBB3C5p17xnv1YBfsEiMnrp2LyCeryE5GPYhkXy?cluster=devnet) funded deployment and topped up the [borrower](https://explorer.solana.com/address/3V5zgFZHywDcma3ikDhmVYEZzsFm3sAVuXn7f6NxSiPJ?cluster=devnet). The [lender](https://explorer.solana.com/address/BgHHeFSN8zPXot96GgJoQM7fB6Me3ABcVri2VRTkqDgb?cluster=devnet) used its existing devnet SOL balance. Use the transaction links to show historical activity for requests 0 and 1, whose loan accounts were closed.

## 1. Deploy and initialize

| Step | What to show | Transaction |
| --- | --- | --- |
| Deploy test-swap v3 | Creates the executable account for the test venue. | [Explorer](https://explorer.solana.com/tx/4ArwgcaiB8SCxqnu5r8nwxAgJdh7wcjLs3orMXwSeVfYamyj57pDNYXjWDM6A7YBThrWgZ875FRGnCXzJQ8YfHnQ?cluster=devnet) |
| Upgrade to the verified swap build | Uploads the clean build. The workflow verified the on-chain bytes against the build artifact. | [Explorer](https://explorer.solana.com/tx/2obLQktRsReRPcrfMR4YsFrDGR6DVSSTQQNhKbwfkemn4UvcX5PZbYAnF1Qgq2PEjn7r6YLWduLWnNDTyVtPV45D?cluster=devnet) |
| Deploy lending v3 | Creates the lending program. The workflow verified the on-chain bytes against the build artifact. | [Explorer](https://explorer.solana.com/tx/2oFwRKHEVT9Xd52vAhY6gpcNNBRaU6yp8wsCY8XVWbiV1bNfy5XUV3gBrzDGb2KUAfusSywwFJFajz27mio5Koiu?cluster=devnet) |
| create mock mint | Creates the Token-2022 Mock SPCX mint. | [Explorer](https://explorer.solana.com/tx/67dwXSY4nipiGWoA3EZYUMd1kWTCyBTqYXUHiyUvZjsH6Y2XgGGu1FzDa9TgZH46bRpGswswyLFK3i313ydSqq4C?cluster=devnet) |
| create mock mint | Creates the classic SPL Token Mock USDC mint. | [Explorer](https://explorer.solana.com/tx/5gYpF1MuwaoQyqjw33tYciZhV3cifBadTszzPr5LzxQtpmEfnqMnRf4zJGwKKesxuW6RztKiRGQwdGxLQ2CDXVTd?cluster=devnet) |
| initialize venue | Creates the venue and its two dedicated reserve accounts. | [Explorer](https://explorer.solana.com/tx/3McHdZ7twvgNL1uvrivAn9N825Ytzsep4F91Dpebt2XBPFTTCU2DEoSbDAMiphXXX6XMKqbWf8agwPP4cJYr3tiB?cluster=devnet) |
| initialize market | Pins the market authority, oracle, mints, and venue. | [Explorer](https://explorer.solana.com/tx/3MYPcBy6WWNx3bPCJ5aUeb7ojmULZpxXnpGV1aZGZPcD54cTa59nn1Kb9g3m35UvvPHt83pLNU1TTMnzQgMsrQ6Y?cluster=devnet) |
| publish oracle and venue price | Sets both prices to 125 Mock USDC per Mock SPCX. | [Explorer](https://explorer.solana.com/tx/3JHmiUU7ncie9tcBxYjAqn2pxbHgrVoE8oFx64Fu9PRSHso3rxGY2cVfZnuMsVL1HC6XDnA3GMXgabV2nk8ySmDU?cluster=devnet) |
| fund mock token ATA | Mints the operator’s Mock SPCX inventory. | [Explorer](https://explorer.solana.com/tx/4ERs8jobztRW2UzjeZigNjUekqXxW6cuDRVs1vPj67e8V6c88ZfeMvrpnKqJvJSjuTbf6mH6sfVR6GiF429knwgg?cluster=devnet) |
| stock venue reserve | Transfers 1,000 Mock SPCX into the venue reserve. | [Explorer](https://explorer.solana.com/tx/mkgrcq46TiXgDZq2jyzr68CLHBjpoekXyhHGD67SYW8AuXscngbkKyaxTJy896AcazUEGm9axkwdCQgkYq1WJkZ?cluster=devnet) |
| fund mock token ATA | Mints the operator’s Mock USDC inventory. | [Explorer](https://explorer.solana.com/tx/2LZGax82ZGQgtW75pgXFRWmoRE6iNNST4zdibUvGqm4GtHxZYM2po4XFzNDzj9SjPv4hWzXrzZeNirqKaYN51vz8?cluster=devnet) |
| stock venue reserve | Transfers 100,000 Mock USDC into the venue reserve. | [Explorer](https://explorer.solana.com/tx/5orjCZtHazFRFqMgDMSv2YY2HgRy1ewHNdXpJAvvBykVd7kiJAS7Aqxs7xs7rC6PSvcRw9rt5pJ1TTe8kVvdKguH?cluster=devnet) |
| fund actor transaction fees and rent | Tops up the borrower’s devnet SOL for transactions and rent. | [Explorer](https://explorer.solana.com/tx/44GDdoiXiGddbvmKvqiqv5rbCvdsTZEgp8sRdDkvNWsMbwVtCnnMRCvSk23kD1CHwQmGXJg8LoT4nste5k2CmgMR?cluster=devnet) |
| fund mock token ATA | Funds the borrower’s Mock SPCX account. | [Explorer](https://explorer.solana.com/tx/4HrVv6HHuy9LkcnceH3JY3sXz4WNPFnLyqWdBDWCbDD3S42KcpCSBfedCC53Za2UzLcp9mukCW9pRRAQ4aJ4Rvw1?cluster=devnet) |
| fund mock token ATA | Funds the borrower’s Mock USDC account. | [Explorer](https://explorer.solana.com/tx/4iixp3ppRQrnQBTqcgiMWKDd3TDRXjgL6xSeZ8bQmksHxRqfYyTV9RQjgG8twDdBFeFLyur63XAmb1aQG7W9fEMa?cluster=devnet) |
| fund mock token ATA | Funds the lender’s Mock USDC account. | [Explorer](https://explorer.solana.com/tx/3qw1f4xFfRPmzZC1KToSKpsVudeJ9TJZoFEH43Q9MYYjpnXT7AQAWoyia5fSG4goF5sotPehtbmyUdBkweK6R9Ut?cluster=devnet) |

## 2. Repay and close request 0

[Loan address](https://explorer.solana.com/address/CoqgUhSQ1PJE61FSWmJHWGZpDJnnmPBsjbviA5gHmjt7?cluster=devnet). The borrower received 100 Mock USDC, repaid 101.5 Mock USDC, and got back 100 Mock SPCX. The lender claimed 101 Mock USDC and the treasury received 0.5 Mock USDC.

| Step | What to show | Transaction |
| --- | --- | --- |
| publish oracle and venue price | Refreshes the test price to 125. | [Explorer](https://explorer.solana.com/tx/5M6FqqjgDbnCxpHqk7vVqMqeYLWKY1i7PJHQ8hpSWyXkF6F4Hb5mgvMWdcKmFgGkQgkLJWMYvNwwTr9vxzRgvudS?cluster=devnet) |
| create request | Requests 100 Mock USDC for 60 seconds at 1% whole-term interest. | [Explorer](https://explorer.solana.com/tx/2AQgRk1692QvvsvwCXjbhXP9FtgYY4BF1gYgnSNx5yPg1dpfasy13e7Qa9LmXDT3gicBjHsg3hdVxXoCHMFLwSPg?cluster=devnet) |
| accept and deposit | Escrows 100 Mock SPCX. | [Explorer](https://explorer.solana.com/tx/3bfCd6VCLNuumqcWeo8tgnDVRLv3G4drXKpsh6gaebombwMg7e689Ye6BB7QTAA5yur9w3TcMghjsKAa25YDQ1fy?cluster=devnet) |
| fund loan | Moves the lender’s 100 Mock USDC into the loan and issues the receipt. | [Explorer](https://explorer.solana.com/tx/2SuSpqN3VPj572dxmNsgUUznfvoM8HKakoqjaojQ27EkPDKBYWqniGaJJAwFrUaibAL5DY78M4J1SFw4Ewr4x74M?cluster=devnet) |
| draw down | Pays 100 Mock USDC to the borrower and starts the term. | [Explorer](https://explorer.solana.com/tx/5HcMEidwVAbdk3FMqA21FUPvRGjwpsPg1cjS3atX7sDCXwRabLXMYc9YyipwPbt63kRzu5N8uJqCj3BsYSGQB8qB?cluster=devnet) |
| repay | Collects 101.5 Mock USDC, pays the fee, and returns all 100 Mock SPCX. | [Explorer](https://explorer.solana.com/tx/5qjfvb6TXKRsavLkSPsTaHWV3QAncsz3kEg3ddGa9x1ues6LnYmrTKXw3STuBfpQ8Hqfn9WyFj4JxGZtaK8F8JZD?cluster=devnet) |
| claim repayment | Pays 101 Mock USDC to the original lender. | [Explorer](https://explorer.solana.com/tx/38jxfUc5sdrbeWq51xhvddCDuK6J2Q5Dym6HW7cmQ565n5ExXLf1PrqHagj6gEU5q2r76uUtWASjC5zuo6KkSdSo?cluster=devnet) |
| sweep and close resolved position | Closes the request, loan, and both vaults and returns rent to the recorded payers. | [Explorer](https://explorer.solana.com/tx/3E9EUoi1sDYjqrzPMUcrpwTPr9haE2Gbv6wi5kcuJzgBPxRvg9W4qE4zCWiDFJZTm8KbuLD6WFuvuvDFwWZrsbct?cluster=devnet) |

## 3. Liquidate and sweep request 1

[Loan address](https://explorer.solana.com/address/F7UjZnLuqYPEH2C3S95KkhgGALKR4G9JeTX8gKeEDzc6?cluster=devnet). After maturity, the venue bought 100 Mock SPCX at 120 Mock USDC each. Of the 12,000 Mock USDC proceeds, the lender received 101, the treasury received 0.5, and the borrower received 11,898.5.

| Step | What to show | Transaction |
| --- | --- | --- |
| publish oracle and venue price | Refreshes the origination price to 125. | [Explorer](https://explorer.solana.com/tx/3UmrdD6x2R7i9YBewJrXHbv8qkZmwwLyqzK7wRW3EectdooYt6iTZakNknSTEdNBKLEcbknMTHoqJfH54irNVoRH?cluster=devnet) |
| create request | Opens another 100 Mock USDC request. | [Explorer](https://explorer.solana.com/tx/5EKg4Lb8HGEhDeBysTWAz8V1G5E8ZzgJuEy6jhbbQoynsQbhKEkW17hyKtiTzpE8hbjnvGmZP2D21aKCFruEZPQd?cluster=devnet) |
| accept and deposit | Escrows 100 Mock SPCX. | [Explorer](https://explorer.solana.com/tx/fyDArdQiNJKZh7rMwpaBkY1B7fXjfx2NfCqZkPhg6tSc3ysEt98ixmBGDASYMeMwJmpHVynU7SxFWbNt591cgt9?cluster=devnet) |
| fund loan | Funds 100 Mock USDC and issues a new receipt. | [Explorer](https://explorer.solana.com/tx/5hn8h5L1RgANRiUA7ngVhz2NLnL97EwwN21r5iwv45g15bZVMtC8jh1bBM5BhTUWtu9EX2X9E65t7h2tdorpdrwz?cluster=devnet) |
| draw down | Pays the borrower and starts the 60-second term. | [Explorer](https://explorer.solana.com/tx/3yKQwGzSEMXFjHRFxGsvEkAFtY87QFmThpzgfpEVnWmTpRj8T3TVAZGyXPmnwRmTMKVGejgz7i9HN8BZg6Axbkfz?cluster=devnet) |
| mark default after maturity | Marks the unpaid loan in default after on-chain maturity. | [Explorer](https://explorer.solana.com/tx/3VuZc6fg681DWPz99HEw8ZCp8uKmAMShgsz8p72b3mkafnfM9XbKb8S43HqJkmEmEMTfiVuPnsG79b4i3KmPJoxE?cluster=devnet) |
| publish oracle and venue price | Updates the test oracle and venue price to 120. | [Explorer](https://explorer.solana.com/tx/5rCSr2jUrCysuGrj5amxJiWK3TMJZGJNYnTrVHy8UsGRVrDkYEcvPV3CFS7Qok5PzCGKkFN6dZY3sKFkca2sWs5G?cluster=devnet) |
| settle default through venue | Swaps 100 Mock SPCX for 12,000 Mock USDC through the test venue. | [Explorer](https://explorer.solana.com/tx/2nnYnkiXnmtYtTS9kp3gwvK8SPJHkayzg1np9oVzdnYFLyVrJ5pAhESGD4oXtjNR7Y5mhzwnbmdobxwZmhaxDWJm?cluster=devnet) |
| claim recovery | Pays the original lender 101 Mock USDC. | [Explorer](https://explorer.solana.com/tx/3xoYJDmRZgVLbt8moeULUdk9DNgfmkkywvw4jWyNHBkE53C3Paz9de2oJWLWfH46h3YgZT4RQxSrYdhku1Y4Ju3B?cluster=devnet) |
| claim surplus | Pays the borrower 11,898.5 Mock USDC in a separate transaction. | [Explorer](https://explorer.solana.com/tx/4CjmQrhzxgQ4rEPvsVGc2Y4gDooSFEfLjffAV6nteE9NiUWYhqFvzc9VpvwZXZREKb7cknyPbvp2ZHYZyYhwVC9m?cluster=devnet) |
| donate seven base units for cleanup sweep | Adds 0.000007 Mock USDC to exercise the cleanup sweep. | [Explorer](https://explorer.solana.com/tx/4TztNTCsZAa3296fFTeG3YSJHQ5Zmcdrs3gwFsyDQe1R2PRmApCEXv5iZbKz57pSrtZqc5WxXa2TXYuxPZ4Hp8DT?cluster=devnet) |
| sweep and close resolved position | Sweeps the donated units to the borrower, closes the protocol accounts, and returns rent. | [Explorer](https://explorer.solana.com/tx/A7X5pMnEZEtwQJvLoxRPMV2fw81GpM6HCifbS7EdNtXFbQ3EcoPMVrKMeJWJzCes5eE3f6jyCPt15y16ogUUdp8?cluster=devnet) |

## 4. Prepare the undrawn refund for request 2

[Loan address](https://explorer.solana.com/address/5C3CmBvj23B6LkdVjLwzhGrAtaXa7qPcP4wmsEHkR8Ph?cluster=devnet). The borrower deposited 100 Mock SPCX and the lender funded 100 Mock USDC. The loan remains undrawn. The refund becomes eligible at **2026-12-15 15:51:07 UTC** (chain Unix time `1797349867`).

| Step | What to show | Transaction |
| --- | --- | --- |
| publish oracle and venue price | Restores the test price to 125. | [Explorer](https://explorer.solana.com/tx/4sua6mz3X4q1bSZ2RdAHqL8iQFkoMo52fFX8ruk3DTKGDVrYoRRDpVkbmjh3Y2EmDXYdGcb4uBYnWTkDfytaHfQE?cluster=devnet) |
| create request | Opens the undrawn refund scenario. | [Explorer](https://explorer.solana.com/tx/BUiMoVsHr5Z9C51JjhubKgG2LJPyszx8eH5aqFoLMbBjTkdLt9uhRPxGvvjUwgWEyqaW1QK7VcEasnGGG2DXow7?cluster=devnet) |
| accept and deposit | Escrows 100 Mock SPCX. | [Explorer](https://explorer.solana.com/tx/WppY6dBGhyNmAWkvJqG2MmGk1D5CdcPhQt4KwHHYcHN8LTaMSktATppwk1pS5Lvj5qq9TesPWecmPFeRaFf6J7g?cluster=devnet) |
| fund loan | Places 100 Mock USDC in the vault and starts the 24-hour drawdown window. | [Explorer](https://explorer.solana.com/tx/4dQmoY3ms96DB7N9sQ4wCQYsdkQGQTe9YtYhW3yZkdbpfpk8spQFnUvMZPfWSBThPFTauViPB5n5GCfbBFwftGQQ?cluster=devnet) |

After the chain clock reaches the deadline, `scripts/devnet.sh refund demo` submits the refund and closes the resolved accounts. The [devnet runbook](devnet.md) records the deployment and funding steps.
