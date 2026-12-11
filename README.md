# laminate-verification

Verification rule adapters for [Laminate](https://github.com/taotieren/laminate).

Implements `VerificationRule` from `laminate-core` over derived analysis
contexts. The initial rules cover thermal results: an error-level junction
temperature limit and a warning-level close-coupling delta check. Rules are
read-only and can be extended without changing the domain model.

```rust
use laminate_core::verification::verify;
use laminate_verification::default_rules;

let rules = default_rules();
let refs: Vec<&dyn VerificationRule> = rules.iter().map(|r| r.as_ref()).collect();
let report = verify(&context, &refs);
```

## License

Dual-licensed under either of:

- MIT (`LICENSE-MIT`)
- Apache License 2.0 (`LICENSE-APACHE`)

at your option.
