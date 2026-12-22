### Security

- `rullst-capital`: the InfinitePay adapter's `confirm_one_off_payment` refuses with `InvalidCharge` a transaction already confirmed paid for another order, whatever `payment_check` answers. InfinitePay binds the order, transaction and slug itself (live check, 15 December 2026); this is a local second check. The record is process-wide, keeps the most recent 65,536 paid transactions and is lost on restart; confirming the same order again still succeeds. The README now asks applications to store `transaction_id()` under a unique constraint.
